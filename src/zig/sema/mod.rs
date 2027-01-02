//! Semantic analyzer, lazy declaration resolver, comptime evaluator, and
//! monomorphizing HIR builder for Zig.

mod atomic;
pub mod body;
pub mod builtins;
mod coercion;
pub mod comptime_val;
mod containers;
mod declarations;
pub mod enum_union;
pub mod eval;
mod extern_types;
mod float_routines;
mod functions;
mod in_memory;
mod inferred;
mod initializer;
mod layout;
mod options;
mod panic;
pub mod peers;
mod reify;
mod switch_cover;
mod symbols;
mod type_info;
mod value_key;
mod vector;

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::badc_codegen::target::Target;

use super::ast::*;
use super::diag::{Phase, ZigError, ZigNote};
use super::graph::module_sub_path;
use super::hir::*;
use super::parser::parse_own_module;
use super::span::{LineMap, Span};
use super::types::*;
use super::{OutputMode, stdlib};

use self::comptime_val::{
    ComptimeHeap, ComptimeKey, ComptimePtr, ComptimeVal, FnTemplateKey, TypedComptime,
    serialize_comptime,
};
use self::eval::EvalLoc;
pub use self::peers::Peer;

/// Where a value goes, as AstGen's `ResultInfo.Loc`: an `if`, `switch`,
/// `catch` or `orelse` passes its own to its branches, and a labeled block
/// or loop to its `break` operands and `else`. A destination `P` is one of
/// run-time code or a place in the evaluator's memory.
#[derive(Clone, Debug)]
enum ResultLoc<P = Dest> {
    /// No result type: the value keeps its type, branches their peer type.
    None,
    /// The value coerces to the type.
    Ty(TypeId),
    /// A cast or initializer can use the type, but a value keeps its own.
    Hint(TypeId),
    /// `_ =`: the value is discarded, and branches have no peer type.
    Discard,
    /// `&`: the value is taken by reference, with the address's result type.
    Ref(Option<TypeId>),
    /// A destination: the value is stored there, as `AstFile::storing` says.
    Ptr(P),
    /// A destructuring, with what the elements go to.
    Destructure(Vec<ElemTarget<P>>),
}

/// What an element of a destructured value goes to.
#[derive(Clone, Debug)]
struct ElemTarget<P> {
    /// The result type that the target gives, if any.
    ty: Option<TypeId>,
    /// The place an assigned target names.
    place: Option<P>,
}

/// A place that values are stored to.
trait Destination {
    fn ty(&self) -> TypeId;
}

/// What run-time code stores to: a place of its own, or one in a comptime
/// variable.
#[derive(Clone, Debug)]
enum Dest {
    Place(HirExpr),
    Comptime(eval::SlotDest),
}

impl Destination for Dest {
    fn ty(&self) -> TypeId {
        match self {
            Self::Place(p) => p.ty,
            Self::Comptime(d) => d.ty,
        }
    }
}

impl<P: Destination> ResultLoc<P> {
    fn of(t: Option<TypeId>) -> Self {
        t.map_or(Self::None, Self::Ty)
    }

    /// The result type the value is analyzed and merged with.
    fn ty(&self) -> Option<TypeId> {
        match self {
            Self::Ty(t) | Self::Hint(t) => Some(*t),
            Self::Ref(t) => *t,
            _ => None,
        }
    }

    /// The type that a branch without a value has to have one of.
    fn value_ty(&self) -> Option<TypeId> {
        match self {
            Self::Ptr(p) => Some(p.ty()),
            _ => self.ty(),
        }
    }

    fn operand_ty(&self, kind: &ExprKind) -> Option<TypeId> {
        if matches!(self, Self::Hint(_))
            && !matches!(
                kind,
                ExprKind::BuiltinCall { .. }
                    | ExprKind::Init { .. }
                    | ExprKind::Call { .. }
                    | ExprKind::EnumLiteral(_)
            )
        {
            return None;
        }
        self.ty()
    }

    /// Whether branch values join element by element.
    fn elems(&self) -> bool {
        matches!(self, Self::Destructure(_))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BuildMode {
    Debug,
    ReleaseSafe,
    ReleaseFast,
    ReleaseSmall,
}

impl BuildMode {
    /// The tag of `std.builtin.Optimize` that names the mode.
    pub fn tag_name(self) -> &'static str {
        match self {
            BuildMode::Debug => "debug",
            BuildMode::ReleaseSafe => "safe",
            BuildMode::ReleaseFast => "fast",
            BuildMode::ReleaseSmall => "small",
        }
    }
}

#[derive(Debug, Clone)]
pub struct SourceFile {
    pub name: String,
    pub path: String,
    /// The path from its module's root directory, which `@src().file` gives
    /// and the file's type name is formed from.
    pub sub_path: String,
    pub ast: AstFile,
    pub line_map: LineMap,
}

/// An untyped struct literal's file, span, and field names, types and
/// comptime values.
type AnonStructKey = (u32, u32, u32, Vec<(String, TypeId, Option<ComptimeKey>)>);

#[derive(Debug, Clone)]
pub struct SemaConfig {
    pub target: Target,
    pub test_mode: bool,
    pub test_filter: Option<String>,
    pub build_mode: BuildMode,
    pub output_mode: OutputMode,
    /// `root`, `std` and `builtin`, which every file imports.
    pub named_modules: BTreeMap<String, FileId>,
    /// `(m, name)`: the module the files of the module rooted at `m` import
    /// as `name`.
    pub module_deps: BTreeMap<(FileId, String), FileId>,
    /// The root file of the module of each file that is not a module's root
    /// itself.
    pub file_modules: BTreeMap<FileId, FileId>,
    pub relative_imports: BTreeMap<(FileId, String), FileId>,
    /// The contents `@embedFile` names, by the embedding file and the path
    /// as written there.
    pub embedded_files: BTreeMap<(FileId, String), Vec<u8>>,
    /// Reads an embedded file `embedded_files` does not hold.
    pub embed_loader: Option<super::EmbedLoader>,
    /// The root file of the module whose tests a test runner `root` runs.
    pub main_module: Option<FileId>,
    /// `std` is Zig's own library, not the bundled one.
    pub upstream_std: bool,
}

/// Where a call is written: the caller's file and the call's span. A root
/// site instantiates an entry point or an export, which nothing calls.
#[derive(Clone, Copy, Debug)]
pub struct CallSite {
    pub file: FileId,
    pub span: Span,
    pub is_call: bool,
    /// An inline call, whose body is analyzed at the call.
    pub inline: bool,
}

impl CallSite {
    pub fn at(file: FileId, span: Span) -> Self {
        Self {
            file,
            span,
            is_call: true,
            inline: false,
        }
    }

    pub fn root(file: FileId, span: Span) -> Self {
        Self {
            file,
            span,
            is_call: false,
            inline: false,
        }
    }
}

/// A call expression's span, that of its callee, and the source offset of its `(`.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CallPos {
    pub span: Span,
    pub callee: Span,
    pub lparen: u32,
    pub form: CallForm,
    /// A consumer will use the returned pointer before lowering to runtime.
    pub pointer_operand: bool,
}

/// How a call is written.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CallForm {
    /// `f(args)`, where an argument has the type of its parameter as its
    /// result type.
    Plain,
    /// `@call`, whose arguments are the fields of a tuple, with the inlining
    /// that the modifier requires (true) or forbids (false).
    Builtin { inline: Option<bool> },
}

impl CallForm {
    pub fn inline(self) -> Option<bool> {
        match self {
            Self::Plain => None,
            Self::Builtin { inline } => inline,
        }
    }

    /// The result type of an argument to a parameter of type `param`.
    pub fn result_type(self, param: Option<TypeId>) -> Option<TypeId> {
        param.filter(|_| self == Self::Plain)
    }
}

/// How many arguments a function takes, a receiver included, and where it is
/// declared, when that is known.
#[derive(Debug, Clone, Copy)]
pub(super) struct Arity {
    pub params: usize,
    pub is_varargs: bool,
    pub declared: Option<(FileId, Span)>,
}

impl Arity {
    pub fn of_decl(file: FileId, proto: &FnProto) -> Self {
        Self {
            params: proto.params.len(),
            is_varargs: proto.is_varargs,
            declared: Some((file, proto.span)),
        }
    }

    pub fn of_type(sig: &FnTypeInfo, declared: Option<(FileId, Span)>) -> Self {
        Self {
            params: sig.params.len(),
            is_varargs: sig.is_varargs,
            declared,
        }
    }
}

/// The value of a `std.builtin.CallModifier`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum CallModifier {
    Auto,
    NeverTail,
    NeverInline,
    NoSuspend,
    AlwaysTail,
    AlwaysInline,
    CompileTime,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct EvalSite {
    pub file: FileId,
    pub cid: ContainerId,
    pub span: Span,
}

/// The address of a typed declaration can be taken before its value is known.
#[derive(Clone, Copy)]
enum InitAddress {
    Constant {
        ty: TypeId,
        align: Option<u64>,
    },
    Variable {
        ty: TypeId,
        align: Option<u64>,
        id: Option<GlobalId>,
    },
}

#[derive(Debug, Clone)]
pub enum DeclBinding {
    Comptime(TypedComptime),
    Global {
        id: GlobalId,
        ty: TypeId,
        is_const: bool,
    },
    FnTemplate(FnTemplateKey),
    ExternFn {
        id: ExternFnId,
        ty: TypeId,
    },
}

impl DeclBinding {
    /// The function a declaration names: a function declaration, or a
    /// constant whose value is a function (`pub const f = other.f;`).
    pub fn fn_template(&self, types: &TypeTable) -> Option<&FnTemplateKey> {
        match self {
            DeclBinding::FnTemplate(key) => Some(key),
            DeclBinding::Comptime(cv) => cv.fn_template(types),
            _ => None,
        }
    }

