use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use super::codegen::Target;
use super::error::C5Error;
use super::host::Host;
use super::ir::FunctionSsa;
use super::program::Program;

mod debug;
pub(crate) mod eval;
mod fenv;
mod link;
mod ssa;

pub use debug::{
    DebugStop, DebugVar, ExpandRef, FrameVariables, ResolvedBreakpoint, SourceLoc, StackFrameInfo,
    StepMode, StopReason, VmDebugger,
};

/// A guest value -- an address, a size, a count -- as a host index: its 64
/// bits where the host's `usize` holds them, `usize::MAX` otherwise. A value
/// past a 32-bit host's width so stays out of range, as it is on a 64-bit
/// host, rather than aliasing its low bits. The interpreter converts every
/// guest value it indexes with through it.
#[inline]
pub(crate) fn host_index(v: i64) -> usize {
    host_index_u64(v as u64)
}

/// [`host_index`] of an unsigned guest value.
#[inline]
pub(crate) fn host_index_u64(v: u64) -> usize {
    usize::try_from(v).unwrap_or(usize::MAX)
}
pub(crate) use ssa::{CtfeConfig, ctfe_mutable_objects, run_ctfe_agg_call, run_ctfe_call};

/// Safe borrowed view of interpreter guest memory passed to [`Host::call_ext`].
/// Enforces null-pointer, bounds, and `--track-pointers` checks on every access.
pub struct VmMemory<'a> {
    mem: &'a mut ssa::Memory,
}

impl<'a> VmMemory<'a> {
    pub(self) fn new(mem: &'a mut ssa::Memory) -> Self {
        Self { mem }
    }

    pub fn target(&self) -> Target {
        self.mem.target
    }

    pub fn read_bytes(&self, addr: u64, len: usize) -> Result<&[u8], C5Error> {
        self.mem.read_bytes_checked(host_index_u64(addr), len)
    }

    pub fn write_bytes(&mut self, addr: u64, data: &[u8]) -> Result<(), C5Error> {
        self.mem.write_bytes_checked(host_index_u64(addr), data)
    }

    pub fn read_cstring(&self, addr: u64, max_len: usize) -> Result<Vec<u8>, C5Error> {
        self.mem.read_cstring_bounded(host_index_u64(addr), max_len)
    }
}

/// Decode a 32-bit float argument from its SSA VM register encoding.
#[inline]
pub fn vm_arg_f32(raw: i64) -> f32 {
    f32::from_bits(fenv::reg_to_f32(raw as u64))
}

/// Decode a 64-bit float argument from its SSA VM register encoding.
#[inline]
pub fn vm_arg_f64(raw: i64) -> f64 {
    f64::from_bits(raw as u64)
}

/// Encode a 32-bit float return value into its SSA VM register form.
#[inline]
pub fn vm_ret_f32(v: f32) -> i64 {
    fenv::f32_to_reg(v.to_bits()) as i64
}

/// Encode a 64-bit float return value into its SSA VM register form.
#[inline]
pub fn vm_ret_f64(v: f64) -> i64 {
    v.to_bits() as i64
}

/// Result of advancing a resumable [`VmSession`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VmStep {
    /// Program terminated normally (or via `exit()` / `abort()`) with status.
    Exited(i64),
    /// A host-supplied external function suspended execution with `tag`.
    Suspended(u64),
}

/// Whether the VM prints each SSA instruction it executes to stderr --
/// the function, the block and the instruction -- during `run`. Only
/// honored under the `std` feature.
///
/// Replaces what used to be a bare `bool` parameter to `Vm::new` --
/// `Vm::new(prog, true)` left the reader guessing what the second
/// argument toggled.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Trace {
    #[default]
    Off,
    On,
}

/// Virtual machine that executes a [`Program`]. The interpreter
/// walks the per-function [`FunctionSsa`] lift produced by
/// `produce_ssa_funcs`; `launch` carries the program's static
/// segment + the concatenated TLS block; `host` plumbs IO and
/// libdl through the [`Host`] trait.
pub struct Vm<H: Host> {
    launch: Launch,
    options: RunOptions,
    host: H,
    /// Flat list of `local_name`s in `#pragma binding(...)` declaration
    /// order -- the same enumeration the parser used when assigning
    /// each `Inst::CallExt`'s `binding_idx`. The SSA interpreter
    /// resolves a binding by index into this list.
    binding_names: Vec<String>,
    /// Pre-lifted SSA functions, populated by `with_host` so
    /// `Vm::run` can dispatch into the interpreter. Lift failures
    /// (walker compile errors, etc.) are deferred to `run`
    /// because `with_host` doesn't return `Result`.
    ssa_funcs: Result<Vec<FunctionSsa>, C5Error>,
    /// The target the program was compiled for, whose assembler syntax
    /// the inline asm templates are written in.
    target: super::codegen::Target,
}

