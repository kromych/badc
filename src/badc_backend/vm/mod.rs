use alloc::collections::BTreeMap;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use crate::badc_backend::host::Host;
use crate::badc_codegen::error::C5Error;
use crate::badc_codegen::ir::FunctionSsa;
use crate::badc_codegen::program::Program;
use crate::badc_codegen::target::Target;

mod debug;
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
pub use ssa::{run_ctfe_agg_call, run_ctfe_call};

/// Safe borrowed view of interpreter guest memory passed to [`Host::call_ext`].
/// Enforces null-pointer, bounds, and `--track-pointers` checks on every access.
pub struct VmMemory<'a> {
    mem: &'a mut ssa::Memory,
}

impl<'a> VmMemory<'a> {
    fn new(mem: &'a mut ssa::Memory) -> Self {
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
/// walks the per-function `FunctionSsa` lift produced by
/// `produce_ssa_funcs`; `launch` carries the program's static
/// segment + the concatenated TLS block; `host` plumbs IO and
/// libdl through the [`Host`] trait.
pub struct Vm<H: Host, Runtime> {
    runtime: core::marker::PhantomData<fn() -> Runtime>,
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
    target: crate::badc_codegen::target::Target,
}

/// Where a run starts: the program's data image and the functions its
/// phases call.
#[derive(Default)]
struct Launch {
    data: Vec<u8>,
    /// First accessible byte. A raw SSA test runs without VM linking.
    data_start: usize,
    /// Runtime relocations for the WebAssembly heap, when referenced.
    wasm_heap: Option<Vec<(usize, i64)>>,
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
    /// reverse after the `atexit` functions, whether the entry returns or
    /// calls `exit`.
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
    /// An access at an address that is not aligned as its instruction says is an error.
    check_align: bool,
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
            check_align: false,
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
    target: crate::badc_codegen::target::Target,
    options: RunOptions,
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
        let options = RunOptions {
            check_align: program.strict_align,
            ..RunOptions::default()
        };
        let linked = link::units(program, sources, host_supplies).and_then(|units| {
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
                data_start: link::NULL_PAGE,
                wasm_heap: linked.wasm_heap,
                stdio: linked.stdio,
                tls_base: linked.tls_base,
                entry_pc: linked.entry_pc,
                init_pcs: linked.init_pcs,
                fini_pcs: linked.fini_pcs,
            },
            debug: linked.debug,
            target,
            options,
        }
    }
}

/// The name the interpreter runs a call through the binding `b` by: the export it binds, in
/// its C spelling, as a call naming that export runs.
fn bound_name(
    b: &crate::badc_codegen::program::Binding,
    format: crate::badc_codegen::target::BinaryFormat,
) -> String {
    match format {
        crate::badc_codegen::target::BinaryFormat::MachO => {
            crate::badc_codegen::mach_o_name::name(&b.real_symbol).into_owned()
        }
        _ => b.real_symbol.clone(),
    }
}

/// The function the interpreter supplies for a reference to `link`, if any: a
/// bundled Windows header's `__c5_X` takes the interpreter's `X`.
fn supplied_name<'a>(link: &'a str, is_supplied: &dyn Fn(&str) -> bool) -> Option<&'a str> {
    let crt =
        crate::badc_backend::object::crt_defined::crt_function(link).filter(|x| is_supplied(x));
    let name = crt.unwrap_or(link);
    is_supplied(name).then_some(name)
}