    /// The extern function a declaration names, with its type.
    pub fn extern_fn(&self) -> Option<(ExternFnId, TypeId)> {
        match *self {
            DeclBinding::ExternFn { id, ty }
            | DeclBinding::Comptime(TypedComptime {
                val: ComptimeVal::ExternFn(id),
                ty,
            }) => Some((id, ty)),
            _ => None,
        }
    }
}

#[derive(Debug, Clone)]
pub struct ContainerData {
    pub id: ContainerId,
    pub file: FileId,
    /// The container's expression; a file's is empty, at its start.
    pub span: Span,
    pub ty: TypeId,
    pub parent: Option<ContainerId>,
    pub captured: BTreeMap<String, TypedComptime>,
    pub members: Vec<ContainerMember>,
    pub decls_by_name: BTreeMap<String, (DeclId, bool)>,
    pub resolved: BTreeMap<String, DeclBinding>,
    pub resolving: BTreeSet<String>,
    pub comptime_blocks_run: bool,
    pub fields_resolved: bool,
    /// Whether the resolution of the fields failed.
    pub fields_failed: bool,
    /// A packed struct's or packed union's backing integer, which Zig
    /// resolves with the layout, where the container's own declarations
    /// are complete.
    pub backing_expr: Option<ExprId>,
}

/// A labeled block, a labeled `switch`, or a loop the evaluator is in, and
/// where the operand of a `break` out of it goes.
struct ComptimeExit {
    label: Option<String>,
    is_loop: bool,
    rl: EvalLoc,
}

impl ComptimeExit {
    fn of(label: Option<&str>, is_loop: bool, rl: &EvalLoc) -> Self {
        Self {
            label: label.map(String::from),
            is_loop,
            rl: rl.clone(),
        }
    }

    /// Whether a `break` with this label leaves it: without one, a loop.
    fn is_left_by(&self, label: Option<&str>) -> bool {
        match label {
            Some(_) => self.label.as_deref() == label,
            None => self.is_loop,
        }
    }
}

/// A labeled `switch` the evaluator is in.
struct ComptimeSwitch {
    label: String,
    operand_ty: TypeId,
    /// Whether a prong captures the operand by reference.
    by_ref: bool,
    /// Where the operand is that a `continue` to it gave, when one did.
    held: Option<eval::HeldOperand>,
}

/// Cached `std.builtin.Type` layout built once on demand by `@typeInfo`.
pub type ContainerMemoKey = (
    FileId,
    ContainerId,
    ExprId,
    Vec<(String, TypeId, ComptimeKey)>,
);
pub type FnMemoKey = (FnTemplateKey, Vec<(TypeId, Option<ComptimeKey>)>);
/// The arguments of a comptime call, by their types and values.
pub type ComptimeArgs = Vec<(TypeId, ComptimeKey)>;

/// The name a `@call` argument tuple that is not a literal is bound to; no
/// identifier spells it.
pub const CALL_ARGS: &str = "@call args";

pub struct Sema {
    pub files: Vec<SourceFile>,
    pub config: SemaConfig,
    pub types: TypeTable,
    pub containers: Vec<ContainerData>,
    pub file_containers: BTreeMap<FileId, ContainerId>,
    pub container_memo: BTreeMap<ContainerMemoKey, TypeId>,
    pub fn_memo: BTreeMap<FnMemoKey, FnId>,
    /// The template each instance came from, with the value of each of its
    /// comptime parameters, so a comptime call through a function pointer
    /// evaluates the template.
    pub fn_origins: BTreeMap<FnId, (FnTemplateKey, Vec<Option<TypedComptime>>)>,
    /// The call each `@call` site stands for: by file, modifier expression,
    /// argument count, whether the tuple is read through `CALL_ARGS`, and
    /// the modifier's value.
    call_nodes: BTreeMap<(FileId, ExprId, usize, bool, CallModifier), ExprId>,
    /// The calls that `@call`s stand for.
    builtin_calls: BTreeMap<(FileId, ExprId), CallForm>,
    /// The types that the comptime calls of each function gave.
    pub comptime_fn_memo: BTreeMap<FnTemplateKey, BTreeMap<ComptimeArgs, TypedComptime>>,
    pub fn_pending_bodies: Vec<PendingFnBody>,
    /// Each instance's place in `fn_pending_bodies`, and the instances whose
    /// body has been analyzed or is under way.
    body_queue_index: BTreeMap<FnId, usize>,
    bodies_done: BTreeSet<FnId>,
    /// The inferred error sets, by type and by the instance they belong to,
    /// and the one the body under analysis adds to.
    inferred_sets: BTreeMap<TypeId, inferred::InferredSet>,
    inferred_by_key: BTreeMap<FnMemoKey, TypeId>,
    open_inferred: Option<TypeId>,
    pub heap: ComptimeHeap,
    pub comptime_defaults: Vec<TypedComptime>,
    /// The containers whose fields are being resolved, innermost last.
    resolving: Vec<ContainerId>,
    /// The layout request each of `resolving` was resolved for.
    resolving_why: Vec<Option<layout::LayoutDep>>,
    /// The layout request being served, which the container it resolves
    /// records.
    layout_request: Option<layout::LayoutDep>,
    /// The default values of the runtime fields of structs, by container,
    /// and the ones to evaluate once no layout is in progress.
    defaults: BTreeMap<ContainerId, layout::Defaults>,
    defaults_queue: Vec<ContainerId>,
    defaults_open: u32,
    /// The containers laid out while one they hold by value was resolving.
    unsettled: Vec<ContainerId>,
    /// Tuple types by their field types and comptime field values.
    tuple_types: BTreeMap<Vec<(TypeId, Option<ComptimeKey>)>, TypeId>,
    anon_struct_types: BTreeMap<AnonStructKey, TypeId>,
    /// The types of each `@Struct`, `@Enum` and `@Union` call, by its place.
    reified_types: BTreeMap<(FileId, u32, u32, reify::ReifiedShape), TypeId>,
    /// The name for the type that the call at a place makes, which is the
    /// next expression evaluated.
    reified_name: Option<(FileId, Span, String)>,
    pub errors_map: BTreeMap<String, u16>,
    pub hir_globals: Vec<HirGlobal>,
    pub hir_extern_fns: Vec<HirExternFn>,
    pub hir_fns: Vec<HirFn>,
    pub hir_tests: Vec<HirTest>,
    pub extern_fn_by_link: BTreeMap<String, ExternFnId>,
    /// Where an external function is declared first.
    extern_fn_decls: BTreeMap<ExternFnId, (FileId, Span)>,
    /// The variables `@extern` names, by name, type, and thread-locality.
    extern_globals: BTreeMap<(String, TypeId, bool), GlobalId>,
    pub const_slice_globals: BTreeMap<(TypeId, ComptimeKey), GlobalId>,
    /// The constant slot of each container-level constant whose address is taken.
    decl_const_slots: BTreeMap<(ContainerId, String), u32>,
    initializing: BTreeMap<(ContainerId, String), InitAddress>,
    pub diagnostics: Vec<ZigError>,
    /// Errors raised, including those a failed analysis unit does not report.
    pub reports: usize,
    /// Outside an analysis unit `None`, else whether it failed: as in Zig, a
    /// unit reports its first error only.
    unit_failed: Option<bool>,
    /// The declarations whose analysis failed.
    failed_decls: Vec<(ContainerId, String)>,
    /// The functions with a parameter type that failed before any argument
    /// could decide it: every instance fails, and only the first reports.
    failed_fns: BTreeSet<FnTemplateKey>,
    /// The declaration's calling convention and incoming stack alignment.
    conventions: BTreeMap<FnTemplateKey, (CallConvKind, Option<u64>)>,
    /// The analysis units begun so far, and the one under way (0 outside any).
    units_begun: u32,
    unit: u32,
    /// The unit each of `diagnostics` and of `compile_logs` was made in.
    diag_units: Vec<u32>,
    log_units: Vec<u32>,
    /// Functions whose type is being resolved, and those of them whose
    /// prototype names the function again.
    pub fn_types_resolving: BTreeSet<FnTemplateKey>,
    pub fn_type_loops: BTreeSet<FnTemplateKey>,
    /// Comptime calls and instantiations in progress, bounded by
    /// [`fit_comptime_depth_to_stack`].
    pub comptime_depth: usize,
    pub eval_steps: usize,
    pub eval_quota: usize,
    /// The comptime calls and instantiations under way, outermost first.
    call_stack: Vec<CallSite>,
    /// The file of the start code, whose call of the root's `main` is no
    /// news to who reads an error.
    start_file: Option<FileId>,
    /// What each `@compileLog` analyzed printed, at its call.
    pub compile_logs: Vec<(FileId, Span, String)>,
    /// The root's panic namespace once looked up.
    panic_ns: Option<Option<ContainerId>>,
    pub panic_handlers: PanicHandlers,
    /// The bundled compiler-rt module once parsed.
    compiler_rt: Option<Result<FileId, String>>,
    /// The functions whose bodies' compiler-rt routines are instantiated.
    rt_scanned: BTreeSet<FnId>,
    /// The compiler-rt routines run-time operands call, by name.
    float_routines: BTreeMap<String, FnId>,
    export_aliases: Vec<crate::zig::hir::HirExportAlias>,
    /// The labeled switches under comptime evaluation, innermost last, with
    /// their operand types: the result type of a `continue` operand.
    comptime_switches: Vec<ComptimeSwitch>,
    /// What `break`s can leave under comptime evaluation, innermost last.
    comptime_exits: Vec<ComptimeExit>,
    /// `std.lang.Type`, once `@typeInfo` has looked it up.
    pub type_info_ty: Option<TypeId>,
    pub next_label_id: u32,
}