/// Where a run starts: the program's data image and the functions its
/// phases call.
#[derive(Default)]
struct Launch {
    data: Vec<u8>,
    /// The stdio block in `data`.
    stdio: usize,
    /// Base address (within `data`) of the thread-local block.
    /// `Inst::TlsAddr N` resolves to `tls_base + N`. The VM is
    /// single-threaded, so the per-thread isolation native
    /// targets get from `TPIDR_EL0` / `fs:0` isn't reproduced
    /// here -- TLS just behaves like a regular global.
    tls_base: usize,
    entry_pc: usize,
    /// Constructor entry pcs (`__attribute__((constructor))`), ordered as
    /// they run before the entry: prioritized ascending, then
    /// unprioritized. The native path runs these through `.init_array`;
    /// the VM calls them itself before `main`.
    init_pcs: Vec<usize>,
    /// Destructor entry pcs, in the same order; the VM runs them in
    /// reverse after the entry returns (a direct `exit()` bypasses them,
    /// as the VM has no atexit chain).
    fini_pcs: Vec<usize>,
}

/// The options of a run, which the builders of [`Vm`] and [`VmDebugger`]
/// set.
#[derive(Clone)]
struct RunOptions {
    /// `--trace`: each executed instruction is printed to stderr. Only
    /// honored under the `std` feature.
    trace: bool,
    /// Arguments passed to `main(int argc, char **argv)`.
    args: Vec<String>,
    /// Every heap-side load / store / bulk-copy goes through the
    /// allocations check; `free` validates its argument.
    track_pointers: bool,
    /// The SVE vector length in bytes the run models.
    sve_vl_bytes: usize,
    /// The bytes the guest memory may span.
    memory_limit: u64,
}

impl Default for RunOptions {
    fn default() -> Self {
        Self {
            trace: false,
            args: Vec::new(),
            track_pointers: false,
            sve_vl_bytes: ssa::SVE_DEFAULT_VL_BYTES,
            memory_limit: ssa::MEMORY_LIMIT,
        }
    }
}

impl RunOptions {
    fn set_args<I, S>(&mut self, args: I)
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.args = args.into_iter().map(Into::into).collect();
    }

    fn set_sve_vector_bits(&mut self, bits: usize) {
        assert!(
            bits.is_multiple_of(128) && (128..=2048).contains(&bits),
            "SVE vector length {bits}"
        );
        self.sve_vl_bytes = bits / 8;
    }
}

/// A program linked for the interpreter: its functions, the library
/// bindings they call, where a run starts, and the debug information when
/// it was collected.
struct Linked {
    funcs: Result<Vec<FunctionSsa>, C5Error>,
    binding_names: Vec<String>,
    launch: Launch,
    debug: Option<debug::VmDebugInfo>,
    target: super::codegen::Target,
}

impl Linked {
    /// Execution is the link step: lift the program and its members, join
    /// them, collecting the debug information when `debug` holds.
    fn new(
        program: Program,
        sources: link::Sources<'_>,
        debug: bool,
        host_supplies: &dyn Fn(&str) -> bool,
    ) -> Self {
        let target = program.target;
        let linked = link::VmUnit::lift(program, host_supplies).and_then(|unit| {
            let units = link::join_on_demand(unit, sources, host_supplies)?;
            if debug {
                link::link_with_debug(units, true)
            } else {
                link::link(units)
            }
        });
        let (funcs, linked) = match linked {
            Ok(mut l) => (Ok(core::mem::take(&mut l.funcs)), l),
            Err(e) => (Err(e), link::Linked::default()),
        };
        Self {
            funcs,
            binding_names: linked.binding_names,
            launch: Launch {
                data: linked.data,
                stdio: linked.stdio,
                tls_base: linked.tls_base,
                entry_pc: linked.entry_pc,
                init_pcs: linked.init_pcs,
                fini_pcs: linked.fini_pcs,
            },
            debug: linked.debug,
            target,
        }
    }

