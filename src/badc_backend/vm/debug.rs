//! Interactive source-level debugger over the SSA VM interpreter.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use super::ssa::engine::{
    self, Entered, Entering, Live, Machine, Monitor, Outcome, ParkedStack, Phase, Stack, StackFrame,
};
use super::ssa::{self, Frame, Memory, Program as SsaProgram};
use super::{Launch, Linked, RunOptions, host_index_u64};
use crate::badc_backend::host::Host;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::ir::{FunctionSsa, Inst, InstSrc, ValueId};
use crate::badc_codegen::program::Program;
use crate::badc_codegen::simd::SveElem;
use crate::badc_codegen::softfp;
use crate::badc_codegen::target::{LongDoubleKind, Target};
use crate::badc_codegen::types;
use crate::badc_codegen::types::Ty;
use crate::badc_codegen::types::{EnumDef, SetElement, SetInfo, StructDef, StructField, SveType};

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
    pub(super) quals: crate::badc_codegen::types::QualifierTable,
    pub(super) enums: Vec<EnumDef>,
    /// The name and type of each typedef the unit's objects spell, by
    /// symbol index.
    pub(super) typedefs: BTreeMap<u32, (String, i64)>,
}

#[derive(Debug, Clone)]
pub(super) struct DebugFuncInfo {
    pub(super) unit_idx: usize,
    pub(super) source_name: Option<String>,
    pub(super) is_user: bool,
    pub(super) locals: Vec<DebugLocal>,
}

impl VmDebugInfo {
    fn function_name<'a>(&'a self, idx: usize, func: &'a FunctionSsa) -> &'a str {
        self.funcs
            .get(idx)
            .and_then(|d| d.source_name.as_deref())
            .unwrap_or(&func.name)
    }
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
    pub(super) vla_extra_high_slots: Box<[i64]>,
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
    HostSuspended {
        tag: u64,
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

/// A set of block indices, the first 64 in one word.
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

/// A frame of the debugged program.
type StoredFrame = StackFrame<FrameDebug>;

/// A frame's stepping state.
struct FrameDebug {
    /// The frame's identity in [`StackFrameInfo::id`].
    id: u64,
    /// The calls between the root and the frame made by a library function
    /// or by a function without line information; a step does not stop in a
    /// frame above its own level.
    level: u32,
    /// The user source line the frame is on.
    cur_loc: Option<(u32, u32)>,
    /// The blocks run since `cur_loc` began: a jump back into one enters the
    /// line again.
    visited: BlockVisited,
    revisited: bool,
}

/// Where a resumed run stops, besides a breakpoint where a line begins. A
/// step stops as gdb's and lldb's do: step into at the next line that
/// begins in the step's frame or in a function it calls, step over at the
/// next line of its frame, step out where the frame returns to; and each
/// stops where the frame returns to when it returns first.
#[derive(Clone, Copy, Debug)]
enum ActiveStep {
    /// The first boundary in user code: [`StopReason::Entry`].
    StartPaused,
    /// The next boundary in user code: [`StopReason::Pause`].
    Land,
    Continue,
    StepInto {
        frame: u64,
        stack: u64,
        level: u32,
    },
    StepOver {
        frame: u64,
    },
    StepOut {
        frame: u64,
    },
    /// The step's frame returned: the next boundary in user code on stack
    /// `stack` at most `depth` frames deep.
    Finish {
        stack: u64,
        depth: usize,
    },
}

/// The stepping state the engine's monitor reads and updates.
struct Stepper {
    breakpoints: BTreeSet<(u32, u32)>,
    step: Option<ActiveStep>,
    total_steps: u64,
    /// The instructions and terminators left in the slice.
    budget: u64,
    next_frame_id: u64,
    /// Why the run stopped; `None` when its slice ran out.
    stopped: Option<StopReason>,
    /// The active stack's bottom frame and its depth.
    stack: u64,
    depth: usize,
}

/// The source location of `src` in function `func_idx` when both are user
/// code.
fn user_loc(
    debug: &VmDebugInfo,
    user_file_mask: &[bool],
    func_idx: usize,
    src: InstSrc,
) -> Option<(u32, u32)> {
    let user = src.line > 0
        && debug.funcs.get(func_idx).is_some_and(|f| f.is_user)
        && user_file_mask.get(src.file as usize).copied() == Some(true);
    user.then_some((src.file, src.line))
}

/// The debugger as the engine's monitor.
struct Watch<'w> {
    stepper: &'w mut Stepper,
    debug: &'w VmDebugInfo,
    user_file_mask: &'w [bool],
    trace: bool,
}

impl Watch<'_> {
    /// Whether the run stops at a boundary of the top frame in `block` at
    /// `loc`, its user source location; one that does not stop is run.
    fn stops(&mut self, data: &mut FrameDebug, block: usize, loc: Option<(u32, u32)>) -> bool {
        let entry = loc.is_some_and(|loc| {
            let entered = data.cur_loc != Some(loc) || data.revisited;
            if entered {
                data.cur_loc = Some(loc);
                data.visited.reset(block);
                data.revisited = false;
            }
            entered
        });
        let st = &mut *self.stepper;
        let reason = loc.and_then(|loc| match st.step? {
            ActiveStep::StartPaused => Some(StopReason::Entry),
            _ if entry && st.breakpoints.contains(&loc) => Some(StopReason::Breakpoint),
            ActiveStep::Land => Some(StopReason::Pause),
            ActiveStep::Continue | ActiveStep::StepOut { .. } => None,
            ActiveStep::StepInto { stack, level, .. } => {
                (entry && st.stack == stack && data.level <= level).then_some(StopReason::Step)
            }
            ActiveStep::StepOver { frame } => {
                (entry && data.id == frame).then_some(StopReason::Step)
            }
            ActiveStep::Finish { stack, depth } => {
                (st.stack == stack && st.depth <= depth).then_some(StopReason::Step)
            }
        });
        if reason.is_some() || st.budget == 0 {
            st.stopped = reason;
            return true;
        }
        st.budget -= 1;
        st.total_steps += 1;
        false
    }
}