#[derive(Debug, Clone)]
pub struct PendingFnBody {
    pub fn_id: FnId,
    pub key: FnTemplateKey,
    pub runtime_params: Vec<(String, TypeId)>,
    pub comptime_bindings: BTreeMap<String, TypedComptime>,
    pub ret_ty: TypeId,
    /// The calls under way when the body was instantiated.
    pub callers: Vec<CallSite>,
}

/// The bound on nested comptime calls where the compile's stack is not known.
pub const MAX_COMPTIME_DEPTH: usize = 1000;

/// The stack one nested comptime call is allowed: four times what a call took
/// on aarch64, 20.8 KB in a release build and 114 KB in a debug one.
const STACK_A_LEVEL: usize = if cfg!(debug_assertions) { 456 } else { 84 } * 1024;

/// The bound in force: [`MAX_COMPTIME_DEPTH`] unless fitted to a stack.
static COMPTIME_DEPTH: core::sync::atomic::AtomicUsize =
    core::sync::atomic::AtomicUsize::new(MAX_COMPTIME_DEPTH);

/// The nested comptime calls a compile thread of `stack` bytes holds.
pub fn comptime_depth_for_stack(stack: usize) -> usize {
    stack / STACK_A_LEVEL
}

/// Bounds nested comptime calls to what a compile thread of `stack` bytes
/// holds.
pub fn fit_comptime_depth_to_stack(stack: usize) {
    let levels = comptime_depth_for_stack(stack);
    COMPTIME_DEPTH.store(levels, core::sync::atomic::Ordering::Relaxed);
}

/// The comptime steps an analysis unit may take before
/// `@setEvalBranchQuota` raises the bound.
const DEFAULT_EVAL_QUOTA: usize = 500_000;

/// The most callers an error lists before summarizing the rest.
const MAX_CALL_NOTES: usize = 6;

/// The note on an error union that is ignored or discarded.
const TRY_NOTE: &str = "consider using 'try', 'catch', or 'if'";

pub fn analyze(files: Vec<SourceFile>, config: SemaConfig) -> Result<HirProgram, Vec<ZigError>> {
    let target = config.target;
    let mut sema = Sema {
        files,
        config,
        types: TypeTable::new(target),
        containers: Vec::new(),
        file_containers: BTreeMap::new(),
        container_memo: BTreeMap::new(),
        fn_memo: BTreeMap::new(),
        fn_origins: BTreeMap::new(),
        call_nodes: BTreeMap::new(),
        builtin_calls: BTreeMap::new(),
        comptime_fn_memo: BTreeMap::new(),
        fn_pending_bodies: Vec::new(),
        body_queue_index: BTreeMap::new(),
        bodies_done: BTreeSet::new(),
        inferred_sets: BTreeMap::new(),
        inferred_by_key: BTreeMap::new(),
        open_inferred: None,
        heap: ComptimeHeap::default(),
        comptime_defaults: Vec::new(),
        resolving: Vec::new(),
        resolving_why: Vec::new(),
        layout_request: None,
        defaults: BTreeMap::new(),
        defaults_queue: Vec::new(),
        defaults_open: 0,
        unsettled: Vec::new(),
        tuple_types: BTreeMap::new(),
        anon_struct_types: BTreeMap::new(),
        reified_types: BTreeMap::new(),
        reified_name: None,
        errors_map: BTreeMap::new(),
        hir_globals: Vec::new(),
        hir_extern_fns: Vec::new(),
        hir_fns: Vec::new(),
        hir_tests: Vec::new(),
        extern_fn_by_link: BTreeMap::new(),
        extern_fn_decls: BTreeMap::new(),
        extern_globals: BTreeMap::new(),
        const_slice_globals: BTreeMap::new(),
        decl_const_slots: BTreeMap::new(),
        initializing: BTreeMap::new(),
        diagnostics: Vec::new(),
        reports: 0,
        unit_failed: None,
        failed_decls: Vec::new(),
        failed_fns: BTreeSet::new(),
        conventions: BTreeMap::new(),
        units_begun: 0,
        unit: 0,
        diag_units: Vec::new(),
        log_units: Vec::new(),
        fn_types_resolving: BTreeSet::new(),
        fn_type_loops: BTreeSet::new(),
        comptime_depth: 0,
        eval_steps: 0,
        eval_quota: DEFAULT_EVAL_QUOTA,
        call_stack: Vec::new(),
        start_file: None,
        compile_logs: Vec::new(),
        panic_ns: None,
        panic_handlers: PanicHandlers::default(),
        compiler_rt: None,
        rt_scanned: BTreeSet::new(),
        float_routines: BTreeMap::new(),
        export_aliases: Vec::new(),
        comptime_switches: Vec::new(),
        comptime_exits: Vec::new(),
        type_info_ty: None,
        next_label_id: 1,
    };

    let root_file = sema
        .config
        .named_modules
        .get("root")
        .copied()
        .unwrap_or(FileId(0));
    let root_cid = sema.ensure_file_container(root_file);

    let mut entry_fn = None;
    if !sema.config.test_mode || sema.config.main_module.is_some() {
        entry_fn = sema.entry_function(root_cid);
    }

    if matches!(
        sema.config.build_mode,
        BuildMode::Debug | BuildMode::ReleaseSafe
    ) {
        sema.panic_namespace();
    }

    // Scan each namespace once it exists, as Zig does: its comptime blocks
    // run, its exported declarations are analyzed, and in test mode the tests
    // of the main module's namespaces join the suite. Scanning and function
    // bodies create more namespaces.
    let main_root = sema.config.main_module.unwrap_or(root_file);
    sema.ensure_file_container(main_root);
    // `std` is analyzed whether or not the program refers to it, so the
    // comptime logic of `std.start` decides the entry point.
    if let Some(&std_root) = sema.config.named_modules.get("std") {
        sema.ensure_file_container(std_root);
    }
    let main_files = sema.main_module_files(main_root);
    let mut scanned = 0usize;
    let mut cursor = 0usize;
    loop {
        if scanned < sema.containers.len() {
            let cid = ContainerId(scanned as u32);
            scanned += 1;
            sema.run_container_comptime_blocks(cid);
            sema.analyze_container_exports(cid);
            if sema.config.test_mode && main_files.contains(&sema.containers[cid.0 as usize].file) {
                sema.analyze_container_tests(cid);
            }
        } else if cursor < sema.fn_pending_bodies.len() {
            let pending = sema.fn_pending_bodies[cursor].clone();
            cursor += 1;
            if sema.bodies_done.insert(pending.fn_id) {
                sema.analyze_fn_body(pending);
            }
        } else if !sema.use_float_routines() {
            break;
        }
    }

    sema.fill_test_functions();
    sema.select_weak_exports();

    // Zig fails a build that analyzed a `@compileLog`, at the first one,
    // with what each printed.
    if let Some(&(file, span, _)) = sema.compile_logs.first() {
        let out: Vec<String> = (sema.compile_logs.iter())
            .map(|(_, _, l)| l.clone())
            .collect();
        let msg = format!(
            "found compile log statement\n\nCompile Log Output:\n{}",
            out.join("\n")
        );
        sema.diagnostics.truncate(sema.diagnostic_limit() - 1);
        sema.err(file, span, msg);
    }
    if !sema.diagnostics.is_empty() {
        return Err(sema.diagnostics);
    }

    let debug_sources = sema
        .files
        .iter()
        .map(|f| (f.path.clone(), f.line_map.clone()))
        .collect();

    let errors = sema.types.error_names.clone();
    Ok(HirProgram {
        types: sema.types,
        errors,
        globals: sema.hir_globals,
        extern_fns: sema.hir_extern_fns,
        fns: sema.hir_fns,
        entry_fn,
        tests: sema.hir_tests,
        debug_sources,
        runtime_safety: matches!(
            sema.config.build_mode,
            BuildMode::Debug | BuildMode::ReleaseSafe
        ),
        panic_handlers: sema.panic_handlers,
        float_routines: sema.float_routines,
        export_aliases: sema.export_aliases,
    })
}

/// Drops the entries of `items` from `from` on, and their `tags`, except those
/// whose tag `keep` accepts.
fn retain_tail<T>(
    items: &mut Vec<T>,
    tags: &mut Vec<u32>,
    from: usize,
    keep: impl Fn(&u32) -> bool,
) {
    let mut i = from;
    while i < items.len() {
        if keep(&tags[i]) {
            i += 1;
        } else {
            items.remove(i);
            tags.remove(i);
        }
    }
}

/// The reports made so far, which a speculative analysis that fails takes
/// back, except those of the units it began: their results are kept.
#[derive(Debug, Clone, Copy)]
pub struct Checkpoint {
    diags: usize,
    logs: usize,
    reports: usize,
    unit_failed: Option<bool>,
    units_begun: u32,
}

/// The comptime parameter values, the run-time parameters and the memo key
/// of a function instance.
pub(crate) type InstanceParams = (
    BTreeMap<String, TypedComptime>,
    Vec<(String, TypeId)>,
    FnMemoKey,
);

