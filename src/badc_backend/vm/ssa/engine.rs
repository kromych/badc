//! The interpreter's execution engine. The program's calls are frames on an
//! explicit stack, one stack per coroutine, and one loop runs the top frame
//! of the active stack. A [`Monitor`] observes the loop: [`Plain`] for a run,
//! the translation-time evaluation's budgets, and the debugger's stops. The
//! library functions that call the program back push the callee's frame on
//! the same stack.

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::sort::{self, Sort};
use super::{
    ArgCopies, CODE_POSITION_FIELD, CODE_POSITION_FIELD_32, CallLink, Flow, Frame, Memory, Program,
    branch, collect_call_args, ctfe_track_addr, decode_import_addr, dispatch_callext,
    dispatch_host_or_lib, enter_frame, eval_phis, finish_agg_return, function_at, pass_sve_args,
    run_inst, slot_addr, stage_main_args, word_at,
};
use crate::badc_backend::host::{Host, HostCall};
use crate::badc_backend::vm::{Launch, RunOptions, host_index, host_index_u64};
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::ir::{
    CallOperands, FunctionSsa, Inst, NO_VALUE, OnFrames, Terminator, ValueId,
};
use crate::badc_codegen::op::Intrinsic;

/// A frame of a run: the function's [`Frame`], where it resumes, the call
/// it waits on, and the monitor's data.
pub(in super::super) struct Live<'a, D> {
    frame: Frame<'a>,
    cursor: Cursor,
    wait: Wait,
    landings: Vec<Landing>,
    pub(in super::super) data: D,
}

/// Where the call of `setjmp` at instruction `v` of a frame returns when it
/// is jumped to, and the top of the stack then.
#[derive(Clone)]
struct Landing {
    buffer: usize,
    v: ValueId,
    block_idx: usize,
    cursor: Cursor,
    stack_top: usize,
}

/// What a function of <setjmp.h> does (C99 7.13).
enum Jump {
    Set,
    Go,
}

impl Jump {
    fn of(name: &str) -> Option<Self> {
        match name {
            "setjmp" | "_setjmp" | "_setjmpex" | "sigsetjmp" | "_sigsetjmp" | "__sigsetjmp"
            | "__c5_msvcrt_setjmp" => Some(Self::Set),
            "longjmp"
            | "_longjmp"
            | "siglongjmp"
            | "_siglongjmp"
            | "__longjmp_chk"
            | "__c5_msvcrt_longjmp" => Some(Self::Go),
            _ => None,
        }
    }
}

/// Whether the engine runs the library function `name`, which calls the
/// program back or jumps.
pub(super) fn runs(name: &str) -> bool {
    sort::NAMES.contains(&name) || Jump::of(name).is_some()
}

/// The frames of the root or of a coroutine during a run, and its stack
/// region while another stack is active.
pub(in super::super) struct Stack<'a, D> {
    frames: Vec<Live<'a, D>>,
    region: (usize, usize, usize),
    is_root: bool,
}

impl<'a, D> Stack<'a, D> {
    /// The root stack, over the memory's stack region while it is active.
    pub(in super::super) fn root() -> Self {
        Self {
            frames: Vec::new(),
            region: (0, 0, 0),
            is_root: true,
        }
    }

    pub(in super::super) fn depth(&self) -> usize {
        self.frames.len()
    }

    /// The data of the stack's bottom frame.
    pub(in super::super) fn bottom(&self) -> Option<&D> {
        self.frames.first().map(|f| &f.data)
    }

    /// The stack between runs.
    pub(in super::super) fn park(self) -> ParkedStack<D> {
        ParkedStack {
            frames: self.frames.into_iter().map(StackFrame::park).collect(),
            region: self.region,
            is_root: self.is_root,
        }
    }
}

/// A stack between runs, its frames detached from the program's functions.
pub(in super::super) struct ParkedStack<D> {
    pub(in super::super) frames: Vec<StackFrame<D>>,
    region: (usize, usize, usize),
    is_root: bool,
}

impl<D> ParkedStack<D> {
    pub(in super::super) fn root() -> Self {
        Stack::root().park()
    }

    /// The stack for a run of `funcs`.
    pub(in super::super) fn attach(self, funcs: &[FunctionSsa]) -> Stack<'_, D> {
        Stack {
            frames: self.frames.into_iter().map(|f| f.attach(funcs)).collect(),
            region: self.region,
            is_root: self.is_root,
        }
    }
}

/// A frame between runs: where its slots lie, its registers, where it
/// resumes and the call it waits on.
pub(in super::super) struct StackFrame<D> {
    pub(in super::super) func_idx: usize,
    regs: Vec<i64>,
    is_addr: Vec<bool>,
    arg_is_addr: Vec<bool>,
    stack_base: usize,
    record: usize,
    frame_bytes: usize,
    locals: usize,
    realign_base: usize,
    pub(in super::super) block_idx: usize,
    vregs: BTreeMap<ValueId, [u8; 64]>,
    sregs: BTreeMap<ValueId, Vec<u8>>,
    sve_args: Vec<Option<Vec<u8>>>,
    pack_len: usize,
    pub(in super::super) cursor: Cursor,
    wait: Wait,
    landings: Vec<Landing>,
    pub(in super::super) data: D,
}

impl<D> StackFrame<D> {
    fn park(live: Live<'_, D>) -> Self {
        let Live {
            frame,
            cursor,
            wait,
            landings,
            data,
        } = live;
        Self {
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
            pack_len: frame.pack_len,
            cursor,
            wait,
            landings,
            data,
        }
    }

    fn attach(self, funcs: &[FunctionSsa]) -> Live<'_, D> {
        let frame = Frame {
            func: &funcs[self.func_idx],
            regs: self.regs,
            is_addr: self.is_addr,
            arg_is_addr: self.arg_is_addr,
            stack_base: self.stack_base,
            record: self.record,
            func_idx: self.func_idx,
            frame_bytes: self.frame_bytes,
            locals: self.locals,
            realign_base: self.realign_base,
            block_idx: self.block_idx,
            vregs: self.vregs,
            sregs: self.sregs,
            sve_args: self.sve_args,
            pack_len: self.pack_len,
        };
        Live {
            frame,
            cursor: self.cursor,
            wait: self.wait,
            landings: self.landings,
            data: self.data,
        }
    }

    /// The byte address of slot `off` of this frame of `func`.
    pub(in super::super) fn slot_addr(&self, func: &FunctionSsa, off: i64) -> Option<usize> {
        slot_addr(
            func,
            self.stack_base,
            self.frame_bytes,
            self.locals,
            self.realign_base,
            off,
        )
    }

    /// The instruction of `func` whose call this frame waits on.
    pub(in super::super) fn call_site(&self, func: &FunctionSsa) -> Option<ValueId> {
        if matches!(self.wait, Wait::Nothing) || self.cursor.pos == 0 {
            return None;
        }
        let block = func.blocks.get(self.block_idx)?;
        Some(block.inst_range.start + self.cursor.pos as u32 - 1)
    }

    pub(in super::super) fn is_host_suspended(&self) -> bool {
        matches!(self.wait, Wait::HostSuspend { .. })
    }
}