    /// [`Linked::new`] joining the target's on-demand sources as a native
    /// link joins them.
    fn with_default_sources(
        program: Program,
        debug: bool,
        host_supplies: &dyn Fn(&str) -> bool,
    ) -> Self {
        #[cfg(feature = "linker")]
        {
            let sources = crate::c5::linker::OnDemandSources::new(
                program.target,
                crate::c5::compiler::CompileOptions::default(),
            );
            Self::new(program, Some(&sources), debug, host_supplies)
        }
        #[cfg(not(feature = "linker"))]
        Self::new(program, None, debug, host_supplies)
    }
}

/// The link step for the interpreter's own C library and host-supplied
/// extensions: calls to unresolved names supplied by `ssa::interp_supplies` or
/// `host_supplies` become `Inst::CallExt`. For `host_supplies` names, address
/// loads (`Inst::ImmCode`) and static code relocations also bind to
/// `Inst::ImmExtCode` so function pointers resolve cleanly.
fn bind_interpreter_library(
    program: &Program,
    funcs: &mut [FunctionSsa],
    weak_fn_pcs: &alloc::collections::BTreeSet<usize>,
    binding_names: &mut Vec<String>,
    host_supplies: &dyn Fn(&str) -> bool,
) -> BTreeMap<String, i64> {
    use super::ir::Inst;
    let mut host_bindings: BTreeMap<String, i64> = BTreeMap::new();
    let mut index = |name: &str, is_host: bool| -> i64 {
        let i = match binding_names.iter().position(|n| n == name) {
            Some(i) => i,
            None => {
                binding_names.push(name.to_string());
                binding_names.len() - 1
            }
        } as i64;
        if is_host {
            host_bindings.entry(name.to_string()).or_insert(i);
        }
        i
    };
    let is_host_only = |name: &str| !ssa::interp_supplies(name) && host_supplies(name);
    let is_supplied = |name: &str| ssa::interp_supplies(name) || host_supplies(name);
    let placeholders: BTreeMap<usize, (String, bool)> = (program.extern_function_imports)
        .iter()
        .filter(|(pc, name)| !weak_fn_pcs.contains(pc) && is_supplied(name))
        .map(|(pc, name)| (*pc, (name.clone(), is_host_only(name))))
        .collect();
    let to_call_ext = |inst: &mut Inst, binding_idx: i64| {
        if let Inst::Call { call, .. } = inst {
            // A call through a binding carries no convention, fixed count or parts.
            let mut call = core::mem::take(call);
            call.fixed_args = 0;
            call.callee_conv = Default::default();
            call.parts = Vec::new();
            *inst = Inst::CallExt { binding_idx, call };
        }
    };
    for f in funcs {
        for (v, sym) in core::mem::take(&mut f.extern_call_refs) {
            let supplied = program
                .symbols
                .get(sym as usize)
                .filter(|s| !s.defined_here && !s.is_weak && is_supplied(s.link_name()));
            match supplied {
                Some(s) => {
                    let lname = s.link_name();
                    to_call_ext(&mut f.insts[v as usize], index(lname, is_host_only(lname)));
                }
                None => f.extern_call_refs.push((v, sym)),
            }
        }
        for (v, sym) in core::mem::take(&mut f.extern_imm_code_refs) {
            let supplied = program
                .symbols
                .get(sym as usize)
                .filter(|s| !s.defined_here && !s.is_weak && is_host_only(s.link_name()));
            match supplied {
                Some(s) => {
                    f.insts[v as usize] = Inst::ImmExtCode(index(s.link_name(), true));
                }
                None => f.extern_imm_code_refs.push((v, sym)),
            }
        }
        for inst in &mut f.insts {
            match inst {
                Inst::Call { target_pc, .. } => {
                    if let Some((name, is_host)) = placeholders.get(target_pc) {
                        to_call_ext(inst, index(name, *is_host));
                    }
                }
                Inst::ImmCode(target_pc) => {
                    if let Some((name, true)) = placeholders.get(target_pc) {
                        *inst = Inst::ImmExtCode(index(name, true));
                    }
                }
                _ => {}
            }
        }
    }
    let relocs = (program.code_relocs.iter()).chain(&program.tls_code_relocs);
    for r in relocs {
        let pc = host_index_u64(r.target_ent_pc);
        if let Some((name, true)) = placeholders.get(&pc) {
            index(name, true);
        }
    }
    host_bindings
}