impl Monitor for Watch<'_> {
    type Data = FrameDebug;
    const OBSERVES: bool = true;

    fn enter(
        &mut self,
        _: &SsaProgram<'_>,
        _: &mut Memory,
        call: Entering<'_, FrameDebug>,
    ) -> Result<Entered<FrameDebug>, C5Error> {
        let id = self.stepper.next_frame_id;
        self.stepper.next_frame_id += 1;
        let level = call.caller.map_or(0, |(caller, func_idx)| {
            let opaque =
                call.callback || !self.debug.funcs.get(func_idx).is_some_and(|f| f.is_user);
            caller.level + u32::from(opaque)
        });
        Ok(Entered::Frame(FrameDebug {
            id,
            level,
            cur_loc: None,
            visited: BlockVisited::with_entry(),
            revisited: false,
        }))
    }

    /// A step in a frame that tail-calls ends where its callee returns.
    fn replaced(&mut self, data: &mut FrameDebug, callers: &[Live<'_, FrameDebug>]) {
        self.left(data, 0, callers);
    }

    fn left(&mut self, data: &mut FrameDebug, _: i64, callers: &[Live<'_, FrameDebug>]) {
        let st = &mut *self.stepper;
        if let Some(
            ActiveStep::StepInto { frame, .. }
            | ActiveStep::StepOver { frame }
            | ActiveStep::StepOut { frame },
        ) = st.step
            && frame == data.id
        {
            st.step = Some(match callers.first() {
                Some(bottom) => ActiveStep::Finish {
                    stack: bottom.data.id,
                    depth: callers.len(),
                },
                None => ActiveStep::Continue,
            });
        }
    }

    fn resume(&mut self, stack: &Stack<'_, FrameDebug>) {
        self.stepper.stack = stack.bottom().map_or(0, |d| d.id);
        self.stepper.depth = stack.depth();
    }

    fn before(
        &mut self,
        frame: &Frame<'_>,
        data: &mut FrameDebug,
        v: ValueId,
    ) -> Result<bool, C5Error> {
        if matches!(frame.func.insts[v as usize], Inst::Phi { .. }) {
            return Ok(false);
        }
        let src = frame
            .func
            .inst_src
            .get(v as usize)
            .copied()
            .unwrap_or_default();
        let loc = user_loc(self.debug, self.user_file_mask, frame.func_idx, src);
        let stop = self.stops(data, frame.block_idx, loc);
        if !stop && self.trace {
            engine::trace(frame, v);
        }
        Ok(stop)
    }

    fn before_exit(&mut self, frame: &Frame<'_>, data: &mut FrameDebug) -> bool {
        let src = frame.func.blocks[frame.block_idx].term_src;
        let loc = user_loc(self.debug, self.user_file_mask, frame.func_idx, src);
        self.stops(data, frame.block_idx, loc)
    }

    fn goto(&mut self, data: &mut FrameDebug, to: usize) {
        if !data.visited.insert(to) {
            data.revisited = true;
        }
    }
}

/// The instructions a pause runs to land on user code.
const LANDING_STEPS: usize = 100_000;

/// Interactive steppable debugger over the SSA VM.
pub struct VmDebugger<H: Host, Runtime> {
    runtime: core::marker::PhantomData<fn() -> Runtime>,
    launch: Launch,
    options: RunOptions,
    host: H,
    binding_names: Vec<String>,
    ssa_funcs: Result<Vec<FunctionSsa>, C5Error>,
    ent_pc_to_idx: BTreeMap<usize, usize>,
    target: Target,
    debug: VmDebugInfo,
    user_files: BTreeSet<String>,
    user_file_mask: Vec<bool>,
    /// Per unified `file_idx`, sorted unique executable line numbers.
    breakable_by_file: BTreeMap<u32, Vec<u32>>,
    /// Per unified `file_idx`, `(min_line, max_line)` span of each user function.
    fn_line_spans: BTreeMap<u32, Vec<(u32, u32)>>,
    mem: Option<Memory>,
    argv: [i64; 3],
    active: ParkedStack<FrameDebug>,
    coros: BTreeMap<usize, ParkedStack<FrameDebug>>,
    phase: Phase,
    /// The entry function's result.
    status: i64,
    stepper: Stepper,
    /// Pending host suspension tag when waiting on [`Self::resume_after_host`].
    host_suspended: Option<u64>,
}

impl<H: Host, Runtime> VmDebugger<H, Runtime> {
    pub(crate) fn with_runtime(
        program: Program,
        host: H,
        #[cfg(feature = "linker")]
        sources: &dyn crate::badc_backend::linker::on_demand::RuntimeSources,
    ) -> Self {
        #[cfg(feature = "linker")]
        let sources = Some(sources);
        #[cfg(not(feature = "linker"))]
        let sources = None;
        let linked = Linked::new(program, sources, true, &|n| host.supplies_ext(n));
        Self::from_linked(linked, host)
    }

    fn from_linked(linked: Linked, host: H) -> Self {
        let ent_pc_to_idx = match linked.funcs.as_ref() {
            Ok(funcs) => ssa::entry_index(funcs),
            Err(_) => BTreeMap::new(),
        };
        let mut dbg = Self {
            runtime: core::marker::PhantomData,
            launch: linked.launch,
            options: RunOptions::default(),
            host,
            binding_names: linked.binding_names,
            ssa_funcs: linked.funcs,
            ent_pc_to_idx,
            target: linked.target,
            debug: linked.debug.unwrap_or_default(),
            user_files: BTreeSet::new(),
            user_file_mask: Vec::new(),
            breakable_by_file: BTreeMap::new(),
            fn_line_spans: BTreeMap::new(),
            mem: None,
            argv: [0; 3],
            active: ParkedStack::root(),
            coros: BTreeMap::new(),
            phase: Phase::NotStarted,
            status: 0,
            stepper: Stepper {
                breakpoints: BTreeSet::new(),
                step: None,
                total_steps: 0,
                budget: 0,
                next_frame_id: 1,
                stopped: None,
                stack: 0,
                depth: 0,
            },
            host_suspended: None,
        };
        dbg.rebuild_line_index();
        dbg
    }

    /// As [`super::Vm::with_trace`].
    pub fn with_trace(mut self) -> Self {
        self.options.trace = true;
        self
    }

    /// As [`super::Vm::with_args`].
    pub fn with_args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.options.set_args(args);
        self
    }

    /// As [`super::Vm::with_pointer_tracking`].
    pub fn with_pointer_tracking(mut self) -> Self {
        self.options.track_pointers = true;
        self
    }

    /// As [`super::Vm::with_memory_limit`].
    pub fn with_memory_limit(mut self, bytes: u64) -> Self {
        self.options.memory_limit = bytes;
        self
    }

    /// As [`super::Vm::with_sve_vector_bits`].
    pub fn with_sve_vector_bits(mut self, bits: usize) -> Self {
        self.options.set_sve_vector_bits(bits);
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
        self.stepper.total_steps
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
        self.stepper.breakpoints.clear();
        let mut out = Vec::with_capacity(bps.len());
        for (file, req_line) in bps {
            let resolved = self.resolve_breakpoint(file, *req_line);
            if let Some((fidx, line)) = resolved {
                self.stepper.breakpoints.insert((fidx, line));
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

    /// Where frame `cf` is: the top frame at its next instruction or
    /// terminator, a caller at its call.
    fn frame_current_loc(&self, cf: &StoredFrame, is_top: bool) -> Option<(u32, u32)> {
        let func = self.ssa_funcs.as_ref().ok()?.get(cf.func_idx)?;
        let at = |v: ValueId| func.inst_src.get(v as usize).filter(|s| s.line > 0);
        let src = if is_top && !cf.is_host_suspended() {
            func.blocks.get(cf.block_idx).and_then(|b| {
                let (start, end) = (b.inst_range.start, b.inst_range.end);
                match start + cf.cursor.pos as u32 {
                    v if v < end => at(v),
                    _ if b.term_src.line > 0 => Some(&b.term_src),
                    _ => (end > start).then(|| at(end - 1)).flatten(),
                }
            })
        } else {
            cf.call_site(func).and_then(at)
        };
        src.map(|s| (s.file, s.line)).or(cf.data.cur_loc)
    }

    fn current_location(&self) -> Option<SourceLoc> {
        let top = self.active.frames.last()?;
        let loc = self.frame_current_loc(top, true)?;
        Some(self.loc_to_source(loc))
    }

    fn paused(&self, reason: StopReason) -> DebugStop {
        DebugStop::Paused {
            reason,
            location: self.current_location(),
            steps: self.stepper.total_steps,
        }
    }

    fn terminal_stop(&self) -> Option<DebugStop> {
        match &self.phase {
            Phase::Exited(code) => Some(DebugStop::Exited {
                code: *code,
                steps: self.stepper.total_steps,
            }),
            Phase::Faulted(err) => Some(DebugStop::Faulted {
                error: err.clone(),
                location: self.current_location(),
                steps: self.stepper.total_steps,
            }),
            _ => None,
        }
    }

    /// Load the program and enter its first phase. A program that cannot be
    /// loaded is an error, as [`super::Vm::run`] reports it; a first frame
    /// that cannot be entered faults the run.
    fn ensure_started(&mut self) -> Result<(), C5Error> {
        if self.phase != Phase::NotStarted {
            return Ok(());
        }
        let funcs = self.ssa_funcs.as_ref().map_err(|e| e.clone())?;
        if funcs.is_empty() {
            return Err(C5Error::Runtime("empty program".to_string()));
        }
        let prog = SsaProgram::new(funcs, &self.ent_pc_to_idx, self.target)
            .with_bindings(&self.binding_names)
            .with_host_ext(&self.host)
            .with_tls_base(self.launch.tls_base);
        let env = self.host.environment();
        let (mem, argv) = engine::load(&prog, &self.launch, &self.options, &env, self.target)?;
        self.mem = Some(mem);
        self.argv = argv;
        self.enter_phase(Phase::NotStarted.next(&self.launch, 0));
        Ok(())
    }

    /// Run `f` on the machine over the debugger's memory and stacks.
    fn with_machine<R>(
        &mut self,
        f: impl FnOnce(&mut Machine<'_, '_, H, FrameDebug>, &mut Watch<'_>) -> R,
    ) -> R {
        let funcs = self.ssa_funcs.as_deref().unwrap_or(&[]);
        let prog = SsaProgram::new(funcs, &self.ent_pc_to_idx, self.target)
            .with_bindings(&self.binding_names)
            .with_host_ext(&self.host)
            .with_tls_base(self.launch.tls_base);
        let mut active = core::mem::replace(&mut self.active, ParkedStack::root()).attach(funcs);
        let mut coros: BTreeMap<_, _> = (core::mem::take(&mut self.coros).into_iter())
            .map(|(ctx, stack)| (ctx, stack.attach(funcs)))
            .collect();
        let mut machine = Machine {
            prog: &prog,
            mem: self.mem.as_mut().expect("a started run has memory"),
            host: &mut self.host,
            active: &mut active,
            coros: &mut coros,
        };
        let mut watch = Watch {
            stepper: &mut self.stepper,
            debug: &self.debug,
            user_file_mask: &self.user_file_mask,
            trace: self.options.trace,
        };
        let out = f(&mut machine, &mut watch);
        self.active = active.park();
        self.coros = (coros.into_iter())
            .map(|(ctx, stack)| (ctx, stack.park()))
            .collect();
        out
    }

    /// Enter the bottom frame of `phase`; the stop when the run ends there.
    fn enter_phase(&mut self, phase: Phase) -> Option<DebugStop> {
        self.phase = phase;
        let funcs = self.ssa_funcs.as_deref().unwrap_or(&[]);
        let prog = SsaProgram::new(funcs, &self.ent_pc_to_idx, self.target);
        let at_exit = &mut self.mem.as_mut().expect("a started run has memory").at_exit;
        let root = (self
            .phase
            .root(&prog, &self.launch, &self.argv, self.status, at_exit))
        .map(|root| root.map(|(func_idx, args)| (func_idx, args.to_vec())));
        let entered = root.map(|root| {
            let (func_idx, args) = root?;
            self.with_machine(|m, w| m.push_root(w, func_idx, &args, Vec::new()))
        });
        match entered {
            Some(Ok(())) => None,
            Some(Err(e)) => self.handle_runtime_error(e),
            None => {
                self.stepper.step = None;
                self.terminal_stop()
            }
        }
    }

    /// Start or continue execution according to `mode`, executing at most
    /// `max_steps` SSA instructions before yielding. A session not started
    /// yet starts paused at its first user line for every mode but
    /// [`StepMode::Continue`].
    pub fn resume(&mut self, mode: StepMode, max_steps: usize) -> Result<DebugStop, C5Error> {
        if let Some(tag) = self.host_suspended {
            return Ok(DebugStop::HostSuspended {
                tag,
                steps: self.stepper.total_steps,
            });
        }
        let fresh = self.phase == Phase::NotStarted;
        self.ensure_started()?;
        if let Some(stop) = self.terminal_stop() {
            return Ok(stop);
        }
        self.set_step_mode(mode, fresh);
        self.resume_slice(max_steps)
    }

    fn set_step_mode(&mut self, mode: StepMode, fresh: bool) {
        let stack = self.active.frames.first().map_or(0, |f| f.data.id);
        let top = self.active.frames.last().map(|f| (f.data.id, f.data.level));
        self.stepper.step = Some(match (mode, top) {
            (StepMode::Continue, _) => ActiveStep::Continue,
            (StepMode::StartPaused, _) | (_, None) => ActiveStep::StartPaused,
            _ if fresh => ActiveStep::StartPaused,
            (StepMode::StepInto, Some((frame, level))) => ActiveStep::StepInto {
                frame,
                stack,
                level,
            },
            (StepMode::StepOver, Some((frame, _))) => ActiveStep::StepOver { frame },
            (StepMode::StepOut, Some((frame, _))) => ActiveStep::StepOut { frame },
        });
    }

    /// Complete a pending [`DebugStop::HostSuspended`] with scalar return
    /// value `ret` and resume execution. When `mode` is `None`, continues the
    /// stepping mode that was active when the host suspended.
    pub fn resume_after_host(
        &mut self,
        ret: i64,
        mode: Option<StepMode>,
        max_steps: usize,
    ) -> Result<DebugStop, C5Error> {
        if let Some(stop) = self.terminal_stop() {
            return Ok(stop);
        }
        if self.host_suspended.take().is_none() {
            return Err(C5Error::Runtime(
                "vm_debug: resume_after_host called when not host-suspended".to_string(),
            ));
        }
        if let Err(e) = self.with_machine(|m, w| m.complete_host_suspend(w, ret))
            && let Some(stop) = self.handle_runtime_error(e)
        {
            return Ok(stop);
        }
        if let Some(m) = mode {
            self.set_step_mode(m, false);
        }
        self.resume_slice(max_steps)
    }

    /// Continue a previously yielded debug operation for up to `max_steps` instructions.
    pub fn resume_slice(&mut self, max_steps: usize) -> Result<DebugStop, C5Error> {
        if let Some(stop) = self.terminal_stop() {
            return Ok(stop);
        }
        if let Some(tag) = self.host_suspended {
            return Ok(DebugStop::HostSuspended {
                tag,
                steps: self.stepper.total_steps,
            });
        }
        if self.phase == Phase::NotStarted {
            return self.resume(StepMode::StartPaused, max_steps);
        }
        if self.stepper.step.is_none() {
            return Ok(self.paused(StopReason::Pause));
        }
        self.stepper.budget = max_steps.max(1) as u64;
        loop {
            match self.with_machine(|m, w| m.run(w)) {
                Ok(Outcome::Stopped) => {
                    let Some(reason) = self.stepper.stopped.take() else {
                        return Ok(DebugStop::Yielded {
                            steps: self.stepper.total_steps,
                        });
                    };
                    self.stepper.step = None;
                    self.enter_reported_line();
                    return Ok(self.paused(reason));
                }
                Ok(Outcome::Suspended(tag)) => {
                    self.host_suspended = Some(tag);
                    return Ok(DebugStop::HostSuspended {
                        tag,
                        steps: self.stepper.total_steps,
                    });
                }
                Ok(Outcome::Returned(r)) => {
                    if self.phase == Phase::Entry {
                        self.status = r;
                    }
                    let next = self.phase.next(&self.launch, self.status);
                    if let Some(stop) = self.enter_phase(next) {
                        return Ok(stop);
                    }
                }
                Err(e) => {
                    if let Some(stop) = self.handle_runtime_error(e) {
                        return Ok(stop);
                    }
                }
            }
        }
    }

    /// The top frame is on the line a stop reports, so the next step leaves
    /// it rather than stopping on it again.
    fn enter_reported_line(&mut self) {
        let loc = (self.active.frames.last()).and_then(|top| self.frame_current_loc(top, true));
        if let (Some(loc), Some(top)) = (loc, self.active.frames.last_mut())
            && top.data.cur_loc != Some(loc)
        {
            top.data.cur_loc = Some(loc);
            top.data.visited.reset(top.block_idx);
            top.data.revisited = false;
        }
    }

    /// Pause the run at the next boundary in user code, within
    /// `LANDING_STEPS` instructions, else where it is. A session not
    /// started yet starts paused as [`StepMode::StartPaused`] starts it; a
    /// paused one stays where it is.
    pub fn pause_now(&mut self) -> Result<DebugStop, C5Error> {
        if let Some(stop) = self.terminal_stop() {
            return Ok(stop);
        }
        if let Some(tag) = self.host_suspended {
            self.stepper.step = Some(ActiveStep::Land);
            return Ok(DebugStop::HostSuspended {
                tag,
                steps: self.stepper.total_steps,
            });
        }
        let stop = if self.phase == Phase::NotStarted {
            self.resume(StepMode::StartPaused, LANDING_STEPS)?
        } else if self.stepper.step.is_none() {
            return Ok(self.paused(StopReason::Pause));
        } else {
            self.stepper.step = Some(ActiveStep::Land);
            self.resume_slice(LANDING_STEPS)?
        };
        Ok(match stop {
            DebugStop::Yielded { .. } => {
                self.stepper.step = None;
                self.enter_reported_line();
                self.paused(StopReason::Pause)
            }
            stop => stop,
        })
    }

    /// The stop an error ends the run with, or `None` when the run goes on:
    /// an `exit()` goes on to the functions `atexit` registered and the
    /// destructors, `_Exit()` and `abort()` end it, and a fault keeps the
    /// frames for inspection.
    fn handle_runtime_error(&mut self, e: C5Error) -> Option<DebugStop> {
        self.host_suspended = None;
        match ssa::exit_status_of(&e) {
            Some((status, true)) => {
                self.with_machine(|m, _| m.abandon_frames());
                self.status = status;
                return self.enter_phase(self.phase.on_exit(&self.launch, status));
            }
            Some((code, false)) => {
                self.active.frames.clear();
                self.phase = Phase::Exited(code);
            }
            None => self.phase = Phase::Faulted(e.to_string()),
        }
        self.stepper.step = None;
        self.terminal_stop()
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
        let name = self.debug.function_name(cf.func_idx, func);
        let name = if name.is_empty() {
            format!("fn_{}", func.ent_pc)
        } else {
            name.to_string()
        };
        StackFrameInfo {
            id: cf.data.id,
            index,
            function: name,
            file,
            line,
            is_user,
        }
    }

    /// Return the active call stack, innermost frame first.
    /// Very deep stacks are bounded to `MAX_STACK_FRAMES`, preserving the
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
        let plain = self.debug.units[unit_idx].quals.format_type(ty, structs);
        if let (Some(spelled), Some(rest)) = (
            self.debug.units[unit_idx]
                .quals
                .format_type_over(ty, name, *base_ty),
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
        let read_slot = |slot, offset| {
            cf.slot_addr(func, slot)
                .and_then(|a| a.checked_add(offset))
                .and_then(|a| mem.peek_bytes(a, 8))
                .map(|b| u64::from_le_bytes(b.try_into().unwrap()))
        };
        let ptr_addr = read_slot(ptr_slot, local.slot_offset as usize);
        let read_bound = |slot, dim: usize| {
            // A captured open array stores the pointer and every HIGH
            // together in the enclosing procedure's capture frame.
            let offset = if local.vla_high && slot == ptr_slot {
                (local.slot_offset as usize).checked_add(8 * (dim + 1))?
            } else {
                0
            };
            read_slot(slot, offset)
        };
        // An SVE object's size is the vector length's (an eighth of it for
        // a predicate), which its declaration does not keep in a slot.
        let sve = self.sve_type(unit_idx, local.type_tag);
        let byte_size = match sve {
            Some(SveType::Vector { .. }) => Some(mem.sve_vl_bytes as u64),
            Some(SveType::Predicate) => Some(mem.sve_vl_bytes as u64 / 8),
            None => read_bound(size_slot, 0),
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
            let elem = self.debug.units[unit_idx].quals.pointee_ty(local.type_tag);
            let count = |high: u64| high.saturating_add(1).min(u64::from(u32::MAX)) as i64;
            let mut dims = vec![count(bytes)];
            for (i, &slot) in local.vla_extra_high_slots.iter().enumerate() {
                let Some(high) = read_bound(slot, i + 1) else {
                    return DebugVar::leaf(
                        &local.name,
                        format!("{base_type}[*]"),
                        "<unavailable>",
                        None,
                    );
                };
                dims.push(count(high));
            }
            return self.decode_array(&local.name, unit_idx, base, elem, &dims, 0, mem, 0, budget);
        }
        if let Some(sve) = sve {
            let type_name = self.debug.units[unit_idx]
                .quals
                .format_type(local.type_tag, self.unit_structs(unit_idx));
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
                    ret_ty = self.debug.units[unit_idx].quals.pointee_ty(ret_ty);
                }
            }
            let ret = self.debug.units[unit_idx]
                .quals
                .format_type(ret_ty, structs);
            let stars = "*".repeat(fn_ptr_indirection.min(16) as usize);
            return format!("{ret} ({stars}{arr_suffix})(...)");
        }
        let base = self.debug.units[unit_idx].quals.format_type(ty, structs);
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
                if let Some(set) = sd.debug_set.as_deref() {
                    return decode_set(
                        name,
                        &sd.name,
                        addr,
                        set,
                        self.unit_enums(unit_idx),
                        mem,
                        budget,
                    );
                }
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
        let pw = self.target.ptr_width_bytes();
        let Some(bytes) = mem.peek_bytes(addr, pw) else {
            return DebugVar::leaf(name, type_name, "<unreadable>", Some(addr));
        };
        let raw = if pw == 4 {
            u64::from(u32::from_le_bytes(bytes.try_into().unwrap())) as i64
        } else {
            i64::from_le_bytes(bytes.try_into().unwrap())
        };
        let mut expand = None;
        let value = if raw == 0 {
            "NULL".to_string()
        } else if indirection == 1 {
            self.format_code_addr(mem, raw)
        } else {
            if !ssa::is_tagged_addr(self.target, raw) {
                let target_addr = host_index_u64(raw as u64);
                if mem.peek_bytes(target_addr, pw).is_some() {
                    expand = Some(ExpandRef {
                        unit_idx,
                        type_tag: self.debug.units[unit_idx].quals.pointee_ty(ty),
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

    fn format_code_addr(&self, mem: &Memory, raw: i64) -> String {
        if ssa::decode_import_addr(self.target, raw).is_some() {
            if let Some(name) = mem.proc_name(raw) {
                return format!("&{name}");
            }
            return format!("0x{:x}", raw as u64);
        }
        let target_pc = ssa::decode_code_addr(self.target, raw);
        if let (Some(pc), Ok(funcs)) = (target_pc, self.ssa_funcs.as_ref())
            && let Some(&idx) = self.ent_pc_to_idx.get(&pc)
            && let name = self.debug.function_name(idx, &funcs[idx])
            && !name.is_empty()
        {
            return format!("&{name}");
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
        let ptr_size = if types::is_ptr32_ty(ty) {
            4
        } else {
            self.target.ptr_width_bytes()
        };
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
        if ssa::is_tagged_addr(self.target, raw_i64) {
            let value = self.format_code_addr(mem, raw_i64);
            return DebugVar::leaf(name, type_name, value, Some(addr));
        }
        let target_addr = host_index_u64(raw);
        let pointee_ty = self.debug.units[unit_idx].quals.pointee_ty(ty);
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

/// A set stores the lowest ordinal in the low bit of its first byte.
/// Ignore unused bits in its final word and bound dense previews just
/// as for arrays.
fn decode_set(
    name: &str,
    type_name: &str,
    addr: usize,
    set: &SetInfo,
    enums: &[EnumDef],
    mem: &Memory,
    budget: &mut usize,
) -> DebugVar {
    let Some(bytes) = mem.peek_bytes(addr, set.count.div_ceil(8)) else {
        return DebugVar::leaf(name, type_name, "<unreadable>", Some(addr));
    };
    let variants = match set.element {
        SetElement::Enum(id) => enums.iter().find(|e| e.tag_id == Some(id)),
        _ => None,
    };
    let mut members = Vec::new();
    let mut total = 0;
    for (i, &byte) in bytes.iter().enumerate() {
        let mut mask = byte;
        while mask != 0 {
            let bit = 8 * i + mask.trailing_zeros() as usize;
            mask &= mask - 1;
            if bit >= set.count {
                break;
            }
            total += 1;
            if members.len() >= MAX_DISPLAY_ELEMS {
                continue;
            }
            let ordinal = set.low + bit as i128;
            let value = match set.element {
                SetElement::Integer => None,
                SetElement::Boolean => {
                    Some(if ordinal == 0 { "FALSE" } else { "TRUE" }.to_string())
                }
                SetElement::Char => u8::try_from(ordinal).ok().and_then(format_char_literal),
                SetElement::Enum(_) => variants
                    .and_then(|e| e.constants.get(ordinal as usize))
                    .map(|(s, _)| s.clone()),
            };
            members.push(value.unwrap_or_else(|| ordinal.to_string()));
        }
    }
    let head = members.len().min(MAX_SUMMARY_ELEMS);
    let mut value = members[..head].join(", ");
    if total > head {
        value.push_str(&format!(", ... ({total})"));
    }
    let mut var = DebugVar::leaf(name, type_name, format!("{{{value}}}"), Some(addr));
    for (i, value) in members.into_iter().take(*budget).enumerate() {
        var.children
            .push(DebugVar::leaf(format!("[{i}]"), "", value, None));
    }
    *budget -= var.children.len();
    if total > var.children.len() {
        var.children.push(DebugVar::leaf(
            format!("... ({} more)", total - var.children.len()),
            "",
            "",
            None,
        ));
    }
    var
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