impl Sema {
    /// The function that the program begins with, if its root file has a
    /// `main`: `std.start.entry` of the bundled library, which calls that one
    /// with what it asks for and reports its error. A C function is called as
    /// it is, and so is one without a library, or with Zig's own `std`, whose
    /// `std.start` exports its function itself.
    fn entry_function(&mut self, root: ContainerId) -> Option<FnId> {
        if let Some(&(decl, false)) = self.containers[root.0 as usize].decls_by_name.get("main") {
            // A module without a system needs no entry point.
            let is_needed = self.config.output_mode == OutputMode::Exe
                && !matches!(self.config.target, Target::Wasm32 | Target::Wasm64);
            if is_needed {
                let file = self.containers[root.0 as usize].file;
                let at = self.files[file.0 as usize].ast.decl(decl).from_keyword();
                self.err(file, at, "'main' is not marked 'pub'");
            }
            return None;
        }
        let binding = self.resolve_container_decl(root, "main")?;
        let Some(key) = binding.fn_template(&self.types).cloned() else {
            if self.config.output_mode == OutputMode::Exe {
                let file = self.containers[root.0 as usize].file;
                self.err(file, Span::DUMMY, "`main` must be a function");
            }
            return None;
        };
        let is_c = self.declared_callconv(&key)?.0 == CallConvKind::C;
        let start = self.start_function().filter(|_| !is_c);
        let site = CallSite::root(key.file, Span::DUMMY);
        let Some(start) = start else {
            let decl = self.files[key.file.0 as usize].ast.decl(key.decl);
            if let DeclKind::Fn(f) = &decl.kind
                && !f.proto.params.is_empty()
                && !is_c
                && !self.config.upstream_std
            {
                let span = decl.span;
                self.err(key.file, span, "only `std` can pass an argument to `main`");
                return None;
            }
            return self.instantiate_fn(&key, &[], site);
        };
        self.start_file = Some(start.file);
        let entry = self.instantiate_fn(&start, &[], site)?;
        self.hir_fns[entry.0 as usize].link_name = String::from(ENTRY_NAME);
        Some(entry)
    }

    /// `std.start.entry`, when `std` is the bundled one.
    fn start_function(&mut self) -> Option<FnTemplateKey> {
        let std = (self.config.named_modules.get("std").copied())
            .filter(|_| !self.config.upstream_std)?;
        let mut namespace = self.ensure_file_container(std);
        if !self.container_has_decl(namespace, "start") {
            return None;
        }
        let start = self.resolve_container_decl(namespace, "start")?;
        namespace = self.binding_container(&start)?;
        let entry = self.resolve_container_decl(namespace, "entry")?;
        entry.fn_template(&self.types).cloned()
    }

    /// The safety tag of `u` (see [`UnionInfo::safety_tag`]): an enum of
    /// its fields for a bare union in the safe build modes, as Zig gives a
    /// union whose `runtime_tag` is `.safety`.
    pub fn safety_tag(&mut self, u: &UnionInfo) -> Option<TypeId> {
        let safe = matches!(
            self.config.build_mode,
            BuildMode::Debug | BuildMode::ReleaseSafe
        );
        if !safe || u.tag_ty.is_some() || u.layout != ContainerLayout::Auto {
            return None;
        }
        let fields: Vec<EnumFieldInfo> = (u.fields.iter())
            .map(|f| EnumFieldInfo::new(f.name.clone(), f.tag().clone()))
            .collect();
        let backing_ty = self.types.enum_backing_for_count(fields.len());
        Some(self.types.alloc_enum(EnumInfo {
            name: format!("{}.Tag", u.name),
            backing_ty,
            tag_explicit: false,
            fields,
            non_exhaustive: false,
            container_id: None,
        }))
    }

    pub fn checkpoint(&self) -> Checkpoint {
        Checkpoint {
            diags: self.diagnostics.len(),
            logs: self.compile_logs.len(),
            reports: self.reports,
            unit_failed: self.unit_failed,
            units_begun: self.units_begun,
        }
    }

    /// A checkpoint that also begins a speculative evaluation of comptime
    /// state, ended by [`Self::end_speculation`].
    pub fn begin_speculation(&mut self) -> Checkpoint {
        self.heap.begin_speculation();
        self.checkpoint()
    }

    /// Ends the speculation begun at `cp`: kept, or rolled back with the
    /// writes it made to comptime variables.
    pub fn end_speculation(&mut self, cp: Checkpoint, keep: bool) {
        self.heap.end_speculation(keep);
        if !keep {
            self.rollback(cp);
        }
    }

    /// Whether an error was reported after `cp`.
    pub fn reported_since(&self, cp: Checkpoint) -> bool {
        self.reports > cp.reports
    }

    pub fn rollback(&mut self, cp: Checkpoint) {
        let begun_since = |u: &u32| *u > cp.units_begun;
        retain_tail(
            &mut self.diagnostics,
            &mut self.diag_units,
            cp.diags,
            begun_since,
        );
        retain_tail(
            &mut self.compile_logs,
            &mut self.log_units,
            cp.logs,
            begun_since,
        );
        (self.reports, self.unit_failed) = (cp.reports, cp.unit_failed);
    }

    pub fn push_compile_log(&mut self, file: FileId, span: Span, text: String) {
        self.compile_logs.push((file, span, text));
        self.log_units.push(self.unit);
    }

    /// Fails the current analysis unit with no report, for its use of a
    /// declaration whose analysis failed, as Zig's transitive failure does.
    fn fail_transitively(&mut self) {
        self.reports += 1;
        if let Some(f) = &mut self.unit_failed {
            *f = true;
        }
    }

    /// The tuple of runtime fields of the types `tys`.
    pub fn tuple_of(&mut self, tys: &[TypeId]) -> TypeId {
        let field = |(i, &ty): (usize, &TypeId)| StructFieldInfo {
            name: format!("{i}"),
            ty,
            is_comptime: false,
            offset: 0,
            bit_offset: 0,
            bit_width: 0,
            align: 0,
            default_expr: None,
            comptime_val_idx: None,
        };
        let fields = tys.iter().enumerate().map(field).collect();
        self.intern_tuple(fields)
    }

    /// The tuple type with `fields`: equal to every tuple with the same field
    /// types and comptime field values, as Zig's InternPool keys tuple types.
    pub fn intern_tuple(&mut self, fields: Vec<StructFieldInfo>) -> TypeId {
        self.intern_tuple_laid_out(fields, true)
    }

    /// The tuple type `@Tuple` creates, laid out where its layout is needed.
    pub fn intern_reified_tuple(&mut self, fields: Vec<StructFieldInfo>) -> TypeId {
        self.intern_tuple_laid_out(fields, false)
    }

    fn intern_tuple_laid_out(&mut self, fields: Vec<StructFieldInfo>, lay_out: bool) -> TypeId {
        let key: Vec<_> = (fields.iter())
            .map(|f| (f.ty, self.comptime_field_key(f)))
            .collect();
        if let Some(&ty) = self.tuple_types.get(&key) {
            if lay_out {
                self.ensure_fields(ty);
            }
            return ty;
        }
        let names: Vec<String> = (fields.iter())
            .map(|f| match f.is_comptime {
                true => format!("comptime {}", self.types.type_name(f.ty)),
                false => self.types.type_name(f.ty),
            })
            .collect();
        let mut sinfo = StructInfo {
            name: match names.is_empty() {
                true => String::from("@TypeOf(.{})"),
                false => format!("struct {{ {} }}", names.join(", ")),
            },
            layout: ContainerLayout::Auto,
            backing_ty: None,
            is_tuple: true,
            fields,
            size: 0,
            align: 1,
            container_id: None,
        };
        if lay_out {
            self.lay_out_struct(&mut sinfo);
        }
        let ty = self.types.alloc_struct(sinfo);
        self.types.set_unresolved(ty, !lay_out);
        self.tuple_types.insert(key, ty);
        ty
    }

    /// The key of the value that `f` has in every value of its type.
    fn comptime_field_key(&mut self, f: &StructFieldInfo) -> Option<ComptimeKey> {
        let i = f.comptime_val_idx.filter(|_| f.is_comptime)?;
        let v = self.comptime_defaults[i].clone();
        Some(self.value_key(v.ty, &v.val))
    }

    /// The type of the untyped struct literal at `span` of `file`, with
    /// `fields`: the same for each evaluation of the literal that gives the
    /// fields the same types and comptime values, as Zig keys the type by
    /// the literal and those.
    pub(crate) fn intern_anon_struct(
        &mut self,
        site: EvalSite,
        fields: Vec<StructFieldInfo>,
    ) -> TypeId {
        let EvalSite { file, cid, span } = site;
        let shape = (fields.iter())
            .map(|f| (f.name.clone(), f.ty, self.comptime_field_key(f)))
            .collect();
        let key = (file.0, span.start, span.end, shape);
        if let Some(&ty) = self.anon_struct_types.get(&key) {
            return ty;
        }
        let name = format!(
            "{}__struct_{}",
            self.scope_name(file, cid, span, true),
            self.types.len()
        );
        let mut sinfo = StructInfo {
            name,
            layout: ContainerLayout::Auto,
            backing_ty: None,
            is_tuple: false,
            fields,
            size: 0,
            align: 1,
            container_id: None,
        };
        self.lay_out_struct(&mut sinfo);
        let ty = self.types.alloc_struct(sinfo);
        self.anon_struct_types.insert(key, ty);
        ty
    }

    /// The name of the tag an enum value or an enum literal names.
    pub(crate) fn enum_tag_name(&self, v: &TypedComptime) -> Option<String> {
        match (self.types.get(v.ty), &v.val) {
            (_, ComptimeVal::EnumLiteral(s)) => Some(s.clone()),
            (TypeKind::Enum(e), val) => e.field_with(&self.types, val).map(|f| f.name.clone()),
            _ => None,
        }
    }

    /// Token to point at when an operand fails a semantic check. The full
    /// expression range is still used for source containment and traversal.
    fn expr_span(&self, file: FileId, expr: ExprId) -> Span {
        self.files[file.0 as usize].ast.expr(expr).diagnostic_span()
    }