/// Where a frame resumes in its block.
#[derive(Clone, Copy, Default)]
pub(in super::super) struct Cursor {
    /// The next instruction's index in the block; the block's length at its
    /// terminator.
    pub(in super::super) pos: usize,
    /// The block control came from, whose phis the block's entry assigns.
    prev_block: Option<u32>,
    phis_done: bool,
}

/// What a frame below the top waits for.
#[derive(Default)]
enum Wait {
    #[default]
    Nothing,
    /// The return of the call at instruction `v`; its SVE argument copies
    /// took the stack from `copies`.
    Call {
        v: ValueId,
        copies: usize,
        ret_agg: Option<u32>,
        ret_slot: i64,
    },
    /// The comparison the library function at its instruction asked for.
    Library(Box<Library>),
    /// A host-supplied external call that cooperatively suspended the VM.
    HostSuspend {
        v: ValueId,
        ret_agg: Option<u32>,
        ret_slot: i64,
    },
}

/// A library call at instruction `v` running the program's function.
struct Library {
    sort: Sort,
    v: ValueId,
    ret_agg: Option<u32>,
    ret_slot: i64,
    /// The function the comparison pointer last designated, by its index.
    callee: Option<(i64, usize)>,
}

/// A call about to be entered.
pub(in super::super) struct Entering<'e, D> {
    pub(in super::super) callee: usize,
    /// The calling frame's data and function; `None` for a bottom frame.
    pub(in super::super) caller: Option<(&'e D, usize)>,
    /// A library function calls the program back.
    pub(in super::super) callback: bool,
    pub(in super::super) args: &'e [i64],
    pub(in super::super) arg_aggs: &'e [Option<u32>],
    pub(in super::super) arg_is_addr: &'e [bool],
    /// The frames below the callee on its stack.
    pub(in super::super) depth: usize,
}

/// A monitor's answer to a call.
pub(in super::super) enum Entered<D> {
    /// Enter the callee with this frame data.
    Frame(D),
    /// The call's result, without entering it.
    Answered(i64),
}

/// An observer of a run. The hooks of the loop over instructions are called
/// only when [`Monitor::OBSERVES`] holds.
pub(in super::super) trait Monitor {
    type Data;
    const OBSERVES: bool;

    fn enter(
        &mut self,
        prog: &Program<'_>,
        mem: &mut Memory,
        call: Entering<'_, Self::Data>,
    ) -> Result<Entered<Self::Data>, C5Error>;