/// `Vm::new` is only available with the `std` feature; it picks the
/// `StdHost` adapter as the default. In `no_std`, callers must use
/// [`Vm::with_host`] and supply their own host.
#[cfg(feature = "std")]
impl Vm<super::host::StdHost> {
    /// Construct a `Vm` with the default (std-backed) host. Trace is
    /// off by default -- chain [`Vm::with_trace`] to opt in.
    pub fn new(program: Program) -> Self {
        Self::with_host(program, super::host::StdHost::default())
    }
}

impl<H: Host> Vm<H> {
    /// Construct a `Vm` with an explicit `Host`. Required in `no_std`
    /// where there's no default; convenient in `std` for tests that
    /// want to stub IO. Trace defaults to off.
    /// The target's on-demand sources join as [`Vm::with_sources`] joins them.
    pub fn with_host(program: Program, host: H) -> Self {
        let linked = Linked::with_default_sources(program, false, &|n| host.supplies_ext(n));
        Self::from_linked(linked, host)
    }

    /// [`Vm::with_host`] joining `sources` as a native link joins them, for
    /// the names the interpreter's own library does not supply.
    #[cfg(feature = "linker")]
    pub fn with_sources(
        program: Program,
        host: H,
        sources: &crate::c5::linker::OnDemandSources,
    ) -> Self {
        let linked = Linked::new(program, Some(sources), false, &|n| host.supplies_ext(n));
        Self::from_linked(linked, host)
    }

    fn from_linked(linked: Linked, host: H) -> Self {
        Self {
            launch: linked.launch,
            options: RunOptions::default(),
            host,
            binding_names: linked.binding_names,
            ssa_funcs: linked.funcs,
            target: linked.target,
        }
    }

    /// Enable per-instruction trace output. Mirrors
    /// [`Vm::with_pointer_tracking`]: the absence of the call leaves
    /// the feature off, calling once turns it on. There's no `off`
    /// builder -- just don't call this.
    pub fn with_trace(mut self) -> Self {
        self.options.trace = true;
        self
    }

    /// Set the argv list seen by `main`. Conventional first entry is the
    /// program name. Builder-style: `Vm::new(p, false).with_args(["x", "y"])`.
    pub fn with_args<I, S>(mut self, args: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        self.options.set_args(args);
        self
    }

    /// Enable runtime tracking of heap allocations. With this on, every
    /// load/store into the heap region is checked against the allocation
    /// table and produces a `Runtime` error on use-after-free, double-free,
    /// or out-of-bounds access. Off by default -- the checks add a per-access
    /// linear scan over the allocations list.
    pub fn with_pointer_tracking(mut self) -> Self {
        self.options.track_pointers = true;
        self
    }

    /// Bound the guest memory -- static storage, stack and heap -- at
    /// `bytes`: an allocation past it returns a null pointer, as one the
    /// host cannot back does (C17 7.22.3). A program whose static storage
    /// and 256 KiB stack do not fit does not start. The default is 4 GiB.
    pub fn with_memory_limit(mut self, bytes: u64) -> Self {
        self.options.memory_limit = bytes;
        self
    }

    /// Model an SVE vector length of `bits`, a multiple of 128 from 128 to
    /// 2048 (Arm ARM, SVE vector length), for the whole run.
    pub fn with_sve_vector_bits(mut self, bits: usize) -> Self {
        self.options.set_sve_vector_bits(bits);
        self
    }