    // Each independent test can fail. Keep its diagnostic even when an
    // earlier file has already exhausted a single program's allowance.
    fn diagnostic_limit(&self) -> usize {
        if self.config.test_mode {
            usize::MAX
        } else {
            32
        }
    }

    pub fn err(&mut self, file: FileId, span: Span, msg: impl Into<String>) {
        self.err_under(file, span, msg, 0);
    }

    /// Reports a `@compileError`. What one of the bundled library says is
    /// about the program's call into it, so the error is there.
    pub(crate) fn err_to_caller(&mut self, file: FileId, span: Span, msg: impl Into<String>) {
        let is_std = |f: FileId| stdlib::is_bundled_std(&self.files[f.0 as usize].path);
        let caller = is_std(file)
            .then(|| {
                self.calls_under_way()
                    .enumerate()
                    .find(|(_, s)| !is_std(s.file))
            })
            .flatten();
        match caller {
            Some((inner, site)) => self.err_under(site.file, site.span, msg, inner + 1),
            None => self.err(file, span, msg),
        }
    }

    /// The calls in the program that led to the code under analysis, the last
    /// one first.
    fn calls_under_way(&self) -> impl Iterator<Item = CallSite> {
        let is_call = |s: &&CallSite| s.is_call && Some(s.file) != self.start_file;
        self.call_stack.iter().rev().filter(is_call).copied()
    }

    /// Reports an error with the calls that led to it, without the last
    /// `skipped` ones.
    fn err_under(&mut self, file: FileId, span: Span, msg: impl Into<String>, skipped: usize) {
        self.reports += 1;
        match self.unit_failed {
            Some(true) => return,
            Some(false) => self.unit_failed = Some(true),
            None => {}
        }
        if self.diagnostics.len() < self.diagnostic_limit() {
            let mut e = ZigError::new(Phase::Sema, span, msg);
            if let Some(f) = self.files.get(file.0 as usize) {
                e = e.with_file(f.path.clone());
            }
            let path = |s: &Self, f: FileId| s.files.get(f.0 as usize).map(|f| f.path.clone());
            let calls: Vec<CallSite> = self.calls_under_way().skip(skipped).collect();
            for site in calls.iter().take(MAX_CALL_NOTES) {
                e.notes.push(ZigNote {
                    span: site.span,
                    file: path(self, site.file),
                    message: String::from(match site.inline {
                        true => "called inline here",
                        false => "called from here",
                    }),
                });
            }
            if calls.len() > MAX_CALL_NOTES {
                let more = calls.len() - MAX_CALL_NOTES;
                let outer = calls[MAX_CALL_NOTES];
                e.notes.push(ZigNote {
                    span: outer.span,
                    file: path(self, outer.file),
                    message: format!("{more} more calls lead here, the next from here"),
                });
            }
            self.diagnostics.push(e);
            self.diag_units.push(self.unit);
        }
    }

    /// Reports `e`, an error of `file` found by AstGen, which no rollback
    /// takes back as the file is analyzed once.
    fn err_astgen(&mut self, file: FileId, e: ZigError) {
        self.reports += 1;
        if self.diagnostics.len() < self.diagnostic_limit() {
            let path = self.files[file.0 as usize].path.clone();
            let mut e = e.with_file(path.clone());
            for n in &mut e.notes {
                n.file.get_or_insert_with(|| path.clone());
            }
            self.diagnostics.push(e);
            self.diag_units.push(u32::MAX);
        }
    }

    /// Reports `msg` with `notes`, each a span in `file` and its message.
    /// Reports the fields an initializer of a struct leaves out with no
    /// default value, by index and name, as Zig's `finishStructInit`: the
    /// first one, the others in notes.
    pub fn report_missing_fields(
        &mut self,
        file: FileId,
        span: Span,
        is_tuple: bool,
        missing: &[(usize, String)],
    ) {
        let msg = |(i, name): &(usize, String)| match is_tuple {
            true => format!("missing tuple field with index {i}"),
            false => format!("missing struct field: {name}"),
        };
        let Some((first, rest)) = missing.split_first() else {
            return;
        };
        let notes = rest.iter().map(|m| (span, msg(m))).collect();
        self.err_with_notes(file, span, &msg(first), notes);
    }

    /// Reports a container-level declaration's initializer that holds a
    /// run-time value: Zig resolves every one in a comptime block.
    fn init_holds_runtime(&mut self, file: FileId, at: Span, cv: Option<&TypedComptime>) -> bool {
        if !cv.is_some_and(|c| c.val.holds_runtime()) {
            return false;
        }
        let note = "initializer of container-level variable must be comptime-known";
        let msg = "unable to resolve comptime value";
        self.err_with_notes(file, at, msg, vec![(at, note.into())]);
        true
    }

    pub fn err_with_notes(
        &mut self,
        file: FileId,
        span: Span,
        msg: &str,
        notes: Vec<(Span, String)>,
    ) {
        let n = self.diagnostics.len();
        self.err(file, span, msg);
        let path = self.files.get(file.0 as usize).map(|f| f.path.clone());
        if let Some(e) = self.diagnostics.get_mut(n) {
            for (i, (span, message)) in notes.into_iter().enumerate() {
                let file = path.clone();
                e.notes.insert(
                    i,
                    ZigNote {
                        span,
                        file,
                        message,
                    },
                );
            }
        }
    }

    /// [`Self::err`] with a note at `note` in `note_file`.
    pub fn err_with_note_in(
        &mut self,
        file: FileId,
        span: Span,
        msg: &str,
        note_file: FileId,
        note: (Span, &str),
    ) {
        let note = (note_file, note.0, String::from(note.1));
        self.err_with_notes_in(file, span, msg, vec![note]);
    }

    /// [`Self::err`] with `notes`, each in its own file.
    pub fn err_with_notes_in(
        &mut self,
        file: FileId,
        span: Span,
        msg: &str,
        notes: Vec<(FileId, Span, String)>,
    ) {
        let n = self.diagnostics.len();
        self.err(file, span, msg);
        let paths: Vec<_> = (notes.iter())
            .map(|(f, ..)| self.files.get(f.0 as usize).map(|f| f.path.clone()))
            .collect();
        if let Some(e) = self.diagnostics.get_mut(n) {
            for (i, ((_, span, message), file)) in notes.into_iter().zip(paths).enumerate() {
                e.notes.insert(
                    i,
                    ZigNote {
                        span,
                        file,
                        message,
                    },
                );
            }
        }
    }

    /// Zig's `ensure_result_used`: the value of a statement, of a loop
    /// body or continue expression, and of a `defer` body is `void` or
    /// `noreturn`. Returns whether it is.
    pub(crate) fn ensure_result_used(&mut self, file: FileId, span: Span, ty: TypeId) -> bool {
        let tn = self.types.type_name(ty);
        match self.types.get(ty) {
            TypeKind::Void | TypeKind::NoReturn => return true,
            TypeKind::ErrorSet(_) | TypeKind::AnyError => {
                self.err(file, span, format!("error set of type `{tn}` is ignored"))
            }
            TypeKind::ErrorUnion { .. } => {
                let msg = format!("error union of type `{tn}` is ignored");
                self.err_with_notes(file, span, &msg, vec![(span, String::from(TRY_NOTE))]);
            }
            _ => {
                let msg = format!("value of type `{tn}` ignored");
                let notes = [
                    "all non-void values must be used",
                    "to discard the value, assign it to '_'",
                ];
                self.err_with_notes(
                    file,
                    span,
                    &msg,
                    notes.map(|n| (span, String::from(n))).to_vec(),
                );
            }
        }
        false
    }

    /// Zig's `ensure_result_non_error`: a value assigned to `_` is not an
    /// error set or error union. Returns whether it is not.
    pub(crate) fn ensure_result_non_error(&mut self, file: FileId, span: Span, ty: TypeId) -> bool {
        match self.types.get(ty) {
            TypeKind::ErrorSet(_) | TypeKind::AnyError => {
                self.err(file, span, "error set is discarded")
            }
            TypeKind::ErrorUnion { .. } => {
                let note = vec![(span, String::from(TRY_NOTE))];
                self.err_with_notes(file, span, "error union is discarded", note);
            }
            _ => return true,
        }
        false
    }

    /// Reports `msg` with notes at the declaration of a container type, or
    /// of its named field; an empty name puts the note at `span`.
    pub fn err_with_decl_notes<'a>(
        &mut self,
        file: FileId,
        span: Span,
        msg: &str,
        notes: impl IntoIterator<Item = (TypeId, Option<&'a str>, String)>,
    ) {
        let notes = (notes.into_iter())
            .filter_map(|(ty, field, text)| {
                if field == Some("") {
                    return Some((file, span, text));
                }
                let c = &self.containers[self.types.container_id_of(ty)?.0 as usize];
                let at = match field {
                    None => c.span,
                    Some(name) => c.members.iter().find_map(|m| match m {
                        ContainerMember::Field(f) if f.name.as_deref() == Some(name) => {
                            Some(f.span)
                        }
                        _ => None,
                    })?,
                };
                Some((c.file, at, text))
            })
            .collect();
        self.err_with_notes_in(file, span, msg, notes);
    }

    /// Reports `msg` for a comptime evaluation that failed with no
    /// diagnostic of its own, with a note at the expression it stopped at.
    fn err_comptime_failed(&mut self, file: FileId, span: Span, msg: &str, stop: eval::EvalStop) {
        let n = self.diagnostics.len();
        self.err(file, span, msg);
        let (Some((sf, ss)), Some(e)) = (stop, self.diagnostics.get_mut(n)) else {
            return;
        };
        if (sf, ss) != (file, span) {
            let path = self.files.get(sf.0 as usize).map(|f| f.path.clone());
            e.notes.insert(
                0,
                ZigNote {
                    span: ss,
                    file: path,
                    message: String::from("evaluation stopped here"),
                },
            );
        }
    }