    /// The frame with `data` returned `ret` to `callers`.
    fn left(&mut self, _data: &mut Self::Data, _ret: i64, _callers: &[Live<'_, Self::Data>]) {}

    /// The frame with `data` made a tail call, its callee taking its place
    /// above `callers`.
    fn replaced(&mut self, _data: &mut Self::Data, _callers: &[Live<'_, Self::Data>]) {}

    /// The top frame of `stack` runs.
    fn resume(&mut self, _stack: &Stack<'_, Self::Data>) {}

    /// Before instruction `v` of the top frame; `true` stops the run there.
    fn before(
        &mut self,
        _frame: &Frame<'_>,
        _data: &mut Self::Data,
        _v: ValueId,
    ) -> Result<bool, C5Error> {
        Ok(false)
    }

    /// Instruction `v` of `frame` completed.
    fn after(
        &mut self,
        _mem: &mut Memory,
        _frame: &mut Frame<'_>,
        _v: ValueId,
    ) -> Result<(), C5Error> {
        Ok(())
    }

    /// Before the terminator of the top frame's block; `true` stops the run.
    fn before_exit(&mut self, _frame: &Frame<'_>, _data: &mut Self::Data) -> bool {
        false
    }

    /// The top frame goes to block `to`.
    fn goto(&mut self, _data: &mut Self::Data, _to: usize) -> Result<(), C5Error> {
        Ok(())
    }
}

/// A run with no observer.
pub(in super::super) struct Plain;

impl Monitor for Plain {
    type Data = ();
    const OBSERVES: bool = false;

    #[inline(always)]
    fn enter(
        &mut self,
        _prog: &Program<'_>,
        _mem: &mut Memory,
        _call: Entering<'_, ()>,
    ) -> Result<Entered<()>, C5Error> {
        Ok(Entered::Frame(()))
    }
}

/// `--trace`: each instruction is printed to stderr before it runs.
pub(in super::super) struct Trace;

impl Monitor for Trace {
    type Data = ();
    const OBSERVES: bool = true;

    fn enter(
        &mut self,
        _prog: &Program<'_>,
        _mem: &mut Memory,
        _call: Entering<'_, ()>,
    ) -> Result<Entered<()>, C5Error> {
        Ok(Entered::Frame(()))
    }

    fn before(&mut self, frame: &Frame<'_>, _: &mut (), v: ValueId) -> Result<bool, C5Error> {
        trace(frame, v);
        Ok(false)
    }
}

/// Print instruction `v` of `frame` to stderr.
pub(in super::super) fn trace(frame: &Frame<'_>, v: ValueId) {
    #[cfg(feature = "std")]
    {
        let inst = &frame.func.insts[v as usize];
        std::eprintln!("{} b{} v{v} {inst:?}", frame.func.name, frame.block_idx);
    }
    #[cfg(not(feature = "std"))]
    let _ = (frame, v);
}

/// The translation-time evaluation: its step and depth budgets, the calls
/// it does not enter, and the results of its pure calls. A frame's data is
/// its call's memoization key.
pub(super) struct Ctfe<'c> {
    steps_left: u64,
    depth_limit: usize,
    opaque: &'c BTreeSet<usize>,
    memo: BTreeMap<(usize, Vec<i64>), i64>,
}

impl<'c> Ctfe<'c> {
    pub(super) fn new(steps: u64, depth_limit: usize, opaque: &'c BTreeSet<usize>) -> Self {
        Self {
            steps_left: steps,
            depth_limit,
            opaque,
            memo: BTreeMap::new(),
        }
    }

    fn charge(&mut self) -> Result<(), C5Error> {
        if self.steps_left == 0 {
            return Err(C5Error::Runtime(
                "CTFE: step limit exceeded (possible infinite loop)".to_string(),
            ));
        }
        self.steps_left -= 1;
        Ok(())
    }
}

impl Monitor for Ctfe<'_> {
    type Data = Option<(usize, Vec<i64>)>;
    const OBSERVES: bool = true;

    fn enter(
        &mut self,
        prog: &Program<'_>,
        mem: &mut Memory,
        call: Entering<'_, Self::Data>,
    ) -> Result<Entered<Self::Data>, C5Error> {
        let func = &prog.funcs[call.callee];
        if self.opaque.contains(&func.ent_pc) {
            return Err(C5Error::Runtime(format!(
                "CTFE: a call of `{}` does more than its body here",
                func.name
            )));
        }
        // A transitively pure function of scalar arguments: its result is
        // memoized by them.
        let pure = prog.is_ctfe_scalar(call.callee)
            && call.arg_aggs.iter().all(Option::is_none)
            && call.arg_is_addr.iter().all(|&a| !a);
        let key = pure.then(|| (func.ent_pc, call.args.to_vec()));
        if let Some(key) = &key
            && call.caller.is_some()
            && let Some(&cached) = self.memo.get(key)
        {
            self.charge()?;
            mem.ctfe_ret_is_addr = false;
            return Ok(Entered::Answered(cached));
        }
        if call.depth + 1 > self.depth_limit {
            return Err(C5Error::Runtime(
                "CTFE: recursion depth limit exceeded".to_string(),
            ));
        }
        Ok(Entered::Frame(key))
    }

    fn left(&mut self, data: &mut Self::Data, ret: i64, _: &[Live<'_, Self::Data>]) {
        if let Some(key) = data.take()
            && self.memo.len() < 4096
        {
            self.memo.insert(key, ret);
        }
    }

    fn before(&mut self, _: &Frame<'_>, _: &mut Self::Data, _: ValueId) -> Result<bool, C5Error> {
        self.charge().map(|()| false)
    }

    fn after(
        &mut self,
        mem: &mut Memory,
        frame: &mut Frame<'_>,
        v: ValueId,
    ) -> Result<(), C5Error> {
        ctfe_track_addr(mem, frame, v)
    }

    /// The blocks of a loop can be empty.
    fn goto(&mut self, _: &mut Self::Data, _: usize) -> Result<(), C5Error> {
        self.charge()
    }
}

/// How a run stopped.
pub(in super::super) enum Outcome {
    /// The bottom frame of the root stack returned this value.
    Returned(i64),
    /// The monitor stopped the run.
    Stopped,
    /// A host-supplied external call suspended the run with `tag`.
    Suspended(u64),
}

/// Where the top frame's run left off.
enum Exit {
    Stop,
    /// The instruction calls, operates on coroutines, or calls a library
    /// function that calls the program back or jumps.
    Call(ValueId),
    Return(Option<i64>),
    Fault(C5Error),
}

/// The state a run works on.
pub(in super::super) struct Machine<'m, 'a, H, D> {
    pub(in super::super) prog: &'m Program<'a>,
    pub(in super::super) mem: &'m mut Memory,
    pub(in super::super) host: &'m mut H,
    pub(in super::super) active: &'m mut Stack<'a, D>,
    pub(in super::super) coros: &'m mut BTreeMap<usize, Stack<'a, D>>,
}

/// The machine with the monitor, as the engine's functions use them.
struct Cx<'c, 'a, H, M: Monitor> {
    prog: &'c Program<'a>,
    mem: &'c mut Memory,
    host: &'c mut H,
    coros: &'c mut BTreeMap<usize, Stack<'a, M::Data>>,
    monitor: &'c mut M,
    /// The register storage of returned frames, which the next calls reuse.
    pool: Vec<Vec<i64>>,
}

/// The register storage the pool keeps at most.
const POOL: usize = 64;

impl<'a, H: Host, D> Machine<'_, 'a, H, D> {
    /// Drop the frames of every stack, as `exit` leaves them, and run on
    /// the root stack, empty, over the memory's stack region.
    pub(in super::super) fn abandon_frames(&mut self) {
        if !self.active.is_root {
            let root = (self.coros.iter()).find_map(|(&ctx, s)| s.is_root.then_some(ctx));
            if let Some(root) = root.and_then(|ctx| self.coros.remove(&ctx)) {
                *self.active = root;
                let mem = &mut *self.mem;
                (mem.stack_base, mem.stack_top, mem.stack_limit) = self.active.region;
            }
        }
        self.active.frames.clear();
        self.mem.stack_top = self.mem.stack_base;
    }

    /// Enter function `func_idx` with `args` as the bottom frame of the
    /// active stack.
    pub(in super::super) fn push_root<M: Monitor<Data = D>>(
        &mut self,
        monitor: &mut M,
        func_idx: usize,
        args: &[i64],
        arg_is_addr: Vec<bool>,
    ) -> Result<(), C5Error> {
        let call = Entering {
            callee: func_idx,
            caller: None,
            callback: false,
            args,
            arg_aggs: &[],
            arg_is_addr: &arg_is_addr,
            depth: 0,
        };
        let Entered::Frame(data) = monitor.enter(self.prog, self.mem, call)? else {
            return Err(C5Error::Runtime(
                "vm_ssa: a bottom frame was answered without a run".to_string(),
            ));
        };
        let link = CallLink::entry(func_idx);
        let frame = enter_frame(
            self.prog,
            self.mem,
            link,
            args,
            ArgCopies::InFrame(&[]),
            arg_is_addr,
            Vec::new(),
        )?;
        self.active.frames.push(Live::new(frame, data));
        Ok(())
    }

    /// Complete a suspended [`Wait::HostSuspend`] on the top frame by supplying
    /// the call's return value `ret`.
    pub(in super::super) fn complete_host_suspend<M: Monitor<Data = D>>(
        &mut self,
        monitor: &mut M,
        ret: i64,
    ) -> Result<(), C5Error> {
        let active = &mut *self.active;
        let mut cx = Cx {
            prog: self.prog,
            mem: &mut *self.mem,
            host: &mut *self.host,
            coros: &mut *self.coros,
            monitor,
            pool: Vec::new(),
        };
        let Some(top) = active.frames.last_mut() else {
            return Err(C5Error::Runtime(
                "vm_ssa: complete_host_suspend with no active frame".to_string(),
            ));
        };
        match core::mem::take(&mut top.wait) {
            Wait::HostSuspend {
                v,
                ret_agg,
                ret_slot,
            } => {
                let frame = &mut top.frame;
                frame.regs[v as usize] =
                    finish_agg_return(frame, cx.mem, ret_agg, ret_slot, Some(ret))?;
                completed(&mut cx, active, v)
            }
            other => {
                top.wait = other;
                Err(C5Error::Runtime(
                    "vm_ssa: top frame is not suspended on a host call".to_string(),
                ))
            }
        }
    }

    /// Run until the bottom frame of the root stack returns or the monitor
    /// stops the run. An error leaves the frames as they were at the fault.
    pub(in super::super) fn run<M: Monitor<Data = D>>(
        &mut self,
        monitor: &mut M,
    ) -> Result<Outcome, C5Error> {
        let active = &mut *self.active;
        let mut cx = Cx {
            prog: self.prog,
            mem: &mut *self.mem,
            host: &mut *self.host,
            coros: &mut *self.coros,
            monitor,
            pool: Vec::new(),
        };
        let mut phis = Vec::new();
        loop {
            cx.monitor.resume(active);
            let Some(top) = active.frames.last_mut() else {
                return Err(C5Error::Runtime("vm_ssa: no frame to run".to_string()));
            };
            match run_frame(&mut cx, top, &mut phis) {
                Exit::Call(v) => {
                    if let Some(tag) = call(&mut cx, active, v)? {
                        return Ok(Outcome::Suspended(tag));
                    }
                }
                Exit::Return(rv) => {
                    let r = rv.unwrap_or(0);
                    let (done, callers) = active.frames.split_last_mut().expect("the top");
                    cx.mem.release_frame(done.frame.stack_base);
                    cx.monitor.left(&mut done.data, r, callers);
                    if cx.pool.len() < POOL {
                        cx.pool.push(core::mem::take(&mut done.frame.regs));
                    }
                    let depth = callers.len();
                    active.frames.truncate(depth);
                    if active.frames.is_empty() {
                        if !active.is_root {
                            return Err(C5Error::Runtime(
                                "vm_ssa: coroutine returned past its bottom frame".to_string(),
                            ));
                        }
                        return Ok(Outcome::Returned(r));
                    }
                    returned(&mut cx, active, rv)?;
                }
                Exit::Stop => return Ok(Outcome::Stopped),
                Exit::Fault(e) => return Err(e),
            }
        }
    }
}

impl<'a, D> Live<'a, D> {
    fn new(frame: Frame<'a>, data: D) -> Self {
        Self {
            frame,
            cursor: Cursor::default(),
            wait: Wait::Nothing,
            landings: Vec::new(),
            data,
        }
    }
}

/// Run the top frame until it calls, returns, faults or the monitor stops
/// it.
fn run_frame<'a, H: Host, M: Monitor>(
    cx: &mut Cx<'_, 'a, H, M>,
    live: &mut Live<'a, M::Data>,
    phis: &mut Vec<(u32, i64, bool)>,
) -> Exit {
    let Live {
        frame,
        cursor,
        data,
        ..
    } = live;
    let func = frame.func;
    let Cursor {
        mut pos,
        mut prev_block,
        mut phis_done,
    } = *cursor;
    let exit = 'run: loop {
        let block = &func.blocks[frame.block_idx];
        let (start, end) = (block.inst_range.start, block.inst_range.end);
        if !phis_done {
            if let Some(pred) = prev_block {
                eval_phis(frame, cx.mem, pred, start..end, phis);
            }
            phis_done = true;
        }
        let mut v = start + pos as u32;
        while v < end {
            pos = (v - start) as usize;
            if M::OBSERVES {
                match cx.monitor.before(frame, data, v) {
                    Ok(false) => {}
                    Ok(true) => break 'run Exit::Stop,
                    Err(e) => break 'run Exit::Fault(e),
                }
            }
            let engine_runs = match &func.insts[v as usize] {
                Inst::Call { .. } | Inst::CallIndirect { .. } => true,
                Inst::CallExt { binding_idx, .. } => cx.prog.runs_in_engine(*binding_idx),
                Inst::Intrinsic { kind, .. } => is_control(cx.prog, *kind),
                _ => false,
            };
            if engine_runs {
                break 'run Exit::Call(v);
            }
            if let Err(e) = run_inst(cx.prog, cx.mem, cx.host, frame, v) {
                break 'run Exit::Fault(e);
            }
            if M::OBSERVES
                && let Err(e) = cx.monitor.after(cx.mem, frame, v)
            {
                break 'run Exit::Fault(e);
            }
            v += 1;
        }
        pos = (end - start) as usize;
        if M::OBSERVES && cx.monitor.before_exit(frame, data) {
            break 'run Exit::Stop;
        }
        match branch(frame, cx.mem, block.terminator) {
            Ok(Flow::Goto(b)) => {
                if M::OBSERVES
                    && let Err(e) = cx.monitor.goto(data, b)
                {
                    break 'run Exit::Fault(e);
                }
                prev_block = Some(frame.block_idx as u32);
                frame.block_idx = b;
                pos = 0;
                phis_done = false;
            }
            Ok(Flow::Return(r)) => return Exit::Return(r),
            Err(e) => break 'run Exit::Fault(e),
        }
    };
    *cursor = Cursor {
        pos,
        prev_block,
        phis_done,
    };
    exit
}

/// Coroutine operations and jumps run in the engine, which holds the
/// stacks; the translation-time evaluation refuses them in [`run_inst`].
fn is_control(prog: &Program<'_>, kind: i64) -> bool {
    let is_it = matches!(
        Intrinsic::from_i64(kind),
        Some(
            Intrinsic::CoroInit
                | Intrinsic::CoroSwitch
                | Intrinsic::SetjmpAArch64
                | Intrinsic::LongjmpAArch64
        )
    );
    is_it && !prog.ctfe
}

/// `setjmp(buffer)` at instruction `v` of the top frame.
fn set_jump<H: Host, M: Monitor>(
    cx: &mut Cx<'_, '_, H, M>,
    active: &mut Stack<'_, M::Data>,
    v: ValueId,
    buffer: usize,
) -> Result<(), C5Error> {
    let top = active.frames.last_mut().expect("the calling frame");
    top.frame.regs[v as usize] = 0;
    top.cursor.pos += 1;
    top.landings.retain(|l| l.buffer != buffer);
    top.landings.push(Landing {
        buffer,
        v,
        block_idx: top.frame.block_idx,
        cursor: top.cursor,
        stack_top: cx.mem.stack_top,
    });
    completed(cx, active, v)
}

/// The call `v` of a function that leaves frames ([`OnFrames::Leaves`]), beginning with
/// the top one: they end up to one whose block has a cleanup for the call in it. The two frame
/// addresses are at `frames`.
fn leave_frames<H: Host, M: Monitor>(
    cx: &mut Cx<'_, '_, H, M>,
    active: &mut Stack<'_, M::Data>,
    mut v: ValueId,
    frames: usize,
) -> Result<(), C5Error> {
    let border = host_index_u64(word_at(cx.mem, frames + 8));
    while let Some(top) = active.frames.last_mut() {
        let frame = &mut top.frame;
        let block = &frame.func.blocks[frame.block_idx];
        if let Terminator::Invoke { cleanup, .. } = block.terminator
            && crate::badc_codegen::passes::invokes::last_call(frame.func, block) == Some(v)
        {
            cx.mem
                .write_bytes(frames, &(frame.record as u64).to_le_bytes())?;
            top.cursor = Cursor {
                prev_block: Some(frame.block_idx as u32),
                ..Cursor::default()
            };
            frame.block_idx = cleanup as usize;
            return Ok(());
        }
        if frame.record == border {
            break;
        }
        let stack_base = frame.stack_base;
        active.frames.pop();
        cx.mem.release_frame(stack_base);
        let Some(caller) = active.frames.last_mut() else {
            break;
        };
        let Wait::Call {
            v: call, copies, ..
        } = core::mem::take(&mut caller.wait)
        else {
            break;
        };
        cx.mem.release_frame(copies);
        v = call;
    }
    Err(C5Error::Runtime(
        "vm_ssa: a panic left a cleanup, or a frame of another language".to_string(),
    ))
}

/// `longjmp(buffer, value)`: the frames above that of the `setjmp` end.
fn jump<H: Host, M: Monitor>(
    cx: &mut Cx<'_, '_, H, M>,
    active: &mut Stack<'_, M::Data>,
    buffer: usize,
    value: i32,
) -> Result<(), C5Error> {
    let found = active.frames.iter().enumerate().rev().find_map(|(i, f)| {
        let landing = f.landings.iter().find(|l| l.buffer == buffer)?;
        Some((i, landing.clone()))
    });
    let Some((index, landing)) = found else {
        return Err(C5Error::Runtime(
            "vm_ssa: longjmp to a function that has ended or never called setjmp".to_string(),
        ));
    };
    active.frames.truncate(index + 1);
    cx.mem.release_frame(landing.stack_top);
    let top = active.frames.last_mut().expect("the frame of the setjmp");
    top.wait = Wait::Nothing;
    top.cursor = landing.cursor;
    top.frame.block_idx = landing.block_idx;
    top.frame.regs[landing.v as usize] = if value == 0 { 1 } else { value.into() };
    Ok(())
}

/// The top frame of `active` completed instruction `v`.
fn completed<H: Host, M: Monitor>(
    cx: &mut Cx<'_, '_, H, M>,
    active: &mut Stack<'_, M::Data>,
    v: ValueId,
) -> Result<(), C5Error> {
    if M::OBSERVES {
        let top = active.frames.last_mut().expect("the top");
        cx.monitor.after(cx.mem, &mut top.frame, v)?;
    }
    Ok(())
}

/// A compile-time evaluation reaching a function with no body here: one of
/// another unit or of the C library, whose effects are not the evaluation's,
/// or one this unit defines later.
fn ctfe_external() -> C5Error {
    C5Error::Runtime("CTFE: cannot call external function".to_string())
}

/// The call, library call or coroutine operation at instruction `v` of the
/// top frame of `active`, which resumes after it once it completes.
/// Returns `Ok(Some(tag))` when a host call requested cooperative suspension.
fn call<'a, H: Host, M: Monitor>(
    cx: &mut Cx<'_, 'a, H, M>,
    active: &mut Stack<'a, M::Data>,
    v: ValueId,
) -> Result<Option<u64>, C5Error> {
    let prog = cx.prog;
    let top = active.frames.last_mut().expect("the calling frame");
    match &top.frame.func.insts[v as usize] {
        Inst::Call { .. } if prog.is_ctfe_foreign(top.frame.func_idx, v) => Err(ctfe_external()),
        Inst::CallExt { .. } if prog.ctfe => Err(ctfe_external()),
        Inst::Call { target_pc, call } => {
            let callee = prog.lookup(*target_pc).ok_or_else(|| {
                C5Error::Runtime(format!("vm_ssa: Call: no function at ent_pc {target_pc}"))
            })?;
            enter(cx, active, v, callee, call)?;
            Ok(None)
        }
        Inst::CallIndirect { target, call, .. } => {
            let raw = top.frame.regs[*target as usize];
            // A call through the address of an imported function
            // (`Inst::ImmExtCode`, `fp = strcmp; fp(...)`) carries the
            // binding index under the import tag, past the program's
            // bindings one a lookup by name added.
            if let Some(idx) = decode_import_addr(prog.target, raw) {
                if prog.ctfe {
                    return Err(ctfe_external());
                }
                if let Some(name) = (usize::try_from(idx).ok())
                    .filter(|&i| i >= prog.binding_names.len())
                    .and_then(|_| cx.mem.proc_name(raw))
                {
                    let name = name.to_string();
                    return library(cx, active, v, &name, call);
                }
                let name = prog.binding_name(idx)?;
                return library(cx, active, v, name, call);
            }
            let callee = function_at(prog, raw)?;
            enter(cx, active, v, callee, call)?;
            Ok(None)
        }
        Inst::CallExt {
            binding_idx, call, ..
        } => {
            let name = prog.binding_name(*binding_idx)?;
            library(cx, active, v, name, call)
        }
        Inst::Intrinsic { kind, args } if *kind == Intrinsic::CoroInit as i64 => {
            coro_init(cx, &top.frame, args)?;
            top.cursor.pos += 1;
            completed(cx, active, v)?;
            Ok(None)
        }
        Inst::Intrinsic { kind, args } if *kind == Intrinsic::SetjmpAArch64 as i64 => {
            let buffer = host_index(top.frame.regs[args[0] as usize]);
            set_jump(cx, active, v, buffer)?;
            Ok(None)
        }
        Inst::Intrinsic { kind, args } if *kind == Intrinsic::LongjmpAArch64 as i64 => {
            let buffer = host_index(top.frame.regs[args[0] as usize]);
            let value = top.frame.regs[args[1] as usize] as i32;
            jump(cx, active, buffer, value)?;
            Ok(None)
        }
        Inst::Intrinsic { args, .. } => {
            let [from, to] = args[..] else {
                return Err(C5Error::Runtime(
                    "vm_ssa: CoroSwitch expects 2 args".to_string(),
                ));
            };
            let from = host_index(top.frame.regs[from as usize]);
            let to = host_index(top.frame.regs[to as usize]);
            if from == 0 || to == 0 {
                return Err(C5Error::Runtime(
                    "vm_ssa: CoroSwitch null context pointer".to_string(),
                ));
            }
            if from != to && !cx.coros.contains_key(&to) {
                return Err(C5Error::Runtime(format!(
                    "vm_ssa: CoroSwitch target 0x{to:x} is not an initialized coroutine"
                )));
            }
            top.cursor.pos += 1;
            completed(cx, active, v)?;
            if from != to {
                let mem = &mut *cx.mem;
                active.region = (mem.stack_base, mem.stack_top, mem.stack_limit);
                let next = cx.coros.remove(&to).expect("checked above");
                let prev = core::mem::replace(active, next);
                cx.coros.insert(from, prev);
                (mem.stack_base, mem.stack_top, mem.stack_limit) = active.region;
            }
            Ok(None)
        }
        _ => unreachable!("the engine runs calls and coroutine operations"),
    }
}