    pub fn host(&self) -> &H {
        &self.host
    }

    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }

    /// Convert this configured VM into a resumable [`VmSession`] that supports
    /// cooperative suspension from [`super::host::HostCall::Suspend`].
    pub fn into_session(self) -> VmSession<H> {
        let ent_pc_to_idx = match self.ssa_funcs.as_ref() {
            Ok(funcs) => ssa::entry_index(funcs),
            Err(_) => BTreeMap::new(),
        };
        VmSession {
            launch: self.launch,
            options: self.options,
            host: self.host,
            binding_names: self.binding_names,
            ent_pc_to_idx,
            ssa_funcs: self.ssa_funcs,
            target: self.target,
            mem: None,
            argv: [0; 3],
            active: ssa::engine::ParkedStack::root(),
            coros: BTreeMap::new(),
            phase: ssa::engine::Phase::NotStarted,
            status: 0,
            suspended: None,
        }
    }

    /// Execute the program. Consumes the VM because `run` moves
    /// `data`, `host`, and the pre-lifted `ssa_funcs` into the
    /// interpreter; the resulting heap state is not retained
    /// on the `Vm` instance, so reusing it would re-run from
    /// the program's static initializers and double-invoke the
    /// host's TLS / atexit hooks. Build a fresh `Vm` for each
    /// run.
    pub fn run(mut self) -> Result<i64, C5Error> {
        // `with_host` already pre-lifted every function into
        // `ssa_funcs`; surface lift errors here so callers see a
        // clean `Result` boundary instead of a panic at
        // construction time.
        let funcs = self.ssa_funcs.as_ref().map_err(|e| e.clone())?;
        if funcs.is_empty() {
            return Err(C5Error::Runtime("empty program".to_string()));
        }
        let index = ssa::entry_index(funcs);
        let prog = ssa::Program::new(funcs, &index, self.target)
            .with_bindings(&self.binding_names)
            .with_host_ext(&self.host)
            .with_tls_base(self.launch.tls_base);
        let env = self.host.environment();
        let (mut mem, argv) =
            ssa::engine::load(&prog, &self.launch, &self.options, &env, self.target)?;
        let trace = self.options.trace;
        ssa::engine::run_to_exit(&prog, &mut mem, &mut self.host, &self.launch, argv, trace)
    }
}

/// Resumable interpreter session built from [`Vm::into_session`]. Executes at
/// full speed (`Plain` monitor unless `--trace` is enabled) and parks its
/// stacks cleanly whenever a host call returns [`super::host::HostCall::Suspend`].
pub struct VmSession<H: Host> {
    launch: Launch,
    options: RunOptions,
    host: H,
    binding_names: Vec<String>,
    ent_pc_to_idx: BTreeMap<usize, usize>,
    ssa_funcs: Result<Vec<FunctionSsa>, C5Error>,
    target: Target,
    mem: Option<ssa::Memory>,
    argv: [i64; 3],
    active: ssa::engine::ParkedStack<()>,
    coros: BTreeMap<usize, ssa::engine::ParkedStack<()>>,
    phase: ssa::engine::Phase,
    status: i64,
    suspended: Option<u64>,
}