/// The link step for the interpreter's own C library and host-supplied
/// extensions: calls to unresolved names supplied by `ssa::interp_supplies` or
/// `host_supplies` become `Inst::CallExt`, and their address loads
/// (`Inst::ImmCode`) and static code relocations bind to `Inst::ImmExtCode`,
/// as a library binding's do. The result maps each such name to its binding.
fn bind_interpreter_library(
    program: &Program,
    funcs: &mut [FunctionSsa],
    weak_fn_pcs: &alloc::collections::BTreeSet<usize>,
    binding_names: &mut Vec<String>,
    host_supplies: &dyn Fn(&str) -> bool,
) -> BTreeMap<String, i64> {
    use crate::badc_codegen::ir::Inst;
    let mut supplied_bindings: BTreeMap<String, i64> = BTreeMap::new();
    // The binding of the supplied function `name`, which the program
    // references as `link`.
    let mut index = |name: &str, link: &str| -> i64 {
        let i = match binding_names.iter().position(|n| n == name) {
            Some(i) => i,
            None => {
                binding_names.push(name.to_string());
                binding_names.len() - 1
            }
        } as i64;
        supplied_bindings.entry(link.to_string()).or_insert(i);
        i
    };
    let is_supplied = |name: &str| ssa::interp_supplies(name) || host_supplies(name);
    let placeholders: BTreeMap<usize, (String, String)> = (program.extern_function_imports)
        .iter()
        .filter(|(pc, _)| !weak_fn_pcs.contains(pc))
        .filter_map(|(pc, link)| {
            Some((
                *pc,
                (supplied_name(link, &is_supplied)?.to_string(), link.clone()),
            ))
        })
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
            let s = (program.symbols.get(sym as usize)).filter(|s| !s.defined_here && !s.is_weak);
            match s.and_then(|s| Some((supplied_name(s.link_name(), &is_supplied)?, s.link_name())))
            {
                Some((name, link)) => to_call_ext(&mut f.insts[v as usize], index(name, link)),
                None => f.extern_call_refs.push((v, sym)),
            }
        }
        for (v, sym) in core::mem::take(&mut f.extern_imm_code_refs) {
            let s = (program.symbols.get(sym as usize)).filter(|s| !s.defined_here && !s.is_weak);
            match s.and_then(|s| Some((supplied_name(s.link_name(), &is_supplied)?, s.link_name())))
            {
                Some((name, link)) => f.insts[v as usize] = Inst::ImmExtCode(index(name, link)),
                None => f.extern_imm_code_refs.push((v, sym)),
            }
        }
        for inst in &mut f.insts {
            match inst {
                Inst::Call { target_pc, .. } => {
                    if let Some((name, link)) = placeholders.get(target_pc) {
                        to_call_ext(inst, index(name, link));
                    }
                }
                Inst::ImmCode(target_pc) => {
                    if let Some((name, link)) = placeholders.get(target_pc) {
                        *inst = Inst::ImmExtCode(index(name, link));
                    }
                }
                _ => {}
            }
        }
    }
    let relocs = (program.code_relocs.iter()).chain(&program.tls_code_relocs);
    for r in relocs {
        let pc = host_index_u64(r.target_ent_pc);
        if let Some((name, link)) = placeholders.get(&pc) {
            index(name, link);
        }
    }
    supplied_bindings
}

/// Supplies a default library for a VM constructed without explicit sources.
/// The driver chooses the library. A VM retains only the linked program.
pub trait DefaultRuntime {
    fn with_sources<T>(
        target: Target,
        run: impl FnOnce(crate::badc_backend::RunSources<'_>) -> T,
    ) -> T;
}

macro_rules! constructors {
    ($vm:ident) => {
        #[cfg(any(feature = "std", test))]
        impl<R: DefaultRuntime> $vm<super::StdHost, R> {
            /// Construct an interpreter with the standard host and tracing off.
            pub fn new(program: Program) -> Self {
                Self::with_host(program, super::StdHost::default())
            }
        }

        impl<H: Host, R: DefaultRuntime> $vm<H, R> {
            /// Use an explicit host and the default runtime for this target.
            /// In no_std builds the caller supplies the host.
            pub fn with_host(program: Program, host: H) -> Self {
                R::with_sources(program.target, |sources| {
                    Self::with_runtime(program, host, sources)
                })
            }

            /// Join the given sources for names the interpreter does not supply.
            #[cfg(feature = "linker")]
            pub fn with_sources(
                program: Program,
                host: H,
                sources: &dyn crate::badc_backend::linker::on_demand::RuntimeSources,
            ) -> Self {
                Self::with_runtime(program, host, Some(sources))
            }
        }
    };
}

constructors!(Vm);
constructors!(VmDebugger);

impl<H: Host, Runtime> Vm<H, Runtime> {
    pub(crate) fn with_runtime(
        program: Program,
        host: H,
        sources: crate::badc_backend::RunSources<'_>,
    ) -> Self {
        let linked = Linked::new(program, sources, false, &|n| host.supplies_ext(n));
        Self::from_linked(linked, host)
    }