/// The callee of the top frame of `active` returned `rv` to it.
fn returned<'a, H: Host, M: Monitor>(
    cx: &mut Cx<'_, 'a, H, M>,
    active: &mut Stack<'a, M::Data>,
    rv: Option<i64>,
) -> Result<(), C5Error> {
    let top = active.frames.last_mut().expect("the caller");
    match core::mem::take(&mut top.wait) {
        Wait::Call {
            v,
            copies,
            ret_agg,
            ret_slot,
        } => {
            cx.mem.release_frame(copies);
            let frame = &mut top.frame;
            frame.regs[v as usize] = finish_agg_return(frame, cx.mem, ret_agg, ret_slot, rv)?;
            completed(cx, active, v)
        }
        Wait::Library(lib) => compare(cx, active, lib, Some(rv.unwrap_or(0))),
        Wait::HostSuspend { .. } | Wait::Nothing => Err(C5Error::Runtime(
            "vm_ssa: a frame not waiting for a call was returned to".to_string(),
        )),
    }
}

/// A call of the program's function `callee` at instruction `v`.
fn enter<'a, H: Host, M: Monitor>(
    cx: &mut Cx<'_, 'a, H, M>,
    active: &mut Stack<'a, M::Data>,
    v: ValueId,
    callee: usize,
    call: &CallOperands,
) -> Result<(), C5Error> {
    if call.must_tail {
        return tail_enter(cx, active, v, callee, call);
    }
    match cx.prog.funcs[callee].on_frames {
        OnFrames::Nothing => {}
        OnFrames::Leaves => {
            let top = active.frames.last().expect("the calling frame");
            let frames = host_index(top.frame.regs[call.args[0] as usize]);
            return leave_frames(cx, active, v, frames);
        }
        // The value of a constant cannot depend on the frames of the interpreter.
        OnFrames::Finds if cx.prog.ctfe => return Err(ctfe_external()),
        OnFrames::Finds => {
            let top = active.frames.last_mut().expect("the calling frame");
            top.cursor.pos += 1;
            return completed(cx, active, v);
        }
    }
    let CallOperands {
        arg_aggs,
        args,
        fixed_args,
        ret_agg,
        ret_slot_local,
        ..
    } = call;
    let depth = active.frames.len();
    let top = active.frames.last_mut().expect("the calling frame");
    let frame = &mut top.frame;
    let mut arg_vals = collect_call_args(frame, cx.mem, args, arg_aggs, *fixed_args)?;
    let mut pack_len = args.len().saturating_sub(*fixed_args);
    if call.pack {
        arg_vals.extend(frame.pack_cells(cx.mem)?);
        pack_len += frame.pack_len;
    }
    let copies = pass_sve_args(frame, cx.mem, args, &mut arg_vals)?;
    let arg_is_addr: Vec<bool> = if cx.mem.ctfe_readonly_data {
        (args.iter())
            .map(|&a| a != NO_VALUE && frame.is_addr[a as usize])
            .collect()
    } else {
        Vec::new()
    };
    let entering = Entering {
        callee,
        caller: Some((&top.data, frame.func_idx)),
        callback: false,
        args: &arg_vals,
        arg_aggs,
        arg_is_addr: &arg_is_addr,
        depth,
    };
    let data = match cx.monitor.enter(cx.prog, cx.mem, entering) {
        Ok(Entered::Frame(data)) => data,
        Ok(Entered::Answered(r)) => {
            cx.mem.release_frame(copies);
            frame.regs[v as usize] =
                finish_agg_return(frame, cx.mem, *ret_agg, *ret_slot_local, Some(r))?;
            top.cursor.pos += 1;
            return completed(cx, active, v);
        }
        Err(e) => {
            cx.mem.release_frame(copies);
            return Err(e);
        }
    };
    let link = frame.link_to(cx.mem, cx.prog.target, callee, v);
    let regs = cx.pool.pop().unwrap_or_default();
    let frame = match enter_frame(
        cx.prog,
        cx.mem,
        link,
        &arg_vals,
        ArgCopies::InFrame(arg_aggs),
        arg_is_addr,
        regs,
    ) {
        Ok(frame) => Frame { pack_len, ..frame },
        Err(e) => {
            cx.mem.release_frame(copies);
            return Err(e);
        }
    };
    top.cursor.pos += 1;
    top.wait = Wait::Call {
        v,
        copies,
        ret_agg: *ret_agg,
        ret_slot: *ret_slot_local,
    };
    active.frames.push(Live {
        frame,
        cursor: Cursor::default(),
        wait: Wait::Nothing,
        landings: Vec::new(),
        data,
    });
    Ok(())
}