impl<H: Host> VmSession<H> {
    pub fn host(&self) -> &H {
        &self.host
    }

    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }

    pub fn is_finished(&self) -> bool {
        matches!(
            self.phase,
            ssa::engine::Phase::Exited(_) | ssa::engine::Phase::Faulted(_)
        )
    }

    pub fn suspended_tag(&self) -> Option<u64> {
        self.suspended
    }

    /// Start executing the program until exit or cooperative host suspension.
    pub fn start(&mut self) -> Result<VmStep, C5Error> {
        use ssa::engine::Phase;
        if self.phase != Phase::NotStarted {
            return Err(C5Error::Runtime(
                "vm_ssa: VmSession::start called more than once".to_string(),
            ));
        }
        let funcs = self.ssa_funcs.as_ref().map_err(|e| e.clone())?;
        if funcs.is_empty() {
            return Err(C5Error::Runtime("empty program".to_string()));
        }
        let prog = ssa::Program::new(funcs, &self.ent_pc_to_idx, self.target)
            .with_bindings(&self.binding_names)
            .with_host_ext(&self.host)
            .with_tls_base(self.launch.tls_base);
        let env = self.host.environment();
        let (mem, argv) =
            ssa::engine::load(&prog, &self.launch, &self.options, &env, self.target)?;
        self.mem = Some(mem);
        self.argv = argv;
        self.phase = Phase::NotStarted.next(&self.launch, 0);
        if let Some(code) = self.enter_current_phase()? {
            return Ok(VmStep::Exited(code));
        }
        self.drive()
    }

    /// Resume a suspended session by delivering `ret` as the suspended host
    /// call's return value.
    pub fn resume_with(&mut self, ret: i64) -> Result<VmStep, C5Error> {
        if self.suspended.take().is_none() {
            return Err(C5Error::Runtime(
                "vm_ssa: VmSession::resume_with called when not suspended".to_string(),
            ));
        }
        if let Err(e) = self.with_machine(|m, trace| {
            if trace {
                m.complete_host_suspend(&mut ssa::engine::Trace, ret)
            } else {
                m.complete_host_suspend(&mut ssa::engine::Plain, ret)
            }
        }) {
            return self.finish_err(e);
        }
        self.drive()
    }

    fn with_machine<R>(
        &mut self,
        f: impl FnOnce(&mut ssa::engine::Machine<'_, '_, H, ()>, bool) -> R,
    ) -> R {
        let funcs = self.ssa_funcs.as_deref().unwrap_or(&[]);
        let prog = ssa::Program::new(funcs, &self.ent_pc_to_idx, self.target)
            .with_bindings(&self.binding_names)
            .with_host_ext(&self.host)
            .with_tls_base(self.launch.tls_base);
        let mut active = core::mem::replace(&mut self.active, ssa::engine::ParkedStack::root())
            .attach(funcs);
        let mut coros: BTreeMap<_, _> = (core::mem::take(&mut self.coros).into_iter())
            .map(|(ctx, stack)| (ctx, stack.attach(funcs)))
            .collect();
        let mut machine = ssa::engine::Machine {
            prog: &prog,
            mem: self.mem.as_mut().expect("a started session has memory"),
            host: &mut self.host,
            active: &mut active,
            coros: &mut coros,
        };
        let out = f(&mut machine, self.options.trace);
        self.active = active.park();
        self.coros = (coros.into_iter())
            .map(|(ctx, stack)| (ctx, stack.park()))
            .collect();
        out
    }

    fn enter_current_phase(&mut self) -> Result<Option<i64>, C5Error> {
        let funcs = self.ssa_funcs.as_deref().unwrap_or(&[]);
        let prog = ssa::Program::new(funcs, &self.ent_pc_to_idx, self.target);
        let root = self
            .phase
            .root(&prog, &self.launch, &self.argv)
            .map(|r| r.map(|(idx, args)| (idx, args.to_vec())));
        match root {
            Some(Ok((func_idx, args))) => {
                self.with_machine(|m, trace| {
                    if trace {
                        m.push_root(&mut ssa::engine::Trace, func_idx, &args, Vec::new())
                    } else {
                        m.push_root(&mut ssa::engine::Plain, func_idx, &args, Vec::new())
                    }
                })?;
                Ok(None)
            }
            Some(Err(e)) => {
                self.phase = ssa::engine::Phase::Faulted(e.to_string());
                Err(e)
            }
            None => {
                let code = match self.phase {
                    ssa::engine::Phase::Exited(c) => c,
                    _ => self.status,
                };
                self.phase = ssa::engine::Phase::Exited(code);
                Ok(Some(code))
            }
        }
    }

    fn finish_err(&mut self, e: C5Error) -> Result<VmStep, C5Error> {
        self.suspended = None;
        if let Some(code) = ssa::exit_status_of(&e) {
            self.active.frames.clear();
            self.phase = ssa::engine::Phase::Exited(code);
            Ok(VmStep::Exited(code))
        } else {
            self.phase = ssa::engine::Phase::Faulted(e.to_string());
            Err(e)
        }
    }

    fn drive(&mut self) -> Result<VmStep, C5Error> {
        use ssa::engine::{Outcome, Phase};
        loop {
            let outcome = self.with_machine(|m, trace| {
                if trace {
                    m.run(&mut ssa::engine::Trace)
                } else {
                    m.run(&mut ssa::engine::Plain)
                }
            });
            match outcome {
                Ok(Outcome::Returned(r)) => {
                    if self.phase == Phase::Entry {
                        self.status = r;
                    }
                    self.phase = self.phase.next(&self.launch, self.status);
                    if let Some(code) = self.enter_current_phase()? {
                        return Ok(VmStep::Exited(code));
                    }
                }
                Ok(Outcome::Suspended(tag)) => {
                    self.suspended = Some(tag);
                    return Ok(VmStep::Suspended(tag));
                }
                Ok(Outcome::Stopped) => {
                    return Err(C5Error::Runtime(
                        "vm_ssa: unexpected monitor stop in VmSession".to_string(),
                    ));
                }
                Err(e) => return self.finish_err(e),
            }
        }
    }
}