    /// Reports a `@bitCast` of the operand at `at` from `src` to `dst` that
    /// Zig's `zirBitcast` refuses: to or from a pointer or an optional, or
    /// an array of them, and one that changes the bit size.
    pub fn check_bitcast(&mut self, file: FileId, span: Span, at: Span, src: TypeId, dst: TypeId) {
        if self.bitcast_ptr_err(file, span, dst, src, "to")
            || self.bitcast_ptr_err(file, at, src, dst, "from")
        {
            return;
        }
        let comptime_num = matches!(
            self.types.get(src),
            TypeKind::ComptimeInt | TypeKind::ComptimeFloat
        );
        if src == dst || comptime_num {
            return;
        }
        let (s, d) = (self.bit_size_of(src), self.bit_size_of(dst));
        if s != d {
            let (sn, dn) = (self.types.type_name(src), self.types.type_name(dst));
            let msg = format!(
                "@bitCast size mismatch: destination type `{dn}` has {d} bits but source type `{sn}` has {s} bits"
            );
            self.err(file, span, msg);
        }
    }

    /// Reports `ty`, the type a `@bitCast` casts `dir` ("to" or "from"),
    /// when it or its vector's elements are a pointer or an optional, or an
    /// array's are, with the builtin for a cast between a pointer and
    /// `other`. Whether it reported.
    fn bitcast_ptr_err(
        &mut self,
        file: FileId,
        span: Span,
        ty: TypeId,
        other: TypeId,
        dir: &str,
    ) -> bool {
        let ptr_like =
            |s: &Self, t| matches!(s.types.get(t), TypeKind::Pointer(_) | TypeKind::Optional(_));
        let scalar = match self.types.get(ty) {
            TypeKind::Vector(v) => v.child,
            _ => ty,
        };
        let mut base = ty;
        while let TypeKind::Array(a) = self.types.get(base) {
            base = a.child;
        }
        if !ptr_like(self, scalar) && !ptr_like(self, base) {
            return false;
        }
        let msg = format!("cannot @bitCast {dir} `{}`", self.types.type_name(ty));
        let builtin = match (self.types.get(other), dir) {
            (TypeKind::Int { .. } | TypeKind::ComptimeInt, "to") => "@ptrFromInt",
            (TypeKind::Int { .. } | TypeKind::ComptimeInt, _) => "@intFromPtr",
            (TypeKind::Pointer(_), _) => "@ptrCast",
            _ => "",
        };
        let notes = match ptr_like(self, scalar) && !builtin.is_empty() {
            true => {
                let toward = if dir == "to" { "from" } else { "to" };
                let other = self.types.type_name(other);
                alloc::vec![(span, format!("use {builtin} to cast {toward} `{other}`"))]
            }
            false => Vec::new(),
        };
        self.err_with_notes(file, span, &msg, notes);
        true
    }

    pub fn fresh_label(&mut self) -> u32 {
        let id = self.next_label_id;
        self.next_label_id += 1;
        id
    }

    pub fn intern_error(&mut self, name: &str) -> u16 {
        if let Some(&code) = self.errors_map.get(name) {
            return code;
        }
        let code = (self.types.error_names.len() + 1) as u16;
        self.types.error_names.push(String::from(name));
        self.errors_map.insert(String::from(name), code);
        code
    }

    pub fn ensure_file_container(&mut self, file: FileId) -> ContainerId {
        if let Some(&cid) = self.file_containers.get(&file) {
            return cid;
        }
        let cid = ContainerId(self.containers.len() as u32);
        let name = self.file_namespace_name(file);
        let members = self.files[file.0 as usize].ast.root_members.clone();
        let ty = self.types.alloc_struct(StructInfo {
            name,
            layout: ContainerLayout::Auto,
            backing_ty: None,
            is_tuple: false,
            fields: Vec::new(),
            size: 0,
            align: 1,
            container_id: Some(cid),
        });
        let decls_by_name = collect_decl_map(&self.files[file.0 as usize].ast, &members);
        for e in self.files[file.0 as usize].ast.astgen_errors.clone() {
            self.err_astgen(file, e);
        }
        self.types.set_unresolved(ty, true);
        self.containers.push(ContainerData {
            id: cid,
            file,
            span: Span::default(),
            ty,
            parent: None,
            captured: BTreeMap::new(),
            members,
            decls_by_name,
            resolved: BTreeMap::new(),
            resolving: BTreeSet::new(),
            comptime_blocks_run: false,
            fields_resolved: false,
            fields_failed: false,
            backing_expr: None,
        });
        self.file_containers.insert(file, cid);
        cid
    }

    /// Resolves the layout of `ty` and of the containers it holds in place:
    /// Zig's `ensureLayoutResolved`.
    pub fn ensure_type_laid_out(&mut self, ty: TypeId) {
        match self.types.get(ty).clone() {
            TypeKind::Struct(_) | TypeKind::Union(_) | TypeKind::Enum(_) => self.ensure_fields(ty),
            TypeKind::Array(a) => self.ensure_type_laid_out(a.child),
            TypeKind::Vector(v) => self.ensure_type_laid_out(v.child),
            TypeKind::Optional(c) => self.ensure_type_laid_out(c),
            TypeKind::ErrorUnion { payload, .. } => self.ensure_type_laid_out(payload),
            _ => {}
        }
    }

    /// The size of `ty` in bytes, its layout resolved first, as Zig's
    /// `abiSize` follows `ensureLayoutResolved`. Analysis sizes a type
    /// through this and its siblings; the type table's queries assert.
    pub fn size_of(&mut self, ty: TypeId) -> u64 {
        self.ensure_type_laid_out(ty);
        self.types.size_of(ty)
    }

    /// The alignment of `ty`, its layout resolved first.
    pub fn align_of(&mut self, ty: TypeId) -> u64 {
        self.ensure_type_laid_out(ty);
        self.types.align_of(ty)
    }

    /// The size of `ty` in bits, its layout resolved first.
    pub fn bit_size_of(&mut self, ty: TypeId) -> u64 {
        self.ensure_type_laid_out(ty);
        self.types.bit_size_of(ty)
    }

    /// The fields of a tuple literal `.{ a, b }`.
    pub fn tuple_literal_elems(&self, file: FileId, tuple: ExprId) -> Option<Vec<ExprId>> {
        let ExprKind::Init { ty: None, fields } = &self.files[file.0 as usize].ast.expr(tuple).kind
        else {
            return None;
        };
        (fields.iter())
            .map(|f| match f {
                InitField::Positional(e) => Some(*e),
                InitField::Named { .. } => None,
            })
            .collect()
    }

    /// The modifier a `@call` operand `cv` names; `None` after an error.
    pub(crate) fn call_modifier(
        &mut self,
        file: FileId,
        span: Span,
        cv: &TypedComptime,
    ) -> Option<CallModifier> {
        use CallModifier::*;
        let tags = [
            ("auto", Auto),
            ("never_tail", NeverTail),
            ("never_inline", NeverInline),
            ("no_suspend", NoSuspend),
            ("always_tail", AlwaysTail),
            ("always_inline", AlwaysInline),
            ("compile_time", CompileTime),
        ];
        self.option_tag(file, span, cv, ("CallModifier", &tags))
    }

    pub(crate) fn call_form(&self, file: FileId, call: ExprId) -> CallForm {
        let form = self.builtin_calls.get(&(file, call));
        form.copied().unwrap_or(CallForm::Plain)
    }

    /// The call `@call(modifier, callee, tuple)` stands for: `callee` applied
    /// to a tuple literal's fields, or to the `len` fields of `tuple` or, with
    /// `bound`, of the tuple named `CALL_ARGS`. Under `.compile_time` the call
    /// is `comptime`. The runtime checker applies `.always_tail` to the
    /// resolved call, when the function's signature is known.
    /// `at` is the offset of the `@call` token, the call's debug position.
    pub(crate) fn call_builtin_node(
        &mut self,
        file: FileId,
        (args, at): ([ExprId; 3], u32),
        len: usize,
        bound: bool,
        modifier: CallModifier,
    ) -> ExprId {
        let [modifier_expr, callee, tuple] = args;
        let key = (file, modifier_expr, len, bound, modifier);
        if let Some(&node) = self.call_nodes.get(&key) {
            return node;
        }
        let literal = self.tuple_literal_elems(file, tuple);
        let ast = &mut self.files[file.0 as usize].ast;
        let span = ast.expr(modifier_expr).span;
        let mut alloc = |kind| ast.alloc_expr(Expr { kind, span });
        let elems = literal.unwrap_or_else(|| {
            let base = if bound {
                alloc(ExprKind::Ident(String::from(CALL_ARGS)))
            } else {
                tuple
            };
            (0..len)
                .map(|i| {
                    let index = alloc(ExprKind::IntLit(i as u128));
                    alloc(ExprKind::Index { base, index })
                })
                .collect()
        });
        let call = alloc(ExprKind::Call {
            callee,
            args: elems,
            lparen: at,
        });
        let node = if modifier == CallModifier::CompileTime {
            alloc(ExprKind::Comptime(call))
        } else {
            call
        };
        let inline = match modifier {
            CallModifier::AlwaysInline => Some(true),
            CallModifier::NeverInline => Some(false),
            _ => None,
        };
        self.builtin_calls
            .insert((file, call), CallForm::Builtin { inline });
        self.call_nodes.insert(key, node);
        node
    }