/// A required tail call of the program's function `callee` at instruction
/// `v`: the callee's frame takes the caller's place and memory and returns
/// to the caller's caller, so a chain of them runs in constant depth.
fn tail_enter<'a, H: Host, M: Monitor>(
    cx: &mut Cx<'_, 'a, H, M>,
    active: &mut Stack<'a, M::Data>,
    v: ValueId,
    callee: usize,
    call: &CallOperands,
) -> Result<(), C5Error> {
    let (top, callers) = active.frames.split_last_mut().expect("the calling frame");
    let frame = &top.frame;
    if call.pack || call.args.iter().any(|a| frame.sregs.contains_key(a)) {
        return Err(C5Error::Runtime(format!(
            "vm_ssa: required tail call v{v} passes a variadic pack or SVE value"
        )));
    }
    let args = collect_call_args(frame, cx.mem, &call.args, &call.arg_aggs, call.fixed_args)?;
    let arg_is_addr: Vec<bool> = match cx.mem.ctfe_readonly_data {
        true => (call.args.iter())
            .map(|&a| a != NO_VALUE && frame.is_addr[a as usize])
            .collect(),
        false => Vec::new(),
    };
    let entering = Entering {
        callee,
        caller: callers.last().map(|c| (&c.data, c.frame.func_idx)),
        callback: false,
        args: &args,
        arg_aggs: &call.arg_aggs,
        arg_is_addr: &arg_is_addr,
        depth: callers.len(),
    };
    let data = match cx.monitor.enter(cx.prog, cx.mem, entering)? {
        Entered::Frame(data) => data,
        // The result completes the call, which the caller returns next.
        Entered::Answered(r) => {
            top.frame.regs[v as usize] = r;
            top.cursor.pos += 1;
            return completed(cx, active, v);
        }
    };
    // The callee may overwrite any byte of the current frame, including
    // a by-value aggregate the caller passed by its address.
    let mut saved = Vec::with_capacity(call.arg_aggs.len());
    for (tag, &addr) in call.arg_aggs.iter().zip(&args) {
        saved.push(match tag {
            Some(idx) => {
                let size = frame.func.agg_descs[*idx as usize].size as usize;
                Some(cx.mem.read_bytes(host_index(addr), size)?.to_vec())
            }
            None => None,
        });
    }
    let link = CallLink::replacing(&top.frame, cx.mem, callee);
    cx.mem.release_frame(top.frame.stack_base);
    cx.monitor.replaced(&mut top.data, callers);
    let regs = core::mem::take(&mut top.frame.regs);
    let frame = enter_frame(
        cx.prog,
        cx.mem,
        link,
        &args,
        ArgCopies::Saved(&saved),
        arg_is_addr,
        regs,
    )?;
    *top = Live::new(frame, data);
    Ok(())
}

