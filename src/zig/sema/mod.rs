//! Semantic analyzer, lazy declaration resolver, comptime evaluator, and
//! monomorphizing HIR builder for Zig.

mod atomic;
pub mod body;
pub mod builtins;
pub mod comptime_val;
pub mod enum_union;
pub mod eval;
mod extern_types;
mod float_routines;
mod in_memory;
mod inferred;
mod layout;
mod options;
mod panic;
mod reify;
mod switch_cover;
mod symbols;
mod type_info;

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;

use crate::c5::target::Target;

use super::ast::*;
use super::diag::{Phase, ZigError, ZigNote};
use super::hir::*;
use super::span::{LineMap, Span};
use super::types::*;

use self::comptime_val::{
    ComptimeHeap, ComptimeKey, ComptimePtr, ComptimeVal, FnTemplateKey, TypedComptime,
    serialize_comptime,
};
use self::eval::{EvalEnv, const_env};
use crate::c5::bigint::BigInt;
use crate::c5::softfloat::F128;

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

/// A call expression's span, the source offset of its `(`, and whether a
/// `@call` modifier requires (true) or forbids (false) inlining it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct CallPos {
    pub span: Span,
    pub lparen: u32,
    pub inline: Option<bool>,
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
    pub fn fn_template(&self) -> Option<&FnTemplateKey> {
        match self {
            DeclBinding::FnTemplate(key)
            | DeclBinding::Comptime(TypedComptime {
                val: ComptimeVal::FnTemplate(key),
                ..
            }) => Some(key),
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

/// A labeled `switch` the evaluator is in: its label, its operand's type,
/// and the place of the operand a `continue` to it gave, where one did.
pub struct ComptimeSwitch {
    pub label: String,
    pub operand_ty: TypeId,
    pub place: Option<ComptimePlace>,
}

/// A comptime variable's slot, a path to a place in its value, and the
/// qualifiers of a pointer to that place.
pub type ComptimePlace = (u32, Vec<comptime_val::ComptimePathStep>, PlaceAttrs);

/// Cached `std.builtin.Type` layout built once on demand by `@typeInfo`.
pub type ContainerMemoKey = (
    FileId,
    ContainerId,
    ExprId,
    Vec<(String, TypeId, ComptimeKey)>,
);
pub type FnMemoKey = (FnTemplateKey, Vec<(TypeId, Option<ComptimeKey>)>);

/// The name a `@call` argument tuple that is not a literal is bound to; no
/// identifier spells it.
pub const CALL_ARGS: &str = "@call args";

/// A peer of a peer type resolution: its type and, when known, where it
/// comes from.
pub type Peer = (TypeId, Option<Span>);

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
    /// The calls `@call` makes with `.always_inline` (true) and
    /// `.never_inline` (false).
    pub(crate) call_inline: BTreeMap<(FileId, ExprId), bool>,
    pub comptime_fn_memo: BTreeMap<(FnTemplateKey, Vec<(TypeId, ComptimeKey)>), TypedComptime>,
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
    pub errors_map: BTreeMap<String, u16>,
    pub hir_globals: Vec<HirGlobal>,
    pub hir_extern_fns: Vec<HirExternFn>,
    pub hir_fns: Vec<HirFn>,
    pub hir_tests: Vec<HirTest>,
    pub extern_fn_by_link: BTreeMap<String, ExternFnId>,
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
    /// Whether each function is inline, by `is_inline_fn`.
    inline_fns: BTreeMap<FnTemplateKey, bool>,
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
    /// Set while runtime analysis folds an expression, which is no comptime
    /// scope: `@inComptime()` is false there.
    pub folding_runtime: bool,
    /// Set while the operand of `@TypeOf` is evaluated, which has no run-time
    /// effects: a call on a run-time value yields its return type unrun.
    pub typeof_operand: bool,
    /// Set while a builtin that computes from its operands' values is
    /// evaluated: a run-time operand leaves it with no comptime value.
    pub builtin_needs_values: bool,
    /// The comptime calls and instantiations under way, outermost first.
    call_stack: Vec<CallSite>,
    /// The innermost expression whose comptime evaluation failed, kept
    /// while the evaluations enclosing it fail too.
    pub comptime_stop: Option<(FileId, Span)>,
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
    /// The name the container expression `(file, expr)` takes when it is
    /// instantiated next: its declaration's, or its function's with arguments.
    pub container_name_hint: Option<(FileId, ExprId, String)>,
    /// The labeled switches under comptime evaluation, innermost last, with
    /// their operand types: the result type of a `continue` operand.
    pub comptime_switches: Vec<ComptimeSwitch>,
    /// The labeled blocks being evaluated, with the result type their
    /// `break`s' operands take.
    pub comptime_blocks: Vec<(String, Option<TypeId>)>,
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
        call_inline: BTreeMap::new(),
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
        errors_map: BTreeMap::new(),
        hir_globals: Vec::new(),
        hir_extern_fns: Vec::new(),
        hir_fns: Vec::new(),
        hir_tests: Vec::new(),
        extern_fn_by_link: BTreeMap::new(),
        extern_globals: BTreeMap::new(),
        const_slice_globals: BTreeMap::new(),
        decl_const_slots: BTreeMap::new(),
        initializing: BTreeMap::new(),
        diagnostics: Vec::new(),
        reports: 0,
        unit_failed: None,
        failed_decls: Vec::new(),
        failed_fns: BTreeSet::new(),
        inline_fns: BTreeMap::new(),
        units_begun: 0,
        unit: 0,
        diag_units: Vec::new(),
        log_units: Vec::new(),
        fn_types_resolving: BTreeSet::new(),
        fn_type_loops: BTreeSet::new(),
        comptime_depth: 0,
        eval_steps: 0,
        eval_quota: DEFAULT_EVAL_QUOTA,
        folding_runtime: false,
        typeof_operand: false,
        builtin_needs_values: false,
        call_stack: Vec::new(),
        comptime_stop: None,
        compile_logs: Vec::new(),
        panic_ns: None,
        panic_handlers: PanicHandlers::default(),
        compiler_rt: None,
        rt_scanned: BTreeSet::new(),
        float_routines: BTreeMap::new(),
        export_aliases: Vec::new(),
        container_name_hint: None,
        comptime_switches: Vec::new(),
        comptime_blocks: Vec::new(),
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
        // Resolve `main` if present in root container.
        if let Some(binding) = sema.resolve_container_decl(root_cid, "main") {
            match binding {
                DeclBinding::FnTemplate(key) => {
                    let site = CallSite::root(key.file, Span::DUMMY);
                    if let Some(fid) = sema.instantiate_fn(&key, &[], site) {
                        entry_fn = Some(fid);
                    }
                }
                _ => {
                    sema.err(root_file, Span::DUMMY, "`main` must be a function");
                }
            }
        }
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
            .map(|f| {
                let ct = f.comptime_val_idx.filter(|_| f.is_comptime);
                (f.ty, ct.map(|i| self.comptime_defaults[i].val.to_key()))
            })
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
                true => String::from("struct {}"),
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
        let field_key = |f: &StructFieldInfo| {
            let ct = f.comptime_val_idx.filter(|_| f.is_comptime);
            (
                f.name.clone(),
                f.ty,
                ct.map(|i| self.comptime_defaults[i].val.to_key()),
            )
        };
        let key = (
            file.0,
            span.start,
            span.end,
            fields.iter().map(field_key).collect(),
        );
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
            let calls: Vec<CallSite> = (self.call_stack.iter().rev())
                .filter(|s| s.is_call)
                .copied()
                .collect();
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
    pub fn err_comptime_failed(&mut self, file: FileId, span: Span, msg: &str) {
        let stop = self.comptime_stop.take();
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

    /// The alignment of the peer type of pointers `a` and `b`, reading the
    /// pointee of one without an alignment when the other states one,
    /// resolved first.
    fn peer_ptr_align(&mut self, a: &PtrTypeInfo, b: &PtrTypeInfo) -> Option<u32> {
        match (a.align, b.align) {
            (None, Some(_)) => self.ensure_type_laid_out(a.child),
            (Some(_), None) => self.ensure_type_laid_out(b.child),
            _ => {}
        }
        self.types.peer_ptr_align(a, b)
    }

    /// A C pointer and a pointer other than a slice, as Zig's `c_ptr`
    /// strategy: a C pointer to the child one coerces to in memory, with the
    /// qualifiers of both and the sentinel they share.
    fn peer_c_ptr(&mut self, a: &PtrTypeInfo, b: &PtrTypeInfo) -> Option<TypeId> {
        let (c, o) = match (a.size, b.size) {
            (PtrSize::C, s) if s != PtrSize::Slice => (a, b),
            (s, PtrSize::C) if s != PtrSize::Slice => (b, a),
            _ => return None,
        };
        let child = if c.child == o.child || self.in_memory(c.child, o.child, false) {
            c.child
        } else if self.in_memory(o.child, c.child, false) {
            o.child
        } else {
            return None;
        };
        let align = self.peer_ptr_align(c, o);
        Some(self.types.intern_ptr(PtrTypeInfo {
            child,
            is_const: c.is_const || o.is_const,
            is_volatile: c.is_volatile || o.is_volatile,
            align,
            sentinel: c.sentinel.filter(|_| c.sentinel == o.sentinel),
            ..*c
        }))
    }

    /// The length and common element of a homogeneous tuple, as Zig's
    /// `typeIsArrayLike`. The empty tuple can coerce to any element type.
    fn tuple_array_like(&mut self, ty: TypeId) -> Option<(u64, TypeId)> {
        self.ensure_fields(ty);
        let TypeKind::Struct(s) = self.types.get(ty) else {
            return None;
        };
        let first = match s.fields.first() {
            _ if !s.is_tuple => return None,
            None => return Some((0, TypeId::NORETURN)),
            Some(f) => f.ty,
        };
        (s.fields.iter().all(|f| f.ty == first)).then_some((s.fields.len() as u64, first))
    }

    /// The peer type of two pointers where one points to a tuple, which
    /// joins as a pointer to an array of its fields' type: a pointer to an
    /// array of a shared length, else a slice, or a many-item pointer with
    /// one.
    fn peer_tuple_ptr(&mut self, pa: &PtrTypeInfo, pb: &PtrTypeInfo) -> Option<TypeId> {
        let mut tuple = |p: &PtrTypeInfo| match p.size {
            PtrSize::One => self.tuple_array_like(p.child),
            _ => None,
        };
        let (ta, tb) = (tuple(pa), tuple(pb));
        if ta.is_none() && tb.is_none() {
            return None;
        }
        let view = |s: &Self, p: &PtrTypeInfo, t: Option<(u64, TypeId)>| match (p.size, t) {
            (PtrSize::One, Some((n, e))) => Some((Some(n), e)),
            (PtrSize::One, None) => match s.types.get(p.child) {
                TypeKind::Array(a) => Some((Some(a.len), a.child)),
                _ => None,
            },
            (PtrSize::Slice | PtrSize::Many, _) => Some((None, p.child)),
            (PtrSize::C, _) => None,
        };
        let ((la, ea), (lb, eb)) = (view(self, pa, ta)?, view(self, pb, tb)?);
        let elem = match (ea, eb) {
            _ if ea == eb => ea,
            (TypeId::NORETURN, _) => eb,
            (_, TypeId::NORETURN) => ea,
            _ => return None,
        };
        let many = pa.size == PtrSize::Many || pb.size == PtrSize::Many;
        let (size, child) = match (la, lb) {
            (Some(n), Some(m)) if n == m && ea == eb => {
                (PtrSize::One, self.types.intern_array(n, elem, None))
            }
            _ if many => (PtrSize::Many, elem),
            _ => (PtrSize::Slice, elem),
        };
        let align = self.peer_ptr_align(pa, pb);
        Some(self.types.intern_ptr(PtrTypeInfo {
            size,
            is_const: pa.is_const || pb.is_const,
            is_volatile: pa.is_volatile || pb.is_volatile,
            is_allowzero: pa.is_allowzero || pb.is_allowzero,
            align,
            sentinel: None,
            child,
            packed: None,
        }))
    }

    /// The slice of `child` that pointers `a` and `b` resolve to as peers,
    /// aligned by [`Self::peer_ptr_align`].
    fn peer_slice(
        &mut self,
        child: TypeId,
        a: &PtrTypeInfo,
        b: &PtrTypeInfo,
        sentinel: Option<Sentinel>,
    ) -> TypeId {
        self.peer_ptr_align(a, b);
        self.types.peer_slice(child, a, b, sentinel)
    }

    /// Reports `fname` as a field the struct or union `ty`, or the one it
    /// points to, lacks, in Zig's words with a note at the type's
    /// declaration. Whether it does lack it.
    pub(crate) fn report_missing_field(
        &mut self,
        file: FileId,
        span: Span,
        ty: TypeId,
        fname: &str,
    ) -> bool {
        let ty = match self.types.get(ty) {
            TypeKind::Pointer(p) if p.size == PtrSize::One => p.child,
            _ => ty,
        };
        self.ensure_fields(ty);
        let (kind, name, cid) = match self.types.get(ty) {
            TypeKind::Struct(s)
                if !s.fields.iter().any(|f| f.name == fname) && !(s.is_tuple && fname == "len") =>
            {
                ("struct", s.name.clone(), s.container_id)
            }
            TypeKind::Union(u) if !u.fields.iter().any(|f| f.name == fname) => {
                ("union", u.name.clone(), u.container_id)
            }
            _ => return false,
        };
        let msg = format!("no field named `{fname}` in {kind} `{name}`");
        match cid
            .map(|c| &self.containers[c.0 as usize])
            .map(|c| (c.file, c.span))
        {
            Some((f, at)) => {
                self.err_with_note_in(file, span, &msg, f, (at, &format!("{kind} declared here")))
            }
            None => self.err(file, span, msg),
        }
        true
    }

    /// Whether every name the initializer `fields` gives is a field of the
    /// struct `ty`, as Zig's `zirStructInit` requires; the first that is not
    /// is reported.
    pub(crate) fn struct_init_names(
        &mut self,
        file: FileId,
        ty: TypeId,
        fields: &[InitField],
    ) -> bool {
        fields.iter().all(|f| match f {
            InitField::Named { name, span, .. } => {
                !self.report_missing_field(file, *span, ty, name)
            }
            InitField::Positional(_) => true,
        })
    }

    /// The field index and value of the initializer `fields` of the union
    /// `ty`, which must name exactly one of its fields, as Zig's
    /// `zirStructInit` and `zirStructInitEmpty` require; else reported.
    pub(crate) fn union_init_field(
        &mut self,
        file: FileId,
        span: Span,
        ty: TypeId,
        fields: &[InitField],
    ) -> Option<(usize, ExprId)> {
        let (name, value, at) = match fields {
            [InitField::Named { name, value, span }] => (name, *value, *span),
            [] => {
                self.err(file, span, "union initializer must initialize one field");
                return None;
            }
            [InitField::Positional(_), ..] => {
                let name = self.types.type_name(ty);
                let msg = format!("type `{name}` does not support array initialization syntax");
                self.err(file, span, msg);
                return None;
            }
            _ => {
                self.err(file, span, "union initialization expects exactly one field");
                return None;
            }
        };
        let TypeKind::Union(u) = self.types.get(ty) else {
            return None;
        };
        match u.fields.iter().position(|f| &f.name == name) {
            Some(idx) => Some((idx, value)),
            None => {
                self.report_missing_field(file, at, ty, name);
                None
            }
        }
    }

    /// Resolves the fields of `cid` as an analysis unit of its own, as Zig
    /// resolves a container's type; a use of one that failed fails too.
    pub fn ensure_container_fields(&mut self, cid: ContainerId) {
        if self.containers[cid.0 as usize].fields_resolved {
            if self.containers[cid.0 as usize].fields_failed {
                self.fail_transitively();
            }
            return;
        }
        self.containers[cid.0 as usize].fields_resolved = true;
        self.types
            .set_unresolved(self.containers[cid.0 as usize].ty, false);
        self.resolving.push(cid);
        self.resolving_why.push(self.layout_request.take());
        let failed = self.branch_scope(|s| {
            s.resolve_container_fields(cid);
            s.unit_failed == Some(true)
        });
        self.resolving.pop();
        self.resolving_why.pop();
        if failed {
            self.containers[cid.0 as usize].fields_failed = true;
            self.fail_transitively();
        }
        if self.resolving.is_empty() && !self.unsettled.is_empty() {
            let pending = core::mem::take(&mut self.unsettled);
            let mut done = Vec::new();
            for &c in &pending {
                self.settle_layout(c, &pending, &mut done);
            }
        }
        self.flush_struct_defaults();
    }

    /// Resolves the fields of the struct, union or enum `ty`: a container's as
    /// its own analysis unit, a reified type's by laying it out. Zig resolves
    /// both where their layout is needed.
    pub fn ensure_fields(&mut self, ty: TypeId) {
        if let Some(c) = self.types.container_id_of(ty) {
            return self.ensure_container_fields(c);
        }
        if !self.types.is_unresolved(ty) {
            return;
        }
        self.types.set_unresolved(ty, false);
        match self.types.get(ty).clone() {
            TypeKind::Struct(mut s) => {
                self.lay_out_struct(&mut s);
                *self.types.get_mut(ty) = TypeKind::Struct(s);
            }
            TypeKind::Union(mut u) => {
                self.lay_out_union(&mut u);
                *self.types.get_mut(ty) = TypeKind::Union(u);
            }
            _ => {}
        }
    }

    /// Lays out the struct `s` once the containers its fields hold in place
    /// are resolved.
    pub fn lay_out_struct(&mut self, s: &mut StructInfo) {
        let held: Vec<TypeId> = (s.fields.iter().filter(|f| !f.is_comptime))
            .map(|f| f.ty)
            .collect();
        held.into_iter().for_each(|t| self.ensure_type_laid_out(t));
        self.types.layout_struct(s);
    }

    /// Lays out the union `u` once the containers its fields hold in place
    /// are resolved.
    pub fn lay_out_union(&mut self, u: &mut UnionInfo) {
        let held: Vec<TypeId> = u.fields.iter().map(|f| f.ty).collect();
        held.into_iter().for_each(|t| self.ensure_type_laid_out(t));
        self.types.layout_union(u);
    }

    /// Resolves the layout of what the pointer, or optional pointer, `ptr`
    /// points to, which its alignment needs: Zig's `ensureLayoutResolved`
    /// for an alignment check.
    pub fn ensure_pointee_layout(&mut self, ptr: TypeId) {
        let ptr = match self.types.get(ptr) {
            TypeKind::Optional(c) => *c,
            _ => ptr,
        };
        if let TypeKind::Pointer(p) = self.types.get(ptr) {
            self.ensure_type_laid_out(p.child);
        }
    }

    /// The container a value of type `ty` holds in place, through arrays,
    /// vectors, optionals and error unions.
    fn by_value_container(&self, mut ty: TypeId) -> Option<ContainerId> {
        loop {
            ty = match self.types.get(ty) {
                TypeKind::Array(a) => a.child,
                TypeKind::Vector(v) => v.child,
                TypeKind::Optional(c) => *c,
                TypeKind::ErrorUnion { payload, .. } => *payload,
                TypeKind::Struct(s) => return s.container_id,
                TypeKind::Union(u) => return u.container_id,
                _ => return None,
            };
        }
    }

    /// Whether a field of type `ty` holds a container whose layout is not
    /// final yet.
    fn holds_unsettled(&self, ty: TypeId) -> bool {
        self.by_value_container(ty)
            .is_some_and(|c| self.resolving.contains(&c) || self.unsettled.contains(&c))
    }

    /// Lays out `cid` again, after the unsettled containers it holds.
    fn settle_layout(
        &mut self,
        cid: ContainerId,
        pending: &[ContainerId],
        done: &mut Vec<ContainerId>,
    ) {
        if done.contains(&cid) {
            return;
        }
        done.push(cid);
        let ty = self.containers[cid.0 as usize].ty;
        let held: Vec<TypeId> = match self.types.get(ty) {
            TypeKind::Struct(s) => s
                .fields
                .iter()
                .filter(|f| !f.is_comptime)
                .map(|f| f.ty)
                .collect(),
            TypeKind::Union(u) => u.fields.iter().map(|f| f.ty).collect(),
            _ => return,
        };
        for t in held {
            if let Some(c) = self.by_value_container(t)
                && pending.contains(&c)
            {
                self.settle_layout(c, pending, done);
            }
        }
        match self.types.get(ty).clone() {
            TypeKind::Struct(mut s) => {
                self.types.layout_struct(&mut s);
                *self.types.get_mut(ty) = TypeKind::Struct(s);
            }
            TypeKind::Union(mut u) => {
                self.types.layout_union(&mut u);
                *self.types.get_mut(ty) = TypeKind::Union(u);
            }
            _ => {}
        }
    }

    /// The type of the field `f` of `cid`, its layout resolved; one that
    /// needs the layout of a container being resolved is a dependency loop,
    /// and the field takes `void`.
    fn field_type(&mut self, file: FileId, cid: ContainerId, f: &FieldDef) -> TypeId {
        let Some(texpr) = f.ty else {
            return TypeId::VOID;
        };
        let ty = (self.eval_type_expr(file, cid, &BTreeMap::new(), texpr)).unwrap_or(TypeId::VOID);
        let span = self.files[file.0 as usize].ast.expr(texpr).span;
        match self.ensure_layout_resolved(file, span, ty, layout::LayoutReason::Field) {
            true => ty,
            false => TypeId::VOID,
        }
    }

    fn resolve_container_fields(&mut self, cid: ContainerId) {
        let file = self.containers[cid.0 as usize].file;
        let ty = self.containers[cid.0 as usize].ty;
        let members = self.containers[cid.0 as usize].members.clone();

        match self.types.get(ty).clone() {
            TypeKind::Struct(mut sinfo) => {
                let mut fields = Vec::new();
                let mut is_tuple = false;
                let mut idx = 0usize;
                for m in &members {
                    if let ContainerMember::Field(f) = m {
                        if f.name.is_none() {
                            is_tuple = true;
                        }
                        let fname = f.name.clone().unwrap_or_else(|| format!("{idx}"));
                        let fty = self.field_type(file, cid, f);
                        let falign = if let Some(aexpr) = f.align {
                            self.resolve_align(file, cid, &BTreeMap::new(), aexpr)
                                .unwrap_or(0)
                        } else {
                            0
                        };
                        // A comptime field's value is part of the layout; the
                        // other defaults wait for it.
                        if f.default.is_some()
                            && !f.is_comptime
                            && self
                                .defaults
                                .insert(cid, layout::Defaults::Pending)
                                .is_none()
                        {
                            self.defaults_queue.push(cid);
                        }
                        let comptime_val_idx =
                            if let Some(dexpr) = f.default.filter(|_| f.is_comptime) {
                                if let Some(v) = self.eval_comptime_with_target(
                                    file,
                                    cid,
                                    &BTreeMap::new(),
                                    dexpr,
                                    Some(fty),
                                ) {
                                    let v = self.coerce_comptime(file, f.span, v, fty);
                                    let cidx = self.comptime_defaults.len();
                                    self.comptime_defaults.push(v);
                                    Some(cidx)
                                } else {
                                    None
                                }
                            } else {
                                None
                            };
                        fields.push(StructFieldInfo {
                            name: fname,
                            ty: fty,
                            is_comptime: f.is_comptime,
                            offset: 0,
                            bit_offset: 0,
                            bit_width: 0,
                            align: falign,
                            default_expr: f.default.map(|d| (file, d)),
                            comptime_val_idx,
                        });
                        idx += 1;
                    }
                }
                sinfo.is_tuple = is_tuple;
                sinfo.fields = fields;
                if sinfo
                    .fields
                    .iter()
                    .any(|f| !f.is_comptime && self.holds_unsettled(f.ty))
                {
                    self.unsettled.push(cid);
                }
                if let Some(e) = self.containers[cid.0 as usize].backing_expr {
                    sinfo.backing_ty = self.eval_type_expr(file, cid, &BTreeMap::new(), e);
                }
                self.types.layout_struct(&mut sinfo);
                *self.types.get_mut(ty) = TypeKind::Struct(sinfo);
            }
            TypeKind::Enum(mut einfo) => {
                let defs: Vec<&FieldDef> = (members.iter())
                    .filter_map(|m| match m {
                        ContainerMember::Field(f) => Some(f),
                        _ => None,
                    })
                    .collect();
                let tag_ty = (einfo.backing_ty != TypeId::VOID).then_some(einfo.backing_ty);
                let fields = self.tag_values(file, cid, tag_ty, &defs);
                if einfo.backing_ty == TypeId::VOID {
                    einfo.backing_ty = if fields.is_empty() && !einfo.non_exhaustive {
                        TypeId::NORETURN
                    } else {
                        self.types.enum_backing_for_count(fields.len())
                    };
                }
                einfo.fields = fields;
                *self.types.get_mut(ty) = TypeKind::Enum(einfo);
            }
            TypeKind::Union(mut uinfo) => {
                if let Some(tt) = uinfo.tag_ty {
                    self.ensure_type_laid_out(tt);
                }
                let mut fields = Vec::new();
                // If explicit tag_ty is an enum, look up its field values.
                let tag_enum_fields: Option<Vec<EnumFieldInfo>> = uinfo.tag_ty.and_then(|tt| {
                    if let TypeKind::Enum(e) = self.types.get(tt) {
                        Some(e.fields.clone())
                    } else {
                        None
                    }
                });
                let defs: Vec<&FieldDef> = (members.iter())
                    .filter_map(|m| match m {
                        ContainerMember::Field(f) => Some(f),
                        _ => None,
                    })
                    .collect();
                let int_tag = uinfo
                    .tag_ty
                    .filter(|&t| matches!(self.types.get(t), TypeKind::Int { .. }));
                let auto_enum_fields = match tag_enum_fields {
                    Some(_) => Vec::new(),
                    None => self.tag_values(file, cid, int_tag, &defs),
                };
                for (i, m) in members.iter().enumerate() {
                    if let ContainerMember::Field(f) = m {
                        let fname = f.name.clone().unwrap_or_default();
                        let fty = self.field_type(file, cid, f);
                        let falign = if let Some(aexpr) = f.align {
                            self.resolve_align(file, cid, &BTreeMap::new(), aexpr)
                                .unwrap_or(0)
                        } else {
                            0
                        };
                        let tag = match tag_enum_fields {
                            Some(ref efs) => efs.iter().find(|ef| ef.name == fname),
                            None => auto_enum_fields.get(fields.len()),
                        };
                        let tag = tag.map_or(ComptimeVal::Int(i as i128), |ef| ef.value().clone());
                        fields.push(UnionFieldInfo::new(fname, fty, falign, tag));
                    }
                }
                // Synthesize auto enum if `union(enum)` placeholder (TypeId::ENUM_LITERAL sentinel).
                if uinfo.tag_ty == Some(TypeId::ENUM_LITERAL) {
                    let backing = self.types.enum_backing_for_count(auto_enum_fields.len());
                    let tag_enum_ty = self.types.alloc_enum(EnumInfo {
                        name: format!("{}.Tag", uinfo.name),
                        backing_ty: backing,
                        tag_explicit: false,
                        fields: auto_enum_fields,
                        non_exhaustive: false,
                        container_id: None,
                    });
                    uinfo.tag_ty = Some(tag_enum_ty);
                } else if let Some(tt) = uinfo.tag_ty {
                    // `union(enum(BackingInt))` sentinel: tag_ty was an int type, wrap in enum.
                    if matches!(self.types.get(tt), TypeKind::Int { .. }) {
                        let tag_enum_ty = self.types.alloc_enum(EnumInfo {
                            name: format!("{}.Tag", uinfo.name),
                            backing_ty: tt,
                            tag_explicit: true,
                            fields: auto_enum_fields,
                            non_exhaustive: false,
                            container_id: None,
                        });
                        uinfo.tag_ty = Some(tag_enum_ty);
                    }
                }
                uinfo.fields = fields;
                uinfo.safety_tag = self.safety_tag(&uinfo);
                if uinfo.fields.iter().any(|f| self.holds_unsettled(f.ty)) {
                    self.unsettled.push(cid);
                }
                if let Some(e) = self.containers[cid.0 as usize].backing_expr {
                    uinfo.backing_ty = self.eval_type_expr(file, cid, &BTreeMap::new(), e);
                }
                self.types.layout_union(&mut uinfo);
                *self.types.get_mut(ty) = TypeKind::Union(uinfo);
            }
            _ => {}
        }
    }

    /// The tag values of the fields `defs` of an enum or a tagged union with
    /// the integer tag type `tag_ty`, `None` when the field count gives it.
    /// An explicit value is coerced to the tag type and an implicit one is
    /// the previous plus one, the first 0; a value taken twice is an error.
    fn tag_values(
        &mut self,
        file: FileId,
        cid: ContainerId,
        tag_ty: Option<TypeId>,
        defs: &[&FieldDef],
    ) -> Vec<EnumFieldInfo> {
        let mut out: Vec<EnumFieldInfo> = Vec::with_capacity(defs.len());
        let mut taken: BTreeMap<ComptimeKey, usize> = BTreeMap::new();
        let env = BTreeMap::new();
        let ty = tag_ty.unwrap_or(TypeId::COMPTIME_INT);
        for (i, f) in defs.iter().enumerate() {
            let name = f.name.clone().unwrap_or_default();
            let value = match (f.default, out.last()) {
                (Some(e), _) => {
                    let why = "enum field values must be comptime-known";
                    self.resolve_comptime_int_val(file, cid, &env, e, ty, why)
                }
                (None, None) => Some(ComptimeVal::Int(0)),
                (None, Some(prev)) => {
                    let next = comptime_val::int_value(&self.types, prev.value(), ty)
                        .map(|v| v.add(&BigInt::from_i128(1)));
                    let fits = (next.as_ref())
                        .and_then(|n| comptime_val::int_of_type(&self.types, n, ty, false));
                    if fits.is_none()
                        && let Some(n) = next
                    {
                        let tn = self.types.type_name(ty);
                        let msg = format!("enum tag value `{n}` too large for type `{tn}`");
                        self.err(file, f.span, msg);
                    }
                    fits
                }
            };
            let Some(value) = value else {
                // The error is reported; the field index stands in for the value.
                out.push(EnumFieldInfo::new(name, ComptimeVal::Int(i as i128)));
                continue;
            };
            let key = (comptime_val::int_value(&self.types, &value, ty))
                .map_or_else(|| value.to_key(), |n| ComptimeVal::from_big(n).to_key());
            if let Some(&j) = taken.get(&key) {
                let shown = comptime_val::int_value(&self.types, &value, ty)
                    .map_or_else(String::new, |v| format!("{v}"));
                let msg = format!("enum tag value `{shown}` for field `{name}` already taken");
                let note = format!("previous occurrence in field `{}`", out[j].name);
                self.err_with_notes(file, f.span, &msg, vec![(defs[j].span, note)]);
            } else {
                taken.insert(key, i);
            }
            out.push(EnumFieldInfo::new(name, value));
        }
        out
    }

    pub fn run_container_comptime_blocks(&mut self, cid: ContainerId) {
        if self.containers[cid.0 as usize].comptime_blocks_run {
            return;
        }
        self.containers[cid.0 as usize].comptime_blocks_run = true;
        let file = self.containers[cid.0 as usize].file;
        let members = self.containers[cid.0 as usize].members.clone();
        for m in members {
            if let ContainerMember::ComptimeBlock { body, .. } = m {
                self.branch_scope(|s| {
                    let _ = s.eval_comptime_expr(file, cid, &BTreeMap::new(), body, None);
                });
            }
        }
    }

    pub fn resolve_container_decl(&mut self, cid: ContainerId, name: &str) -> Option<DeclBinding> {
        if let Some(b) = self.containers[cid.0 as usize].resolved.get(name).cloned() {
            return Some(b);
        }
        if let Some(&(decl_id, _is_pub)) = self.containers[cid.0 as usize].decls_by_name.get(name) {
            if self
                .failed_decls
                .iter()
                .any(|(c, n)| *c == cid && n == name)
            {
                self.fail_transitively();
                return None;
            }
            if !self.containers[cid.0 as usize]
                .resolving
                .insert(String::from(name))
            {
                // The use may be in another file: the report is at the
                // declaration.
                let file = self.containers[cid.0 as usize].file;
                let decl = self.files[file.0 as usize].ast.decl(decl_id);
                // A container's identity precedes its tag type, which may name
                // a declaration in the container being defined.
                if let DeclKind::Var(v) = &decl.kind
                    && v.is_const
                    && let Some(expr) = v.init
                    && let Some(&ty) = self.container_memo.get(&(file, cid, expr, Vec::new()))
                {
                    return Some(DeclBinding::Comptime(TypedComptime::new(
                        TypeId::TYPE,
                        ComptimeVal::Type(ty),
                    )));
                }
                let span = decl.span;
                self.err(
                    file,
                    span,
                    format!("cyclic dependency while resolving `{name}`"),
                );
                return None;
            }
            let binding = self.branch_scope(|s| {
                let b = s.analyze_container_decl(cid, decl_id);
                if b.is_none() {
                    let file = s.containers[cid.0 as usize].file;
                    let span = s.files[file.0 as usize].ast.decl(decl_id).span;
                    let msg = format!("unable to evaluate the value of `{name}`");
                    s.err_comptime_failed(file, span, &msg);
                }
                b
            });
            self.containers[cid.0 as usize].resolving.remove(name);
            if !self.initializing.is_empty() {
                self.initializing.remove(&(cid, name.into()));
            }
            match binding {
                Some(ref b) => {
                    let resolved = &mut self.containers[cid.0 as usize].resolved;
                    resolved.insert(String::from(name), b.clone());
                }
                None => {
                    self.failed_decls.push((cid, String::from(name)));
                    self.fail_transitively();
                }
            }
            return binding;
        }
        None
    }

    pub fn container_has_decl(&mut self, cid: ContainerId, name: &str) -> bool {
        self.has_decl_in(cid, name, false)
    }

    /// Whether `name` is a public declaration of `cid`, as `@hasDecl` sees it.
    pub fn container_has_pub_decl(&mut self, cid: ContainerId, name: &str) -> bool {
        self.has_decl_in(cid, name, true)
    }

    fn has_decl_in(&mut self, cid: ContainerId, name: &str, public_only: bool) -> bool {
        match self.containers[cid.0 as usize].decls_by_name.get(name) {
            Some(&(_, is_pub)) => is_pub || !public_only,
            None => false,
        }
    }

    /// `name` at `span` names nothing in scope. AstGen reports such a name
    /// unless an earlier error ended its walk of the declaration, and Zig
    /// analyzes no file with AstGen errors: the unit fails with no report.
    pub fn unresolved_name(&mut self, file: FileId, span: Span, name: &str) {
        if self.files[file.0 as usize].ast.astgen_errors.is_empty() {
            let msg = int_type_name_error(name)
                .unwrap_or_else(|| format!("undeclared identifier `{name}`"));
            self.err(file, span, msg);
        } else {
            self.fail_transitively();
        }
    }

    /// Whether `name` is declared in `cid` or a container enclosing it: a
    /// lookup that fails then failed in its declaration, which reported it.
    pub fn declared_lexically(&mut self, cid: ContainerId, name: &str) -> bool {
        let mut cur = Some(cid);
        while let Some(c) = cur {
            if self.container_has_decl(c, name) {
                return true;
            }
            cur = self.containers[c.0 as usize].parent;
        }
        false
    }

    /// Look up a lexical identifier walking captured bindings -> enclosing containers -> primitives.
    /// The container whose declaration binds `name` as seen from `cid`;
    /// None when a captured comptime value or a built-in binds it.
    pub fn declaring_container(&mut self, cid: ContainerId, name: &str) -> Option<ContainerId> {
        let mut cur = Some(cid);
        while let Some(c) = cur {
            if self.container_has_decl(c, name) {
                return Some(c);
            }
            if self.containers[c.0 as usize].captured.contains_key(name) {
                return None;
            }
            cur = self.containers[c.0 as usize].parent;
        }
        None
    }

    pub fn lookup_lexical(&mut self, cid: ContainerId, name: &str) -> Option<DeclBinding> {
        // Walk container chain: check decls in `cur`, then captured comptime env of `cur`, then parent container.
        let mut cur = Some(cid);
        while let Some(c) = cur {
            if let Some(b) = self.resolve_container_decl(c, name) {
                return Some(b);
            }
            if let Some(cv) = self.containers[c.0 as usize].captured.get(name).cloned() {
                return Some(DeclBinding::Comptime(cv));
            }
            cur = self.containers[c.0 as usize].parent;
        }
        None
    }

    /// The primitive a bare identifier `e` names: `true`, `false`, `null`,
    /// `undefined` or a primitive type, which no declaration shadows, as
    /// AstGen's `identifier`. A name spelled `@"..."` names a declaration.
    pub fn bare_primitive(&mut self, file: FileId, e: ExprId, name: &str) -> Option<DeclBinding> {
        if self.files[file.0 as usize].ast.quoted_idents.contains(&e) {
            return None;
        }
        self.lookup_primitive(name)
    }

    /// Whether `e` is the identifier `name` spelled bare, not `@"..."`.
    pub fn is_bare_ident(&self, file: FileId, e: ExprId, name: &str) -> bool {
        let ast = &self.files[file.0 as usize].ast;
        matches!(&ast.expr(e).kind, ExprKind::Ident(n) if n == name)
            && !ast.quoted_idents.contains(&e)
    }

    /// The universe-scope identifiers: the primitive values and types.
    fn lookup_primitive(&mut self, name: &str) -> Option<DeclBinding> {
        match name {
            "true" => {
                return Some(DeclBinding::Comptime(TypedComptime::new(
                    TypeId::BOOL,
                    ComptimeVal::Bool(true),
                )));
            }
            "false" => {
                return Some(DeclBinding::Comptime(TypedComptime::new(
                    TypeId::BOOL,
                    ComptimeVal::Bool(false),
                )));
            }
            "null" => {
                return Some(DeclBinding::Comptime(TypedComptime::new(
                    TypeId::NULL,
                    ComptimeVal::Null,
                )));
            }
            "undefined" => {
                return Some(DeclBinding::Comptime(TypedComptime::new(
                    TypeId::UNDEFINED,
                    ComptimeVal::Undef,
                )));
            }
            _ => {}
        }
        if let Some(prim) = self.types.parse_primitive_name(name) {
            return Some(DeclBinding::Comptime(TypedComptime::new(
                TypeId::TYPE,
                ComptimeVal::Type(prim),
            )));
        }
        None
    }

    fn analyze_container_decl(&mut self, cid: ContainerId, decl_id: DeclId) -> Option<DeclBinding> {
        let file = self.containers[cid.0 as usize].file;
        let decl = self.files[file.0 as usize].ast.decl(decl_id).clone();
        match decl.kind {
            DeclKind::Fn(fdecl) => {
                if fdecl.proto.linkage != LinkageKind::Extern && fdecl.body.is_none() {
                    self.err(file, fdecl.span, "non-extern function has no body");
                    return None;
                }
                if fdecl.proto.linkage == LinkageKind::Extern && fdecl.body.is_none() {
                    let fname = fdecl.proto.name.clone().unwrap_or_default();
                    let fn_ty = self.resolve_fn_proto_type(
                        file,
                        cid,
                        &BTreeMap::new(),
                        &fdecl.proto,
                        None,
                    )?;
                    self.check_extern_fn_type(file, &fdecl.proto, fn_ty);
                    let (params, ret, is_varargs, callconv) = match self.types.get(fn_ty).clone() {
                        TypeKind::Fn(fi) => (fi.params, fi.ret, fi.is_varargs, fi.callconv),
                        _ => return None,
                    };
                    let id = if let Some(&existing) = self.extern_fn_by_link.get(&fname) {
                        existing
                    } else {
                        let align = fdecl
                            .proto
                            .align
                            .and_then(|e| self.resolve_align(file, cid, &BTreeMap::new(), e));
                        let id = ExternFnId(self.hir_extern_fns.len() as u32);
                        self.hir_extern_fns.push(HirExternFn {
                            id,
                            name: fname.clone(),
                            link_name: fname.clone(),
                            extern_lib: fdecl.proto.extern_lib.clone(),
                            align,
                            sym: Default::default(),
                            params,
                            ret,
                            is_varargs,
                            callconv,
                        });
                        self.extern_fn_by_link.insert(fname, id);
                        id
                    };
                    Some(DeclBinding::ExternFn { id, ty: fn_ty })
                } else {
                    Some(DeclBinding::FnTemplate(FnTemplateKey {
                        file,
                        container: cid,
                        decl: decl_id,
                        signature: None,
                    }))
                }
            }
            DeclKind::Var(vdecl) => {
                let explicit_ty = vdecl
                    .ty
                    .and_then(|e| self.eval_type_expr(file, cid, &BTreeMap::new(), e));
                let align = vdecl
                    .align
                    .and_then(|e| self.resolve_align(file, cid, &BTreeMap::new(), e));

                if vdecl.linkage == LinkageKind::Extern {
                    if let Some(init) = vdecl.init {
                        let at = self.files[file.0 as usize].ast.expr(init).span;
                        self.err(file, at, "extern variables have no initializers");
                        return None;
                    }
                    let Some(ty) = explicit_ty else {
                        if vdecl.ty.is_none() {
                            self.err(file, vdecl.span, "unable to infer variable type");
                        }
                        return None;
                    };
                    let id = self.new_variable(file, &vdecl, ty, align);
                    return Some(DeclBinding::Global {
                        id,
                        ty,
                        is_const: vdecl.is_const,
                    });
                }

                let constant =
                    vdecl.is_const && vdecl.linkage != LinkageKind::Export && !vdecl.is_threadlocal;
                let key = (cid, vdecl.name.clone());
                if let Some(ty) = explicit_ty {
                    let place = if constant {
                        InitAddress::Constant { ty, align }
                    } else {
                        InitAddress::Variable {
                            ty,
                            align,
                            id: None,
                        }
                    };
                    self.initializing.insert(key.clone(), place);
                }
                if constant {
                    // Container-level `const`: evaluate at comptime
                    if let Some(init_expr) = vdecl.init {
                        let parent = self.types.type_name(self.containers[cid.0 as usize].ty);
                        self.name_container(file, init_expr, format!("{parent}.{}", vdecl.name));
                        let cv = self.eval_comptime_with_target(
                            file,
                            cid,
                            &BTreeMap::new(),
                            init_expr,
                            explicit_ty,
                        )?;
                        let at = self.files[file.0 as usize].ast.expr(init_expr).span;
                        if self.init_holds_runtime(file, at, Some(&cv)) {
                            return None;
                        }
                        let final_ty = explicit_ty.unwrap_or(cv.ty);
                        let coerced = self.coerce_comptime(file, vdecl.span, cv, final_ty);
                        if let Some(&slot) = self.decl_const_slots.get(&key) {
                            self.heap.finish_const(slot, coerced.val.clone());
                            if let Some(id) = self.heap.const_global(slot) {
                                self.set_const_init(id, &coerced.val, file, vdecl.span);
                            }
                        }
                        // A container-level function alias names the original
                        // declaration after checking the initializer.
                        if let ComptimeVal::FnTemplate(mut key) = coerced.val {
                            key.signature = None;
                            return Some(DeclBinding::FnTemplate(key));
                        }
                        // The stated alignment is that of the declaration's
                        // object, which its address points to.
                        if let Some(a) = align
                            && let Some(slot) = self.decl_const_slot(cid, &vdecl.name, &coerced)
                        {
                            self.heap.set_align(slot, a);
                        }
                        return Some(DeclBinding::Comptime(coerced));
                    }
                }

                // Runtime global (`var`, `threadlocal var`, or `export const`).
                let Some(init_expr) = vdecl.init else {
                    self.err(file, vdecl.span, "variables must be initialized");
                    return None;
                };
                let (ty, init) = {
                    let cp = self.checkpoint();
                    self.comptime_stop = None;
                    let cv = self.eval_comptime_with_target(
                        file,
                        cid,
                        &BTreeMap::new(),
                        init_expr,
                        explicit_ty,
                    );
                    let at = self.files[file.0 as usize].ast.expr(init_expr).span;
                    if self.init_holds_runtime(file, at, cv.as_ref()) {
                        return None;
                    }
                    if cv.is_none() && !self.reported_since(cp) {
                        self.err_comptime_failed(
                            file,
                            at,
                            "unable to evaluate comptime expression",
                        );
                    }
                    let cv = cv?;
                    let ty = explicit_ty.unwrap_or(cv.ty);
                    if vdecl.is_const
                        && vdecl.linkage == LinkageKind::Export
                        && !vdecl.is_threadlocal
                        && matches!(self.types.get(ty), TypeKind::Fn(_))
                    {
                        if !self.check_export_type(file, vdecl.span, ty) {
                            return None;
                        }
                        let value = self.coerce_comptime(file, vdecl.span, cv, ty);
                        let target = self.export_definition(file, vdecl.span, &value.val)?;
                        let section = vdecl.linksection.and_then(|e| {
                            self.link_section((file, cid), &BTreeMap::new(), e, true)
                        });
                        self.register_export(
                            file,
                            vdecl.span,
                            target,
                            vdecl.name,
                            HirSymbolOptions {
                                section,
                                ..Default::default()
                            },
                        );
                        return Some(DeclBinding::Comptime(value));
                    }
                    if self.comptime_only(ty) {
                        if vdecl.is_const {
                            let name = self.types.type_name(ty);
                            self.err(file, vdecl.span, format!("unable to export type `{name}`"));
                        } else {
                            self.report_comptime_only_var(file, ty, at);
                        }
                        return None;
                    }
                    let coerced = self.coerce_comptime(file, vdecl.span, cv, ty);
                    let (bytes, relocs) = self.serialize_value(ty, &coerced.val, file, vdecl.span);
                    (ty, HirGlobalInit::Bytes { bytes, relocs })
                };
                let section = (vdecl.linksection)
                    .and_then(|e| self.link_section((file, cid), &BTreeMap::new(), e, false));
                let id = match self.initializing.get(&key) {
                    Some(InitAddress::Variable { id: Some(id), .. }) => *id,
                    _ => self.new_variable(file, &vdecl, ty, align),
                };
                let global = &mut self.hir_globals[id.0 as usize];
                global.init = init;
                global.sym.section = section;
                Some(DeclBinding::Global {
                    id,
                    ty,
                    is_const: vdecl.is_const,
                })
            }
        }
    }

    fn new_variable(
        &mut self,
        file: FileId,
        vdecl: &VarDecl,
        ty: TypeId,
        align: Option<u64>,
    ) -> GlobalId {
        let id = GlobalId(self.hir_globals.len() as u32);
        let is_extern = vdecl.linkage == LinkageKind::Extern;
        let is_exported = vdecl.linkage == LinkageKind::Export;
        let link_name = if is_extern || is_exported {
            vdecl.name.clone()
        } else {
            format!("__zig_g{}_{}", id.0, vdecl.name)
        };
        self.hir_globals.push(HirGlobal {
            id,
            name: vdecl.name.clone(),
            link_name,
            ty,
            is_const: vdecl.is_const,
            is_threadlocal: vdecl.is_threadlocal,
            is_extern,
            extern_lib: vdecl.extern_lib.clone(),
            is_exported,
            sym: Default::default(),
            is_anon: false,
            align,
            init: HirGlobalInit::Zero,
            file,
            span: vdecl.span,
        });
        id
    }

    fn global_place(&mut self, cid: ContainerId, name: &str) -> Option<DeclBinding> {
        if self.containers[cid.0 as usize].resolving.contains(name) {
            let key = (cid, name.into());
            if let Some(InitAddress::Variable { ty, align, id }) =
                self.initializing.get(&key).copied()
            {
                let id = match id {
                    Some(id) => id,
                    None => {
                        let container = &self.containers[cid.0 as usize];
                        let file = container.file;
                        let (decl, _) = *container.decls_by_name.get(name)?;
                        let DeclKind::Var(v) =
                            self.files[file.0 as usize].ast.decl(decl).kind.clone()
                        else {
                            return None;
                        };
                        let id = self.new_variable(file, &v, ty, align);
                        self.initializing.insert(
                            key,
                            InitAddress::Variable {
                                ty,
                                align,
                                id: Some(id),
                            },
                        );
                        id
                    }
                };
                let is_const = self.hir_globals[id.0 as usize].is_const;
                return Some(DeclBinding::Global { id, ty, is_const });
            }
        }
        self.resolve_container_decl(cid, name)
    }

    fn analyze_container_exports(&mut self, cid: ContainerId) {
        let file = self.containers[cid.0 as usize].file;
        let members = self.containers[cid.0 as usize].members.clone();
        for m in members {
            if let ContainerMember::Decl(did) = m {
                let decl = self.files[file.0 as usize].ast.decl(did).clone();
                match decl.kind {
                    DeclKind::Fn(f) if f.proto.linkage == LinkageKind::Export => {
                        let key = FnTemplateKey {
                            file,
                            container: cid,
                            decl: did,
                            signature: None,
                        };
                        let _ = self.instantiate_fn(&key, &[], CallSite::root(file, f.span));
                    }
                    DeclKind::Var(v) if v.linkage == LinkageKind::Export => {
                        let _ = self.resolve_container_decl(cid, &v.name);
                    }
                    _ => {}
                }
            }
        }
    }

    /// The files of the module rooted at `root`.
    fn main_module_files(&self, root: FileId) -> BTreeSet<FileId> {
        (0..self.files.len() as u32)
            .map(FileId)
            .filter(|&f| self.module_root_of(f) == root)
            .collect()
    }

    /// The root file of `file`'s module.
    pub(crate) fn module_root_of(&self, file: FileId) -> FileId {
        self.config.file_modules.get(&file).copied().unwrap_or(file)
    }

    /// Each test of `cid` joins the suite under its fully qualified name, as
    /// Zig names it: `<namespace>.test.<name>`, `<namespace>.decltest.<name>`
    /// or `<namespace>.test_<i>` for the i-th unnamed one, which a filter
    /// does not select.
    fn analyze_container_tests(&mut self, cid: ContainerId) {
        let file = self.containers[cid.0 as usize].file;
        let ns = self.types.type_name(self.containers[cid.0 as usize].ty);
        let members = self.containers[cid.0 as usize].members.clone();
        let mut unnamed = 0;
        for m in &members {
            if let ContainerMember::Test(td) = m {
                let fqn = match &td.name {
                    Some(n) if td.is_decltest => format!("{ns}.decltest.{n}"),
                    Some(n) => format!("{ns}.test.{n}"),
                    None => {
                        unnamed += 1;
                        format!("{ns}.test_{}", unnamed - 1)
                    }
                };
                if let Some(ref flt) = self.config.test_filter
                    && td.name.is_some()
                    && !fqn.contains(flt.as_str())
                {
                    continue;
                }
                let tname = td
                    .name
                    .clone()
                    .unwrap_or_else(|| format!("test_{}", unnamed - 1));
                self.branch_scope(|s| s.analyze_test_decl(file, cid, tname, fqn, td.body, td.span));
            }
        }
    }

    /// With a test runner as `root`, `builtin.test_functions` lists the
    /// suite, as Zig's compiler sets it once every test is analyzed.
    fn fill_test_functions(&mut self) {
        if self.config.main_module.is_none() {
            return;
        }
        let Some(&builtin) = self.config.named_modules.get("builtin") else {
            return;
        };
        let Some(gi) =
            (self.hir_globals.iter()).position(|g| g.file == builtin && g.name == "test_functions")
        else {
            return;
        };
        let (file, span, slice_ty) = {
            let g = &self.hir_globals[gi];
            (g.file, g.span, g.ty)
        };
        let test_fn_ty = match self.types.get(slice_ty) {
            TypeKind::Pointer(p) if p.size == PtrSize::Slice => p.child,
            _ => return,
        };
        let TypeKind::Struct(info) = self.types.get(test_fn_ty).clone() else {
            return;
        };
        let mut vals = Vec::new();
        for t in self.hir_tests.clone() {
            let mut fields = Vec::new();
            for f in &info.fields {
                let v = match f.name.as_str() {
                    "name" => {
                        let lit = self.string_literal(t.fqn.clone().into_bytes());
                        self.coerce_comptime(file, span, lit, f.ty).val
                    }
                    "func" => ComptimeVal::Ptr(ComptimePtr::Fn(t.fn_id)),
                    _ => ComptimeVal::Undef,
                };
                fields.push(v);
            }
            vals.push(ComptimeVal::Struct(fields));
        }
        let arr_ty = self.types.intern_array(vals.len() as u64, test_fn_ty, None);
        let val = ComptimeVal::Slice {
            len: vals.len(),
            ptr: ComptimePtr::Const {
                val: Box::new(ComptimeVal::Array(vals)),
                ty: arr_ty,
            },
        };
        let (bytes, relocs) = self.serialize_value(slice_ty, &val, file, span);
        self.hir_globals[gi].init = HirGlobalInit::Bytes { bytes, relocs };
    }

    fn analyze_test_decl(
        &mut self,
        file: FileId,
        cid: ContainerId,
        name: String,
        fqn: String,
        body_expr: ExprId,
        span: Span,
    ) {
        let fn_id = FnId(self.hir_fns.len() as u32);
        let ret_ty = self
            .types
            .intern_error_union(TypeId::ANYERROR, TypeId::VOID);
        let link_name = format!("__zig_test_{}", fn_id.0);
        self.hir_fns.push(HirFn {
            id: fn_id,
            name: name.clone(),
            link_name,
            is_exported: false,
            sym: Default::default(),
            align: None,
            is_noinline: false,
            is_varargs: false,
            callconv: CallConvKind::Auto,
            stack_align: None,
            params: Vec::new(),
            ret: ret_ty,
            locals: Vec::new(),
            body: HirBlock {
                label: None,
                stmts: Vec::new(),
                result: None,
                ty: TypeId::VOID,
                span,
            },
            file,
            span,
        });
        let hir_fn = body::analyze_body_expr(
            self,
            fn_id,
            file,
            cid,
            &[],
            &BTreeMap::new(),
            ret_ty,
            body_expr,
            span,
        );
        self.hir_fns[fn_id.0 as usize] = hir_fn;
        self.hir_tests.push(HirTest { name, fqn, fn_id });
    }

    fn field_uses_open_decl(&self, cid: ContainerId) -> bool {
        let owner = &self.containers[cid.0 as usize];
        if owner.fields_resolved || owner.resolving.is_empty() {
            return false;
        }
        let ast = &self.files[owner.file.0 as usize].ast;
        let names: Vec<_> = owner.resolving.iter().map(String::as_str).collect();
        owner.members.iter().any(|m| match m {
            ContainerMember::Field(f) => f.ty.is_some_and(|e| ast.mentions(e, &names)),
            _ => false,
        })
    }

    /// The type of a function with prototype `proto`. A parameter declared
    /// `anytype` or whose type names an earlier parameter, and a return type
    /// that names a parameter, are [`TypeId::GENERIC`], as Zig decides them
    /// from the declaration alone. `!T` takes the inferred error set of the
    /// function `key`, unless it is generic.
    pub(crate) fn resolve_fn_proto_type(
        &mut self,
        file: FileId,
        cid: ContainerId,
        env: &EvalEnv,
        proto: &FnProto,
        key: Option<&FnTemplateKey>,
    ) -> Option<TypeId> {
        let names: Vec<String> = (proto.params.iter())
            .map(|p| p.name.clone().unwrap_or_default())
            .collect();
        let mut params = Vec::new();
        let mut comptime_params = 0u32;
        let mut noalias_params = 0u32;
        for (i, p) in proto.params.iter().enumerate() {
            let prior: Vec<&str> = names[..i].iter().map(String::as_str).collect();
            let pt = match p.ty {
                ParamType::Expr(e) if self.files[file.0 as usize].ast.mentions(e, &prior) => {
                    TypeId::GENERIC
                }
                ParamType::Expr(e) => self.eval_type_expr(file, cid, env, e)?,
                ParamType::Anytype => TypeId::GENERIC,
            };
            if i < 32 && p.is_comptime {
                comptime_params |= 1 << i;
            }
            if i < 32 && p.is_noalias {
                noalias_params |= 1 << i;
            }
            params.push(pt);
        }
        let all: Vec<&str> = names.iter().map(String::as_str).collect();
        // A function pointer field can take its own container by value
        // without requiring its layout to be resolved here.
        let generic = comptime_params != 0
            || params.iter().any(|&t| {
                let owner = key.is_none()
                    && self.types.container_id_of(t) == Some(cid)
                    && self.field_uses_open_decl(cid);
                !owner && self.comptime_only(t)
            });
        let inferred = match key {
            Some(k) if !generic && self.infers_error_set(file, proto.ret_ty) => {
                let args: Vec<_> = params.iter().map(|&t| (t, None)).collect();
                let memo = (k.clone(), params.iter().map(|&t| (t, None)).collect());
                Some(self.inferred_error_set(&memo, &args))
            }
            _ => None,
        };
        let ret = if self.files[file.0 as usize].ast.mentions(proto.ret_ty, &all)
            || generic && inferred.is_none() && self.infers_error_set(file, proto.ret_ty)
        {
            TypeId::GENERIC
        } else {
            self.eval_return_type(file, cid, env, proto.ret_ty, inferred)?
        };
        let (cc, stack_align) = if proto.is_inline {
            (CallConvKind::Inline, None)
        } else {
            self.eval_callconv(file, cid, env, proto.callconv, proto.linkage)?
        };
        Some(self.types.intern_fn(FnTypeInfo {
            params,
            ret,
            is_varargs: proto.is_varargs,
            callconv: cc,
            stack_align,
            comptime_params,
            noalias_params,
        }))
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
        match modifier {
            CallModifier::AlwaysInline => self.call_inline.insert((file, call), true),
            CallModifier::NeverInline => self.call_inline.insert((file, call), false),
            _ => None,
        };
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
        self.err(file, span, format!("expected type `{d}`, found `{s}`"));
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

    /// The type of `&f`: `*const fn ...`, aligned as `f` declares.
    pub fn fn_ptr_type(&mut self, fid: FnId) -> TypeId {
        let child = self.instance_fn_type(fid);
        self.types.place_ptr(
            child,
            PlaceAttrs {
                is_const: true,
                align: self.hir_fns[fid.0 as usize].align,
                ..Default::default()
            },
        )
    }

    fn extern_fn_ptr_type(&mut self, id: ExternFnId, child: TypeId) -> TypeId {
        self.types.place_ptr(
            child,
            PlaceAttrs {
                is_const: true,
                align: self.hir_extern_fns[id.0 as usize].align,
                ..Default::default()
            },
        )
    }

    /// The function type of instance `fid`.
    pub fn instance_fn_type(&mut self, fid: FnId) -> TypeId {
        // The run-time parameters are those of the template with no bound value.
        let noalias_params = self.fn_origins.get(&fid).map_or(0, |(key, bound)| {
            let DeclKind::Fn(d) = &self.files[key.file.0 as usize].ast.decl(key.decl).kind else {
                return 0;
            };
            (d.proto.params.iter().zip(bound))
                .filter(|(_, b)| b.is_none())
                .enumerate()
                .filter(|(i, (p, _))| *i < 32 && p.is_noalias)
                .fold(0, |m, (i, _)| m | 1 << i)
        });
        let f = &self.hir_fns[fid.0 as usize];
        let info = FnTypeInfo {
            params: f.params.iter().map(|&(_, t)| t).collect(),
            ret: f.ret,
            is_varargs: false,
            callconv: f.callconv,
            stack_align: f.stack_align,
            comptime_params: 0,
            noalias_params,
        };
        self.types.intern_fn(info)
    }

    /// Whether the function `key` is inline: declared `inline fn`, which
    /// AstGen spells `callconv(.@"inline")`, or with a calling convention
    /// that evaluates to `.@"inline"` where the function is declared.
    pub(crate) fn is_inline_fn(&mut self, key: &FnTemplateKey) -> bool {
        if let Some(&known) = self.inline_fns.get(key) {
            return known;
        }
        let DeclKind::Fn(fdecl) = &self.files[key.file.0 as usize].ast.decl(key.decl).kind else {
            return false;
        };
        let (keyword, cc_expr, linkage) = (
            fdecl.proto.is_inline,
            fdecl.proto.callconv,
            fdecl.proto.linkage,
        );
        let inline = keyword
            || cc_expr.is_some() && {
                let env = const_env(&self.containers[key.container.0 as usize].captured.clone());
                let cp = self.begin_speculation();
                let cc = self.eval_callconv(key.file, key.container, &env, cc_expr, linkage);
                let clean = !self.reported_since(cp);
                self.end_speculation(cp, false);
                clean && matches!(cc, Some((CallConvKind::Inline, _)))
            };
        self.inline_fns.insert(key.clone(), inline);
        inline
    }

    pub(crate) fn eval_callconv(
        &mut self,
        file: FileId,
        cid: ContainerId,
        env: &EvalEnv,
        cc_expr: Option<ExprId>,
        linkage: LinkageKind,
    ) -> Option<(CallConvKind, Option<u64>)> {
        let Some(e) = cc_expr else {
            let default = match linkage {
                LinkageKind::Extern | LinkageKind::Export => CallConvKind::C,
                _ => CallConvKind::Auto,
            };
            return Some((default, None));
        };
        // The operand is comptime, and its result type is
        // `std.builtin.CallingConvention`, where a decl literal such as
        // `.withStackAlign(.c, 16)` resolves.
        let cc_ty = self.std_builtin_type("CallingConvention");
        let span = self.files[file.0 as usize].ast.expr(e).span;
        let cv = self.full_comptime_scope(|s| s.eval_comptime_expr(file, cid, env, e, cc_ty))?;
        self.resolve_callconv(file, span, &cv)
    }

    /// The convention a `std.lang.CallingConvention` value selects, with
    /// its `incoming_stack_alignment`. As Zig's `funcCommon` and
    /// `callconvSupported`, a value not known at comptime, an alignment
    /// not a power of two, and a convention of another architecture or
    /// one the code generator does not lower are errors.
    pub(crate) fn resolve_callconv(
        &mut self,
        file: FileId,
        span: Span,
        cv: &TypedComptime,
    ) -> Option<(CallConvKind, Option<u64>)> {
        let Some(name) = self.tag_name(cv) else {
            if matches!(cv.val, ComptimeVal::RuntimeValue) {
                let note = vec![(
                    span,
                    String::from("calling convention must be comptime-known"),
                )];
                self.err_with_notes(file, span, "unable to resolve comptime value", note);
            }
            return None;
        };
        let align = match &cv.val {
            ComptimeVal::Union { payload, .. } => {
                let payload_ty = self.ti_field_ty(cv.ty, &name);
                payload_ty.and_then(|t| self.named_field(t, payload, "incoming_stack_alignment"))
            }
            _ => None,
        };
        let align = align.and_then(|a| match a {
            ComptimeVal::Optional(Some(v)) => v.as_int(),
            _ => None,
        });
        if let Some(a) = align.filter(|&a| a <= 0 || (a as u128).count_ones() != 1) {
            let msg =
                format!("calling convention incoming stack alignment '{a}' is not a power of two");
            self.err(file, span, msg);
            return None;
        }
        let target = self.config.target;
        if let Some(kind) = CallConvKind::from_zig_name(target, &name) {
            return Some((kind, align.map(|a| a as u64)));
        }
        let arch = match target {
            Target::Wasm32 | Target::Wasm32Wasi => "wasm32",
            Target::Wasm64 | Target::Wasm64Wasi => "wasm64",
            _ if target.is_aarch64() => "aarch64",
            _ => "x86_64",
        };
        let msg = match self.callconv_archs(file, span, cv, &name) {
            Some(archs) if !archs.iter().any(|a| a == arch) => {
                let list: Vec<String> = archs.iter().map(|a| format!("`{a}`")).collect();
                format!(
                    "calling convention `{name}` only available on architectures {}",
                    list.join(", ")
                )
            }
            _ => format!("calling convention `{name}` not supported by compiler backend `other`"),
        };
        self.err(file, span, msg);
        None
    }

    /// The architectures Zig allows the convention `name` on, as
    /// `std.Target.Cpu.Arch.fromCallingConvention` lists them: by the
    /// graph's `std` when it declares that function, and for the x86-64 and
    /// AArch64 conventions otherwise.
    fn callconv_archs(
        &mut self,
        file: FileId,
        span: Span,
        cv: &TypedComptime,
        name: &str,
    ) -> Option<Vec<String>> {
        if let Some(archs) = self.std_callconv_archs(file, span, cv) {
            return Some(archs);
        }
        let archs: &[&str] = match name {
            "auto" | "async" | "naked" | "inline" => return None,
            _ if name.starts_with("x86_64_") => &["x86_64"],
            _ if name.starts_with("aarch64_") => &["aarch64", "aarch64_be"],
            _ if name.starts_with("wasm_") => &["wasm32", "wasm64"],
            _ => return None,
        };
        Some(archs.iter().map(|a| String::from(*a)).collect())
    }

    fn std_callconv_archs(
        &mut self,
        file: FileId,
        span: Span,
        cv: &TypedComptime,
    ) -> Option<Vec<String>> {
        let ComptimeVal::Union { field_idx, .. } = cv.val else {
            return None;
        };
        let TypeKind::Union(u) = self.types.get(cv.ty) else {
            return None;
        };
        let tag = TypedComptime::new(u.tag_ty?, u.fields.get(field_idx)?.tag().clone());
        let std_file = *self.config.named_modules.get("std")?;
        let mut cid = self.ensure_file_container(std_file);
        for name in ["Target", "Cpu", "Arch"] {
            let DeclBinding::Comptime(v) = self.resolve_container_decl(cid, name)? else {
                return None;
            };
            cid = self.types.container_id_of(v.val.as_type()?)?;
        }
        let DeclBinding::FnTemplate(key) =
            self.resolve_container_decl(cid, "fromCallingConvention")?
        else {
            return None;
        };
        let archs = self.call_comptime_fn(&key, &[tag], CallSite::at(file, span))?;
        let arch_ty = self.list_elem_ty(archs.ty)?;
        let elems = self.seq_elems(&archs)?;
        (elems.into_iter())
            .map(|e| self.tag_name(&TypedComptime::new(arch_ty, e)))
            .collect()
    }

    /// The return type `ret_expr` names; `!T` takes the error set `inferred`.
    pub(crate) fn eval_return_type(
        &mut self,
        file: FileId,
        cid: ContainerId,
        env: &EvalEnv,
        ret_expr: ExprId,
        inferred: Option<TypeId>,
    ) -> Option<TypeId> {
        if let ExprKind::InferredErrorUnion(inner) =
            self.files[file.0 as usize].ast.expr(ret_expr).kind
        {
            let payload = self.eval_type_expr(file, cid, env, inner)?;
            let err = inferred.unwrap_or(TypeId::ANYERROR);
            return Some(self.types.intern_error_union(err, payload));
        }
        self.eval_type_expr(file, cid, env, ret_expr)
    }

    pub(crate) fn infers_error_set(&self, file: FileId, ret_expr: ExprId) -> bool {
        let kind = &self.files[file.0 as usize].ast.expr(ret_expr).kind;
        matches!(kind, ExprKind::InferredErrorUnion(_))
    }

    /// Instantiate (or reuse memoized) concrete runtime `FnId` for a function template.
    /// `arg_specs` carries `(arg_type, Option<comptime_val>)` for each call argument.
    pub fn instantiate_fn(
        &mut self,
        key: &FnTemplateKey,
        arg_specs: &[(TypeId, Option<TypedComptime>)],
        site: CallSite,
    ) -> Option<FnId> {
        // Zig abandons an analysis at its first error, so a failed unit
        // instantiates no function.
        if self.unit_failed == Some(true) {
            return None;
        }
        self.nested(site, |s| s.instantiate_fn_at(key, arg_specs, site))
    }

    /// The runtime function a template names when it takes no compile-time
    /// parameters and returns a run-time type, as Zig's `fnHasRuntimeBits`
    /// has it; a generic one names no runtime function.
    pub fn instantiate_concrete(&mut self, key: &FnTemplateKey, site: CallSite) -> Option<FnId> {
        let DeclKind::Fn(fdecl) = &self.files[key.file.0 as usize].ast.decl(key.decl).kind else {
            return None;
        };
        let names: Vec<_> = fdecl
            .proto
            .params
            .iter()
            .filter_map(|p| p.name.as_deref())
            .collect();
        if self.files[key.file.0 as usize]
            .ast
            .mentions(fdecl.proto.ret_ty, &names)
        {
            return None;
        }
        let params: Vec<_> = fdecl
            .proto
            .params
            .iter()
            .map(|p| (p.is_comptime, p.ty.clone()))
            .collect();
        let ret_ty = fdecl.proto.ret_ty;
        let env = BTreeMap::new();
        for (is_comptime, ty) in params {
            let ParamType::Expr(te) = ty else {
                return None;
            };
            let cp = self.checkpoint();
            let pty = self.eval_type_expr(key.file, key.container, &const_env(&env), te);
            self.rollback(cp);
            if is_comptime || pty.is_none_or(|t| self.comptime_only(t)) {
                return None;
            }
        }
        let cp = self.checkpoint();
        let ret = self.eval_type_expr(key.file, key.container, &const_env(&env), ret_ty);
        self.rollback(cp);
        if ret.is_some_and(|t| self.comptime_only(t)) {
            return None;
        }
        self.instantiate_fn(key, &[], site)
    }

    /// Runs `f`, a comptime call or an instantiation, one level deeper;
    /// past the bound [`fit_comptime_depth_to_stack`] sets it is an error,
    /// not a stack the compiler runs out of.
    pub fn nested<T>(
        &mut self,
        site: CallSite,
        f: impl FnOnce(&mut Self) -> Option<T>,
    ) -> Option<T> {
        if !self.enter_nested(site) {
            return None;
        }
        let r = f(self);
        self.leave_nested();
        r
    }

    /// Enters a call at `site` one level deeper, unless that is past the
    /// bound, which is reported.
    pub(crate) fn enter_nested(&mut self, site: CallSite) -> bool {
        let limit = COMPTIME_DEPTH.load(core::sync::atomic::Ordering::Relaxed);
        if self.comptime_depth >= limit {
            let msg = format!("comptime calls nest deeper than {limit} levels");
            self.err(site.file, site.span, msg);
            return false;
        }
        self.comptime_depth += 1;
        self.call_stack.push(site);
        true
    }

    pub(crate) fn leave_nested(&mut self) {
        self.call_stack.pop();
        self.comptime_depth -= 1;
    }

    /// Concrete slots of a coerced generic signature decide the argument
    /// and result types. Only the generic slots consult the declaration.
    fn signature_type(&self, key: &FnTemplateKey, param: Option<usize>) -> Option<TypeId> {
        let TypeKind::Fn(sig) = self.types.get(key.signature?) else {
            return None;
        };
        let ty = match param {
            Some(i) => *sig.params.get(i)?,
            None => sig.ret,
        };
        (ty != TypeId::GENERIC).then_some(ty)
    }

    fn instance_return_type(
        &mut self,
        key: &FnTemplateKey,
        env: &EvalEnv,
        ret: ExprId,
        inferred: Option<TypeId>,
    ) -> Option<TypeId> {
        self.signature_type(key, None)
            .or_else(|| self.eval_return_type(key.file, key.container, env, ret, inferred))
    }

    /// The receiver is addressed or dereferenced before wrapping the argument.
    fn receiver_type(&self, mut ty: TypeId) -> TypeId {
        while let TypeKind::Optional(payload) | TypeKind::ErrorUnion { payload, .. } =
            self.types.get(ty)
        {
            ty = *payload;
        }
        ty
    }

    /// The declared type of parameter `i` of `key`'s function in `env`, `None`
    /// for `anytype`. One that fails before any argument can decide it fails
    /// the function, as its declaration's type fails in Zig.
    pub(crate) fn declared_param_type(
        &mut self,
        key: &FnTemplateKey,
        proto: &FnProto,
        i: usize,
        env: &BTreeMap<String, TypedComptime>,
    ) -> Result<Option<TypeId>, ()> {
        if let Some(t) = self.signature_type(key, Some(i)) {
            return Ok(Some(t));
        }
        let ParamType::Expr(te) = proto.params[i].ty else {
            return Ok(None);
        };
        if let Some(t) = self.eval_type_expr(key.file, key.container, &const_env(env), te) {
            return Ok(Some(t));
        }
        let decided = !self.is_inline_fn(key)
            && (proto.params[..i].iter())
                .all(|q| !q.is_comptime && matches!(q.ty, ParamType::Expr(_)))
            && env
                .values()
                .all(|v| matches!(v.val, ComptimeVal::RuntimeValue));
        if decided {
            self.failed_fns.insert(key.clone());
        }
        Err(())
    }

    /// Whether `key`'s function failed for every argument; its use then
    /// fails the analysis unit without a report.
    pub(crate) fn fn_failed(&mut self, key: &FnTemplateKey) -> bool {
        let failed = self.failed_fns.contains(key);
        if failed {
            self.fail_transitively();
        }
        failed
    }

    /// The comptime bindings, the run-time parameters and the memo key of the
    /// instance of `key` that a call with `arg_specs` names.
    pub(crate) fn instance_params(
        &mut self,
        key: &FnTemplateKey,
        proto: &FnProto,
        arg_specs: &[(TypeId, Option<TypedComptime>)],
        site: CallSite,
    ) -> Option<InstanceParams> {
        let mut env: BTreeMap<String, TypedComptime> = BTreeMap::new();
        let mut runtime_params: Vec<(String, TypeId)> = Vec::new();
        let mut memo_key_args: Vec<(TypeId, Option<ComptimeKey>)> = Vec::new();
        if self.fn_failed(key) {
            return None;
        }
        for (i, p) in proto.params.iter().enumerate() {
            let pname = p.name.clone().unwrap_or_else(|| format!("__p{i}"));
            let spec = arg_specs.get(i);
            // The declared type, evaluated once; one that fails fails the instance.
            let declared = self.declared_param_type(key, proto, i, &env).ok()?;
            let p_is_type_param = declared.is_some_and(|t| self.comptime_only(t));
            if p.is_comptime || p_is_type_param {
                let expected = declared;
                let cv = match spec.and_then(|(_, c)| c.clone()) {
                    Some(c) => {
                        if let Some(et) = expected {
                            self.coerce_comptime(site.file, site.span, c, et)
                        } else {
                            c
                        }
                    }
                    None => {
                        self.err(
                            site.file,
                            site.span,
                            format!("comptime parameter `{pname}` requires a compile-time known argument"),
                        );
                        return None;
                    }
                };
                memo_key_args.push((cv.ty, Some(cv.val.to_key())));
                env.insert(pname, cv);
            } else {
                // An inline call keeps its comptime-known arguments comptime-known.
                if (site.inline || self.is_inline_fn(key))
                    && let Some(cv) = spec.and_then(|(_, c)| c.clone())
                {
                    memo_key_args.push((cv.ty, Some(cv.val.to_key())));
                    env.insert(pname, cv);
                    continue;
                }
                let pty = match declared {
                    None => {
                        let raw = spec.map(|(t, _)| *t).unwrap_or(TypeId::VOID);
                        if self.comptime_only(raw)
                            && let Some(cv) = spec.and_then(|(_, c)| c.clone())
                        {
                            memo_key_args.push((cv.ty, Some(cv.val.to_key())));
                            env.insert(pname, cv);
                            continue;
                        }
                        raw
                    }
                    Some(t) => t,
                };
                memo_key_args.push((pty, None));
                env.insert(
                    pname.clone(),
                    TypedComptime::new(pty, ComptimeVal::RuntimeValue),
                );
                runtime_params.push((pname, pty));
            }
        }

        Some((env, runtime_params, (key.clone(), memo_key_args)))
    }

    fn instantiate_fn_at(
        &mut self,
        key: &FnTemplateKey,
        arg_specs: &[(TypeId, Option<TypedComptime>)],
        site: CallSite,
    ) -> Option<FnId> {
        let decl = self.files[key.file.0 as usize].ast.decl(key.decl).clone();
        let DeclKind::Fn(fdecl) = decl.kind else {
            return None;
        };
        let proto = &fdecl.proto;
        // An exported function has no caller to bind a comptime parameter.
        let generic =
            (proto.params.iter()).any(|p| p.is_comptime || matches!(p.ty, ParamType::Anytype));
        if proto.linkage == LinkageKind::Export && generic {
            let env = const_env(&self.containers[key.container.0 as usize].captured.clone());
            let (cc, _) =
                self.eval_callconv(key.file, key.container, &env, proto.callconv, proto.linkage)?;
            if self.report_comptime_params(key.file, proto, cc) {
                return None;
            }
        }
        let (env, runtime_params, memo_key) = self.instance_params(key, proto, arg_specs, site)?;
        if let Some(&existing) = self.fn_memo.get(&memo_key) {
            return Some(existing);
        }

        let inferred = self.infers_error_set(key.file, proto.ret_ty);
        let inferred = inferred.then(|| self.inferred_error_set(&memo_key, arg_specs));
        let ret_ty = self
            .instance_return_type(key, &const_env(&env), proto.ret_ty, inferred)
            .unwrap_or(TypeId::VOID);

        let fn_align = (proto.align)
            .and_then(|e| self.resolve_align(key.file, key.container, &const_env(&env), e));
        let at = (key.file, key.container);
        let section =
            (proto.linksection).and_then(|e| self.link_section(at, &const_env(&env), e, true));
        let fn_id = FnId(self.hir_fns.len() as u32);
        let raw_name = proto
            .name
            .clone()
            .unwrap_or_else(|| format!("anon_{}", fn_id.0));
        let is_exported = proto.linkage == LinkageKind::Export;
        let (callconv, stack_align) = self.eval_callconv(
            key.file,
            key.container,
            &const_env(&env),
            proto.callconv,
            proto.linkage,
        )?;
        let sig: Vec<TypeId> = runtime_params.iter().map(|&(_, t)| t).collect();
        self.check_extern_signature(key.file, proto, &sig, ret_ty, callconv);
        let link_name = if is_exported {
            raw_name.clone()
        } else {
            format!("__zig_f{}_{}", fn_id.0, raw_name)
        };

        self.fn_memo.insert(memo_key, fn_id);
        let bound = (proto.params.iter().enumerate())
            .map(|(i, p)| {
                let pname = p.name.clone().unwrap_or_else(|| format!("__p{i}"));
                env.get(&pname)
                    .filter(|cv| !matches!(cv.val, ComptimeVal::RuntimeValue))
                    .cloned()
            })
            .collect();
        self.fn_origins.insert(fn_id, (key.clone(), bound));
        self.hir_fns.push(HirFn {
            id: fn_id,
            name: raw_name,
            link_name,
            is_exported,
            sym: HirSymbolOptions {
                section,
                ..Default::default()
            },
            align: fn_align,
            is_noinline: proto.is_noinline,
            is_varargs: proto.is_varargs,
            callconv,
            stack_align,
            params: runtime_params
                .iter()
                .enumerate()
                .map(|(i, (_, t))| (LocalId(i as u32), *t))
                .collect(),
            ret: ret_ty,
            locals: Vec::new(),
            body: HirBlock {
                label: None,
                stmts: Vec::new(),
                result: None,
                ty: ret_ty,
                span: fdecl.span,
            },
            file: key.file,
            span: fdecl.span,
        });

        self.fn_pending_bodies.push(PendingFnBody {
            fn_id,
            key: key.clone(),
            runtime_params,
            comptime_bindings: env,
            ret_ty,
            callers: self.call_stack.clone(),
        });
        self.body_queue_index
            .insert(fn_id, self.fn_pending_bodies.len() - 1);
        if let Some(set) = inferred.and_then(|t| self.inferred_sets.get_mut(&t)) {
            set.fn_id = Some(fn_id);
        }
        // As in Zig's `analyzeCall`, the parameter and return types are laid out.
        let sig: Vec<TypeId> = self.hir_fns[fn_id.0 as usize]
            .params
            .iter()
            .map(|&(_, t)| t)
            .collect();
        for ty in sig.into_iter().chain([ret_ty]) {
            self.ensure_type_laid_out(ty);
        }
        Some(fn_id)
    }

    /// Analyze a queued body under the calls that instantiated it, which an
    /// error inside it lists.
    fn analyze_fn_body(&mut self, pending: PendingFnBody) {
        let outer = core::mem::replace(&mut self.call_stack, pending.callers.clone());
        let stop = self.comptime_stop.take();
        let switches = core::mem::take(&mut self.comptime_switches);
        let blocks = core::mem::take(&mut self.comptime_blocks);
        let hint = self.container_name_hint.take();
        let inferred = self.open_inferred_set(pending.fn_id, pending.ret_ty);
        self.branch_scope(|s| s.analyze_fn_body_in(pending));
        self.close_inferred_set(inferred);
        self.comptime_stop = stop;
        (self.comptime_switches, self.comptime_blocks) = (switches, blocks);
        self.container_name_hint = hint;
        self.call_stack = outer;
    }

    /// Analyzes the body of `fn_id` now, ahead of its place in the queue,
    /// unless it has been.
    pub(crate) fn ensure_body_analyzed(&mut self, fn_id: FnId) {
        if let Some(&i) = self.body_queue_index.get(&fn_id)
            && self.bodies_done.insert(fn_id)
        {
            let pending = self.fn_pending_bodies[i].clone();
            self.analyze_fn_body(pending);
        }
    }

    /// Run `f` as an analysis unit with its own branch quota, as each of Zig's
    /// analyses of a declaration, a function body, a test or a comptime block has.
    fn branch_scope<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let outer = (
            self.eval_steps,
            self.eval_quota,
            self.unit_failed,
            self.unit,
        );
        (self.eval_steps, self.eval_quota) = (0, DEFAULT_EVAL_QUOTA);
        self.units_begun += 1;
        (self.unit_failed, self.unit) = (Some(false), self.units_begun);
        let r = self.full_comptime_scope(f);
        (
            self.eval_steps,
            self.eval_quota,
            self.unit_failed,
            self.unit,
        ) = outer;
        r
    }

    /// Run `f` in a comptime scope when `comptime`, else as runtime folding.
    pub fn comptime_scope<T>(&mut self, comptime: bool, f: impl FnOnce(&mut Self) -> T) -> T {
        let outer = core::mem::replace(&mut self.folding_runtime, !comptime);
        let r = f(self);
        self.folding_runtime = outer;
        r
    }

    /// A comptime scope that is evaluated in full even within an `@TypeOf`
    /// operand: a type, a comptime-known value, a `comptime` expression.
    pub fn full_comptime_scope<T>(&mut self, f: impl FnOnce(&mut Self) -> T) -> T {
        let typeof_operand = core::mem::take(&mut self.typeof_operand);
        let r = self.comptime_scope(true, f);
        self.typeof_operand = typeof_operand;
        r
    }

    fn analyze_fn_body_in(&mut self, pending: PendingFnBody) {
        let decl = self.files[pending.key.file.0 as usize]
            .ast
            .decl(pending.key.decl)
            .clone();
        let DeclKind::Fn(fdecl) = decl.kind else {
            return;
        };
        let Some(body_expr) = fdecl.body else {
            return;
        };
        let hir_fn = body::analyze_body_expr(
            self,
            pending.fn_id,
            pending.key.file,
            pending.key.container,
            &pending.runtime_params,
            &pending.comptime_bindings,
            pending.ret_ty,
            body_expr,
            fdecl.span,
        );
        self.hir_fns[pending.fn_id.0 as usize] = hir_fn;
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
    pub(crate) fn float_operand_type(
        &mut self,
        file: FileId,
        span: Span,
        name: &str,
        ty: Option<TypeId>,
    ) -> Result<Option<TypeId>, ()> {
        let Some(base) = ty.map(|t| self.types.opt_eu_base(t)) else {
            return Ok(None);
        };
        if self.types.is_float(self.types.scalar_type(base)) {
            return Ok(Some(base));
        }
        if matches!(name, "floor" | "ceil" | "trunc" | "round") {
            return Ok(None);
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

    /// The peer type of `peers`, whatever their order. Zig resolves all
    /// peers at once, so a many-item or C pointer joins pointers to arrays of
    /// any lengths; it is taken first, before two such pointers meet as a
    /// slice. Reports as [`Self::peer_type_at`] does.
    pub fn peer_types_at(&mut self, file: FileId, at: Span, peers: &[Peer]) -> TypeId {
        let many = |s: &Self, t: TypeId| matches!(s.types.get(t), TypeKind::Pointer(p) if matches!(p.size, PtrSize::Many | PtrSize::C));
        let (first, rest): (Vec<Peer>, Vec<Peer>) = peers.iter().partition(|p| many(self, p.0));
        let mut res: Peer = (TypeId::NORETURN, None);
        for p in first.into_iter().chain(rest) {
            let ty = self.peer_type_at(file, at, res, p);
            res = (ty, res.1.or(p.1).filter(|_| ty != TypeId::NORETURN));
        }
        res.0
    }

    /// The peer type of `a` and `b`. When no rule joins them, reports Zig's
    /// "incompatible types" at `at`, with a note at each peer's location
    /// known, and gives `a`'s type.
    pub fn peer_type_at(&mut self, file: FileId, at: Span, a: Peer, b: Peer) -> TypeId {
        self.peer_type_in(file, at, a, b, false)
    }

    /// `peer_type_at`, of the values of a destructuring when `elems`.
    pub fn peer_type_in(
        &mut self,
        file: FileId,
        at: Span,
        a: Peer,
        b: Peer,
        elems: bool,
    ) -> TypeId {
        if let Some(ty) = self.peer_join_in(a.0, b.0, elems) {
            return ty;
        }
        if let Some((sa, sb)) = self.tuple_pair(a.0, b.0) {
            for i in 0..sa.fields.len() {
                if self
                    .tuple_field_join((a.0, &sa), (b.0, &sb), i, elems)
                    .is_none()
                {
                    let fa = self.types.type_name(sa.fields[i].ty);
                    let fb = self.types.type_name(sb.fields[i].ty);
                    let note = (at, format!("incompatible types: `{fa}` and `{fb}`"));
                    let msg = format!("struct field `{i}` has conflicting types");
                    self.err_with_notes(file, at, &msg, vec![note]);
                    return a.0;
                }
            }
        }
        let (na, nb) = (self.types.type_name(a.0), self.types.type_name(b.0));
        let notes = [(a.1, &na), (b.1, &nb)]
            .into_iter()
            .filter_map(|(at, n)| Some((at?, format!("type `{n}` here"))))
            .collect();
        let msg = format!("incompatible types: `{na}` and `{nb}`");
        self.err_with_notes(file, at, &msg, notes);
        a.0
    }

    /// The type two integers of different types compare in, as Zig's
    /// `cmpNumeric`: one that holds both, signed and one bit wider than an
    /// unsigned operand when either is signed.
    pub fn int_cmp_type(&mut self, a: TypeId, b: TypeId) -> Option<TypeId> {
        let (Some((sa, ba)), Some((sb, bb))) = (self.types.int_info(a), self.types.int_info(b))
        else {
            return None;
        };
        if a == b {
            return None;
        }
        let signed = sa || sb;
        let bits = |s: bool, n: u16| n + u16::from(!s && signed);
        Some(
            self.types
                .intern_int(signed, bits(sa, ba).max(bits(sb, bb))),
        )
    }

    /// The peer type of `a` and `b` as Zig's `resolvePeerTypes` gives it;
    /// `None` when no rule joins them.
    pub fn peer_join(&mut self, a: TypeId, b: TypeId) -> Option<TypeId> {
        self.peer_join_in(a, b, false)
    }

    /// `peer_join` of a destructuring's values when `elems`: Zig stores
    /// each element into its own result.
    pub fn peer_join_in(&mut self, a: TypeId, b: TypeId, elems: bool) -> Option<TypeId> {
        if a == b {
            return Some(a);
        }
        if a == TypeId::NORETURN || a == TypeId::UNDEFINED {
            return Some(b);
        }
        if b == TypeId::NORETURN || b == TypeId::UNDEFINED {
            return Some(a);
        }
        if a == TypeId::COMPTIME_INT && (self.types.is_int(b) || self.types.is_float(b)) {
            return Some(b);
        }
        if b == TypeId::COMPTIME_INT && (self.types.is_int(a) || self.types.is_float(a)) {
            return Some(a);
        }
        if a == TypeId::COMPTIME_FLOAT && self.types.is_float(b) {
            return Some(b);
        }
        if b == TypeId::COMPTIME_FLOAT && self.types.is_float(a) {
            return Some(a);
        }
        if a == TypeId::ENUM_LITERAL
            && matches!(self.types.get(b), TypeKind::Enum(_) | TypeKind::Union(_))
        {
            return Some(b);
        }
        if b == TypeId::ENUM_LITERAL
            && matches!(self.types.get(a), TypeKind::Enum(_) | TypeKind::Union(_))
        {
            return Some(a);
        }
        // An enum joins a union whose tag type it is, as the union.
        let tagged_by = |s: &Self, u: TypeId, e: TypeId| {
            matches!(s.types.get(e), TypeKind::Enum(_))
                && matches!(s.types.get(u), TypeKind::Union(info) if info.tag_ty == Some(e))
        };
        if tagged_by(self, b, a) {
            return Some(b);
        }
        if tagged_by(self, a, b) {
            return Some(a);
        }
        // Error sets merge; an error set and a payload make an error union,
        // which holds any optional, as `E!?T`.
        let (ka, kb) = (self.types.get(a).clone(), self.types.get(b).clone());
        let is_set = |k: &TypeKind| matches!(k, TypeKind::ErrorSet(_) | TypeKind::AnyError);
        match (ka, kb) {
            (ka, kb) if is_set(&ka) && is_set(&kb) => return Some(self.merge_error_sets(a, b)),
            (ka, TypeKind::ErrorUnion { err, payload }) if is_set(&ka) => {
                let e = self.merge_error_sets(a, err);
                return Some(self.types.intern_error_union(e, payload));
            }
            (TypeKind::ErrorUnion { err, payload }, kb) if is_set(&kb) => {
                let e = self.merge_error_sets(err, b);
                return Some(self.types.intern_error_union(e, payload));
            }
            (ka, _) if is_set(&ka) => return Some(self.types.intern_error_union(a, b)),
            (_, kb) if is_set(&kb) => return Some(self.types.intern_error_union(b, a)),
            (TypeKind::ErrorUnion { err, payload }, kb) => {
                let (e, p) = match kb {
                    TypeKind::ErrorUnion {
                        err: eb,
                        payload: pb,
                    } => (self.merge_error_sets(err, eb), self.peer_join(payload, pb)?),
                    _ => (err, self.peer_join(payload, b)?),
                };
                return Some(self.types.intern_error_union(e, p));
            }
            (_, TypeKind::ErrorUnion { err, payload }) => {
                let p = self.peer_join(a, payload)?;
                return Some(self.types.intern_error_union(err, p));
            }
            _ => {}
        }
        // `null` + `T` -> `?T` (or if `T` is already `?U`, `?U`); a C pointer
        // takes `null` and an optional as it is (Sema.PeerResolveStrategy).
        if a == TypeId::NULL {
            return Some(
                if matches!(self.types.get(b), TypeKind::Optional(_)) || self.types.is_c_ptr(b) {
                    b
                } else {
                    self.types.intern_optional(b)
                },
            );
        }
        if b == TypeId::NULL {
            return Some(
                if matches!(self.types.get(a), TypeKind::Optional(_)) || self.types.is_c_ptr(a) {
                    a
                } else {
                    self.types.intern_optional(a)
                },
            );
        }
        match (self.types.get(a).clone(), self.types.get(b).clone()) {
            (TypeKind::Optional(inner), _) if self.types.is_c_ptr(b) => {
                return self.peer_join(inner, b);
            }
            (_, TypeKind::Optional(inner)) if self.types.is_c_ptr(a) => {
                return self.peer_join(a, inner);
            }
            _ => {}
        }
        // `?T` + `U` or `?U` -> `?peer(T, U)`
        if let TypeKind::Optional(inner) = self.types.get(a).clone() {
            let b_inner = match self.types.get(b) {
                TypeKind::Optional(c) => *c,
                _ => b,
            };
            let p = self.peer_join(inner, b_inner)?;
            return Some(self.types.intern_optional(p));
        }
        if let TypeKind::Optional(inner) = self.types.get(b).clone() {
            let p = self.peer_join(a, inner)?;
            return Some(self.types.intern_optional(p));
        }
        // Integer widening: two ints -> larger bit width (preferring signed if mixed).
        if let (Some((sa, ba)), Some((sb, bb))) = (self.types.int_info(a), self.types.int_info(b)) {
            if sa == sb {
                return Some(if ba >= bb { a } else { b });
            }
            let bits = ba.max(bb);
            return Some(self.types.intern_int(true, bits));
        }
        if let (Some(fa), Some(fb)) = (self.types.float_bits(a), self.types.float_bits(b)) {
            return Some(if fa >= fb { a } else { b });
        }
        // A float and an integer of at most its significand's precision.
        for (f, i) in [(a, b), (b, a)] {
            if let (Some(fbits), Some((signed, bits))) =
                (self.types.float_bits(f), self.types.int_info(i))
            {
                let significand = match fbits {
                    16 => 11,
                    32 => 24,
                    64 => 53,
                    80 => 64,
                    _ => 113,
                };
                return (bits - u16::from(signed) <= significand).then_some(f);
            }
        }
        for (ptr, other) in [(a, b), (b, a)] {
            if let TypeKind::Pointer(p) = self.types.get(ptr).clone() {
                if p.size == PtrSize::C
                    && (other == TypeId::COMPTIME_INT
                        || self.types.int_info(other).is_some_and(|(_, bits)| {
                            usize::from(bits) <= 8 * self.types.target.ptr_width_bytes()
                        }))
                {
                    return Some(ptr);
                }
                if p.size == PtrSize::One
                    && p.is_const
                    && matches!(self.types.get(other), TypeKind::Fn(_))
                    && self.in_memory(p.child, other, false)
                {
                    return Some(ptr);
                }
            }
        }
        // `*const [N:0]u8` + `*const [M:0]u8` or `[]const u8` -> `[]const u8`
        if let (TypeKind::Pointer(pa), TypeKind::Pointer(pb)) =
            (self.types.get(a).clone(), self.types.get(b).clone())
        {
            if let Some(t) = self.peer_tuple_ptr(&pa, &pb) {
                return Some(t);
            }
            if let Some(t) = self.peer_c_ptr(&pa, &pb) {
                return Some(t);
            }
            // Equal array types keep the length when only the pointers'
            // qualifiers or alignments differ.
            if pa.size == PtrSize::One
                && pb.size == PtrSize::One
                && pa.child != pb.child
                && let (TypeKind::Array(aa), TypeKind::Array(ab)) = (
                    self.types.get(pa.child).clone(),
                    self.types.get(pb.child).clone(),
                )
                && aa.child == ab.child
            {
                let sent = aa.sentinel.filter(|_| aa.sentinel == ab.sentinel);
                return Some(self.peer_slice(aa.child, &pa, &pb, sent));
            }
            // Slice + pointer to array -> slice.
            if pa.size == PtrSize::Slice {
                if pb.size == PtrSize::One {
                    if let TypeKind::Array(ab) = self.types.get(pb.child).clone()
                        && ab.child == pa.child
                    {
                        let sent = pa.sentinel.filter(|_| pa.sentinel == ab.sentinel);
                        return Some(self.peer_slice(pa.child, &pa, &pb, sent));
                    }
                } else if pb.size == PtrSize::Slice && pa.child == pb.child {
                    let sent = pa.sentinel.filter(|_| pa.sentinel == pb.sentinel);
                    return Some(self.peer_slice(pa.child, &pa, &pb, sent));
                }
            }
            if pb.size == PtrSize::Slice
                && pa.size == PtrSize::One
                && let TypeKind::Array(aa) = self.types.get(pa.child).clone()
                && aa.child == pb.child
            {
                let sent = pb.sentinel.filter(|_| pb.sentinel == aa.sentinel);
                return Some(self.peer_slice(pb.child, &pb, &pa, sent));
            }
            // A many-item pointer and a pointer to an array of its element.
            for (m, o) in [(&pa, &pb), (&pb, &pa)] {
                if m.size == PtrSize::Many
                    && o.size == PtrSize::One
                    && let TypeKind::Array(arr) = self.types.get(o.child)
                    && arr.child == m.child
                {
                    let sentinel = m.sentinel.filter(|_| m.sentinel == arr.sentinel);
                    let align = self.peer_ptr_align(m, o);
                    return Some(self.types.intern_ptr(PtrTypeInfo {
                        is_const: m.is_const || o.is_const,
                        is_volatile: m.is_volatile || o.is_volatile,
                        align,
                        sentinel,
                        ..*m
                    }));
                }
            }
            // Const widening on pointers of same child, size, and bit range.
            if pa.size == pb.size && pa.child == pb.child && pa.packed == pb.packed {
                let align = self.peer_ptr_align(&pa, &pb);
                return Some(self.types.intern_ptr(PtrTypeInfo {
                    align,
                    is_const: pa.is_const || pb.is_const,
                    is_volatile: pa.is_volatile || pb.is_volatile,
                    is_allowzero: pa.is_allowzero || pb.is_allowzero,
                    sentinel: if pa.sentinel == pb.sentinel {
                        pa.sentinel
                    } else {
                        None
                    },
                    ..pa
                }));
            }
            // Nested pointers can have different types with compatible
            // representations, including an explicit ABI alignment.
            if self.in_memory(a, b, false) {
                return Some(a);
            }
            if self.in_memory(b, a, false) {
                return Some(b);
            }
        }
        if let (TypeKind::Array(aa), TypeKind::Array(ab)) =
            (self.types.get(a).clone(), self.types.get(b).clone())
            && aa.len == ab.len
        {
            let child = if self.in_memory(aa.child, ab.child, false) {
                aa.child
            } else if self.in_memory(ab.child, aa.child, false) {
                ab.child
            } else {
                return None;
            };
            let sentinel = aa.sentinel.filter(|_| aa.sentinel == ab.sentinel);
            return Some(self.types.intern_array(aa.len, child, sentinel));
        }
        // A vector and a vector or array of its length: a vector of the
        // elements' peer type.
        let len_child = |k: &TypeKind| match k {
            TypeKind::Vector(v) => Some((true, u64::from(v.len), v.child)),
            TypeKind::Array(a) => Some((false, a.len, a.child)),
            _ => None,
        };
        if let (Some((va, la, ca)), Some((vb, lb, cb))) =
            (len_child(self.types.get(a)), len_child(self.types.get(b)))
            && (va || vb)
            && la == lb
            && let Ok(len) = u32::try_from(la)
        {
            let child = self.peer_join(ca, cb)?;
            return Some(self.types.intern_vector(len, child));
        }
        // A tuple supplies the length. Coercion checks each of its elements.
        for (seq, tuple) in [(a, b), (b, a)] {
            if let Some((_, len, _)) = len_child(self.types.get(seq))
                && matches!(self.types.get(tuple), TypeKind::Struct(s) if s.is_tuple)
                && let Some((n, _)) = self.tuple_array_like(tuple)
                && len == n
            {
                return Some(seq);
            }
        }
        // Tuples of as many fields, field by field.
        if let Some((sa, sb)) = self.tuple_pair(a, b) {
            let mut fields = Vec::with_capacity(sa.fields.len());
            for i in 0..sa.fields.len() {
                fields.push(self.tuple_field_join((a, &sa), (b, &sb), i, elems)?);
            }
            return Some(self.intern_tuple(fields));
        }
        None
    }

    /// The tuples `a` and `b` when they have as many fields.
    fn tuple_pair(&self, a: TypeId, b: TypeId) -> Option<(StructInfo, StructInfo)> {
        match (self.types.get(a), self.types.get(b)) {
            (TypeKind::Struct(sa), TypeKind::Struct(sb))
                if sa.is_tuple && sb.is_tuple && sa.fields.len() == sb.fields.len() =>
            {
                Some((sa.clone(), sb.clone()))
            }
            _ => None,
        }
    }

    /// Field `i` of the peer type of the tuples `a` and `b`. As Zig's
    /// `resolvePeerTypes`, a field's value joins only from a comptime-known
    /// tuple, so a comptime number field of a run-time tuple has no type to
    /// take, unless `elems`: a destructuring joins each field as a value.
    fn tuple_field_join(
        &mut self,
        (a, sa): (TypeId, &StructInfo),
        (b, sb): (TypeId, &StructInfo),
        i: usize,
        elems: bool,
    ) -> Option<StructFieldInfo> {
        let (fa, fb) = (&sa.fields[i], &sb.fields[i]);
        let key = |s: &Self, f: &StructFieldInfo| {
            (f.comptime_val_idx).map(|ci| s.comptime_defaults[ci].val.to_key())
        };
        if fa.ty == fb.ty && fa.is_comptime == fb.is_comptime && key(self, fa) == key(self, fb) {
            return Some(fa.clone());
        }
        let valueless = |s: &mut Self, t: TypeId, st: &StructInfo, f: &StructFieldInfo| {
            matches!(f.ty, TypeId::COMPTIME_INT | TypeId::COMPTIME_FLOAT)
                && !st.fields.iter().all(|f| f.is_comptime)
                && !s.comptime_only(t)
        };
        if fa.ty != fb.ty && !elems && (valueless(self, a, sa, fa) || valueless(self, b, sb, fb)) {
            return None;
        }
        let mut f = fa.clone();
        (f.ty, f.is_comptime, f.comptime_val_idx) = (self.peer_join(fa.ty, fb.ty)?, false, None);
        Some(f)
    }

    /// Coerce a `TypedComptime` value to target type `dst_ty` (handles `comptime_int`,
    /// `null` -> `?T`, `T` -> `?T`, `T` -> `E!T`, `E` -> `E!T`, `.lit` -> Enum/Union,
    /// `*[N]T` -> `[]T`, `*const [N:0]u8` -> `[]const u8`, array -> vector, etc.).
    /// The result and operation types of `@min` (`@max` when `is_max`) over
    /// operands of the given types and comptime values, as Zig refines them:
    /// the result type fits every value the result can take, the operation
    /// type every operand. `None` leaves floats to peer type resolution.
    pub fn min_max_types(
        &mut self,
        ops: &[(TypeId, Option<&ComptimeVal>)],
        is_max: bool,
    ) -> Option<(TypeId, TypeId)> {
        let mut len = None;
        let mut all: Option<(BigInt, BigInt)> = None;
        let mut res: Option<(BigInt, BigInt)> = None;
        let mut all_comptime_int = true;
        for &(ty, val) in ops {
            let elem = match self.types.get(ty) {
                TypeKind::Vector(v) => {
                    len = Some(v.len);
                    v.child
                }
                _ => ty,
            };
            let int = |v: &ComptimeVal| comptime_val::int_value(&self.types, v, elem);
            let known = match val {
                Some(ComptimeVal::Vector(es)) => {
                    let vs: Option<Vec<BigInt>> = es.iter().map(int).collect();
                    vs.and_then(|vs| Some((vs.iter().min()?.clone(), vs.iter().max()?.clone())))
                }
                Some(v) => int(v).map(|v| (v.clone(), v)),
                None => None,
            };
            let (lo, hi) = if elem == TypeId::COMPTIME_INT {
                known?
            } else {
                all_comptime_int = false;
                let (signed, bits) = self.types.int_info(elem)?;
                known.unwrap_or_else(|| BigInt::int_range(signed, bits))
            };
            all = Some(match all {
                None => (lo.clone(), hi.clone()),
                Some((al, ah)) => (al.min(lo.clone()), ah.max(hi.clone())),
            });
            res = Some(match res {
                None => (lo, hi),
                Some((rl, rh)) if is_max => (rl.max(lo), rh.max(hi)),
                Some((rl, rh)) => (rl.min(lo), rh.min(hi)),
            });
        }
        if all_comptime_int {
            return Some((TypeId::COMPTIME_INT, TypeId::COMPTIME_INT));
        }
        let ((rl, rh), (al, ah)) = (res?, all?);
        let mut fit = |lo: &BigInt, hi: &BigInt| {
            let (signed, bits) = comptime_val::int_fitting_range(lo, hi);
            let t = self.types.intern_int(signed, bits);
            len.map_or(t, |n| self.types.intern_vector(n, t))
        };
        Some((fit(&rl, &rh), fit(&al, &ah)))
    }

    /// Whether integer `v` of type `src_ty` is a value of `dst_ty`.
    pub fn int_value_fits(&self, v: i128, src_ty: TypeId, dst_ty: TypeId) -> bool {
        let Some((signed, bits)) = self.types.int_info(dst_ty) else {
            return true;
        };
        if v < 0 && self.types.int_info(src_ty) == Some((false, 128)) {
            return !signed && bits >= 128;
        }
        comptime_val::int_fits(v, signed, bits)
    }

    /// Reports `v` of type `src_ty` unless it is a value of `dst_ty`.
    pub fn check_int_fits(
        &mut self,
        file: FileId,
        span: Span,
        v: i128,
        src_ty: TypeId,
        dst_ty: TypeId,
    ) -> bool {
        if self.int_value_fits(v, src_ty, dst_ty) {
            return true;
        }
        let v = comptime_val::int_value(&self.types, &ComptimeVal::Int(v), src_ty)
            .unwrap_or_else(|| BigInt::from_i128(v));
        self.int_unrepresentable(file, span, dst_ty, &v);
        false
    }

    /// Reports that integer type `ty` cannot represent the integer `v`.
    pub(crate) fn int_unrepresentable(&mut self, file: FileId, span: Span, ty: TypeId, v: &BigInt) {
        let name = self.types.type_name(ty);
        self.err(
            file,
            span,
            format!("type `{name}` cannot represent integer value `{v}`"),
        );
    }

    /// The float `fv` as a value of integer type `ty`, as Zig's
    /// `intFromFloat`: reported when `ty` cannot hold its integer part, or,
    /// when `exact`, when it has a fractional part.
    pub fn int_from_float(
        &mut self,
        file: FileId,
        span: Span,
        fv: F128,
        ty: TypeId,
        exact: bool,
    ) -> Option<ComptimeVal> {
        let name = self.types.type_name(ty);
        let Some(int) = fv.to_big() else {
            let v = if fv.is_nan() { "NaN" } else { "Inf" };
            self.err(
                file,
                span,
                format!("float value {v} cannot be stored in integer type `{name}`"),
            );
            return None;
        };
        if exact && !fv.is_integral() {
            let msg = format!(
                "fractional component prevents float value `{fv}` from coercion to type `{name}`"
            );
            self.err(file, span, msg);
            return None;
        }
        let v = comptime_val::int_of_type(&self.types, &int, ty, false);
        if v.is_none() {
            let msg = format!("float value `{fv}` cannot be stored in integer type `{name}`");
            self.err(file, span, msg);
        }
        v
    }

    /// Integer literal `v` given integer type `ty`, reported when `ty` cannot
    /// represent it.
    pub fn int_lit(
        &mut self,
        file: FileId,
        span: Span,
        v: u128,
        ty: TypeId,
    ) -> Option<TypedComptime> {
        self.exact_int(file, span, BigInt::from_u128(v), ty)
    }

    /// The exact integer `v` as a value of integer type `ty`, reported when
    /// `ty` cannot represent it.
    pub fn exact_int(
        &mut self,
        file: FileId,
        span: Span,
        v: BigInt,
        ty: TypeId,
    ) -> Option<TypedComptime> {
        if let Some(cv) = comptime_val::int_of_type(&self.types, &v, ty, false) {
            return Some(TypedComptime::new(ty, cv));
        }
        self.int_unrepresentable(file, span, ty, &v);
        None
    }

    /// Reports that the integer `v` an operation gives is not a value of
    /// its type `ty`, Zig's comptime overflow error.
    pub(crate) fn int_overflow(&mut self, file: FileId, span: Span, ty: TypeId, v: &BigInt) {
        let name = self.types.type_name(ty);
        let msg = format!("overflow of integer type `{name}` with value `{v}`");
        self.err(file, span, msg);
    }

    /// Reports a comptime division or remainder by zero.
    pub(crate) fn div_by_zero(&mut self, file: FileId, span: Span) {
        self.err(file, span, "division by zero here causes illegal behavior");
    }

    /// The negative integer literal `-v` given result type `target`.
    pub fn neg_int_lit(
        &mut self,
        file: FileId,
        span: Span,
        v: BigInt,
        target: Option<TypeId>,
    ) -> Option<TypedComptime> {
        let ty = match target {
            Some(t) if self.types.int_info(t).is_some() => t,
            _ => TypeId::COMPTIME_INT,
        };
        self.exact_int(file, span, v.neg(), ty)
    }

    /// The value of the integer literal `expr`, of any width.
    pub fn int_lit_value(&self, file: FileId, expr: ExprId) -> Option<BigInt> {
        match &self.files[file.0 as usize].ast.expr(expr).kind {
            ExprKind::IntLit(v) => Some(BigInt::from_u128(*v)),
            ExprKind::BigIntLit(limbs) => Some(BigInt::from_limbs(limbs)),
            _ => None,
        }
    }

    /// `src` coerced to `payload`, the payload of the optional or error
    /// union `dst_ty`; a failure is a mismatch with `dst_ty`, as Zig's
    /// `coerceExtra` tries the payload without reporting.
    fn coerce_comptime_payload(
        &mut self,
        file: FileId,
        span: Span,
        src: TypedComptime,
        (payload, dst_ty): (TypeId, TypeId),
    ) -> TypedComptime {
        let (src_ty, cp) = (src.ty, self.checkpoint());
        let c = self.coerce_comptime(file, span, src, payload);
        if self.reported_since(cp) {
            self.rollback(cp);
            self.err_coercion(file, span, src_ty, dst_ty);
        }
        c
    }

    pub fn coerce_comptime(
        &mut self,
        file: FileId,
        span: Span,
        src: TypedComptime,
        dst_ty: TypeId,
    ) -> TypedComptime {
        if self.types.is_array_ptr(dst_ty)
            && let ComptimeVal::Slice { ptr, len } = &src.val
            && let Some(ty) = self.types.slice_array_ptr(src.ty, *len)
        {
            if !self.coercion_ok(ty, dst_ty, true) {
                self.err_coercion(file, span, src.ty, dst_ty);
                return TypedComptime::new(dst_ty, ComptimeVal::Undef);
            }
            return TypedComptime::new(dst_ty, ptr.clone().into_val());
        }
        self.note_error_flow(src.ty, dst_ty);
        if src.ty == dst_ty {
            return src;
        }
        if !self.ensure_layout_resolved(file, span, dst_ty, layout::LayoutReason::Coerce) {
            return TypedComptime::new(dst_ty, ComptimeVal::Undef);
        }
        let known = !matches!(src.val, ComptimeVal::RuntimeValue);
        if !self.coercion_ok(src.ty, dst_ty, known) {
            self.err_coercion(file, span, src.ty, dst_ty);
            return TypedComptime::new(dst_ty, ComptimeVal::Undef);
        }
        if matches!(src.val, ComptimeVal::Undef) && !self.wraps_payload(src.ty, dst_ty) {
            return TypedComptime::new(dst_ty, ComptimeVal::Undef);
        }
        if matches!(src.val, ComptimeVal::RuntimeValue) {
            return TypedComptime::new(dst_ty, ComptimeVal::RuntimeValue);
        }
        self.ensure_fields(dst_ty);
        match self.types.get(dst_ty).clone() {
            TypeKind::Fn(f) if f.is_generic(&self.types) => {
                if let ComptimeVal::FnTemplate(mut key) = src.val {
                    key.signature = Some(dst_ty);
                    return TypedComptime::new(dst_ty, ComptimeVal::FnTemplate(key));
                }
            }
            TypeKind::ComptimeInt => {
                let v = match src.val {
                    ComptimeVal::Float(fv) => self.int_from_float(file, span, fv, dst_ty, true),
                    _ => comptime_val::int_value(&self.types, &src.val, src.ty)
                        .map(ComptimeVal::from_big),
                };
                return TypedComptime::new(dst_ty, v.unwrap_or(ComptimeVal::Undef));
            }
            TypeKind::Int { signed, bits } => {
                if (bits > 128 || matches!(src.val, ComptimeVal::BigInt(_)))
                    && let Some(v) = comptime_val::int_value(&self.types, &src.val, src.ty)
                {
                    let types = &self.types;
                    let cv = comptime_val::int_of_type(types, &v, dst_ty, false);
                    let cv = cv.or_else(|| {
                        self.int_unrepresentable(file, span, dst_ty, &v);
                        comptime_val::int_of_type(&self.types, &v, dst_ty, true)
                    });
                    return TypedComptime::new(dst_ty, cv.unwrap_or(ComptimeVal::Undef));
                }
                if let ComptimeVal::Float(fv) = src.val {
                    let v = self.int_from_float(file, span, fv, dst_ty, true);
                    return TypedComptime::new(dst_ty, v.unwrap_or(ComptimeVal::Undef));
                }
                if let Some(iv) = src.val.as_int() {
                    self.check_int_fits(file, span, iv, src.ty, dst_ty);
                    return TypedComptime::new(
                        dst_ty,
                        ComptimeVal::Int(comptime_val::wrap_int(iv, signed, bits)),
                    );
                }
            }
            TypeKind::Float { .. } | TypeKind::ComptimeFloat => {
                let fmt = comptime_val::float_format(&self.types, dst_ty);
                // An integer or a typed float coerces only to a float holding
                // its value exactly; a `comptime_float` rounds.
                let int = comptime_val::int_value(&self.types, &src.val, src.ty);
                let typed = self.types.float_bits(src.ty).is_some();
                let converted = match (&src.val, int) {
                    (ComptimeVal::Float(fv), _) => {
                        let r = comptime_val::convert_float(&self.types, *fv, src.ty, dst_ty);
                        // Zig compares the value converted back by its bits.
                        let back = comptime_val::convert_float(&self.types, r, dst_ty, src.ty);
                        let lost = typed && back != *fv;
                        let text = if fv.is_nan() {
                            "nan".into()
                        } else {
                            fv.to_string()
                        };
                        Some((r, lost.then(|| format!("float value `{text}`"))))
                    }
                    (_, Some(v)) => {
                        let r = F128::from_big(&v, fmt);
                        let lost = r.to_big().as_ref() != Some(&v);
                        Some((r, lost.then(|| format!("integer value `{v}`"))))
                    }
                    _ => None,
                };
                if let Some((rounded, inexact)) = converted {
                    if let Some(value) = inexact {
                        let name = self.types.type_name(dst_ty);
                        self.err(
                            file,
                            span,
                            format!("type `{name}` cannot represent {value}"),
                        );
                    }
                    return TypedComptime::new(dst_ty, ComptimeVal::Float(rounded));
                }
            }
            TypeKind::Optional(inner) => {
                if self.optional_wraps_optional(dst_ty, src.ty) {
                    let inner_c = self.coerce_comptime_payload(file, span, src, (inner, dst_ty));
                    let some = ComptimeVal::Optional(Some(alloc::boxed::Box::new(inner_c.val)));
                    return TypedComptime::new(dst_ty, some);
                }
                if matches!(src.val, ComptimeVal::Null) {
                    return TypedComptime::new(dst_ty, ComptimeVal::Optional(None));
                }
                if let ComptimeVal::Optional(opt) = src.val {
                    let coerced = opt.map(|v| {
                        let inner_src_ty = match self.types.get(src.ty) {
                            TypeKind::Optional(c) => *c,
                            _ => src.ty,
                        };
                        alloc::boxed::Box::new(
                            self.coerce_comptime(
                                file,
                                span,
                                TypedComptime::new(inner_src_ty, *v),
                                inner,
                            )
                            .val,
                        )
                    });
                    return TypedComptime::new(dst_ty, ComptimeVal::Optional(coerced));
                }
                let inner_c = self.coerce_comptime_payload(file, span, src, (inner, dst_ty));
                return TypedComptime::new(
                    dst_ty,
                    ComptimeVal::Optional(Some(alloc::boxed::Box::new(inner_c.val))),
                );
            }
            TypeKind::ErrorUnion { payload, .. } => {
                if let ComptimeVal::Error(code) = src.val {
                    return TypedComptime::new(dst_ty, ComptimeVal::ErrorUnion(Err(code)));
                }
                if let ComptimeVal::ErrorUnion(res) = src.val {
                    // An error union converts to another only in memory.
                    if matches!(self.types.get(src.ty), TypeKind::ErrorUnion { .. })
                        && !self.in_memory(dst_ty, src.ty, false)
                    {
                        self.err_coercion(file, span, src.ty, dst_ty);
                        return TypedComptime::new(dst_ty, ComptimeVal::Undef);
                    }
                    let out = match res {
                        Ok(v) => {
                            let inner_src_ty = match self.types.get(src.ty) {
                                TypeKind::ErrorUnion { payload: p, .. } => *p,
                                _ => src.ty,
                            };
                            Ok(alloc::boxed::Box::new(
                                self.coerce_comptime(
                                    file,
                                    span,
                                    TypedComptime::new(inner_src_ty, *v),
                                    payload,
                                )
                                .val,
                            ))
                        }
                        Err(e) => Err(e),
                    };
                    return TypedComptime::new(dst_ty, ComptimeVal::ErrorUnion(out));
                }
                let inner_c = self.coerce_comptime_payload(file, span, src, (payload, dst_ty));
                return TypedComptime::new(
                    dst_ty,
                    ComptimeVal::ErrorUnion(Ok(alloc::boxed::Box::new(inner_c.val))),
                );
            }
            TypeKind::Enum(e) => {
                if let ComptimeVal::EnumLiteral(ref lit) = src.val {
                    if let Some(f) = e.fields.iter().find(|f| &f.name == lit) {
                        return TypedComptime::new(dst_ty, f.value().clone());
                    }
                    let name = self.types.type_name(dst_ty);
                    self.err(
                        file,
                        span,
                        format!("enum `{name}` has no member named `{lit}`"),
                    );
                    return TypedComptime::new(dst_ty, ComptimeVal::Undef);
                }
                if let ComptimeVal::Union { field_idx, .. } = src.val
                    && let Some(tag) = self.types.union_field_tag(src.ty, field_idx)
                {
                    return TypedComptime::new(dst_ty, tag.clone());
                }
            }
            TypeKind::Union(_)
                if matches!(
                    self.types.get(src.ty),
                    TypeKind::Enum(_) | TypeKind::EnumLiteral
                ) =>
            {
                let val = match self.enum_to_union(file, span, (src.ty, Some(&src.val)), dst_ty) {
                    enum_union::EnumToUnion::Field(idx) => ComptimeVal::Union {
                        field_idx: idx,
                        payload: Box::new(ComptimeVal::Void),
                    },
                    enum_union::EnumToUnion::Runtime => src.val,
                    enum_union::EnumToUnion::Invalid => ComptimeVal::Undef,
                };
                return TypedComptime::new(dst_ty, val);
            }
            TypeKind::Pointer(dp) => {
                if dp.size == PtrSize::Slice {
                    // Coerce `*[N]T` or `*const [N:0]u8` or `Bytes` to `[]T`.
                    match &src.val {
                        ComptimeVal::Int(addr) if self.types.is_array_ptr(src.ty) => {
                            let ptr = ComptimePtr::Address(*addr);
                            let len = self.array_ptr_len(src.ty, &ptr);
                            return TypedComptime::new(dst_ty, ComptimeVal::Slice { ptr, len });
                        }
                        ComptimeVal::Bytes(b) => {
                            return TypedComptime::new(
                                dst_ty,
                                ComptimeVal::Slice {
                                    ptr: ComptimePtr::Bytes {
                                        bytes: b.clone(),
                                        offset: 0,
                                        nul_terminated: true,
                                        within: None,
                                    },
                                    len: b.len(),
                                },
                            );
                        }
                        ComptimeVal::Ptr(p) => {
                            if let Some(s) = self.tuple_ptr_to_slice(file, span, src.ty, p, dst_ty)
                            {
                                return s;
                            }
                            let len = self.array_ptr_len(src.ty, p);
                            return TypedComptime::new(
                                dst_ty,
                                ComptimeVal::Slice {
                                    ptr: p.clone(),
                                    len,
                                },
                            );
                        }
                        ComptimeVal::Slice { ptr, len } => {
                            return TypedComptime::new(
                                dst_ty,
                                ComptimeVal::Slice {
                                    ptr: ptr.clone(),
                                    len: *len,
                                },
                            );
                        }
                        _ => {}
                    }
                } else if dp.size == PtrSize::One
                    && matches!(self.types.get(dp.child), TypeKind::Fn(_))
                {
                    // Function template / concrete fn -> `*const fn(...) ...`.
                    if let ComptimeVal::FnTemplate(ref key) = src.val {
                        if let Some(fid) = self.instantiate_concrete(key, CallSite::at(file, span))
                        {
                            return TypedComptime::new(
                                dst_ty,
                                ComptimeVal::Ptr(ComptimePtr::Fn(fid)),
                            );
                        }
                    } else if let ComptimeVal::FnConcrete(fid) = src.val {
                        return TypedComptime::new(dst_ty, ComptimeVal::Ptr(ComptimePtr::Fn(fid)));
                    } else if let ComptimeVal::ExternFn(eid) = src.val {
                        return TypedComptime::new(
                            dst_ty,
                            ComptimeVal::Ptr(ComptimePtr::ExternFn(eid)),
                        );
                    }
                } else if matches!(src.val, ComptimeVal::Ptr(_)) {
                    // Single-item pointer `*T` -> `*[1]T` or anonymous struct pointee coercion.
                    if dp.size == PtrSize::One
                        && let ComptimeVal::Ptr(ComptimePtr::Const { val, ty }) = src.val
                    {
                        if let TypeKind::Array(a) = self.types.get(dp.child).clone()
                            && a.len == 1
                            && ty == a.child
                        {
                            return TypedComptime::new(
                                dst_ty,
                                ComptimeVal::Ptr(ComptimePtr::Const {
                                    val: alloc::boxed::Box::new(ComptimeVal::Array(alloc::vec![
                                        *val
                                    ])),
                                    ty: dp.child,
                                }),
                            );
                        }
                        if ty != dp.child
                            && matches!(
                                self.types.get(dp.child),
                                TypeKind::Struct(_) | TypeKind::Union(_)
                            )
                        {
                            let coerced = self.coerce_comptime(
                                file,
                                span,
                                TypedComptime::new(ty, *val),
                                dp.child,
                            );
                            return TypedComptime::new(
                                dst_ty,
                                ComptimeVal::Ptr(ComptimePtr::Const {
                                    val: alloc::boxed::Box::new(coerced.val),
                                    ty: dp.child,
                                }),
                            );
                        }
                        return TypedComptime::new(
                            dst_ty,
                            ComptimeVal::Ptr(ComptimePtr::Const { val, ty }),
                        );
                    }
                    if let ComptimeVal::Ptr(ComptimePtr::Slot { slot, path, offset }) = &src.val
                        && let TypeKind::Pointer(sp) = self.types.get(src.ty)
                        && sp.size == PtrSize::One
                        && !matches!(self.types.get(sp.child), TypeKind::Array(_))
                        && let TypeKind::Array(a) = self.types.get(dp.child)
                        && (a.len, a.child) == (1, sp.child)
                    {
                        let mut path = path.clone();
                        path.push(comptime_val::ComptimePathStep::Single);
                        let ptr = ComptimePtr::Slot {
                            slot: *slot,
                            path,
                            offset: *offset,
                        };
                        return TypedComptime::new(dst_ty, ComptimeVal::Ptr(ptr));
                    }
                    return TypedComptime::new(dst_ty, src.val);
                }
            }
            TypeKind::Struct(dst_s) => {
                if let ComptimeVal::Struct(src_vals) = src.val {
                    if let Some(tcid) = dst_s.container_id {
                        self.ensure_container_fields(tcid);
                    }
                    self.ensure_struct_defaults(file, span, dst_ty);
                    let dst_s = match self.types.get(dst_ty).clone() {
                        TypeKind::Struct(s) => s,
                        _ => return TypedComptime::new(dst_ty, ComptimeVal::Struct(src_vals)),
                    };
                    let src_s = match self.types.get(src.ty).clone() {
                        TypeKind::Struct(s) => Some(s),
                        _ => None,
                    };
                    let mut out_vals = Vec::with_capacity(dst_s.fields.len());
                    for (di, df) in dst_s.fields.iter().enumerate() {
                        let matched = if let Some(ref ss) = src_s {
                            if let Some((si, sf)) = ss
                                .fields
                                .iter()
                                .enumerate()
                                .find(|(_, f)| f.name == df.name)
                            {
                                src_vals.get(si).map(|v| (sf.ty, v.clone()))
                            } else if ss.is_tuple || dst_s.is_tuple {
                                src_vals.get(di).map(|v| {
                                    let sty = ss.fields.get(di).map(|f| f.ty).unwrap_or(df.ty);
                                    (sty, v.clone())
                                })
                            } else {
                                None
                            }
                        } else {
                            src_vals.get(di).map(|v| (df.ty, v.clone()))
                        };
                        if let Some((sty, sv)) = matched {
                            let c = self.coerce_comptime(
                                file,
                                span,
                                TypedComptime::new(sty, sv),
                                df.ty,
                            );
                            if dst_s.is_tuple
                                && df.is_comptime
                                && let Some(ci) = df.comptime_val_idx
                                && self.comptime_defaults[ci].val.to_key() != c.val.to_key()
                            {
                                self.err(file, span, "value stored in comptime field does not match the default value of the field");
                            }
                            out_vals.push(c.val);
                        } else if let Some(ci) = df.comptime_val_idx {
                            out_vals.push(self.comptime_defaults[ci].val.clone());
                        } else {
                            if dst_s.is_tuple {
                                self.err(file, span, format!("missing tuple field: {di}"));
                            }
                            self.ensure_type_fields_deep(df.ty);
                            out_vals.push(comptime_val::default_undef_val(&self.types, df.ty));
                        }
                    }
                    return TypedComptime::new(dst_ty, ComptimeVal::Struct(out_vals));
                }
            }
            TypeKind::Array(a) => {
                if let ComptimeVal::Array(elems)
                | ComptimeVal::Struct(elems)
                | ComptimeVal::Vector(elems) = src.val
                {
                    let src_kind = self.types.get(src.ty).clone();
                    let coerced: Vec<ComptimeVal> = elems
                        .into_iter()
                        .enumerate()
                        .map(|(i, e)| {
                            let sty = match &src_kind {
                                TypeKind::Array(sa) => sa.child,
                                TypeKind::Vector(sv) => sv.child,
                                TypeKind::Struct(ss) => ss
                                    .fields
                                    .get(i)
                                    .map(|f| f.ty)
                                    .unwrap_or(TypeId::COMPTIME_INT),
                                _ => TypeId::COMPTIME_INT,
                            };
                            self.coerce_comptime(file, span, TypedComptime::new(sty, e), a.child)
                                .val
                        })
                        .collect();
                    return TypedComptime::new(dst_ty, ComptimeVal::Array(coerced));
                }
            }
            TypeKind::Vector(v) => {
                // A byte array's elements, as a vector holds them.
                let src_val = match src.val {
                    ComptimeVal::Bytes(b) => ComptimeVal::Array(
                        b.iter().map(|&x| ComptimeVal::Int(i128::from(x))).collect(),
                    ),
                    val => val,
                };
                if let ComptimeVal::Array(elems)
                | ComptimeVal::Struct(elems)
                | ComptimeVal::Vector(elems) = src_val
                {
                    let src_kind = self.types.get(src.ty).clone();
                    let coerced: Vec<ComptimeVal> = elems
                        .into_iter()
                        .enumerate()
                        .map(|(i, e)| {
                            let sty = match &src_kind {
                                TypeKind::Array(sa) => sa.child,
                                TypeKind::Vector(sv) => sv.child,
                                TypeKind::Struct(ss) => ss
                                    .fields
                                    .get(i)
                                    .map(|f| f.ty)
                                    .unwrap_or(TypeId::COMPTIME_INT),
                                _ => TypeId::COMPTIME_INT,
                            };
                            self.coerce_comptime(file, span, TypedComptime::new(sty, e), v.child)
                                .val
                        })
                        .collect();
                    return TypedComptime::new(dst_ty, ComptimeVal::Vector(coerced));
                }
                return TypedComptime::new(dst_ty, src_val);
            }
            _ => {}
        }
        TypedComptime::new(dst_ty, src.val)
    }

    /// The slice `dst_ty` of a pointer to a tuple: Zig coerces the tuple to
    /// an array of the slice's element type and points to that.
    fn tuple_ptr_to_slice(
        &mut self,
        file: FileId,
        span: Span,
        ptr_ty: TypeId,
        ptr: &ComptimePtr,
        dst_ty: TypeId,
    ) -> Option<TypedComptime> {
        let (TypeKind::Pointer(sp), TypeKind::Pointer(dp)) = (
            self.types.get(ptr_ty).clone(),
            self.types.get(dst_ty).clone(),
        ) else {
            return None;
        };
        if !matches!(self.types.get(sp.child), TypeKind::Struct(s) if s.is_tuple) {
            return None;
        }
        let val = match ptr {
            ComptimePtr::Const { val, .. } => (**val).clone(),
            ComptimePtr::Slot {
                slot,
                path,
                offset: 0,
            } => self.heap.read_path(&self.types, *slot, path)?,
            _ => return None,
        };
        let ComptimeVal::Struct(fields) = &val else {
            return None;
        };
        let len = fields.len();
        let arr_ty = self.types.intern_array(len as u64, dp.child, None);
        let arr = self.coerce_comptime(file, span, TypedComptime::new(sp.child, val), arr_ty);
        let ptr = ComptimePtr::Const {
            val: alloc::boxed::Box::new(arr.val),
            ty: arr_ty,
        };
        Some(TypedComptime::new(dst_ty, ComptimeVal::Slice { ptr, len }))
    }

    fn array_ptr_len(&self, ptr_ty: TypeId, ptr: &ComptimePtr) -> usize {
        if let TypeKind::Pointer(p) = self.types.get(ptr_ty)
            && let TypeKind::Array(a) = self.types.get(p.child)
        {
            return a.len as usize;
        }
        match ptr {
            ComptimePtr::Bytes { bytes, offset, .. } => bytes.len().saturating_sub(*offset),
            ComptimePtr::Const { val, .. } => match val.as_ref() {
                ComptimeVal::Bytes(b) => b.len(),
                ComptimeVal::Array(a) => a.len(),
                _ => 0,
            },
            ComptimePtr::Slot { slot, path, offset } => {
                match self.heap.read_path(&self.types, *slot, path) {
                    Some(ComptimeVal::Bytes(b)) => b.len().saturating_sub(*offset),
                    Some(ComptimeVal::Array(a)) => a.len().saturating_sub(*offset),
                    _ => 0,
                }
            }
            _ => 0,
        }
    }

    /// The constant slot that `&` of the constant `v` points into: one per
    /// type and value, as Zig interns an anonymous declaration. None for a
    /// value with no run-time representation.
    pub fn const_slot(&mut self, v: &TypedComptime) -> Option<u32> {
        let val = v.val.clone();
        self.const_representable(v)
            .then(|| self.heap.intern_const(v.ty, val))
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
        let key = (arr_ty, val.to_key());
        if let Some(&gid) = self.const_slice_globals.get(&key) {
            return gid;
        }
        let elems = self.extract_val_list(val).unwrap_or_default();
        let arr_val = ComptimeVal::Array(elems);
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
                    for f in s2.fields {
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
    pub fn resolve_import(&self, from_file: FileId, target: &str) -> Option<FileId> {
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
        None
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