    /// Reports the coercion of a `src` value to `dst` that Zig rejects.
    pub fn err_coercion(&mut self, file: FileId, span: Span, src: TypeId, dst: TypeId) {
        // The implicit address of a function is the pointer being coerced.
        let src = if matches!(self.types.get(src), TypeKind::Fn(_))
            && matches!(self.types.get(dst), TypeKind::Pointer(_))
        {
            self.types.intern_one_ptr(src, true)
        } else {
            src
        };
        let (d, s) = (self.types.type_name(dst), self.types.type_name(src));
        let msg = format!("expected type `{d}`, found `{s}`");
        let note = |ty| {
            let kind = match self.types.get(ty) {
                TypeKind::Struct(_) => "struct",
                TypeKind::Enum(_) => "enum",
                TypeKind::Union(_) => "union",
                TypeKind::Opaque { .. } => "opaque",
                _ => return None,
            };
            Some((ty, None, format!("{kind} declared here")))
        };
        // Zig points at the value's declaration before the expected type's.
        let notes = [note(src), note(dst)].into_iter().flatten();
        self.err_with_decl_notes(file, span, &msg, notes);
    }

    pub fn is_non_slice_ptr(&self, t: TypeId) -> bool {
        matches!(self.types.get(t), TypeKind::Pointer(p) if p.size != PtrSize::Slice)
    }

    /// The element size `lhs - rhs` of two pointers counts in: that of the
    /// child, or of the array a single pointer points to; `None` once an
    /// error is reported, as Zig's `analyzeArithmetic` rejects the operands.
    pub fn ptr_diff_elem_size(
        &mut self,
        file: FileId,
        span: Span,
        lhs: TypeId,
        rhs: TypeId,
    ) -> Option<u64> {
        let elem = |s: &Self, t: TypeId| match s.types.get(t) {
            TypeKind::Pointer(p) => match s.types.get(p.child) {
                TypeKind::Array(a) if p.size == PtrSize::One => a.child,
                _ => p.child,
            },
            _ => t,
        };
        let (le, re) = (elem(self, lhs), elem(self, rhs));
        if le != re {
            let (l, r) = (self.types.type_name(lhs), self.types.type_name(rhs));
            self.err(
                file,
                span,
                format!("incompatible pointer arithmetic operands `{l}` and `{r}`"),
            );
            return None;
        }
        let size = self.size_of(le);
        if size == 0 {
            let name = self.types.type_name(le);
            let msg =
                format!("pointer subtraction requires element type `{name}` to have runtime bits");
            self.err(file, span, msg);
            return None;
        }
        Some(size)
    }

    /// Reports `ty` unless it is an integer or a vector of integers, the
    /// operand of Zig's `checkIntOrVector`.
    pub(crate) fn check_int_or_vector(&mut self, file: FileId, span: Span, ty: TypeId) -> bool {
        let msg = match self.types.get(ty) {
            TypeKind::Int { .. } => return true,
            TypeKind::Vector(v) if self.types.int_info(v.child).is_some() => return true,
            TypeKind::Vector(v) => format!(
                "expected vector of integers; found vector of `{}`",
                self.types.type_name(v.child)
            ),
            _ => format!(
                "expected integer or vector, found `{}`",
                self.types.type_name(ty)
            ),
        };
        self.err(file, span, msg);
        false
    }

    /// Reports `ty`, the type of an overflow builtin's operands, unless it
    /// is an integer or a vector of integers, as Zig's `zirOverflowArithmetic`.
    pub(crate) fn check_overflow_type(&mut self, file: FileId, span: Span, ty: TypeId) -> bool {
        let ok = self.types.int_info(self.types.scalar_type(ty)).is_some();
        if !ok {
            let name = self.types.type_name(ty);
            let msg = format!("expected vector of integers or integer tag type, found `{name}`");
            self.err(file, span, msg);
        }
        ok
    }

    /// The result type AstGen's `floatUnOp` and `floatRoundOp` give the
    /// operand of the float builtin `name` from its result type `ty`: the
    /// float or vector of floats under its optionals and error unions. A
    /// rounding builtin's other result types give none, and a float
    /// operation reports them, as Zig's `float_op_result_ty`.
    fn float_operand_loc<P>(
        &mut self,
        file: FileId,
        span: Span,
        name: &str,
        ty: Option<TypeId>,
    ) -> Result<ResultLoc<P>, ()> {
        let Some(base) = ty.map(|t| self.types.opt_eu_base(t)) else {
            return Ok(ResultLoc::None);
        };
        let rounds = matches!(name, "floor" | "ceil" | "trunc" | "round");
        if self.types.is_float(self.types.scalar_type(base)) {
            return Ok(if rounds {
                ResultLoc::Hint(base)
            } else {
                ResultLoc::Ty(base)
            });
        }
        if rounds {
            return Ok(ResultLoc::None);
        }
        let name = self.types.type_name(base);
        let msg = format!("expected vector of floats or float type, found `{name}`");
        self.err(file, span, msg);
        Err(())
    }

    /// Reports `ty`, the operand of a float builtin, unless it is a float or
    /// a vector of floats: with Zig's `zirRoundCast` message when it rounds
    /// to a result type, and its `unaryMath` message otherwise.
    pub(crate) fn check_float_math_operand(
        &mut self,
        file: FileId,
        span: Span,
        ty: TypeId,
        to_result: bool,
    ) -> bool {
        let ok = self.types.is_float(self.types.scalar_type(ty));
        if !ok {
            let name = self.types.type_name(ty);
            let msg = match to_result {
                true => format!("expected float or vector type, found `{name}`"),
                false => format!("expected vector of floats or float type, found `{name}`"),
            };
            self.err(file, span, msg);
        }
        ok
    }

    /// A `var` of the comptime-only type `ty`, which Zig's `validateVarType`
    /// rejects.
    pub(crate) fn report_comptime_only_var(&mut self, file: FileId, ty: TypeId, at: Span) {
        let name = self.types.type_name(ty);
        let msg = format!("variable of type `{name}` must be const or comptime");
        let number = matches!(ty, TypeId::COMPTIME_INT | TypeId::COMPTIME_FLOAT);
        let note = "to modify this variable at runtime, it must be given an explicit fixed-size number type";
        let notes = number.then(|| (at, note.into())).into_iter().collect();
        self.err_with_notes(file, at, &msg, notes);
    }

    /// The result type of `b` in `a op= b` with `a` of type `ty`, as AstGen's
    /// `assignOp`, `assignShift`, and `assignShiftSat` give it: `Log2Int(ty)`
    /// for a shift amount, none for a saturating one, and for a many-item or
    /// C pointer `usize` added to it and none subtracted from it.
    pub(crate) fn compound_operand_type(&mut self, op: AssignOp, ty: TypeId) -> Option<TypeId> {
        let many = matches!(self.types.get(ty), TypeKind::Pointer(p) if matches!(p.size, PtrSize::Many | PtrSize::C));
        match op {
            AssignOp::Shl | AssignOp::Shr => self.types.log2_int_type(ty),
            AssignOp::ShlSat => None,
            AssignOp::Add if many => Some(TypeId::USIZE),
            AssignOp::Sub if many => None,
            _ => Some(ty),
        }
    }

    /// Compute Zig peer type resolution over two types.
    /// `@intFromFloat` accepts a comptime number or a floating-point operand.
    pub fn check_float_operand(&mut self, file: FileId, span: Span, ty: TypeId) -> bool {
        let scalar = self.types.scalar_type(ty);
        let ok = self.types.is_float(scalar) || scalar == TypeId::COMPTIME_INT;
        if !ok {
            let msg = format!("expected float type, found `{}`", self.types.type_name(ty));
            self.err(file, span, msg);
        }
        ok
    }

    /// The constant slot that `&` of the constant `v` points into: one per
    /// type and value, as Zig interns an anonymous declaration. None for a
    /// value with no run-time representation.
    pub fn const_slot(&mut self, v: &TypedComptime) -> Option<u32> {
        let val = v.val.clone();
        self.const_representable(v)
            .then(|| self.intern_const(v.ty, val))
    }

    /// The constant slot of the container-level constant `name` of `cid`:
    /// one per declaration, as each declaration has its own address.
    pub fn decl_const_slot(
        &mut self,
        cid: ContainerId,
        name: &str,
        v: &TypedComptime,
    ) -> Option<u32> {
        let key = (cid, String::from(name));
        if let Some(&slot) = self.decl_const_slots.get(&key) {
            return Some(slot);
        }
        let slot = self
            .const_representable(v)
            .then(|| self.heap.alloc_const(v.ty, v.val.clone()))?;
        self.decl_const_slots.insert(key, slot);
        Some(slot)
    }

    fn const_representable(&mut self, v: &TypedComptime) -> bool {
        self.size_of(v.ty) > 0
            && !self.comptime_only(v.ty)
            && !v.val.holds_runtime()
            && !v.val.refs_comptime_var(&self.heap)
    }

    /// The constant global that the constant slot `slot` lowers to.
    pub fn const_slot_global(&mut self, slot: u32, file: FileId, span: Span) -> GlobalId {
        if let Some(gid) = self.heap.const_global(slot) {
            return gid;
        }
        let ty = self.heap.slot_ty(slot).unwrap_or(TypeId::U8);
        let val = self
            .heap
            .read_slot(slot)
            .cloned()
            .unwrap_or(ComptimeVal::Undef);
        let gid = GlobalId(self.hir_globals.len() as u32);
        let name = format!("__zig_const_{}", gid.0);
        // A declaration is its own object; any other constant may share one.
        let is_anon = !self.decl_const_slots.values().any(|&s| s == slot);
        self.hir_globals.push(HirGlobal {
            id: gid,
            link_name: name.clone(),
            name,
            ty,
            is_const: true,
            is_threadlocal: false,
            is_extern: false,
            extern_lib: None,
            is_exported: false,
            sym: Default::default(),
            is_anon,
            align: self.heap.slot_align(slot),
            init: HirGlobalInit::Zero,
            file,
            span,
        });
        // Relocations in the initializer may point back to this slot.
        self.heap.set_const_global(slot, gid);
        if !matches!(val, ComptimeVal::RuntimeValue) {
            self.set_const_init(gid, &val, file, span);
        }
        gid
    }