/// A call of the interpreter's C library or host-supplied function `name` at
/// instruction `v`: run in place, suspend on the host, or push the first
/// callback frame.
fn library<'a, H: Host, M: Monitor>(
    cx: &mut Cx<'_, 'a, H, M>,
    active: &mut Stack<'a, M::Data>,
    v: ValueId,
    name: &str,
    call: &CallOperands,
) -> Result<Option<u64>, C5Error> {
    let top = active.frames.last_mut().expect("the calling frame");
    let frame = &mut top.frame;
    let mut args: Vec<i64> = (call.args.iter())
        .map(|&a| frame.regs[a as usize])
        .collect();
    if call.pack {
        args.extend(frame.pack_cells(cx.mem)?);
    }
    if let Some(operation) = Jump::of(name).filter(|_| !cx.prog.ctfe) {
        let arg = |i: usize| args.get(i).copied().unwrap_or(0);
        match operation {
            Jump::Set => set_jump(cx, active, v, host_index(arg(0)))?,
            Jump::Go => jump(cx, active, host_index(arg(0)), arg(1) as i32)?,
        }
        return Ok(None);
    }
    let (ret_agg, ret_slot) = (call.ret_agg, call.ret_slot_local);
    let Some(sort) = Sort::start(name, &args, cx.mem) else {
        return match dispatch_host_or_lib(name, &args, cx.mem, cx.host)? {
            HostCall::Return(ret) => {
                frame.regs[v as usize] =
                    finish_agg_return(frame, cx.mem, ret_agg, ret_slot, Some(ret))?;
                top.cursor.pos += 1;
                completed(cx, active, v)?;
                Ok(None)
            }
            HostCall::Suspend(tag) => {
                top.cursor.pos += 1;
                top.wait = Wait::HostSuspend {
                    v,
                    ret_agg,
                    ret_slot,
                };
                Ok(Some(tag))
            }
        };
    };
    let lib = Library {
        sort: sort?,
        v,
        ret_agg,
        ret_slot,
        callee: None,
    };
    compare(cx, active, Box::new(lib), None)?;
    Ok(None)
}