    fn from_linked(linked: Linked, host: H) -> Self {
        Self {
            runtime: core::marker::PhantomData,
            launch: linked.launch,
            options: linked.options,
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

    /// The text of the SSA functions `run` interprets, as `--dump-ssa`
    /// prints a native build's before register allocation.
    #[cfg(feature = "std")]
    pub fn ssa_dump(&self) -> String {
        let Ok(funcs) = &self.ssa_funcs else {
            return String::new();
        };
        let dump = crate::badc_codegen::ssa::dump::dump_ssa;
        funcs
            .iter()
            .map(|f| alloc::format!("; name={}\n{}", f.name, dump(f, None)))
            .collect()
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
    /// host cannot back does (C17 7.22.3). The stack has 8 MiB, or half of
    /// what the static storage leaves of a low limit. A program that has not
    /// 256 KiB for it does not start. The default is 4 GiB.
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

    /// This run as a [`VmSession`], which a host call can suspend.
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
            state: SessionState::NotStarted,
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

/// A run that a host call can suspend ([`crate::badc_backend::host::HostCall::Suspend`]), made by
/// [`Vm::into_session`]: [`VmSession::start`] runs the program until it
/// exits or suspends, and [`VmSession::resume_with`] hands the suspended
/// call its result and runs on.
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
    state: SessionState,
}

/// Where a [`VmSession`] stands.
enum SessionState {
    NotStarted,
    Suspended(ssa::engine::Phases, u64),
    Finished,
}

impl<H: Host> VmSession<H> {
    pub fn host(&self) -> &H {
        &self.host
    }

    pub fn host_mut(&mut self) -> &mut H {
        &mut self.host
    }

    /// The program exited or faulted.
    pub fn is_finished(&self) -> bool {
        matches!(self.state, SessionState::Finished)
    }

    /// The tag of the host call the run is suspended in.
    pub fn suspended_tag(&self) -> Option<u64> {
        match self.state {
            SessionState::Suspended(_, tag) => Some(tag),
            _ => None,
        }
    }

    /// Load the program and run it until it exits or a host call suspends it.
    pub fn start(&mut self) -> Result<VmStep, C5Error> {
        if !matches!(self.state, SessionState::NotStarted) {
            return Err(C5Error::Runtime(
                "vm_ssa: a VmSession starts once".to_string(),
            ));
        }
        self.state = SessionState::Finished;
        let funcs = self.ssa_funcs.as_ref().map_err(|e| e.clone())?;
        if funcs.is_empty() {
            return Err(C5Error::Runtime("empty program".to_string()));
        }
        let prog = ssa::Program::new(funcs, &self.ent_pc_to_idx, self.target)
            .with_bindings(&self.binding_names)
            .with_host_ext(&self.host)
            .with_tls_base(self.launch.tls_base);
        let env = self.host.environment();
        let (mem, argv) = ssa::engine::load(&prog, &self.launch, &self.options, &env, self.target)?;
        (self.mem, self.argv) = (Some(mem), argv);
        self.advance(ssa::engine::Phases::new(&self.launch), None)
    }

    /// Give the suspended host call its result `ret` and run on.
    pub fn resume_with(&mut self, ret: i64) -> Result<VmStep, C5Error> {
        match core::mem::replace(&mut self.state, SessionState::Finished) {
            SessionState::Suspended(phases, _) => self.advance(phases, Some(ret)),
            state => {
                self.state = state;
                Err(C5Error::Runtime(
                    "vm_ssa: VmSession::resume_with without a suspended host call".to_string(),
                ))
            }
        }
    }

    fn advance(
        &mut self,
        mut phases: ssa::engine::Phases,
        resume: Option<i64>,
    ) -> Result<VmStep, C5Error> {
        use ssa::engine::{Driven, Plain, Trace};
        let funcs = self.ssa_funcs.as_deref().unwrap_or(&[]);
        let prog = ssa::Program::new(funcs, &self.ent_pc_to_idx, self.target)
            .with_bindings(&self.binding_names)
            .with_host_ext(&self.host)
            .with_tls_base(self.launch.tls_base);
        let mut active =
            core::mem::replace(&mut self.active, ssa::engine::ParkedStack::root()).attach(funcs);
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
        let (launch, argv) = (&self.launch, &self.argv);
        let driven = if self.options.trace {
            phases.drive(&mut machine, &mut Trace, launch, argv, resume)
        } else {
            phases.drive(&mut machine, &mut Plain, launch, argv, resume)
        };
        self.active = active.park();
        self.coros = (coros.into_iter())
            .map(|(ctx, stack)| (ctx, stack.park()))
            .collect();
        match driven? {
            Driven::Exited(code) => Ok(VmStep::Exited(code)),
            Driven::Suspended(tag) => {
                self.state = SessionState::Suspended(phases, tag);
                Ok(VmStep::Suspended(tag))
            }
        }
    }
}