    fn set_const_init(&mut self, id: GlobalId, val: &ComptimeVal, file: FileId, span: Span) {
        let ty = self.hir_globals[id.0 as usize].ty;
        let (bytes, relocs) = self.serialize_value(ty, val, file, span);
        self.hir_globals[id.0 as usize].init = HirGlobalInit::Bytes { bytes, relocs };
    }

    /// `val` of type `ty` as bytes and relocations, each constant it points
    /// into lowered to its global first.
    pub fn serialize_value(
        &mut self,
        ty: TypeId,
        val: &ComptimeVal,
        file: FileId,
        span: Span,
    ) -> (Vec<u8>, Vec<HirReloc>) {
        self.ensure_type_laid_out(ty);
        self.lower_const_slots(val, file, span);
        let (mut bytes, mut relocs) = (Vec::new(), Vec::new());
        if serialize_comptime(&self.types, &self.heap, ty, val, &mut bytes, &mut relocs).is_none() {
            self.err(
                file,
                span,
                "a pointer relocation in a packed value must start on a byte boundary",
            );
        }
        (bytes, relocs)
    }

    fn lower_const_slots(&mut self, val: &ComptimeVal, file: FileId, span: Span) {
        match val {
            ComptimeVal::Ptr(ComptimePtr::Slot { slot, .. })
            | ComptimeVal::Slice {
                ptr: ComptimePtr::Slot { slot, .. },
                ..
            } if self.heap.is_const(*slot) => {
                self.const_slot_global(*slot, file, span);
            }
            ComptimeVal::Ptr(ComptimePtr::Const { val, ty })
            | ComptimeVal::Slice {
                ptr: ComptimePtr::Const { val, ty },
                ..
            } => {
                self.ensure_type_laid_out(*ty);
                self.lower_const_slots(val, file, span);
            }
            ComptimeVal::Array(vs) | ComptimeVal::Vector(vs) | ComptimeVal::Struct(vs) => {
                for v in vs {
                    self.lower_const_slots(v, file, span);
                }
            }
            ComptimeVal::Optional(Some(v))
            | ComptimeVal::ErrorUnion(Ok(v))
            | ComptimeVal::Union { payload: v, .. } => self.lower_const_slots(v, file, span),
            _ => {}
        }
    }

    /// Intern a canonical read-only global for a comptime sequence so pointer identity
    /// holds across slice uses and `inline for (slice) |*elem|` captures.
    pub fn intern_const_seq_global(
        &mut self,
        elem_ty: TypeId,
        sentinel: Option<Sentinel>,
        val: &ComptimeVal,
        len: usize,
        file: FileId,
        span: Span,
    ) -> GlobalId {
        let arr_ty = self.types.intern_array(len as u64, elem_ty, sentinel);
        let key = (arr_ty, self.value_key(arr_ty, val));
        if let Some(&gid) = self.const_slice_globals.get(&key) {
            return gid;
        }
        let elems = self.extract_val_list(val).unwrap_or_default();
        let arr_val = ComptimeVal::Array(elems.into());
        let (bytes, relocs) = self.serialize_value(arr_ty, &arr_val, file, span);
        let gid = GlobalId(self.hir_globals.len() as u32);
        let align = self.align_of(elem_ty).max(1);
        self.hir_globals.push(HirGlobal {
            id: gid,
            name: format!("__zig_cseq_{}", gid.0),
            link_name: format!("__zig_cseq_{}", gid.0),
            ty: arr_ty,
            is_const: true,
            is_threadlocal: false,
            is_extern: false,
            extern_lib: None,
            is_exported: false,
            sym: Default::default(),
            is_anon: true,
            align: Some(align),
            init: HirGlobalInit::Bytes { bytes, relocs },
            file,
            span,
        });
        self.const_slice_globals.insert(key, gid);
        gid
    }

    /// Whether values of `ty` exist only at comptime, with the fields of the
    /// containers it reaches resolved first.
    pub fn comptime_only(&mut self, ty: TypeId) -> bool {
        if let Some(known) = self.types.comptime_only_final(ty) {
            return known;
        }
        let mut seen = BTreeSet::new();
        let mut work = vec![ty];
        while let Some(t) = work.pop() {
            if self.types.comptime_only_final(t).is_some() || !seen.insert(t) {
                continue;
            }
            self.ensure_fields(t);
            match self.types.get(t) {
                TypeKind::Struct(s) => {
                    work.extend(s.fields.iter().filter(|f| !f.is_comptime).map(|f| f.ty));
                }
                TypeKind::Union(u) => work.extend(u.fields.iter().map(|f| f.ty)),
                TypeKind::Array(a) => work.push(a.child),
                TypeKind::Vector(v) => work.push(v.child),
                TypeKind::Optional(c) => work.push(*c),
                TypeKind::ErrorUnion { payload, .. } => work.push(*payload),
                _ => {}
            }
        }
        let known = self.types.is_comptime_only(ty);
        // With no container mid-resolution, each one reached has its final
        // fields, and the answer stands.
        if self.resolving.is_empty() {
            self.types.keep_comptime_only(ty, known);
        }
        known
    }

    pub fn ensure_type_fields_deep(&mut self, ty: TypeId) {
        match self.types.get(ty).clone() {
            TypeKind::Struct(s) => {
                if let Some(cid) = s.container_id {
                    self.ensure_container_fields(cid);
                }
                if let TypeKind::Struct(s2) = self.types.get(ty).clone() {
                    for f in &s2.fields {
                        if f.ty != ty {
                            self.ensure_type_fields_deep(f.ty);
                        }
                    }
                }
            }
            TypeKind::Union(u) => {
                if let Some(cid) = u.container_id {
                    self.ensure_container_fields(cid);
                }
            }
            TypeKind::Enum(e) => {
                if let Some(cid) = e.container_id {
                    self.ensure_container_fields(cid);
                }
            }
            TypeKind::Array(a) => self.ensure_type_fields_deep(a.child),
            TypeKind::Optional(c) => self.ensure_type_fields_deep(c),
            TypeKind::ErrorUnion { payload, .. } => self.ensure_type_fields_deep(payload),
            _ => {}
        }
    }

    /// Resolve `@import("target")` from `from_file` to a `FileId`, as Zig's
    /// `doImport` does: `root`, `std` and `builtin`, then the dependencies
    /// of the file's module, then a file relative to it.
    pub fn resolve_import(&mut self, from_file: FileId, target: &str) -> Option<FileId> {
        if let Some(&fid) = self.config.named_modules.get(target) {
            return Some(fid);
        }
        let module = self.module_root_of(from_file);
        if let Some(&fid) = (self.config.module_deps).get(&(module, String::from(target))) {
            return Some(fid);
        }
        if let Some(&fid) = self
            .config
            .relative_imports
            .get(&(from_file, String::from(target)))
        {
            return Some(fid);
        }
        // Normalize leading `./`.
        let stripped = target.strip_prefix("./").unwrap_or(target);
        if let Some(&fid) = self
            .config
            .relative_imports
            .get(&(from_file, String::from(stripped)))
        {
            return Some(fid);
        }
        self.import_std_file(from_file, target)
    }

    /// The file that `from_file` imports as `target` where both are of the
    /// bundled `std`. The first import parses it.
    fn import_std_file(&mut self, from_file: FileId, target: &str) -> Option<FileId> {
        let from = &self.files[from_file.0 as usize];
        if !stdlib::is_bundled_std(&from.path) {
            return None;
        }
        let sub_path = module_sub_path(&from.sub_path, target);
        let &(_, path, source) = (stdlib::BUNDLED_STD_FILES.iter()).find(|f| f.0 == sub_path)?;
        let fid = match self.files.iter().position(|f| f.path == path) {
            Some(i) => FileId(i as u32),
            None => {
                let ast = match parse_own_module(source) {
                    Ok(ast) => ast,
                    Err(errs) => {
                        let what = errs.first().map_or("does not parse", |e| &*e.message);
                        self.err(from_file, Span::DUMMY, format!("{path}: {what}"));
                        return None;
                    }
                };
                let stem = target.rsplit('/').next().unwrap_or(target);
                self.files.push(SourceFile {
                    name: String::from(stem.strip_suffix(".zig").unwrap_or(stem)),
                    path: String::from(path),
                    sub_path,
                    ast,
                    line_map: LineMap::new(source),
                });
                FileId(self.files.len() as u32 - 1)
            }
        };
        let module = self.module_root_of(from_file);
        self.config.file_modules.insert(fid, module);
        (self.config.relative_imports).insert((from_file, String::from(target)), fid);
        Some(fid)
    }
}

pub fn collect_decl_map(
    ast: &AstFile,
    members: &[ContainerMember],
) -> BTreeMap<String, (DeclId, bool)> {
    let mut map = BTreeMap::new();
    for m in members {
        if let ContainerMember::Decl(did) = m {
            let d = ast.decl(*did);
            let name = match &d.kind {
                DeclKind::Var(v) => Some(v.name.clone()),
                DeclKind::Fn(f) => f.proto.name.clone(),
            };
            if let Some(n) = name {
                map.insert(n, (*did, d.is_pub));
            }
        }
    }
    map
}

#[cfg(test)]
mod comptime_int_tests;
#[cfg(test)]
mod tests;