/// The position of the instruction after `v` in `frame`'s block.
fn past(frame: &Frame<'_>, v: ValueId) -> usize {
    (v - frame.func.blocks[frame.block_idx].inst_range.start) as usize + 1
}

/// Resume the library call `lib` of the top frame of `active` with the
/// comparison result `answer` until it needs the program's function or
/// completes.
fn compare<'a, H: Host, M: Monitor>(
    cx: &mut Cx<'_, 'a, H, M>,
    active: &mut Stack<'a, M::Data>,
    mut lib: Box<Library>,
    mut answer: Option<i64>,
) -> Result<(), C5Error> {
    let depth = active.frames.len();
    let top = active.frames.last_mut().expect("the calling frame");
    let frame = &mut top.frame;
    loop {
        let (f, operands) = match lib.sort.step(cx.mem, answer.take())? {
            sort::Step::Done(ret) => {
                let v = lib.v;
                frame.regs[v as usize] =
                    finish_agg_return(frame, cx.mem, lib.ret_agg, lib.ret_slot, Some(ret))?;
                top.cursor.pos = past(frame, v);
                return completed(cx, active, v);
            }
            sort::Step::Compare { f, operands } => (f, operands),
        };
        let operands = operands.as_slice();
        if let Some(idx) = decode_import_addr(cx.prog.target, f) {
            let name = cx.prog.binding_name(idx)?;
            answer = Some(dispatch_callext(name, operands, cx.mem, cx.host)?);
            continue;
        }
        let callee = match lib.callee {
            Some((g, callee)) if g == f => callee,
            _ => {
                let callee = function_at(cx.prog, f)?;
                lib.callee = Some((f, callee));
                callee
            }
        };
        let entering = Entering {
            callee,
            caller: Some((&top.data, frame.func_idx)),
            callback: true,
            args: operands,
            arg_aggs: &[],
            arg_is_addr: &[],
            depth,
        };
        match cx.monitor.enter(cx.prog, cx.mem, entering)? {
            Entered::Answered(r) => answer = Some(r),
            Entered::Frame(data) => {
                let link = frame.link_to(cx.mem, cx.prog.target, callee, lib.v);
                let regs = cx.pool.pop().unwrap_or_default();
                let callee = enter_frame(
                    cx.prog,
                    cx.mem,
                    link,
                    operands,
                    ArgCopies::InFrame(&[]),
                    Vec::new(),
                    regs,
                )?;
                top.cursor.pos = past(frame, lib.v);
                top.wait = Wait::Library(lib);
                active.frames.push(Live::new(callee, data));
                return Ok(());
            }
        }
    }
}

/// `CoroInit(ctx, entry, _, size)`: a coroutine at `ctx` that runs `entry`
/// on a stack of at least 64 KiB from the heap, reusing the stack of the
/// coroutine it replaces when that one is large enough.
fn coro_init<'a, H: Host, M: Monitor>(
    cx: &mut Cx<'_, 'a, H, M>,
    frame: &Frame<'a>,
    args: &[ValueId],
) -> Result<(), C5Error> {
    let [ctx, entry, _, size] = args[..] else {
        return Err(C5Error::Runtime(
            "vm_ssa: CoroInit expects 4 args".to_string(),
        ));
    };
    let ctx = host_index(frame.regs[ctx as usize]);
    if ctx == 0 {
        return Err(C5Error::Runtime(
            "vm_ssa: CoroInit null context pointer".to_string(),
        ));
    }
    let work_size = host_index(frame.regs[size as usize]).max(65_536);
    let callee = function_at(cx.prog, frame.regs[entry as usize])?;
    let mem = &mut *cx.mem;
    let (base, limit) = match cx.coros.remove(&ctx) {
        Some(old) if old.region.2 - old.region.0 >= work_size => (old.region.0, old.region.2),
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
    let entering = Entering {
        callee,
        caller: None,
        callback: false,
        args: &[],
        arg_aggs: &[],
        arg_is_addr: &[],
        depth: 0,
    };
    let Entered::Frame(data) = cx.monitor.enter(cx.prog, mem, entering)? else {
        return Err(C5Error::Runtime(
            "vm_ssa: a coroutine entry was answered without a run".to_string(),
        ));
    };
    let saved = (mem.stack_base, mem.stack_top, mem.stack_limit);
    (mem.stack_base, mem.stack_top, mem.stack_limit) = (base, base, limit);
    let link = CallLink::entry(callee);
    let entry = enter_frame(
        cx.prog,
        mem,
        link,
        &[],
        ArgCopies::InFrame(&[]),
        Vec::new(),
        Vec::new(),
    );
    let top = mem.stack_top;
    (mem.stack_base, mem.stack_top, mem.stack_limit) = saved;
    let stack = Stack {
        frames: alloc::vec![Live::new(entry?, data)],
        region: (base, top, limit),
        is_root: false,
    };
    cx.coros.insert(ctx, stack);
    Ok(())
}

/// The parts of a run: the constructors in order, the entry, the functions
/// `atexit` registered, latest first, then the destructors in reverse. An
/// `exit()` leaves the constructors or the entry for the at-exit functions,
/// and a destructor for the next one.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in super::super) enum Phase {
    NotStarted,
    Init(usize),
    Entry,
    AtExit,
    Fini(usize),
    Exited(i64),
    Faulted(String),
}

impl Phase {
    /// The phase after this one ends; `status` is the entry's result.
    pub(in super::super) fn next(&self, launch: &Launch, status: i64) -> Phase {
        match self {
            Phase::NotStarted if !launch.init_pcs.is_empty() => Phase::Init(0),
            Phase::Init(i) if i + 1 < launch.init_pcs.len() => Phase::Init(i + 1),
            Phase::NotStarted | Phase::Init(_) => Phase::Entry,
            Phase::Entry | Phase::AtExit => Phase::AtExit,
            Phase::Fini(0) => Phase::Exited(status),
            Phase::Fini(i) => Phase::Fini(i - 1),
            done => done.clone(),
        }
    }

    /// The phase an `exit(status)` made in this phase goes on with.
    pub(in super::super) fn on_exit(&self, launch: &Launch, status: i64) -> Phase {
        match self {
            Phase::Fini(_) => self.next(launch, status),
            _ => Phase::AtExit,
        }
    }

    /// The function this phase runs and its arguments; `None` once the run
    /// is over. The at-exit phase takes the latest of `at_exit` and passes
    /// on to the destructors once none is left.
    pub(in super::super) fn root<'r>(
        &mut self,
        prog: &Program<'_>,
        launch: &Launch,
        argv: &'r [i64; 3],
        status: i64,
        at_exit: &mut Vec<i64>,
    ) -> Option<Result<(usize, &'r [i64]), C5Error>> {
        if *self == Phase::AtExit {
            match at_exit.pop() {
                Some(f) => return Some(super::function_at(prog, f).map(|idx| (idx, &[][..]))),
                None => {
                    *self = match launch.fini_pcs.len() {
                        0 => Phase::Exited(status),
                        n => Phase::Fini(n - 1),
                    }
                }
            }
        }
        let (pc, what) = match self {
            Phase::Init(i) => (launch.init_pcs[*i], "constructor"),
            Phase::Entry => (launch.entry_pc, "entry function"),
            Phase::Fini(i) => (launch.fini_pcs[*i], "destructor"),
            _ => return None,
        };
        let Some(idx) = prog.lookup(pc) else {
            return Some(Err(C5Error::Runtime(format!(
                "vm_ssa: no {what} at ent_pc {pc}"
            ))));
        };
        let args: &[i64] = match self {
            Phase::Entry => &argv[..prog.funcs[idx].n_params.min(argv.len())],
            _ => &[],
        };
        Some(Ok((idx, args)))
    }
}

/// The memory a run of `prog` starts with and `main`'s `argc`, `argv` and
/// `envp`: the data image with the arguments staged past it, the stack and
/// the heap.
pub(in super::super) fn load(
    prog: &Program<'_>,
    launch: &Launch,
    options: &RunOptions,
    env: &[String],
    target: crate::badc_codegen::target::Target,
) -> Result<(Memory, [i64; 3]), C5Error> {
    let too_large = if target.ptr_width_bytes() == 4 {
        prog.funcs.len() >= CODE_POSITION_FIELD_32
            || prog
                .funcs
                .iter()
                .any(|f| f.blocks.len() >= CODE_POSITION_FIELD_32)
    } else {
        prog.funcs.len() >= CODE_POSITION_FIELD
            || prog.funcs.iter().any(|f| {
                f.blocks.len() >= CODE_POSITION_FIELD
                    || (f.blocks.iter()).any(|b| b.inst_range.len() >= CODE_POSITION_FIELD)
            })
    };
    if too_large {
        return Err(C5Error::Runtime(
            "vm_ssa: the program has more functions, blocks or instructions in a block \
             than a code position encodes"
                .to_string(),
        ));
    }
    let (data, main_args) = stage_main_args(&launch.data, &options.args, env, target);
    let mut mem = Memory::try_new(
        &data,
        data.len(),
        launch.stdio,
        target,
        options.memory_limit,
        super::STACK_BYTES,
    )?
    .with_track_pointers(options.track_pointers);
    mem.check_align = options.check_align;
    mem.data_start = launch.data_start;
    if let Some(slots) = &launch.wasm_heap {
        for &(addr, addend) in slots {
            mem.write_ptr(addr, (mem.heap_base as i64).wrapping_add(addend))?;
        }
        mem.claim_wasm_heap(mem.heap_base);
    }
    mem.sve_vl_bytes = options.sve_vl_bytes;
    mem.procs = prog.binding_names.to_vec();
    mem.process.args = options.args.clone();
    Ok((mem, main_args))
}

/// Run every phase of the program to its exit status.
pub(in super::super) fn run_to_exit<H: Host>(
    prog: &Program<'_>,
    mem: &mut Memory,
    host: &mut H,
    launch: &Launch,
    argv: [i64; 3],
    trace: bool,
) -> Result<i64, C5Error> {
    if trace {
        run_phases(prog, mem, host, launch, argv, &mut Trace)
    } else {
        run_phases(prog, mem, host, launch, argv, &mut Plain)
    }
}

fn run_phases<H: Host, M: Monitor>(
    prog: &Program<'_>,
    mem: &mut Memory,
    host: &mut H,
    launch: &Launch,
    argv: [i64; 3],
    monitor: &mut M,
) -> Result<i64, C5Error> {
    let mut active = Stack::root();
    let mut coros = BTreeMap::new();
    let mut machine = Machine {
        prog,
        mem,
        host,
        active: &mut active,
        coros: &mut coros,
    };
    match Phases::new(launch).drive(&mut machine, monitor, launch, &argv, None)? {
        Driven::Exited(status) => Ok(status),
        Driven::Suspended(tag) => Err(C5Error::Runtime(format!(
            "vm_ssa: a host call suspended the run (tag {tag}); a suspendable run is a `VmSession`"
        ))),
    }
}

/// The phase a run is in and the entry function's result, carried across
/// the host suspensions of a [`super::super::VmSession`].
pub(in super::super) struct Phases {
    phase: Phase,
    status: i64,
}

/// How [`Phases::drive`] ended.
pub(in super::super) enum Driven {
    Exited(i64),
    Suspended(u64),
}

impl Phases {
    pub(in super::super) fn new(launch: &Launch) -> Self {
        Self {
            phase: Phase::NotStarted.next(launch, 0),
            status: 0,
        }
    }

    /// Run each phase's root in turn until the program exits or a host call
    /// suspends it. `resume` is the suspended call's result, which the top
    /// frame takes before it runs on.
    pub(in super::super) fn drive<H: Host, D, M: Monitor<Data = D>>(
        &mut self,
        machine: &mut Machine<'_, '_, H, D>,
        monitor: &mut M,
        launch: &Launch,
        argv: &[i64; 3],
        resume: Option<i64>,
    ) -> Result<Driven, C5Error> {
        let mut resumed = match resume {
            Some(ret) => machine.complete_host_suspend(monitor, ret).map(|()| true),
            None => Ok(false),
        };
        loop {
            let outcome = resumed.and_then(|resumed| {
                if !resumed {
                    let at_exit = &mut machine.mem.at_exit;
                    let root = self
                        .phase
                        .root(machine.prog, launch, argv, self.status, at_exit);
                    let Some(root) = root else {
                        return Ok(None);
                    };
                    let (func_idx, args) = root?;
                    machine.push_root(monitor, func_idx, args, Vec::new())?;
                }
                machine.run(monitor).map(Some)
            });
            resumed = Ok(false);
            match outcome {
                Ok(None) => return Ok(Driven::Exited(self.status)),
                Ok(Some(Outcome::Returned(r))) => {
                    if self.phase == Phase::Entry {
                        self.status = r;
                    }
                    self.phase = self.phase.next(launch, self.status);
                }
                Ok(Some(Outcome::Suspended(tag))) => return Ok(Driven::Suspended(tag)),
                Ok(Some(Outcome::Stopped)) => unreachable!("a run without stops"),
                Err(e) => match super::exit_status_of(&e) {
                    Some((status, true)) => {
                        machine.abandon_frames();
                        self.status = status;
                        self.phase = self.phase.on_exit(launch, status);
                    }
                    Some((status, false)) => return Ok(Driven::Exited(status)),
                    None => return Err(e),
                },
            }
        }
    }
}
