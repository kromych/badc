//! Multi-module semantic analysis, generic instantiation, and macro expansion for C3.

mod aliases;
mod builtins;
mod consts;
mod ct_check;
mod decl_cycles;
mod declarations;
mod eval;
mod expr;
mod extname;
mod featdef;
mod fold;
pub use featdef::is_builtin_feature;
mod generics;
mod initializers;
mod names;
mod non_null;
mod safety;
mod stmt;
mod tags;
mod types_resolve;
mod untyped_list;
mod validate;
mod validate_casts;
mod validate_contracts;
mod validate_flow;
mod validate_types;

use alloc::boxed::Box;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_codegen::target::Target;

use super::ast::{
    AliasDecl, Attribute, BitstructDecl, ContractClause, EnumDecl, FnDecl, InterfaceDecl,
    MacroDecl, ModuleFile, ModuleSection, StructDecl, TopDecl, TypeExpr, TypedefDecl, VarDecl,
};
use super::diag::{C3Error, Phase};
use super::hir::{
    EntryKind, ExternFnInfo, FaultId, FaultInfo, FnId, GlobalId, GlobalInit, IfaceImplEntry,
    LocalId, LocalInfo, TypedExpr, TypedExprKind, TypedFn, TypedGlobal, TypedProgram, TypedStmt,
    TypedStmtKind,
};
use super::span::Span;
use super::types::{
    ConstVal, InterfaceLayout, InterfaceMethodSig, TypeId, TypeTable, fnv1a_64_nonzero,
};
use consts::{ConstId, ProvisionalEnum, enum_has_values};
pub(crate) use tags::Tags;

/// A named input module unit fed to semantic analysis.
#[derive(Debug, Clone)]
pub struct SourceUnit {
    pub default_module: String,
    pub file_name: String,
    /// When true (auto-discovered imports during per-file `-c` emission), `@export`
    /// items are imported as external declarations instead of re-emitted.
    pub external_only: bool,
    /// A file of the standard library, bundled or under `--c3-stdlib`: its
    /// definitions are local to each unit and kept only when used.
    pub is_stdlib: bool,
    /// A `.c3i` interface file: its variables and bodiless functions declare
    /// definitions made elsewhere, under the names those definitions have.
    pub is_interface: bool,
    pub file: ModuleFile,
}

#[derive(Debug, Clone)]
pub(crate) struct FnSig {
    pub is_extern: bool,
    pub module: String,
    pub name: String,
    pub link_name: String,
    pub params: Vec<FnParamSig>,
    pub is_variadic: bool,
    pub ret: TypeId,
    pub is_exported: bool,
    pub is_external_linkage: bool,
    pub is_nostrip: bool,
    pub is_weak: bool,
    pub is_stdlib: bool,
    pub is_noreturn: bool,
    pub is_nodiscard: bool,
    pub is_maydiscard: bool,
    pub is_test: bool,
    /// `@init` and `@finalizer`: the priority, None for the default.
    pub init_priority: Option<Option<u32>>,
    pub finalizer_priority: Option<Option<u32>>,
    pub opt_returns: Option<Vec<FaultId>>,
    pub requires: Vec<ContractClause>,
}

#[derive(Debug, Clone)]
pub(crate) struct FnParamSig {
    pub name: Option<String>,
    pub ty: TypeId,
    pub default: Option<super::ast::Expr>,
    pub vararg_elem: Option<TypeId>,
    pub is_vararg_untyped: bool,
    pub nonnull: bool,
    pub inout_mode: super::ast::ParamInOutMode,
}

#[derive(Debug, Clone)]
pub(crate) struct GlobalInfo {
    pub id: GlobalId,
    pub name: String,
    pub link_name: String,
    pub section: Option<String>,
    pub ty: TypeId,
    pub is_const: bool,
    pub is_tlocal: bool,
    pub is_extern: bool,
    pub is_exported: bool,
    pub is_external_linkage: bool,
    pub is_nostrip: bool,
    pub is_weak: bool,
    pub is_stdlib: bool,
    pub qualified_name: String,
    pub source_file: u32,
    pub local: Option<crate::c3::hir::StaticLocal>,
    pub artificial: bool,
    /// The checked initializer of a constant, which constant expressions
    /// read its members from.
    pub const_init: Option<TypedExpr>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Visibility {
    Public,
    Private,
    Local,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum OperatorKind {
    Add,
    Sub,
    Mul,
    Div,
    Mod,
    BitAnd,
    BitOr,
    BitXor,
    Shl,
    Shr,
    Eq,
    Ne,
    Lt,
    Neg,
    BitNot,
    Index,
    IndexAssign,
    IndexRef,
    Len,
    AddAssign,
    SubAssign,
    MulAssign,
    DivAssign,
    ModAssign,
    BitAndAssign,
    BitOrAssign,
    BitXorAssign,
    ShlAssign,
    ShrAssign,
}

#[derive(Debug)]
pub(crate) struct CowBox<T: Clone>(alloc::rc::Rc<T>);

impl<T: Clone> CowBox<T> {
    pub(crate) fn wrap(val: T) -> Self {
        Self(alloc::rc::Rc::new(val))
    }
}

impl<T: Clone + Default> Default for CowBox<T> {
    fn default() -> Self {
        Self::wrap(T::default())
    }
}

impl<'a, T: Clone> IntoIterator for &'a CowBox<T>
where
    &'a T: IntoIterator,
{
    type Item = <&'a T as IntoIterator>::Item;
    type IntoIter = <&'a T as IntoIterator>::IntoIter;
    fn into_iter(self) -> Self::IntoIter {
        (&*self.0).into_iter()
    }
}

impl<T: Clone> Clone for CowBox<T> {
    fn clone(&self) -> Self {
        Self(alloc::rc::Rc::clone(&self.0))
    }
}

impl<T: Clone> core::ops::Deref for CowBox<T> {
    type Target = T;
    fn deref(&self) -> &Self::Target {
        &self.0
    }
}

impl<T: Clone> core::ops::DerefMut for CowBox<T> {
    fn deref_mut(&mut self) -> &mut Self::Target {
        alloc::rc::Rc::make_mut(&mut self.0)
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ModuleScopeInner {
    pub raw_imports: Vec<(String, bool, bool)>,
    pub imports: Vec<String>,
    pub public_imports: Vec<String>,
    pub types: BTreeMap<String, TypeId>,
    pub type_aliases: BTreeMap<String, usize>,
    pub consts: BTreeMap<String, ConstId>,
    pub faults: BTreeMap<String, FaultId>,
    pub globals: BTreeMap<String, GlobalId>,
    pub fns: BTreeMap<String, FnId>,
    /// Index of the declaration group until Pass 4 registers its signatures.
    pending_signatures: BTreeMap<String, usize>,
    pub macros: BTreeMap<String, MacroDecl>,
    pub fn_aliases: BTreeMap<String, (Vec<String>, Vec<super::ast::GenericArg>)>,
    pub expr_aliases: BTreeMap<String, super::ast::Expr>,
    pub item_vis: BTreeMap<String, (Visibility, usize)>,
    pub local_vis: BTreeSet<(usize, String)>,
    pub local_types: BTreeMap<(usize, String), TypeId>,
    pub local_consts: BTreeMap<(usize, String), ConstId>,
    pub local_globals: BTreeMap<(usize, String), GlobalId>,
    pub local_fns: BTreeMap<(usize, String), FnId>,
    pub local_macros: BTreeMap<(usize, String), MacroDecl>,
}

pub(crate) type ModuleScope = CowBox<ModuleScopeInner>;

impl ModuleScopeInner {
    /// Whether the module declares `name` as a function, macro, global,
    /// constant, type, or fault.
    pub(crate) fn declares(&self, name: &str) -> bool {
        self.fns.contains_key(name)
            || self.macros.contains_key(name)
            || self.globals.contains_key(name)
            || self.consts.contains_key(name)
            || self.types.contains_key(name)
            || self.type_aliases.contains_key(name)
            || self.pending_signatures.contains_key(name)
            || self.fn_aliases.contains_key(name)
            || self.expr_aliases.contains_key(name)
            || self.faults.contains_key(name)
    }
}

impl ModuleScope {
    fn new() -> Self {
        Self::new_inner()
    }

    fn new_inner() -> Self {
        CowBox::wrap(ModuleScopeInner {
            raw_imports: Vec::new(),
            imports: Vec::new(),
            public_imports: Vec::new(),
            types: BTreeMap::new(),
            type_aliases: BTreeMap::new(),
            consts: BTreeMap::new(),
            faults: BTreeMap::new(),
            globals: BTreeMap::new(),
            fns: BTreeMap::new(),
            pending_signatures: BTreeMap::new(),
            macros: BTreeMap::new(),
            fn_aliases: BTreeMap::new(),
            expr_aliases: BTreeMap::new(),
            item_vis: BTreeMap::new(),
            local_vis: BTreeSet::new(),
            local_types: BTreeMap::new(),
            local_consts: BTreeMap::new(),
            local_globals: BTreeMap::new(),
            local_fns: BTreeMap::new(),
            local_macros: BTreeMap::new(),
        })
    }
}

#[derive(Debug, Clone)]
pub(crate) struct GenericModuleTemplate {
    pub sections: Vec<(usize, ModuleSection)>,
}

#[derive(Debug, Clone)]
pub(crate) struct GenericItemTemplate {
    pub unit_idx: usize,
    pub generic_params: Vec<super::ast::GenericParam>,
    pub imports: Vec<super::ast::ImportDecl>,
    pub sec_attrs: Vec<Attribute>,
    pub decl: TopDecl,
    /// Each method: its unit, its section's attributes, and its declaration.
    pub methods: Vec<(usize, Vec<Attribute>, TopDecl)>,
}

/// Compile-time configuration for semantic analysis (`$feature` flags, `$embed` payloads, and line maps).
#[derive(Debug, Clone)]
pub struct SemaConfig {
    pub features: BTreeSet<String>,
    /// The features `-U` removes, which a derived `$featdef` may not be.
    pub removed_features: BTreeSet<String>,
    /// The `-D` options that set `features` also define C macros, so one
    /// naming no declared feature does not warn.
    pub defines_reach_c: bool,
    /// The `$featdef`s of library files the program does not load.
    pub library_feature_defs: Vec<super::ast::FeatDefDecl>,
    pub embedded_files: BTreeMap<String, Vec<u8>>,
    pub unit_line_maps: Vec<super::span::LineMap>,
    pub unit_sources: Vec<String>,
    /// Units explicitly supplied for separate object emission.
    pub object_units: core::ops::Range<usize>,
    /// The levels the `-W` options give the cataloged warnings.
    pub diag: crate::diag::Config,
    pub runtime_checks: bool,
    /// Select the optimized value of `$$COMPILER_OPT_LEVEL`.
    pub optimize: bool,
    /// UTC seconds since the Unix epoch for `$$DATE` and `$$TIME`.
    /// Absent an override, read the host clock once during analysis.
    pub translation_time: Option<i64>,
    pub compiler_rt_module: Option<String>,
}

impl Default for SemaConfig {
    fn default() -> Self {
        Self {
            features: BTreeSet::new(),
            removed_features: BTreeSet::new(),
            defines_reach_c: false,
            library_feature_defs: Vec::new(),
            embedded_files: BTreeMap::new(),
            unit_line_maps: Vec::new(),
            unit_sources: Vec::new(),
            object_units: 0..0,
            diag: crate::diag::Config::default(),
            runtime_checks: true,
            optimize: false,
            translation_time: None,
            compiler_rt_module: None,
        }
    }
}

/// Analyze one or more parsed C3 source units into a typed HIR program.
pub fn analyze_units(units: &[SourceUnit], target: Target) -> Result<TypedProgram, Vec<C3Error>> {
    analyze_units_with_config(units, target, &SemaConfig::default())
}

/// Analyze one or more parsed C3 source units with explicit feature flags and embedded files.
pub fn analyze_units_with_config(
    units: &[SourceUnit],
    target: Target,
    cfg: &SemaConfig,
) -> Result<TypedProgram, Vec<C3Error>> {
    analyze_units_with_warnings(units, target, cfg).0
}

/// Analyze the units, and return the cataloged warnings `cfg.diag` reports
/// whether or not analysis succeeds.
pub fn analyze_units_with_warnings(
    units: &[SourceUnit],
    target: Target,
    cfg: &SemaConfig,
) -> (
    Result<TypedProgram, Vec<C3Error>>,
    Vec<crate::diag::Diagnostic>,
) {
    analyze_for_lowering(units, target, cfg, &mut LoweringFacts::default())
}

/// Information needed by SSA lowering beyond the public single-program
/// HIR. Volatile operations have become ordinary dereferences, and separate
/// objects can each have their own main function.
#[derive(Default)]
pub(super) struct LoweringFacts {
    pub fixed_fns: BTreeSet<FnId>,
    pub fixed_initializer: bool,
    pub object_entries: BTreeMap<usize, (FnId, EntryKind)>,
}

pub(super) fn analyze_for_lowering(
    units: &[SourceUnit],
    target: Target,
    cfg: &SemaConfig,
    facts: &mut LoweringFacts,
) -> (
    Result<TypedProgram, Vec<C3Error>>,
    Vec<crate::diag::Diagnostic>,
) {
    let mut a = Analyzer::new(target, cfg);
    a.run(units);
    a.restore_const_check_errors();
    let warnings = a.diag.take();
    if a.errors.is_empty() {
        *facts = core::mem::take(&mut a.facts);
        (Ok(a.finish()), warnings)
    } else {
        (Err(a.errors), warnings)
    }
}

pub(crate) type MethodVisEntry = (String, Visibility, usize);
pub(crate) type MacroMethodEntry = (String, usize, MacroDecl);
/// A top-level `$assert` or `$error`, checked once the declarations are
/// resolved: its module, unit, and statement.
pub(crate) type PendingCtAssert = (String, usize, super::ast::TopDecl);
pub(crate) type PendingCtExpand = (
    String,
    usize,
    Vec<super::ast::ImportDecl>,
    Vec<Attribute>,
    super::ast::Expr,
    Span,
);
pub(crate) type FnCallMeta = (String, Vec<Option<String>>, Vec<Option<super::ast::Expr>>);

/// Only the operand itself inherits an enclosing write or address-of.
/// Expressions that compute its index or value are independent reads.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct OperandContext {
    writing: bool,
    address: bool,
    field_base: bool,
}

/// The declaration being initialized and the storage of any temporaries
/// it creates. Restored as a unit when the checker follows a reference.
#[derive(Clone, Copy, Default, Debug, PartialEq, Eq)]
struct InitializerContext {
    global: Option<GlobalId>,
    local: Option<LocalId>,
    static_storage: bool,
    constant: bool,
}

pub(crate) struct Analyzer {
    facts: LoweringFacts,
    pub(crate) target: Target,
    pub(crate) types: TypeTable,
    pub(crate) modules: CowBox<BTreeMap<String, ModuleScope>>,
    pub(crate) generic_templates: BTreeMap<String, GenericModuleTemplate>,
    pub(crate) generic_instances: CowBox<BTreeMap<String, String>>,
    pub(crate) generic_inst_mods: CowBox<BTreeSet<String>>,
    pub(crate) generic_items: BTreeMap<(String, String), GenericItemTemplate>,
    pub(crate) generic_item_instances: CowBox<BTreeMap<String, String>>,
    pub(crate) builtin_generic_items: BTreeMap<String, String>,
    pub(crate) generic_inst_origin: CowBox<BTreeMap<String, (String, usize)>>,
    /// Each instance's arguments in order: a type argument as its type and
    /// typeid, a value argument as its type and value.
    pub(crate) generic_inst_args: BTreeMap<String, Vec<(TypeId, ConstVal)>>,
    pub(crate) struct_direct_members: BTreeMap<TypeId, Vec<DirectMemberInfo>>,
    pub(crate) anon_sub_types: BTreeSet<TypeId>,
    pub(crate) faults: Vec<FaultInfo>,
    pub(crate) fn_sigs: Vec<FnSig>,
    /// Function requirements being checked, across nested calls.
    active_requires: Vec<FnId>,
    pub(crate) fn_links: BTreeMap<FnId, Vec<String>>,
    pub(crate) global_links: BTreeMap<GlobalId, Vec<String>>,
    pub(crate) extern_fns: Vec<ExternFnInfo>,
    pub(crate) methods: CowBox<BTreeMap<(TypeId, String), FnId>>,
    pub(crate) method_vis: CowBox<BTreeMap<(TypeId, String), MethodVisEntry>>,
    pub(crate) macro_methods: CowBox<BTreeMap<(TypeId, String), MacroMethodEntry>>,
    pub(crate) macro_units: BTreeMap<(String, String), usize>,
    /// Declaration-order method names per receiver `TypeId` (used by `T::methods`).
    pub(crate) method_order: CowBox<BTreeMap<TypeId, Vec<String>>>,
    /// Full parameter metadata (names, defaults, varargs) for interface methods.
    pub(crate) iface_method_params: BTreeMap<(TypeId, String), (String, Vec<FnParamSig>)>,
    /// `@tag("key", val)` attributes attached to functions and lambdas.
    pub(crate) fn_tags: CowBox<BTreeMap<FnId, Tags>>,
    /// Expanded `@tag("key", val)` attributes attached to struct/bitstruct fields.
    pub(crate) field_tags: BTreeMap<(TypeId, usize), Tags>,
    /// Concrete method declarations indexed by method name during Pass 3 (before Pass 4 registers
    /// all methods), so `$defined(T.copy)` in module-level consts sees declared methods on `T`.
    #[allow(clippy::type_complexity)]
    pub(crate) pending_pass2_methods:
        BTreeMap<String, Vec<(String, usize, Vec<Attribute>, TopDecl)>>,
    pending_signatures: Vec<Vec<declarations::PendingSignature>>,
    signature_states: BTreeMap<(usize, Span), declarations::SignatureState>,
    /// User-defined attribute macros (`attrmacro @Foo(x) = @cname(x), ...;`).
    pub(crate) attr_defs: BTreeMap<String, (String, super::ast::AttrDefDecl)>,
    pub(crate) operators: CowBox<BTreeMap<(TypeId, OperatorKind), Vec<FnId>>>,
    pub(crate) symmetric_ops: CowBox<BTreeMap<(TypeId, OperatorKind), Vec<FnId>>>,
    #[allow(clippy::type_complexity)]
    pub(crate) macro_operators:
        BTreeMap<(TypeId, OperatorKind, bool), Vec<(String, usize, MacroDecl)>>,
    pub(crate) globals: Vec<GlobalInfo>,
    pub(crate) global_inits: Vec<Option<GlobalInit>>,
    pub(crate) typed_fns: Vec<TypedFn>,
    pub(crate) pending_fn_bodies: Vec<(String, usize, FnId, FnDecl)>,
    pub(crate) pending_structs: Vec<TypeId>,
    /// The declarations of the structs, unions, and bitstructs whose layout
    /// is not computed yet, laid out on their first need.
    pub(crate) layout_decls: BTreeMap<TypeId, LayoutDecl>,
    seeded_structs: BTreeSet<(usize, Span)>,
    type_aliases: Vec<aliases::AliasState>,
    pending_alias_names: BTreeMap<String, usize>,
    /// The layouts being computed, with the name a cycle through them is
    /// reported by, taken when it is reported.
    pub(crate) layouts_in_progress: Vec<(TypeId, Span, Option<String>)>,
    /// Member types being inferred from expressions in unfinished layouts.
    fields_in_progress: Vec<ResolvingField>,
    pub(crate) all_resolved_structs: Vec<ResolvedStructRecord>,
    pub(crate) all_resolved_struct_tids: BTreeSet<TypeId>,
    pub(crate) const_table: consts::ConstTable,
    /// Whether a constant with an aggregate initializer may be evaluated:
    /// set once struct layouts are resolved.
    pub(crate) const_aggregates_open: bool,
    pub(crate) pending_interfaces: Vec<(String, usize, TypeId, InterfaceDecl)>,
    pub(crate) pending_ct_asserts: Vec<PendingCtAssert>,
    pub(crate) struct_interfaces: Vec<(String, usize, TypeId, Vec<TypeExpr>, Span)>,
    pub(crate) used_iface_impls: BTreeSet<(TypeId, TypeId)>,
    pub(crate) pending_ct_echos: Vec<(String, usize, super::ast::Expr, Span)>,
    pub(crate) pending_ct_expands: Vec<PendingCtExpand>,
    pub(crate) global_tags: BTreeMap<GlobalId, Tags>,
    pub(crate) local_tags: BTreeMap<super::hir::LocalId, Tags>,
    pub(crate) type_tags: BTreeMap<TypeId, Tags>,
    pub(crate) param_tags: BTreeMap<(FnId, usize), Tags>,
    pub(crate) fn_typeof_cache: BTreeMap<FnId, TypeId>,
    pub(crate) fn_type_origin: BTreeMap<TypeId, FnId>,
    pub(crate) iface_method_typeof_cache: BTreeMap<(TypeId, String), TypeId>,
    pub(crate) iface_method_type_origin: BTreeMap<TypeId, (TypeId, String)>,
    pub(crate) param_struct_cache: BTreeMap<u64, TypeId>,
    pub(crate) fn_type_param_names: BTreeMap<TypeId, Vec<String>>,
    pub(crate) pass4_complete: bool,
    pub(crate) pending_aliases: Vec<(String, usize, AliasDecl)>,
    pub(crate) pending_typedefs: Vec<TypeId>,
    pub(crate) pending_bitstructs: Vec<TypeId>,
    pub(crate) pending_consts: Vec<ConstId>,
    /// Exported constants and their explicit external names.
    pub(crate) exported_consts: Vec<(ConstId, Option<String>)>,
    /// What names each user type in its methods' external names.
    pub(crate) type_externs: BTreeMap<TypeId, extname::TypeExtern>,
    /// The `@cname` of each module that declares one.
    pub(crate) module_cnames: BTreeMap<String, String>,
    pub(crate) pending_globals: Vec<(String, usize, GlobalId, VarDecl)>,
    pub(crate) pending_enums: Vec<(String, usize, TypeId, EnumDecl)>,
    /// Enums laid out with provisional values.
    pub(crate) provisional_enums: Vec<ProvisionalEnum>,
    /// The enum laid out with checked values, and its members done.
    pub(crate) enum_layout_progress: Option<(TypeId, usize)>,
    /// Index of the first member read before its value was available.
    pub(crate) enum_forward_read: core::cell::Cell<Option<usize>>,
    pub(crate) entry_fn: Option<FnId>,
    pub(crate) entry_kind: EntryKind,
    pub(crate) errors: Vec<C3Error>,
    pub(crate) next_label_id: u32,
    pub(crate) next_lambda_id: u32,
    /// Active generic substitution map during generic instantiation.
    pub(crate) generic_type_env: BTreeMap<String, TypeId>,
    pub(crate) generic_const_env: BTreeMap<String, ConstVal>,
    pub(crate) generic_const_types: BTreeMap<String, TypeId>,
    /// True defining module for `@builtin` macros registered in `__prelude__`.
    pub(crate) prelude_macro_origin: BTreeMap<String, String>,
    /// Current module and source unit being analyzed.
    pub(crate) unit_files: Vec<String>,
    pub(crate) unit_line_maps: Vec<super::span::LineMap>,
    pub(crate) unit_sources: Vec<String>,
    pub(crate) diag: crate::diag::Sink,
    pub(crate) unit_external_only: Vec<bool>,
    pub(crate) object_units: core::ops::Range<usize>,
    pub(crate) stdlib_units: Vec<bool>,
    pub(crate) interface_units: Vec<bool>,
    pub(crate) runtime_checks: bool,
    optimize: bool,
    translation_time: i64,
    operand: OperandContext,
    pub(crate) cur_mod: String,
    pub(crate) cur_unit_idx: usize,
    /// Outermost macro call-site `(span, caller_module, caller_unit_idx)` so `$$LINE`/`$$FILE`/`$$MODULE`
    /// expand to the caller's location even through nested macro calls.
    pub(crate) macro_call_site: Option<(Span, String, usize)>,
    initializer: InitializerContext,
    /// Unlike the check context, this path spans nested declarations.
    resolving_globals: BTreeSet<GlobalId>,
    /// Generic instances whose declarations are not all registered yet.
    pub(crate) incomplete_modules: BTreeSet<String>,
    /// True while speculatively checking `$defined(...)` (allows method-name probes like `x.popcount`).
    pub(crate) in_defined_probe: bool,
    /// Function-local checking state.
    pub(crate) cur_fn_id: Option<FnId>,
    pub(crate) cur_fn_name: String,
    pub(crate) cur_fn_ret: TypeId,
    pub(crate) cur_fn_ensures: Vec<ContractClause>,
    pub(crate) cur_locals: Vec<LocalInfo>,
    /// Source offset of the statement being checked.
    pub(crate) cur_stmt_start: u32,
    /// Source offset of the end of each enclosing statement that opens a
    /// scope.
    pub(crate) scope_ends: Vec<u32>,
    pub(crate) scopes: Vec<BTreeMap<String, ScopeBinding>>,
    /// Compile-time constant values for function/block-local `const` declarations.
    pub(crate) local_const_vals: BTreeMap<LocalId, ConstVal>,
    /// Locals of optional type `T?` proven non-fault on the current control-flow path.
    pub(crate) unwrapped_opt_locals: BTreeMap<LocalId, TypeId>,
    pub(crate) loop_stack: Vec<LoopTarget>,
    pub(crate) macro_depth: u32,
    pub(crate) macro_limit_exceeded: bool,
    /// The types whose `@tag` values are being evaluated.
    pub(crate) tag_queries: BTreeSet<TypeId>,
    /// The parameter defaults (module, function, index) being checked.
    pub(crate) default_values: BTreeSet<(String, String, usize)>,
    pub(crate) generic_depth: u32,
    pub(crate) generic_limit_exceeded: bool,
    pub(crate) generic_infer_mod: Option<String>,
    /// The path aliases installed, which bounds a chain of them.
    pub(crate) path_aliases: usize,
    /// Hygienic `#expr` macro parameter frames.
    pub(crate) macro_expr_frames: Vec<BTreeMap<String, Option<MacroExprBinding>>>,
    /// Trailing `@body` macro blocks with caller scope, return, module, and owner-stack depths.
    pub(crate) macro_body_frames: Vec<MacroBodyFrame>,
    /// Variadic macro extra arguments (`$vaarg.len`, `$vaarg[i]`, `...$vaarg`).
    pub(crate) macro_va_frames: Vec<MacroVaFrame>,
    /// Active macro return targets so `return` anywhere inside a macro returns from the macro.
    pub(crate) macro_ret_stack: Vec<MacroReturnTarget>,
    /// The labels of the blocks a macro's `return` leaves.
    pub(crate) macro_exit_labels: BTreeSet<u32>,
    /// Active macro defining `(module_name, unit_idx)` stack for visibility checks inside macros.
    pub(crate) macro_owner_stack: Vec<(String, usize)>,
    /// Minimum visible `self.scopes` index per active macro body for lexical hygiene.
    pub(crate) macro_scope_floors: Vec<usize>,
    /// Active compile-time `$var` and `$Type` bindings (for `$for`/`$foreach` and macro `$` params).
    pub(crate) ct_var_env: BTreeMap<String, ConstVal>,
    pub(crate) ct_var_types: BTreeMap<String, TypeId>,
    pub(crate) ct_untyped_vars: BTreeSet<String>,
    pub(crate) ct_type_env: BTreeMap<String, TypeId>,
    /// Captured compile-time environments for lambdas emitted inside macros.
    pub(crate) lambda_ct_envs: BTreeMap<FnId, LambdaCtEnv>,
    /// Deduplication cache for macro-instantiated lambdas keyed by `(span.start, span.end, ct_key)`.
    pub(crate) lambda_cache: BTreeMap<(u32, u32, String), FnId>,
    /// Enabled `$feature(...)` flags and preloaded `$embed(...)` byte blobs.
    pub(crate) features: BTreeSet<String>,
    /// The features `-D` sets and those `-U` removes.
    pub(crate) given_features: BTreeSet<String>,
    pub(crate) removed_features: BTreeSet<String>,
    pub(crate) defines_reach_c: bool,
    /// The names `$featdef` declares, and the undeclared names already warned about.
    pub(crate) declared_features: BTreeSet<String>,
    pub(crate) warned_features: BTreeSet<String>,
    pub(crate) library_feature_defs: Vec<super::ast::FeatDefDecl>,
    pub(crate) embedded_files: BTreeMap<String, Vec<u8>>,
    pub(crate) compiler_rt_module: String,
    pub(crate) all_declared_modules: BTreeSet<String>,
    pub(crate) unit_imports: BTreeMap<String, BTreeMap<usize, Vec<validate::UnitImportEntry>>>,
    pub(crate) unit_module_aliases: BTreeMap<String, BTreeMap<usize, BTreeMap<String, String>>>,
    pub(crate) mustinit_types: BTreeSet<TypeId>,
    pub(crate) pure_fns: BTreeSet<FnId>,
    pub(crate) cur_fn_is_pure: bool,
    pub(crate) weak_globals: BTreeMap<(String, String), validate::Definition<TypeId>>,
    pub(crate) weak_consts: BTreeMap<(String, String), validate::Definition<bool>>,
    pub(crate) weak_fns: BTreeMap<(String, String), (FnId, Span, u32, bool)>,
    pub(crate) weak_type_aliases: BTreeMap<(String, String), (String, String)>,
    pub(crate) declared_mod_types: BTreeSet<(String, String)>,
    pub(crate) all_aliases: Vec<(String, usize, AliasDecl, Vec<Attribute>)>,
    pub(crate) pending_tag_value_checks: Vec<(String, usize, super::ast::Expr)>,
    pub(crate) fatal_errors: Vec<C3Error>,
    pub(crate) nopadding_types: BTreeSet<TypeId>,
    pub(crate) fam_struct_types: BTreeSet<TypeId>,
    pub(crate) validated_struct_tids: BTreeSet<TypeId>,
    pub(crate) pending_array_elem_checks: Vec<(usize, TypeId, Span, Option<u64>)>,
    pub(crate) struct_generic_method_fields: BTreeMap<TypeId, Vec<(String, Span)>>,
    pub(crate) in_top_level_ct_expand: bool,
    pub(crate) ct_expand_queried_types: BTreeSet<TypeId>,
    pub(crate) unresolved_typedef_ids: BTreeSet<TypeId>,
    pub(crate) pending_vector_elem_checks: Vec<(usize, TypeId, Span)>,
    pub(crate) pending_generic_doc_contracts: Vec<PendingGenericDocContract>,
    pub(crate) defer_stack: Vec<(usize, usize)>,
    pub(crate) cur_fn_is_naked: bool,
    pub(crate) cur_fn_param_locals: BTreeSet<LocalId>,
    pub(crate) in_inline_asm: bool,
    pub(crate) cur_fn_opt_returns: Option<Vec<FaultId>>,
    pub(crate) local_inout: BTreeMap<LocalId, super::ast::ParamInOutMode>,
    pub(crate) const_locals: BTreeSet<LocalId>,
    pub(crate) temp_stack_locals: BTreeSet<LocalId>,
    pub(crate) ct_uninit_vars: BTreeSet<String>,
    pub(crate) ct_uninit_types: BTreeSet<String>,
    pub(crate) macro_unbound_ellipsis_params: BTreeSet<String>,
    pub(crate) macro_unbound_frames: Vec<BTreeSet<String>>,
    pub(crate) macro_bound_frames: Vec<BTreeSet<String>>,
    pub(crate) fn_type_call_meta: BTreeMap<TypeId, FnCallMeta>,
    pub(crate) fn_raw_opt_returns: BTreeMap<FnId, (String, Vec<super::ast::Expr>)>,
    pub(crate) fn_format_attrs: BTreeMap<FnId, usize>,
    pub(crate) alias_opt_returns: BTreeMap<(String, String), Vec<super::ast::Expr>>,
    pub(crate) switch_nextcases: Vec<(u32, Vec<(TypedExpr, Span)>)>,
    pub(crate) in_unevaluated_context: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct PendingGenericDocContract {
    pub inst_mod: String,
    pub tenv: BTreeMap<String, TypeId>,
    pub cenv: BTreeMap<String, ConstVal>,
    pub ctenv: BTreeMap<String, TypeId>,
    pub docs: super::ast::DocContractSpec,
    /// A module contract must fold in its defining file. Item contracts
    /// can also depend on runtime parameters checked at the call.
    pub module_unit_idx: Option<usize>,
    pub call_span: Span,
    pub call_unit_idx: usize,
}

/// A declaration waiting for its layout or representation.
#[derive(Debug, Clone)]
pub(crate) struct LayoutDecl {
    pub module: String,
    pub unit: usize,
    pub env: Option<Box<consts::GenericEnv>>,
    pub decl: LayoutDeclKind,
}

struct ResolvingField {
    owner: TypeId,
    unit: usize,
    at: Span,
    name: String,
    previous: Vec<super::types::FieldLayout>,
}

#[derive(Debug, Clone)]
pub(crate) enum LayoutDeclKind {
    Struct(StructDecl),
    Bitstruct(BitstructDecl),
    Typedef(TypedefDecl),
}

#[derive(Debug, Clone)]
pub(crate) struct ResolvedStructRecord {
    pub mname: String,
    pub uidx: usize,
    pub tid: TypeId,
    pub decl: StructDecl,
    pub generic_type_env: BTreeMap<String, TypeId>,
    pub generic_const_env: BTreeMap<String, ConstVal>,
    pub generic_const_types: BTreeMap<String, TypeId>,
}

#[derive(Debug, Clone)]
pub(crate) struct LambdaCtEnv {
    pub vars: BTreeMap<String, ConstVal>,
    pub var_types: BTreeMap<String, TypeId>,
    pub untyped_vars: BTreeSet<String>,
    pub types: BTreeMap<String, TypeId>,
    pub uninit_vars: BTreeSet<String>,
    pub uninit_types: BTreeSet<String>,
    pub unbound_ellipsis_params: BTreeSet<String>,
    pub macro_depth: u32,
}

#[derive(Debug, Clone)]
pub(crate) struct MacroContextSnapshot {
    pub scopes: Vec<BTreeMap<String, ScopeBinding>>,
    pub scope_floors: Vec<usize>,
    pub expr_frames: Vec<BTreeMap<String, Option<MacroExprBinding>>>,
    pub ret_stack: Vec<MacroReturnTarget>,
    pub owner_stack: Vec<(String, usize)>,
}

#[derive(Debug, Clone)]
pub(crate) struct MacroExprBinding {
    pub expr: super::ast::Expr,
    /// The source text of `expr`, for `$stringify`.
    pub text: String,
    pub caller_scope_depth: usize,
    pub caller_ret_depth: usize,
    pub caller_owner_depth: usize,
    pub eval_mod: String,
    pub snapshot: Option<MacroContextSnapshot>,
}

/// The compile-time bindings saved on entry to a macro. A deferred
/// variadic argument needs these same bindings while it is checked.
#[derive(Debug, Clone, Default)]
pub(crate) struct MacroCtBindings {
    vars: BTreeMap<String, ConstVal>,
    var_types: BTreeMap<String, TypeId>,
    untyped_vars: BTreeSet<String>,
    types: BTreeMap<String, TypeId>,
    uninit_vars: BTreeSet<String>,
    uninit_types: BTreeSet<String>,
}

#[derive(Debug, Clone)]
pub(crate) struct MacroVaFrame {
    pub args: Vec<super::ast::Expr>,
    pub caller_ct: MacroCtBindings,
    pub caller_scope_depth: usize,
    pub caller_ret_depth: usize,
    pub caller_owner_depth: usize,
    pub caller_mod: String,
}

#[derive(Debug, Clone)]
pub(crate) struct MacroReturnTarget {
    pub exit_label: u32,
    pub expected_ty: Option<TypeId>,
    pub caller_hint: Option<TypeId>,
    pub result_local: Option<LocalId>,
    pub result_ty: Option<TypeId>,
    pub used_return: bool,
    pub ensures: Vec<ContractClause>,
    pub opt_returns: Option<Vec<FaultId>>,
    pub is_always_const: bool,
}

#[derive(Debug, Clone, Copy)]
pub(crate) enum ScopeBinding {
    Local(LocalId),
    StaticGlobal(GlobalId),
}

#[derive(Debug, Clone)]
pub(crate) struct LoopTarget {
    pub label: Option<String>,
    pub label_id: u32,
    pub is_switch: bool,
    pub is_break_only: bool,
    pub scrut_ty: Option<TypeId>,
}

impl Analyzer {
    fn with_initializer<T>(
        &mut self,
        context: InitializerContext,
        check: impl FnOnce(&mut Self) -> T,
    ) -> T {
        let saved = core::mem::replace(&mut self.initializer, context);
        let result = check(self);
        self.initializer = saved;
        result
    }

    fn new(target: Target, cfg: &SemaConfig) -> Self {
        let mut a = Self {
            facts: LoweringFacts::default(),
            target,
            types: TypeTable::new(target),
            modules: CowBox::default(),
            generic_templates: BTreeMap::new(),
            generic_instances: CowBox::default(),
            generic_inst_mods: CowBox::default(),
            generic_items: BTreeMap::new(),
            generic_item_instances: CowBox::default(),
            builtin_generic_items: BTreeMap::new(),
            generic_inst_origin: CowBox::default(),
            generic_inst_args: BTreeMap::new(),
            struct_direct_members: BTreeMap::new(),
            anon_sub_types: BTreeSet::new(),
            faults: Vec::new(),
            fn_sigs: Vec::new(),
            active_requires: Vec::new(),
            fn_links: BTreeMap::new(),
            global_links: BTreeMap::new(),
            extern_fns: Vec::new(),
            methods: CowBox::default(),
            method_vis: CowBox::default(),
            macro_methods: CowBox::default(),
            macro_units: BTreeMap::new(),
            method_order: CowBox::default(),
            iface_method_params: BTreeMap::new(),
            fn_tags: CowBox::default(),
            field_tags: BTreeMap::new(),
            pending_pass2_methods: BTreeMap::new(),
            pending_signatures: Vec::new(),
            signature_states: BTreeMap::new(),
            attr_defs: BTreeMap::new(),
            operators: CowBox::default(),
            symmetric_ops: CowBox::default(),
            macro_operators: BTreeMap::new(),
            globals: Vec::new(),
            global_inits: Vec::new(),
            typed_fns: Vec::new(),
            pending_fn_bodies: Vec::new(),
            pending_structs: Vec::new(),
            layout_decls: BTreeMap::new(),
            seeded_structs: BTreeSet::new(),
            type_aliases: Vec::new(),
            pending_alias_names: BTreeMap::new(),
            layouts_in_progress: Vec::new(),
            fields_in_progress: Vec::new(),
            all_resolved_structs: Vec::new(),
            all_resolved_struct_tids: BTreeSet::new(),
            const_table: consts::ConstTable::default(),
            const_aggregates_open: false,
            pending_interfaces: Vec::new(),
            pending_ct_asserts: Vec::new(),
            struct_interfaces: Vec::new(),
            used_iface_impls: BTreeSet::new(),
            pending_ct_echos: Vec::new(),
            pending_ct_expands: Vec::new(),
            global_tags: BTreeMap::new(),
            local_tags: BTreeMap::new(),
            type_tags: BTreeMap::new(),
            param_tags: BTreeMap::new(),
            fn_typeof_cache: BTreeMap::new(),
            fn_type_origin: BTreeMap::new(),
            iface_method_typeof_cache: BTreeMap::new(),
            iface_method_type_origin: BTreeMap::new(),
            param_struct_cache: BTreeMap::new(),
            fn_type_param_names: BTreeMap::new(),
            pass4_complete: false,
            pending_aliases: Vec::new(),
            pending_typedefs: Vec::new(),
            pending_bitstructs: Vec::new(),
            pending_consts: Vec::new(),
            exported_consts: Vec::new(),
            type_externs: BTreeMap::new(),
            module_cnames: BTreeMap::new(),
            pending_globals: Vec::new(),
            pending_enums: Vec::new(),
            provisional_enums: Vec::new(),
            enum_layout_progress: None,
            enum_forward_read: core::cell::Cell::new(None),
            entry_fn: None,
            entry_kind: EntryKind::None,
            errors: Vec::new(),
            next_label_id: 1,
            next_lambda_id: 1,
            generic_type_env: BTreeMap::new(),
            generic_const_env: BTreeMap::new(),
            generic_const_types: BTreeMap::new(),
            prelude_macro_origin: BTreeMap::new(),
            unit_files: Vec::new(),
            unit_line_maps: cfg.unit_line_maps.clone(),
            unit_sources: cfg.unit_sources.clone(),
            diag: crate::diag::Sink::new(cfg.diag.clone(), Default::default()),
            unit_external_only: Vec::new(),
            object_units: cfg.object_units.clone(),
            stdlib_units: Vec::new(),
            interface_units: Vec::new(),
            runtime_checks: cfg.runtime_checks,
            optimize: cfg.optimize,
            translation_time: cfg
                .translation_time
                .unwrap_or_else(crate::translation_time::default_translation_time),
            operand: OperandContext::default(),
            cur_mod: String::new(),
            cur_unit_idx: 0,
            macro_call_site: None,
            initializer: InitializerContext::default(),
            resolving_globals: BTreeSet::new(),
            incomplete_modules: BTreeSet::new(),
            in_defined_probe: false,
            cur_fn_id: None,
            cur_fn_name: String::new(),
            cur_fn_ret: TypeId::VOID,
            cur_fn_ensures: Vec::new(),
            cur_locals: Vec::new(),
            cur_stmt_start: 0,
            scope_ends: Vec::new(),
            scopes: Vec::new(),
            local_const_vals: BTreeMap::new(),
            unwrapped_opt_locals: BTreeMap::new(),
            loop_stack: Vec::new(),
            macro_depth: 0,
            macro_limit_exceeded: false,
            tag_queries: BTreeSet::new(),
            default_values: BTreeSet::new(),
            generic_depth: 0,
            generic_limit_exceeded: false,
            generic_infer_mod: None,
            path_aliases: 0,
            macro_expr_frames: Vec::new(),
            macro_body_frames: Vec::new(),
            macro_va_frames: Vec::new(),
            macro_ret_stack: Vec::new(),
            macro_exit_labels: BTreeSet::new(),
            macro_owner_stack: Vec::new(),
            macro_scope_floors: Vec::new(),
            ct_var_env: BTreeMap::new(),
            ct_var_types: BTreeMap::new(),
            ct_untyped_vars: BTreeSet::new(),
            ct_type_env: BTreeMap::new(),
            lambda_ct_envs: BTreeMap::new(),
            lambda_cache: BTreeMap::new(),
            features: cfg.features.clone(),
            given_features: cfg.features.clone(),
            removed_features: cfg.removed_features.clone(),
            defines_reach_c: cfg.defines_reach_c,
            declared_features: BTreeSet::new(),
            warned_features: BTreeSet::new(),
            library_feature_defs: cfg.library_feature_defs.clone(),
            embedded_files: cfg.embedded_files.clone(),
            compiler_rt_module: cfg
                .compiler_rt_module
                .clone()
                .unwrap_or_else(|| String::from("compiler_rt")),
            all_declared_modules: BTreeSet::new(),
            unit_imports: BTreeMap::new(),
            unit_module_aliases: BTreeMap::new(),
            mustinit_types: BTreeSet::new(),
            pure_fns: BTreeSet::new(),
            cur_fn_is_pure: false,
            weak_globals: BTreeMap::new(),
            weak_consts: BTreeMap::new(),
            weak_fns: BTreeMap::new(),
            weak_type_aliases: BTreeMap::new(),
            declared_mod_types: BTreeSet::new(),
            all_aliases: Vec::new(),
            pending_tag_value_checks: Vec::new(),
            fatal_errors: Vec::new(),
            nopadding_types: BTreeSet::new(),
            fam_struct_types: BTreeSet::new(),
            validated_struct_tids: BTreeSet::new(),
            pending_array_elem_checks: Vec::new(),
            struct_generic_method_fields: BTreeMap::new(),
            in_top_level_ct_expand: false,
            ct_expand_queried_types: BTreeSet::new(),
            unresolved_typedef_ids: BTreeSet::new(),
            pending_vector_elem_checks: Vec::new(),
            pending_generic_doc_contracts: Vec::new(),
            defer_stack: Vec::new(),
            cur_fn_is_naked: false,
            cur_fn_param_locals: BTreeSet::new(),
            in_inline_asm: false,
            cur_fn_opt_returns: None,
            local_inout: BTreeMap::new(),
            const_locals: BTreeSet::new(),
            temp_stack_locals: BTreeSet::new(),
            ct_uninit_vars: BTreeSet::new(),
            ct_uninit_types: BTreeSet::new(),
            macro_unbound_ellipsis_params: BTreeSet::new(),
            macro_unbound_frames: Vec::new(),
            macro_bound_frames: Vec::new(),
            fn_type_call_meta: BTreeMap::new(),
            fn_raw_opt_returns: BTreeMap::new(),
            fn_format_attrs: BTreeMap::new(),
            alias_opt_returns: BTreeMap::new(),
            switch_nextcases: Vec::new(),
            in_unevaluated_context: false,
        };
        a.seed_target_features(target);
        a.seed_builtin_aliases();
        a
    }

    fn seed_target_features(&mut self, target: Target) {
        if target.is_ilp32() {
            self.features.insert(String::from("ARCH_32_BIT"));
        } else {
            self.features.insert(String::from("ARCH_64_BIT"));
        }
        self.features.insert(String::from("LITTLE_ENDIAN"));
        self.features.insert(String::from("NATIVE_I128"));
        self.features.insert(String::from("NATIVE_F16"));
        if self.runtime_checks {
            self.features.insert(String::from("SAFE_MODE"));
        }
        self.features.insert(String::from("PRINT_PANIC"));
        if matches!(target, Target::Wasm32 | Target::Wasm64) && !self.features.contains("LIBC") {
            self.features.insert(String::from("NO_LIBC"));
        }
        if !self.features.contains("NO_LIBC") {
            self.features.insert(String::from("LIBC"));
        }
        match target {
            Target::ElfX64(_) | Target::WindowsX64 => {
                self.features.insert(String::from("X86_64"));
            }
            Target::MacOSAarch64 | Target::ElfAarch64(_) | Target::WindowsAarch64 => {
                self.features.insert(String::from("AARCH64"));
                self.features.insert(String::from("ARM64"));
            }
            Target::Wasm32 => {
                self.features.insert(String::from("WASM32"));
            }
            Target::Wasm32Wasi => {
                self.features.insert(String::from("WASM32"));
                self.features.insert(String::from("WASI"));
            }
            Target::Wasm64 => {
                self.features.insert(String::from("WASM64"));
            }
            Target::Wasm64Wasi => {
                self.features.insert(String::from("WASM64"));
                self.features.insert(String::from("WASI"));
            }
        }
        match target.binary_format() {
            crate::BinaryFormat::MachO => {
                self.features.insert(String::from("DARWIN"));
                self.features.insert(String::from("MACOS"));
                self.features.insert(String::from("POSIX"));
            }
            crate::BinaryFormat::Elf => {
                self.features.insert(String::from("LINUX"));
                self.features.insert(String::from("POSIX"));
            }
            crate::BinaryFormat::Pe => {
                self.features.insert(String::from("WIN32"));
            }
            crate::BinaryFormat::Wasm => {
                self.features.insert(String::from("WASM"));
            }
        }
    }

    pub(crate) fn expand_attrs(&self, attrs: &[Attribute]) -> Vec<Attribute> {
        let mut out = Vec::with_capacity(attrs.len());
        self.expand_attrs_rec(attrs, 0, &mut out);
        out
    }

    fn expand_attrs_rec(&self, attrs: &[Attribute], depth: u8, out: &mut Vec<Attribute>) {
        if depth > 8 {
            out.extend(attrs.iter().cloned());
            return;
        }
        for a in attrs {
            if let Some((module, ad)) = self.attr_defs.get(&a.name) {
                let mut subst: BTreeMap<&str, &super::ast::Expr> = BTreeMap::new();
                for (p, arg) in ad.params.iter().zip(a.args.iter()) {
                    subst.insert(p.as_str(), arg);
                }
                let mut body_expanded = Vec::with_capacity(ad.body.len());
                for ba in &ad.body {
                    let args = ba
                        .args
                        .iter()
                        .map(|e| subst_attr_expr(e, &subst, (module, self.modules.get(module))))
                        .collect();
                    body_expanded.push(Attribute {
                        name: ba.name.clone(),
                        args,
                        span: a.span,
                    });
                }
                self.expand_attrs_rec(&body_expanded, depth + 1, out);
            } else {
                out.push(a.clone());
            }
        }
    }

    pub(crate) fn attrs_enabled(&mut self, attrs: &[Attribute]) -> bool {
        self.decl_attrs_enabled(attrs, false)
    }

    fn check_pending_ct_asserts(&mut self) {
        let asserts = core::mem::take(&mut self.pending_ct_asserts);
        let saved_mod = self.cur_mod.clone();
        let saved_unit = self.cur_unit_idx;
        for (mname, uidx, d) in asserts {
            self.cur_mod = mname;
            self.cur_unit_idx = uidx;
            if let super::ast::TopDecl::CtAssert {
                cond,
                msg,
                args,
                span,
            } = &d
            {
                self.check_ct_assert(cond.as_ref(), msg.as_ref(), args, *span);
            }
        }
        let echos = core::mem::take(&mut self.pending_ct_echos);
        for (mname, uidx, expr, _span) in echos {
            self.cur_mod = mname;
            self.cur_unit_idx = uidx;
            self.check_ct_echo(&expr);
        }
        self.cur_mod = saved_mod;
        self.cur_unit_idx = saved_unit;
    }

    fn expand_pending_ct_expands(
        &mut self,
        concrete_sections: &mut Vec<(usize, String, ModuleSection)>,
    ) {
        // Generated declarations can add further expansions. Keep the
        // ancestry of each one, so a recursive expansion is diagnosed
        // without bounding valid chains or rejecting independent repeats.
        let mut parents: Vec<(Option<usize>, Vec<u8>, Span)> = Vec::new();
        let mut pending: Vec<_> = self
            .pending_ct_expands
            .drain(..)
            .map(|e| (None, e))
            .collect();
        while !pending.is_empty() {
            'expand: for (parent, (mname, uidx, imports, attrs, expr, span)) in
                core::mem::take(&mut pending)
            {
                self.cur_mod = mname.clone();
                self.cur_unit_idx = uidx;
                self.in_top_level_ct_expand = true;
                let expand_res = self.eval_const_expr(&expr);
                self.in_top_level_ct_expand = false;
                let Some(ConstVal::String(bytes)) = expand_res else {
                    self.err(span, "$expand requires a compile-time string");
                    continue;
                };
                let mut ancestor: Option<usize> = parent;
                while let Some(index) = ancestor {
                    let (previous, source, root) = &parents[index];
                    if *source == bytes {
                        self.err(*root, "Recursive top-level $expand.");
                        continue 'expand;
                    }
                    ancestor = *previous;
                }
                let Ok(src) = core::str::from_utf8(&bytes) else {
                    self.err(span, "$expand string is not valid UTF-8");
                    continue;
                };
                match super::parser::parse_top_decls_snippet(src) {
                    Ok(decls) => {
                        let synth = ModuleSection {
                            name: Vec::new(),
                            generic_params: Vec::new(),
                            attrs,
                            doc_contracts: None,
                            imports,
                            decls,
                            span,
                        };
                        self.register_section_pass1(&mname, &synth);
                        if !self.pending_ct_expands.is_empty() {
                            let index = parents.len();
                            let root = parent.map_or(span, |index| parents[index].2);
                            parents.push((parent, bytes, root));
                            pending.extend(
                                self.pending_ct_expands.drain(..).map(|e| (Some(index), e)),
                            );
                        }
                        concrete_sections.push((uidx, mname, synth));
                    }
                    Err(perrs) => {
                        for mut pe in perrs {
                            pe.span = span;
                            self.errors.push(pe);
                        }
                    }
                }
            }
            self.attach_generic_item_methods(concrete_sections);
            self.index_pending_signatures(concrete_sections);
            self.resolve_pending_types_and_consts();
            pending.extend(self.pending_ct_expands.drain(..).map(|e| (None, e)));
        }
    }

    fn seed_builtin_aliases(&mut self) {
        // Fallbacks for builds without a standard library. The core string
        // module replaces them with its distinct types when loaded.
        let mut prelude = ModuleScope::new();
        prelude.types.insert(String::from("String"), TypeId::STRING);
        prelude
            .types
            .insert(String::from("ZString"), TypeId::CHAR_PTR);
        let wstr = self.types.make_ptr(TypeId::USHORT);
        prelude.types.insert(String::from("WString"), wstr);
        prelude
            .types
            .insert(String::from("Allocator"), TypeId::VOID_PTR);
        self.modules.insert(String::from("__prelude__"), prelude);
    }

    /// Macro bodies belong to the defining file. Deferred arguments restore
    /// the caller's owner stack while their own expressions are checked.
    fn diagnostic_unit(&self) -> usize {
        if self.macro_owner_stack.is_empty() {
            self.cur_unit_idx
        } else {
            self.eff_unit_idx()
        }
    }

    /// `file:line:col` of `span` in the current unit.
    pub(crate) fn source_position(&self, span: Span) -> String {
        let ui = self.diagnostic_unit();
        let file = self.unit_files.get(ui).map_or("", String::as_str);
        match self.unit_line_maps.get(ui) {
            Some(m) => {
                let lc = m.line_col(span.start);
                format!("{file}:{}:{}", lc.line, lc.col)
            }
            None => format!("{file}: offset {}", span.start),
        }
    }

    fn keep_current_frame(&mut self) {
        if let Some(id) = self.cur_fn_id {
            self.facts.fixed_fns.insert(id);
        }
        // Static local initializers are emitted by the global constructor.
        if self.initializer.static_storage || self.cur_fn_id.is_none() {
            self.facts.fixed_initializer = true;
        }
    }

    /// Whether unit `idx` is a file of the standard library.
    pub(crate) fn unit_is_stdlib(&self, idx: usize) -> bool {
        self.stdlib_units.get(idx).copied().unwrap_or(false)
    }

    pub(crate) fn err(&mut self, span: Span, msg: impl Into<String>) {
        self.err_in_unit(self.diagnostic_unit(), span, msg);
        if !self.macro_owner_stack.is_empty()
            && let Some((call, _, caller)) = self.macro_call_site
        {
            self.note_last(caller, call, "Macro called here.");
        }
    }

    fn err_in_unit(&mut self, unit: usize, span: Span, msg: impl Into<String>) {
        let mut e = C3Error::new(Phase::Sema, span, msg);
        if let Some(fname) = self.unit_files.get(unit)
            && !fname.is_empty()
        {
            e = e.with_file(fname.clone());
        }
        self.errors.push(e);
    }

    fn note_last(&mut self, unit: usize, span: Span, message: &str) {
        let Some(map) = self.unit_line_maps.get(unit) else {
            return;
        };
        let file = self.unit_files.get(unit).map_or("", String::as_str);
        let src = self.unit_sources.get(unit).map_or("", String::as_str);
        let (loc, source_line) = super::diag::locate(span, file, src, map);
        self.errors.last_mut().unwrap().note = Some(Box::new(crate::diag::Note {
            loc: Some(loc),
            text: String::from(message),
            source_line,
        }));
    }

    /// Reports the cataloged warning `code` at `span` in the current unit, at
    /// the level the `-W` options give it.
    pub(crate) fn warn(&mut self, code: crate::diag::Code, span: Span, msg: impl Into<String>) {
        let ui = self.diagnostic_unit();
        let file = self.unit_files.get(ui).map_or("", String::as_str);
        let source = self.unit_sources.get(ui).map_or("", String::as_str);
        let Some(map) = self.unit_line_maps.get(ui) else {
            self.diag.emit(code, None, msg);
            return;
        };
        let (loc, line) = super::diag::locate(span, file, source, map);
        self.diag.emit_with_source(code, Some(loc), msg, line);
    }

    pub(crate) fn alloc_static_const_global(&mut self, ty: TypeId, init: GlobalInit) -> GlobalId {
        let gid = GlobalId(self.globals.len() as u32);
        let name = format!("__c3_const_tmp_{}", gid.0);
        self.globals.push(GlobalInfo {
            section: None,
            id: gid,
            name: name.clone(),
            link_name: name,
            ty,
            is_const: true,
            is_tlocal: false,
            is_extern: false,
            is_exported: false,
            is_external_linkage: false,
            is_nostrip: false,
            is_weak: false,
            is_stdlib: self.unit_is_stdlib(self.cur_unit_idx),
            qualified_name: String::new(),
            source_file: self.cur_unit_idx as u32,
            local: None,
            artificial: true,
            const_init: None,
        });
        self.global_inits.push(Some(init));
        gid
    }

    fn effective_vis_origin<'a>(&'a self, mod_name: &'a str, unit: usize) -> (&'a str, usize) {
        if let Some((orig_mod, orig_unit)) = self.generic_inst_origin.get(mod_name) {
            (orig_mod.as_str(), *orig_unit)
        } else {
            (mod_name, unit)
        }
    }

    fn is_private_allowed(&self, _raw_eff_mod: &str, eff_mod: &str, eff_target_mod: &str) -> bool {
        if eff_target_mod == eff_mod {
            return true;
        }
        self.is_module_visible_from_current_unit(eff_target_mod, true)
    }

    pub(crate) fn eff_unit_idx(&self) -> usize {
        let (raw_mod, raw_unit) = self
            .macro_owner_stack
            .last()
            .map(|(m, u)| (m.as_str(), *u))
            .unwrap_or((self.cur_mod.as_str(), self.cur_unit_idx));
        self.effective_vis_origin(raw_mod, raw_unit).1
    }

    pub(crate) fn is_item_accessible(&self, target_mod: &str, name: &str) -> bool {
        let vis_info = self
            .modules
            .get(target_mod)
            .and_then(|m| m.item_vis.get(name))
            .copied();
        let Some((vis, raw_def_unit)) = vis_info else {
            return true;
        };
        let (eff_target_mod, def_unit) = self.effective_vis_origin(target_mod, raw_def_unit);
        let (raw_eff_mod, raw_eff_unit) = self
            .macro_owner_stack
            .last()
            .map(|(m, u)| (m.as_str(), *u))
            .unwrap_or((self.cur_mod.as_str(), self.cur_unit_idx));
        let (eff_mod, eff_unit) = self.effective_vis_origin(raw_eff_mod, raw_eff_unit);
        match vis {
            Visibility::Public => true,
            Visibility::Private => self.is_private_allowed(raw_eff_mod, eff_mod, eff_target_mod),
            Visibility::Local => {
                eff_target_mod == eff_mod
                    && (def_unit == eff_unit
                        || self
                            .modules
                            .get(target_mod)
                            .is_some_and(|m| m.local_vis.contains(&(eff_unit, String::from(name)))))
            }
        }
    }

    pub(crate) fn check_method_visibility(&mut self, recv: TypeId, name: &str, span: Span) {
        let vis_info = self.method_vis.get(&(recv, String::from(name))).cloned();
        let Some((raw_target_mod, vis, raw_def_unit)) = vis_info else {
            return;
        };
        let (target_mod, def_unit) = self.effective_vis_origin(&raw_target_mod, raw_def_unit);
        let (raw_eff_mod, raw_eff_unit) = self
            .macro_owner_stack
            .last()
            .map(|(m, u)| (m.as_str(), *u))
            .unwrap_or((self.cur_mod.as_str(), self.cur_unit_idx));
        let (eff_mod, eff_unit) = self.effective_vis_origin(raw_eff_mod, raw_eff_unit);
        match vis {
            Visibility::Public => {}
            Visibility::Private => {
                if !self.is_private_allowed(raw_eff_mod, eff_mod, target_mod) {
                    self.err(
                        span,
                        format!("method `{name}` in module `{target_mod}` is @private"),
                    );
                }
            }
            Visibility::Local => {
                if target_mod != eff_mod || def_unit != eff_unit {
                    self.err(
                        span,
                        format!("method `{name}` in module `{target_mod}` is @local"),
                    );
                }
            }
        }
    }

    pub(crate) fn generic_inst_mod_of_type(&self, mut ty: TypeId) -> Option<String> {
        for _ in 0..self.types.len() {
            ty = self.types.unwrap_optional(ty);
            let name_opt = match &self.types.get(ty).kind {
                super::types::TypeKind::Struct(s) => Some(s.name.as_str()),
                super::types::TypeKind::Enum(e) => Some(e.name.as_str()),
                super::types::TypeKind::Bitstruct(b) => Some(b.name.as_str()),
                super::types::TypeKind::Distinct { name, .. } => Some(name.as_str()),
                super::types::TypeKind::Interface(i) => Some(i.name.as_str()),
                _ => None,
            };
            if let Some(full_name) = name_opt
                && let Some((mname, _)) = full_name.rsplit_once("::")
                && self.generic_inst_mods.contains(mname)
            {
                return Some(String::from(mname));
            }
            match self.types.get(ty).kind {
                super::types::TypeKind::Ptr(inner)
                | super::types::TypeKind::Slice(inner)
                | super::types::TypeKind::Array { elem: inner, .. }
                | super::types::TypeKind::Vector { elem: inner, .. }
                | super::types::TypeKind::Distinct { inner, .. } => ty = inner,
                _ => return None,
            }
        }
        None
    }

    pub(crate) fn generic_infer_mod_matching(&self, prefix: &str, suffix: &str) -> Option<&str> {
        let gmod = self.generic_infer_mod.as_deref()?;
        let (orig, _) = self.generic_inst_origin.get(gmod)?;
        if orig == prefix || orig.ends_with(suffix) {
            Some(gmod)
        } else {
            None
        }
    }

    pub(crate) fn cur_mod_matches_qualified(&self, prefix: &str, suffix: &str) -> bool {
        if self.cur_mod == prefix || self.cur_mod.ends_with(suffix) {
            return true;
        }
        if let Some((orig, _)) = self.generic_inst_origin.get(&self.cur_mod) {
            return orig == prefix || orig.ends_with(suffix);
        }
        false
    }

    pub(crate) fn alloc_label(&mut self) -> u32 {
        let id = self.next_label_id;
        self.next_label_id += 1;
        id
    }

    /// Drops the members of `e` whose `@feat`, or `@if` unless `feat_only`, fails.
    fn retain_enabled_variants(&mut self, e: &mut EnumDecl, feat_only: bool) {
        if e.variants.iter().all(|v| v.attrs.is_empty()) {
            return;
        }
        e.variants.retain(|v| {
            if feat_only {
                self.feat_attrs_enabled(&v.attrs)
            } else {
                self.attrs_enabled(&v.attrs)
            }
        });
        if e.variants.is_empty() {
            let kind = if e.is_constset { "constset" } else { "enum" };
            self.err(
                e.span,
                format!(
                    "No {kind} values left in {kind} after @if and @feat resolution, there must be at least one."
                ),
            );
        }
    }

    fn feat_attrs_enabled(&mut self, attrs: &[Attribute]) -> bool {
        attrs.iter().all(|a| {
            a.name != "feat"
                || a.args.is_empty()
                || a.args.iter().any(|arg| self.eval_feature_expr(arg))
        })
    }

    fn record_raw_imports(&mut self, mname: &str, imports: &[super::ast::ImportDecl]) {
        let scope = self
            .modules
            .entry(String::from(mname))
            .or_insert_with(ModuleScope::new);
        for imp in imports {
            let entry = (imp.path.join("::"), imp.is_public, imp.is_recursive);
            if !scope.raw_imports.contains(&entry) {
                scope.raw_imports.push(entry);
            }
        }
    }

    fn all_known_module_names(&self) -> Vec<String> {
        let mut set: BTreeSet<String> = BTreeSet::new();
        for k in self.modules.keys() {
            if k != "__prelude__" && !self.generic_inst_mods.contains(k) {
                set.insert(k.clone());
            }
        }
        for k in self.generic_templates.keys() {
            set.insert(k.clone());
        }
        set.into_iter().collect()
    }

    fn expand_imports_for_module_with(&mut self, mname: &str, all_mods: &[String]) {
        if mname == "__prelude__" {
            return;
        }
        let Some(m) = self.modules.get(mname) else {
            return;
        };
        let raw_imports = m.raw_imports.clone();
        let existing_imports = m.imports.clone();
        let existing_pub = m.public_imports.clone();
        let origin_mod = self
            .generic_inst_origin
            .get(mname)
            .map(|(o, _)| o.clone())
            .unwrap_or_else(|| String::from(mname));

        let mut expanded = Vec::new();
        let mut seen: BTreeSet<String> = BTreeSet::new();
        let mut pub_imps = Vec::new();
        let mut pub_seen: BTreeSet<String> = BTreeSet::new();
        // 0. Builtin (`@builtin`) prelude has higher priority than all imports (only `cur_mod` beats it).
        if mname != "__prelude__" && seen.insert(String::from("__prelude__")) {
            expanded.push(String::from("__prelude__"));
        }
        // Preserve any explicit non-prelude base/owner imports already seeded on generic insts.
        for p in existing_pub {
            if pub_seen.insert(p.clone()) {
                pub_imps.push(p);
            }
        }
        for p in existing_imports {
            if p != "__prelude__" && p != mname && seen.insert(p.clone()) {
                expanded.push(p);
            }
        }
        let mut push_imp = |p: String, is_pub: bool| {
            if p != mname && seen.insert(p.clone()) {
                expanded.push(p.clone());
            }
            if is_pub && pub_seen.insert(p.clone()) {
                pub_imps.push(p);
            }
        };
        // 1. Explicit imports (recursive by default unless @norecurse).
        for (imp_path, is_public, is_recursive) in &raw_imports {
            push_imp(imp_path.clone(), *is_public);
            if *is_recursive {
                for cand in all_mods {
                    if module_inclusion_match(imp_path, cand) {
                        push_imp(cand.clone(), *is_public);
                    }
                }
            }
        }
        // 3. Module inclusion: parent <-> child submodules share public declarations automatically.
        for cand in all_mods {
            if cand != mname && module_inclusion_match(&origin_mod, cand) {
                push_imp(cand.clone(), false);
            }
        }
        // 4. Auto-import `std::core` and all `std::core::*` submodules.
        for cand in all_mods {
            if cand != mname && (cand == "std::core" || cand.starts_with("std::core::")) {
                push_imp(cand.clone(), false);
            }
        }
        if let Some(m) = self.modules.get_mut(mname) {
            m.imports = expanded;
            m.public_imports = pub_imps;
        }
    }

    pub(crate) fn expand_module_imports(&mut self) {
        let all_mods = self.all_known_module_names();
        let mod_names: Vec<String> = self.modules.keys().cloned().collect();
        for mname in mod_names {
            self.expand_imports_for_module_with(&mname, &all_mods);
        }
    }

    pub(crate) fn expand_imports_for_module(&mut self, mname: &str) {
        let all_mods = self.all_known_module_names();
        self.expand_imports_for_module_with(mname, &all_mods);
    }

    fn bootstrap_enums_and_consts(&mut self, sections: &[(usize, String, ModuleSection)]) {
        // Seed unconditional enums (with variant ordinals) and macros so `env::OS_TYPE`,
        // `env::WIN32`, `env::POSIX`, etc. evaluate before `@if(...)` / `$if` filtering.
        for (unit_idx, mname, sec) in sections {
            self.cur_unit_idx = *unit_idx;
            self.cur_mod = mname.clone();
            for decl in &sec.decls {
                match decl {
                    TopDecl::Enum(e)
                        if !has_attr(&e.attrs, "if")
                            && !e.variants.iter().any(|v| has_attr(&v.attrs, "if"))
                            && self.feat_attrs_enabled(&e.attrs) =>
                    {
                        let already = self
                            .modules
                            .get(mname)
                            .is_some_and(|m| m.types.contains_key(&e.name));
                        if !already {
                            let tid = self.types.add_enum(super::types::EnumLayout {
                                name: format!("{mname}::{}", e.name),
                                backing: TypeId::INT,
                                is_constset: e.is_constset,
                                is_inline_backing: e.is_inline_backing,
                                assoc_fields: Vec::new(),
                                variants: Vec::new(),
                            });
                            self.modules
                                .get_mut(mname)
                                .unwrap()
                                .types
                                .insert(e.name.clone(), tid);
                            if has_attr(&e.attrs, "builtin") {
                                self.modules
                                    .get_mut("__prelude__")
                                    .unwrap()
                                    .types
                                    .insert(e.name.clone(), tid);
                            }
                            self.record_vis(mname, &e.name, &e.attrs, &sec.attrs);
                            self.record_type_extern(mname, &e.name, tid, &e.attrs, &sec.attrs);
                            let mut e = e.clone();
                            self.retain_enabled_variants(&mut e, true);
                            if e.backing
                                .as_ref()
                                .is_none_or(|t| self.can_resolve_type_silently(t))
                            {
                                self.set_enum_backing_layout(mname, tid, &e);
                            }
                            self.pending_enums
                                .push((mname.clone(), *unit_idx, tid, e.clone()));
                        }
                    }
                    TopDecl::Macro(mac)
                        if mac.receiver_type.is_none()
                            && mac.generic_params.is_empty()
                            && !has_attr(&mac.attrs, "if")
                            && self.feat_attrs_enabled(&mac.attrs) =>
                    {
                        self.modules
                            .get_mut(mname)
                            .unwrap()
                            .macros
                            .entry(mac.name.clone())
                            .or_insert_with(|| mac.clone());
                    }
                    TopDecl::AttrDef(ad) => {
                        self.attr_defs
                            .insert(ad.name.clone(), (mname.clone(), ad.clone()));
                    }
                    TopDecl::Const(c)
                        if c.generic_params.is_empty()
                            && !has_attr(&c.attrs, "if")
                            && self.feat_attrs_enabled(&c.attrs) =>
                    {
                        let weak = has_attr(&c.attrs, "weak") || has_attr(&sec.attrs, "weak");
                        self.register_const(mname, *unit_idx, c, weak);
                    }
                    _ => {}
                }
            }
        }
    }

    fn run(&mut self, units: &[SourceUnit]) {
        self.unit_files = units.iter().map(|u| u.file_name.clone()).collect();
        self.unit_external_only = units.iter().map(|u| u.external_only).collect();
        self.stdlib_units = units.iter().map(|u| u.is_stdlib).collect();
        self.interface_units = units.iter().map(|u| u.is_interface).collect();
        self.resolve_feature_defs(units);
        // Pass 1: collect generic templates & partition concrete sections into unconditional vs @if-gated.
        let mut concrete_sections: Vec<(usize, String, ModuleSection)> = Vec::new();
        let mut cond_sections: Vec<(usize, String, ModuleSection)> = Vec::new();
        for (unit_idx, unit) in units.iter().enumerate() {
            self.cur_unit_idx = unit_idx;
            for sec in &unit.file.sections {
                let mname = if sec.name.is_empty() {
                    unit.default_module.clone()
                } else {
                    sec.name.join("::")
                };
                self.record_declared_module_hierarchy(&mname);
                if !self.feat_attrs_enabled(&sec.attrs) {
                    continue;
                }
                if !sec.generic_params.is_empty() {
                    for d in &sec.decls {
                        match d {
                            TopDecl::AttrDef(ad) => {
                                self.attr_defs
                                    .insert(ad.name.clone(), (mname.clone(), ad.clone()));
                            }
                            TopDecl::FaultDef(fd) if self.feat_attrs_enabled(&fd.attrs) => {
                                let decl_builtin = has_attr(&fd.attrs, "builtin");
                                for ((fname, _fspan), iattrs) in
                                    fd.names.iter().zip(fd.item_attrs.iter())
                                {
                                    let fid = FaultId(self.faults.len() as u32 + 1);
                                    self.faults.push(FaultInfo {
                                        id: fid,
                                        name: fname.clone(),
                                        qualified: format!("{mname}::{fname}"),
                                    });
                                    self.modules
                                        .entry(mname.clone())
                                        .or_insert_with(ModuleScope::new)
                                        .faults
                                        .insert(fname.clone(), fid);
                                    if decl_builtin || has_attr(iattrs, "builtin") {
                                        self.modules
                                            .get_mut("__prelude__")
                                            .unwrap()
                                            .faults
                                            .insert(fname.clone(), fid);
                                    }
                                }
                            }
                            TopDecl::Fn(f)
                                if f.receiver_type.is_none() && has_attr(&f.attrs, "builtin") =>
                            {
                                self.builtin_generic_items
                                    .insert(f.name.clone(), mname.clone());
                            }
                            TopDecl::Macro(m)
                                if m.receiver_type.is_none() && has_attr(&m.attrs, "builtin") =>
                            {
                                self.builtin_generic_items
                                    .insert(m.name.clone(), mname.clone());
                            }
                            _ => {}
                        }
                    }
                    self.generic_templates
                        .entry(mname)
                        .or_insert_with(|| GenericModuleTemplate {
                            sections: Vec::new(),
                        })
                        .sections
                        .push((unit_idx, sec.clone()));
                } else if has_attr(&sec.attrs, "if") {
                    cond_sections.push((unit_idx, mname, sec.clone()));
                } else {
                    concrete_sections.push((unit_idx, mname, sec.clone()));
                }
            }
        }

        // Pre-seed unconditional modules, expand recursive/std::core imports, and bootstrap
        // unconditional enums & scalar consts (`std::core::env::*`) BEFORE evaluating `@if` / `$if`.
        for (unit_idx, mname, sec) in &concrete_sections {
            self.record_raw_imports(mname, &sec.imports);
            self.record_unit_section_imports(mname, *unit_idx, sec);
        }
        self.expand_module_imports();
        // Register unconditional layouts before a condition can request
        // one, including when the condition occurs earlier in the file.
        for (unit_idx, mname, sec) in &concrete_sections {
            self.cur_unit_idx = *unit_idx;
            self.cur_mod = mname.clone();
            for decl in &sec.decls {
                if let TopDecl::Struct(s) = decl
                    && generic_item_info(decl).is_none()
                    && !has_attr(&self.expand_attrs(&s.attrs), "if")
                    && self.feat_attrs_enabled(&s.attrs)
                {
                    self.register_struct_layout(mname, sec, s.clone());
                    self.seeded_structs.insert((*unit_idx, s.span));
                }
            }
        }
        self.bootstrap_enums_and_consts(&concrete_sections);

        // Evaluate `@if(...)` on conditional sections (with recursive + `std::core` imports active).
        let all_mods_snap = self.all_known_module_names();
        for (unit_idx, mname, sec) in cond_sections {
            self.cur_unit_idx = unit_idx;
            let existed = self.modules.contains_key(&mname);
            let saved_scope = self.modules.get(&mname).cloned();
            let saved_uimps = self
                .unit_imports
                .get(&mname)
                .and_then(|by_u| by_u.get(&unit_idx))
                .cloned();
            self.record_raw_imports(&mname, &sec.imports);
            self.record_unit_section_imports(&mname, unit_idx, &sec);
            self.expand_imports_for_module_with(&mname, &all_mods_snap);
            self.cur_mod = mname.clone();
            let enabled = self.attrs_enabled(&sec.attrs);
            if enabled {
                concrete_sections.push((unit_idx, mname, sec));
            } else {
                if let Some(prev_uimps) = saved_uimps {
                    self.unit_imports
                        .entry(mname.clone())
                        .or_default()
                        .insert(unit_idx, prev_uimps);
                } else if let Some(by_u) = self.unit_imports.get_mut(&mname) {
                    by_u.remove(&unit_idx);
                }
                if let Some(prev) = saved_scope {
                    self.modules.insert(mname, prev);
                } else if !existed {
                    self.modules.remove(&mname);
                }
            }
        }
        self.expand_module_imports();

        // Pass 2: register imports, types (placeholders), faults, macros, and item-level generic templates.
        for (tname, tmpl) in self.generic_templates.clone() {
            for (uidx, sec) in &tmpl.sections {
                self.record_unit_section_imports(&tname, *uidx, sec);
            }
        }
        for (unit_idx, mname, sec) in &concrete_sections {
            self.cur_unit_idx = *unit_idx;
            self.register_section_pass1(mname, sec);
        }
        self.expand_module_imports();
        self.validate_attr_defs();
        self.validate_concrete_sections_pass1(&concrete_sections);

        // Attach non-generic method declarations targeting item-level generic types (`Atomic.load`, etc.)
        // BEFORE Pass 3 so generic instantiations triggered during layout already have all methods.
        self.attach_generic_item_methods(&concrete_sections);
        self.index_pending_signatures(&concrete_sections);

        // Pass 3: resolve aliases, typedefs, enums, bitstructs, struct layouts, interfaces, consts.
        self.resolve_pending_types_and_consts();
        self.expand_pending_ct_expands(&mut concrete_sections);
        // Validate unused aliases too. Like a field that needs a type
        // earlier, $Typeof in the alias can demand a signature here.
        for id in 0..self.type_aliases.len() {
            self.require_type_alias(id);
        }

        // Pass 4: register globals and function signatures (including methods and operators).
        for (unit_idx, mname, sec) in &concrete_sections {
            self.cur_unit_idx = *unit_idx;
            self.register_section_pass2(mname, sec);
        }
        self.pass4_complete = true;
        self.pending_pass2_methods.clear();
        self.clear_pending_signatures();
        self.signature_states.clear();
        self.resolve_pending_types_and_consts();
        self.check_ct_expand_out_of_order_generics();
        self.validate_post_pass4();
        let all_aliases = core::mem::take(&mut self.all_aliases);
        for (mname, uidx, al, sec_attrs) in all_aliases {
            self.cur_mod = mname.clone();
            self.cur_unit_idx = uidx;
            self.check_alias_validation(&mname, uidx, &al, &sec_attrs);
        }

        // Verify explicitly declared struct interfaces after all methods are registered.
        self.verify_declared_interfaces();
        self.drain_pending_generic_doc_contracts();
        self.check_pending_ct_asserts();
        self.export_consts();

        // Pass 5: resolve global initializers and check function bodies.
        // Loop because generic instantiations may queue more functions/types.
        let mut body_cursor = 0usize;
        let mut global_cursor = 0usize;
        loop {
            self.resolve_pending_types_and_consts();
            self.drain_pending_generic_doc_contracts();
            while global_cursor < self.pending_globals.len() {
                let (mname, uidx, gid, decl) = self.pending_globals[global_cursor].clone();
                global_cursor += 1;
                self.cur_unit_idx = uidx;
                self.check_global_init(&mname, gid, &decl);
            }
            if body_cursor >= self.pending_fn_bodies.len() {
                break;
            }
            let (mname, uidx, fid, decl) = self.pending_fn_bodies[body_cursor].clone();
            body_cursor += 1;
            self.cur_unit_idx = uidx;
            if let Some(env) = self.lambda_ct_envs.remove(&fid) {
                let saved_cv = core::mem::replace(&mut self.ct_var_env, env.vars);
                let saved_cvt = core::mem::replace(&mut self.ct_var_types, env.var_types);
                let saved_cuv = core::mem::replace(&mut self.ct_untyped_vars, env.untyped_vars);
                let saved_ct = core::mem::replace(&mut self.ct_type_env, env.types);
                let saved_uiv = core::mem::replace(&mut self.ct_uninit_vars, env.uninit_vars);
                let saved_uit = core::mem::replace(&mut self.ct_uninit_types, env.uninit_types);
                let saved_ub = core::mem::replace(
                    &mut self.macro_unbound_ellipsis_params,
                    env.unbound_ellipsis_params,
                );
                let saved_md = core::mem::replace(&mut self.macro_depth, env.macro_depth);
                let saved_ml = core::mem::replace(&mut self.macro_limit_exceeded, false);
                self.check_fn_body(&mname, fid, &decl);
                self.ct_var_env = saved_cv;
                self.ct_var_types = saved_cvt;
                self.ct_untyped_vars = saved_cuv;
                self.ct_type_env = saved_ct;
                self.ct_uninit_vars = saved_uiv;
                self.ct_uninit_types = saved_uit;
                self.macro_unbound_ellipsis_params = saved_ub;
                self.macro_depth = saved_md;
                self.macro_limit_exceeded = saved_ml;
            } else {
                self.ct_var_env.clear();
                self.ct_var_types.clear();
                self.ct_untyped_vars.clear();
                self.ct_type_env.clear();
                self.ct_uninit_vars.clear();
                self.ct_uninit_types.clear();
                self.macro_unbound_ellipsis_params.clear();
                self.check_fn_body(&mname, fid, &decl);
                self.ct_var_env.clear();
                self.ct_var_types.clear();
                self.ct_untyped_vars.clear();
                self.ct_type_env.clear();
                self.ct_uninit_vars.clear();
                self.ct_uninit_types.clear();
                self.macro_unbound_ellipsis_params.clear();
            }
        }
        if !self.fatal_errors.is_empty() {
            let fatals = core::mem::take(&mut self.fatal_errors);
            self.errors.extend(fatals);
        }
    }

    pub(crate) fn record_vis(
        &mut self,
        mname: &str,
        item: &str,
        item_attrs: &[Attribute],
        sec_attrs: &[Attribute],
    ) {
        let vis = visibility_of(item_attrs, sec_attrs);
        if let Some(m) = self.modules.get_mut(mname) {
            match vis {
                Visibility::Public => {
                    m.item_vis.remove(item);
                }
                Visibility::Private => {
                    m.item_vis
                        .insert(String::from(item), (vis, self.cur_unit_idx));
                }
                Visibility::Local => {
                    m.local_vis.insert((self.cur_unit_idx, String::from(item)));
                    m.item_vis
                        .entry(String::from(item))
                        .or_insert((vis, self.cur_unit_idx));
                }
            }
        }
    }

    pub(crate) fn check_visibility(&mut self, target_mod: &str, name: &str, span: Span) {
        let vis_info = self
            .modules
            .get(target_mod)
            .and_then(|m| m.item_vis.get(name))
            .copied();
        let Some((vis, raw_def_unit)) = vis_info else {
            return;
        };
        let (eff_target_mod, def_unit) = self.effective_vis_origin(target_mod, raw_def_unit);
        let (raw_eff_mod, raw_eff_unit) = self
            .macro_owner_stack
            .last()
            .map(|(m, u)| (m.as_str(), *u))
            .unwrap_or((self.cur_mod.as_str(), self.cur_unit_idx));
        let (eff_mod, eff_unit) = self.effective_vis_origin(raw_eff_mod, raw_eff_unit);
        match vis {
            Visibility::Public => {}
            Visibility::Private => {
                if !self.is_private_allowed(raw_eff_mod, eff_mod, eff_target_mod) {
                    self.err(
                        span,
                        format!("symbol `{name}` in module `{target_mod}` is @private"),
                    );
                }
            }
            Visibility::Local => {
                let has_own_local = eff_target_mod == eff_mod
                    && self
                        .modules
                        .get(target_mod)
                        .is_some_and(|m| m.local_vis.contains(&(eff_unit, String::from(name))));
                if !has_own_local && (eff_target_mod != eff_mod || def_unit != eff_unit) {
                    self.err(
                        span,
                        format!("symbol `{name}` in module `{target_mod}` is @local"),
                    );
                }
            }
        }
    }

    /// Run `f` speculatively and roll back all `Analyzer` side-tables, queues, and diagnostics,
    /// returning `(result, had_no_new_errors)`.
    pub(crate) fn with_speculative_probe<R>(
        &mut self,
        f: impl FnOnce(&mut Self) -> R,
    ) -> (R, bool) {
        let err_mark = self.errors.len();
        let fatal_mark = self.fatal_errors.len();
        let loc_mark = self.cur_locals.len();
        let scopes_saved = self.scopes.clone();
        let lconst_saved = self.local_const_vals.clone();
        let ltags_saved = self.local_tags.clone();
        let linout_saved = self.local_inout.clone();
        let cloc_saved = self.const_locals.clone();
        let tstack_saved = self.temp_stack_locals.clone();
        let unwrap_saved = self.unwrapped_opt_locals.clone();
        let modules_saved = self.modules.clone();
        let gen_inst_saved = self.generic_instances.clone();
        let gen_mods_saved = self.generic_inst_mods.clone();
        let gen_item_saved = self.generic_item_instances.clone();
        let gen_orig_saved = self.generic_inst_origin.clone();
        let gen_args_saved = self.generic_inst_args.clone();
        let methods_saved = self.methods.clone();
        let signatures_saved = self.signature_states.clone();
        let morder_saved = self.method_order.clone();
        let fntags_saved = self.fn_tags.clone();
        let mvis_saved = self.method_vis.clone();
        let mac_methods_saved = self.macro_methods.clone();
        let ops_saved = self.operators.clone();
        let sym_ops_saved = self.symmetric_ops.clone();
        let used_ifaces_saved = self.used_iface_impls.clone();
        let fn_typeof_saved = self.fn_typeof_cache.clone();
        let fn_orig_saved = self.fn_type_origin.clone();
        let fn_pnames_saved = self.fn_type_param_names.clone();
        let fn_cmeta_saved = self.fn_type_call_meta.clone();
        let pstruct_saved = self.param_struct_cache.clone();
        let glob_mark = self.globals.len();
        let ginit_mark = self.global_inits.len();
        let pglob_mark = self.pending_globals.len();
        let pbody_mark = self.pending_fn_bodies.len();
        let pdoc_mark = self.pending_generic_doc_contracts.len();
        let parr_mark = self.pending_array_elem_checks.len();
        let pvec_mark = self.pending_vector_elem_checks.len();
        let tfn_mark = self.typed_fns.len();
        let fsig_mark = self.fn_sigs.len();
        let ext_mark = self.extern_fns.len();
        let fault_mark = self.faults.len();
        let sif_mark = self.struct_interfaces.len();
        let next_lbl = self.next_label_id;
        let next_lam = self.next_lambda_id;
        let lam_cache_saved = self.lambda_cache.clone();
        let lam_envs_saved = self.lambda_ct_envs.clone();
        let ct_var_saved = self.ct_var_env.clone();
        let ct_var_ty_saved = self.ct_var_types.clone();
        let ct_untyped_saved = self.ct_untyped_vars.clone();
        let ct_type_saved = self.ct_type_env.clone();
        let ct_uiv_saved = self.ct_uninit_vars.clone();
        let ct_uit_saved = self.ct_uninit_types.clone();
        let saved_initializer = self.initializer;
        let consts_mark = self.const_table.begin_probe();

        let out = f(self);
        let ok = self.errors.len() == err_mark && self.fatal_errors.len() == fatal_mark;
        let allocated_fns = self.fn_sigs.len() > fsig_mark;

        self.errors.truncate(err_mark);
        self.cur_locals.truncate(loc_mark);
        self.scopes = scopes_saved;
        self.local_const_vals = lconst_saved;
        self.local_tags = ltags_saved;
        self.local_inout = linout_saved;
        self.const_locals = cloc_saved;
        self.temp_stack_locals = tstack_saved;
        self.unwrapped_opt_locals = unwrap_saved;
        self.modules = modules_saved;
        self.generic_instances = gen_inst_saved;
        self.generic_inst_mods = gen_mods_saved;
        self.generic_item_instances = gen_item_saved;
        self.generic_inst_origin = gen_orig_saved;
        self.generic_inst_args = gen_args_saved;
        self.methods = methods_saved;
        self.signature_states = signatures_saved;
        self.method_order = morder_saved;
        self.fn_tags = fntags_saved;
        self.method_vis = mvis_saved;
        self.macro_methods = mac_methods_saved;
        self.operators = ops_saved;
        self.symmetric_ops = sym_ops_saved;
        self.used_iface_impls = used_ifaces_saved;
        self.fn_typeof_cache = fn_typeof_saved;
        self.fn_type_origin = fn_orig_saved;
        self.fn_type_param_names = fn_pnames_saved;
        self.fn_type_call_meta = fn_cmeta_saved;
        self.param_struct_cache = pstruct_saved;
        if allocated_fns {
            let fbound = fsig_mark as u32;
            self.fn_raw_opt_returns.retain(|fid, _| fid.0 < fbound);
            self.fn_format_attrs.retain(|fid, _| fid.0 < fbound);
            self.param_tags.retain(|(fid, _), _| fid.0 < fbound);
            self.pure_fns.retain(|fid| fid.0 < fbound);
        }
        self.globals.truncate(glob_mark);
        self.global_inits.truncate(ginit_mark);
        self.pending_globals.truncate(pglob_mark);
        self.pending_fn_bodies.truncate(pbody_mark);
        self.pending_generic_doc_contracts.truncate(pdoc_mark);
        self.pending_array_elem_checks.truncate(parr_mark);
        self.pending_vector_elem_checks.truncate(pvec_mark);
        self.typed_fns.truncate(tfn_mark);
        self.fn_sigs.truncate(fsig_mark);
        self.extern_fns.truncate(ext_mark);
        self.faults.truncate(fault_mark);
        self.struct_interfaces.truncate(sif_mark);
        self.next_label_id = next_lbl;
        self.macro_exit_labels.split_off(&next_lbl);
        self.next_lambda_id = next_lam;
        self.lambda_cache = lam_cache_saved;
        self.lambda_ct_envs = lam_envs_saved;
        self.ct_var_env = ct_var_saved;
        self.ct_var_types = ct_var_ty_saved;
        self.ct_untyped_vars = ct_untyped_saved;
        self.ct_type_env = ct_type_saved;
        self.ct_uninit_vars = ct_uiv_saved;
        self.ct_uninit_types = ct_uit_saved;
        self.initializer = saved_initializer;
        self.const_table.end_probe(consts_mark);

        (out, ok)
    }

    /// Type-check an unevaluated expression (`$Typeof`), keeping legitimate
    /// type errors and resolved generic instantiations while rolling back runtime locals.
    pub(crate) fn with_unevaluated_expr<R>(&mut self, f: impl FnOnce(&mut Self) -> R) -> R {
        let loc_mark = self.cur_locals.len();
        let scopes_saved = self.scopes.clone();
        let lconst_saved = self.local_const_vals.clone();
        let ltags_saved = self.local_tags.clone();
        let linout_saved = self.local_inout.clone();
        let cloc_saved = self.const_locals.clone();
        let tstack_saved = self.temp_stack_locals.clone();
        let unwrap_saved = self.unwrapped_opt_locals.clone();
        let next_lbl = self.next_label_id;
        let saved_uneval = core::mem::replace(&mut self.in_unevaluated_context, true);
        let out = self.with_initializer(
            InitializerContext {
                static_storage: false,
                ..self.initializer
            },
            f,
        );
        self.in_unevaluated_context = saved_uneval;
        self.cur_locals.truncate(loc_mark);
        self.scopes = scopes_saved;
        self.local_const_vals = lconst_saved;
        self.local_tags = ltags_saved;
        self.local_inout = linout_saved;
        self.const_locals = cloc_saved;
        self.temp_stack_locals = tstack_saved;
        self.unwrapped_opt_locals = unwrap_saved;
        self.next_label_id = next_lbl;
        self.macro_exit_labels.split_off(&next_lbl);
        out
    }

    pub(crate) fn flatten_ct_top_decls(&mut self, decls: &[TopDecl]) -> Vec<TopDecl> {
        self.flatten_ct_top_decls_inner(decls, false)
    }

    fn flatten_ct_top_decls_inner(
        &mut self,
        decls: &[TopDecl],
        defer_pass2_if: bool,
    ) -> Vec<TopDecl> {
        let mut local_generics: BTreeSet<String> = BTreeSet::new();
        if self.generic_type_env.is_empty() {
            for d in decls {
                if let Some((item_name, _, _)) = generic_item_info(d) {
                    local_generics.insert(item_name);
                }
            }
        }
        let mut out = Vec::new();
        for d in decls {
            // Defer `@if(...)` evaluation on methods targeting uninstantiated item-level generics
            // (e.g. `macro Type Atomic.or(...) @if(types::flat_kind(Type) != FLOAT)`).
            if self.generic_type_env.is_empty()
                && generic_item_info(d).is_none()
                && let Some(base_tname) = method_generic_receiver_name(d)
                && (local_generics.contains(&base_tname)
                    || self
                        .generic_items
                        .contains_key(&(self.cur_mod.clone(), base_tname)))
            {
                continue;
            }
            let decl_attrs: Option<&[Attribute]> = match d {
                TopDecl::Fn(x) => Some(&x.attrs),
                TopDecl::Macro(x) => Some(&x.attrs),
                TopDecl::Struct(x) => Some(&x.attrs),
                TopDecl::Enum(x) => Some(&x.attrs),
                TopDecl::Bitstruct(x) => Some(&x.attrs),
                TopDecl::FaultDef(x) => Some(&x.attrs),
                TopDecl::Alias(x) => Some(&x.attrs),
                TopDecl::Typedef(x) => Some(&x.attrs),
                TopDecl::Interface(x) => Some(&x.attrs),
                TopDecl::Const(x) => Some(&x.attrs),
                TopDecl::GlobalVar(x) => Some(&x.attrs),
                _ => None,
            };
            let defer_if = generic_item_info(d).is_some()
                || (defer_pass2_if
                    && matches!(
                        d,
                        TopDecl::Fn(_)
                            | TopDecl::GlobalVar(_)
                            | TopDecl::Macro(_)
                            | TopDecl::Alias(AliasDecl {
                                target: super::ast::AliasTarget::Type(_)
                                    | super::ast::AliasTarget::CondType { .. }
                                    | super::ast::AliasTarget::ConstType(_),
                                ..
                            })
                    ));
            if let Some(attrs) = decl_attrs {
                let enabled = if defer_if {
                    self.feat_attrs_enabled(attrs)
                } else {
                    self.attrs_enabled(attrs)
                };
                if !enabled {
                    continue;
                }
            }
            match d {
                TopDecl::CtIf(ct) => {
                    // The final pass diagnoses a condition with no value; an
                    // earlier one may run before the names it reads exist.
                    let take_then = if defer_pass2_if {
                        Some((self.eval_const_expr(&ct.cond)).is_some_and(|v| const_is_truthy(&v)))
                    } else {
                        self.ct_condition(&ct.cond, ct_check::CT_EVAL)
                    };
                    let branch = match take_then {
                        Some(true) => &ct.then_decls[..],
                        Some(false) => &ct.else_decls[..],
                        None => &[],
                    };
                    out.extend(self.flatten_ct_top_decls_inner(branch, defer_pass2_if));
                }
                TopDecl::CtSwitch {
                    expr,
                    cases,
                    default,
                    ..
                } => {
                    if !defer_pass2_if {
                        let branch = match self.ct_switch_case(expr.as_ref(), cases) {
                            Some(Some(i)) => &cases[i].1[..],
                            Some(None) => &default[..],
                            None => &[],
                        };
                        out.extend(self.flatten_ct_top_decls_inner(branch, false));
                        continue;
                    }
                    let mut chosen: Option<&[TopDecl]> = None;
                    if let Some(scrut) = expr {
                        if let Some((sty, sv)) = self.eval_const_typed(scrut) {
                            for (pats, body) in cases {
                                if pats.iter().any(|p| self.ct_case_matches(p, &sv, Some(sty))) {
                                    chosen = Some(body);
                                    break;
                                }
                            }
                        }
                    } else {
                        for (pats, body) in cases {
                            if pats.iter().any(|p| self.ct_case_is_truthy(p)) {
                                chosen = Some(body);
                                break;
                            }
                        }
                    }
                    let branch = chosen.unwrap_or(default.as_slice());
                    out.extend(self.flatten_ct_top_decls_inner(branch, defer_pass2_if));
                }
                _ => out.push(d.clone()),
            }
        }
        out
    }

    pub(crate) fn eval_attr_string(&mut self, attrs: &[Attribute], name: &str) -> Option<String> {
        if let Some(s) = attr_string(attrs, name) {
            return Some(s);
        }
        let a = attrs.iter().find(|a| a.name == name)?;
        let arg = a.args.first()?;
        match self.eval_const_expr(arg)? {
            ConstVal::String(bytes) => String::from_utf8(bytes).ok(),
            _ => None,
        }
    }

    pub(crate) fn eval_attr_int(&mut self, attrs: &[Attribute], name: &str) -> Option<i128> {
        let a = attrs.iter().find(|a| a.name == name)?;
        let arg = a.args.first()?;
        self.eval_const_int(arg)
    }

    pub(crate) fn eval_align_attr(&mut self, attrs: &[Attribute], span: Span) -> Option<u64> {
        let attr = attrs.iter().find(|a| a.name == "align")?;
        let [arg] = attr.args.as_slice() else {
            self.err(attr.span, "'@align' requires one constant integer.");
            return None;
        };
        let raw = match self.eval_const_expr(arg) {
            Some(ConstVal::Int(n)) => n,
            Some(ConstVal::Uint(n)) => n as i128,
            _ => {
                self.err(attr.span, "Expected a constant integer value as argument.");
                return None;
            }
        };
        if raw <= 0 || raw > (1i128 << 29) || !(raw as u64).is_power_of_two() {
            self.err(
                span,
                format!("alignment `{raw}` must be a positive power of two"),
            );
            return None;
        }
        Some(raw as u64)
    }

    /// An initializer designator selects a constant, nonnegative index.
    pub(super) fn designator_index(&mut self, e: &super::ast::Expr) -> Option<u64> {
        let index = match self.eval_const_expr(e) {
            Some(ConstVal::Int(n)) => u64::try_from(n).ok(),
            Some(ConstVal::Uint(n)) => u64::try_from(n).ok(),
            _ => {
                self.err(e.span, "The index must be a constant value.");
                return None;
            }
        };
        if index.is_none() {
            self.err(
                e.span,
                "The index must be a nonnegative integer within range.",
            );
        }
        index
    }

    /// The extent of a list after splats are expanded. Designator ranges
    /// include both endpoints. An invalid index cannot name a position.
    pub(super) fn infer_init_elems_len(&mut self, elems: &[super::ast::InitElem]) -> Option<u64> {
        use super::ast::Designator;
        let mut cursor = 0u64;
        let mut max_len = 0u64;
        for el in elems {
            if el.is_splat {
                return None;
            }
            let end = match &el.designator {
                Some(Designator::Index(e)) => self.designator_index(e)?,
                Some(Designator::IndexRange(lo, hi)) => {
                    let lo = self.designator_index(lo)?;
                    let hi = self.designator_index(hi)?;
                    if hi < lo {
                        self.err(el.span, "The end of a range cannot precede its start.");
                        return None;
                    }
                    hi
                }
                _ => cursor,
            };
            if u128::from(end) >= validate_types::MAX_TYPE_BYTE_SIZE {
                self.err(el.span, "Type size exceeds maximum allowed size.");
                return None;
            }
            cursor = end + 1;
            max_len = max_len.max(cursor);
        }
        Some(max_len)
    }

    /// Allocate temporary backing storage for `&&expr` or slice literals: uses a persistent
    /// writable `.data` global when inside a global/static initializer, or a stack local otherwise.
    pub(crate) fn alloc_temp_storage(
        &mut self,
        prefix: &str,
        ty: TypeId,
        init: TypedExpr,
        zero_init: bool,
        span: Span,
    ) -> (TypedStmt, TypedExpr) {
        if self.initializer.static_storage {
            let gid = GlobalId(self.globals.len() as u32);
            let mod_clean = self.cur_mod.replace("::", "_");
            let link_name = format!("__c3_{prefix}_{mod_clean}_{}", gid.0);
            self.globals.push(GlobalInfo {
                section: None,
                id: gid,
                name: format!("{prefix}_{}", gid.0),
                link_name,
                ty,
                is_const: false,
                is_tlocal: false,
                is_extern: false,
                is_exported: false,
                is_external_linkage: false,
                is_nostrip: false,
                is_weak: false,
                is_stdlib: self.unit_is_stdlib(self.cur_unit_idx),
                qualified_name: String::new(),
                source_file: self.cur_unit_idx as u32,
                local: None,
                artificial: true,
                const_init: None,
            });
            self.global_inits.push(Some(GlobalInit::Zero));
            let gref = TypedExpr {
                kind: TypedExprKind::Global(gid),
                ty,
                span,
            };
            let assign = TypedStmt {
                kind: TypedStmtKind::Expr(TypedExpr {
                    kind: TypedExprKind::Assign {
                        lhs: Box::new(gref.clone()),
                        rhs: Box::new(init),
                    },
                    ty,
                    span,
                }),
                span,
            };
            (assign, gref)
        } else {
            self.check_stack_object_size(ty, false, span);
            let lid = self.alloc_local(String::from(prefix), ty, false);
            self.temp_stack_locals.insert(lid);
            let stmt = TypedStmt {
                kind: TypedStmtKind::VarInit {
                    local: lid,
                    init: Some(init),
                    zero_init,
                },
                span,
            };
            let lref = TypedExpr {
                kind: TypedExprKind::Local(lid),
                ty,
                span,
            };
            (stmt, lref)
        }
    }

    fn finish(self) -> TypedProgram {
        let mut iface_impls = Vec::new();
        let mut seen_impls = BTreeSet::new();
        for &(concrete_ty, iface_ty) in &self.used_iface_impls {
            let Some(il) = self.types.interface_layout(iface_ty) else {
                continue;
            };
            let concrete_tid = self.types.stable_typeid(concrete_ty);
            for m in &il.methods {
                if let Some((fid, offset)) = self.find_method_for_type(concrete_ty, &m.name)
                    && !self.fn_sigs[fid.0 as usize].is_extern
                {
                    let mhash =
                        fnv1a_64_nonzero(format!("iface:{}::{}", il.name, m.name).as_bytes());
                    if seen_impls.insert((concrete_tid, mhash)) {
                        iface_impls.push(IfaceImplEntry {
                            concrete_tid,
                            method_hash: mhash,
                            fn_id: fid,
                            offset,
                        });
                    }
                }
            }
        }
        let void_tid = self.types.stable_typeid(TypeId::VOID);
        let mut type_meta = Vec::new();
        let mut seen_meta = BTreeSet::new();
        for tid_raw in 0..self.types.len() {
            let tid = TypeId(tid_raw as u32);
            let stable_id = self.types.stable_typeid(tid);
            if !seen_meta.insert(stable_id) {
                continue;
            }
            let unw = self.types.unwrap_distinct(tid);
            let len = match &self.types.get(unw).kind {
                super::types::TypeKind::Enum(e) => e.variants.len() as u64,
                super::types::TypeKind::Array { len, .. }
                | super::types::TypeKind::Vector { len, .. } => *len,
                _ => 0,
            };
            let inner_id = match &self.types.get(tid).kind {
                super::types::TypeKind::Distinct { inner, .. }
                | super::types::TypeKind::Ptr(inner)
                | super::types::TypeKind::Slice(inner)
                | super::types::TypeKind::Optional(inner)
                | super::types::TypeKind::Array { elem: inner, .. }
                | super::types::TypeKind::Vector { elem: inner, .. } => {
                    self.types.stable_typeid(*inner)
                }
                super::types::TypeKind::Enum(e) => self.types.stable_typeid(e.backing),
                super::types::TypeKind::Bitstruct(b) => self.types.stable_typeid(b.backing),
                _ => void_tid,
            };
            let parent_id = self
                .types
                .direct_inline_parent(tid)
                .map(|p| self.types.stable_typeid(p))
                .unwrap_or(void_tid);
            let names = match &self.types.get(unw).kind {
                super::types::TypeKind::Enum(e) => {
                    e.variants.iter().map(|v| v.name.clone()).collect()
                }
                _ => Vec::new(),
            };
            type_meta.push(super::hir::TypeMetaEntry {
                stable_id,
                size: self.types.size_of(tid),
                kind: self.canonical_type_kind(tid) as u8,
                len,
                inner_id,
                parent_id,
                names,
            });
        }
        let globals = self
            .globals
            .into_iter()
            .zip(self.global_inits)
            .map(|(g, init)| TypedGlobal {
                section: g.section,
                id: g.id,
                name: g.name,
                link_name: g.link_name,
                ty: g.ty,
                is_const: g.is_const,
                is_tlocal: g.is_tlocal,
                is_extern: g.is_extern,
                is_exported: g.is_exported,
                is_external_linkage: g.is_external_linkage,
                is_nostrip: g.is_nostrip,
                is_weak: g.is_weak,
                is_stdlib: g.is_stdlib,
                qualified_name: g.qualified_name,
                source_file: g.source_file,
                local: g.local,
                artificial: g.artificial,
                init,
            })
            .collect();
        let mut eq_overloads = BTreeMap::new();
        for (&(recv_ty, op_kind), fids) in &self.operators {
            if op_kind == OperatorKind::Eq
                && let Some(&fid) = fids.first()
            {
                eq_overloads.insert(recv_ty, fid);
            }
        }
        TypedProgram {
            types: self.types,
            faults: self.faults,
            globals,
            extern_fns: self.extern_fns,
            fns: self.typed_fns,
            iface_impls,
            eq_overloads,
            type_meta,
            entry_fn: self.entry_fn,
            entry_kind: self.entry_kind,
            fn_links: self.fn_links,
            global_links: self.global_links,
        }
    }
}

pub(crate) fn has_attr(attrs: &[Attribute], name: &str) -> bool {
    attrs.iter().any(|a| a.name == name)
}

pub(crate) fn visibility_of(item_attrs: &[Attribute], sec_attrs: &[Attribute]) -> Visibility {
    if has_attr(item_attrs, "local") {
        Visibility::Local
    } else if has_attr(item_attrs, "private") {
        Visibility::Private
    } else if has_attr(item_attrs, "public") {
        Visibility::Public
    } else if has_attr(sec_attrs, "local") {
        Visibility::Local
    } else if has_attr(sec_attrs, "private") {
        Visibility::Private
    } else {
        Visibility::Public
    }
}

pub(crate) fn parse_operator_kind(s: &str, param_count: usize) -> Option<OperatorKind> {
    Some(match s {
        "+" => OperatorKind::Add,
        "-" => {
            if param_count <= 1 {
                OperatorKind::Neg
            } else {
                OperatorKind::Sub
            }
        }
        "*" => OperatorKind::Mul,
        "/" => OperatorKind::Div,
        "%" => OperatorKind::Mod,
        "&" => OperatorKind::BitAnd,
        "|" => OperatorKind::BitOr,
        "^" => OperatorKind::BitXor,
        "<<" => OperatorKind::Shl,
        ">>" => OperatorKind::Shr,
        "==" => OperatorKind::Eq,
        "!=" => OperatorKind::Ne,
        "<" => OperatorKind::Lt,
        "~" => OperatorKind::BitNot,
        "[]" => OperatorKind::Index,
        "[]=" => OperatorKind::IndexAssign,
        "&[]" => OperatorKind::IndexRef,
        "len" => OperatorKind::Len,
        "+=" => OperatorKind::AddAssign,
        "-=" => OperatorKind::SubAssign,
        "*=" => OperatorKind::MulAssign,
        "/=" => OperatorKind::DivAssign,
        "%=" => OperatorKind::ModAssign,
        "&=" => OperatorKind::BitAndAssign,
        "|=" => OperatorKind::BitOrAssign,
        "^=" => OperatorKind::BitXorAssign,
        "<<=" => OperatorKind::ShlAssign,
        ">>=" => OperatorKind::ShrAssign,
        _ => return None,
    })
}

fn subst_attr_expr(
    expr: &super::ast::Expr,
    subst: &BTreeMap<&str, &super::ast::Expr>,
    owner: (&str, Option<&ModuleScope>),
) -> super::ast::Expr {
    use super::ast::{Expr, ExprKind};
    match &expr.kind {
        ExprKind::Ident(name) => {
            if let Some(rep) = subst.get(name.as_str()) {
                return (*rep).clone();
            }
            if owner.1.is_some_and(|m| m.consts.contains_key(name)) {
                return Expr {
                    kind: ExprKind::AttrConst {
                        module: String::from(owner.0),
                        name: name.clone(),
                    },
                    span: expr.span,
                };
            }
            expr.clone()
        }
        ExprKind::Binary { op, lhs, rhs } => Expr {
            kind: ExprKind::Binary {
                op: *op,
                lhs: alloc::boxed::Box::new(subst_attr_expr(lhs, subst, owner)),
                rhs: alloc::boxed::Box::new(subst_attr_expr(rhs, subst, owner)),
            },
            span: expr.span,
        },
        ExprKind::Unary { op, expr: inner } => Expr {
            kind: ExprKind::Unary {
                op: *op,
                expr: alloc::boxed::Box::new(subst_attr_expr(inner, subst, owner)),
            },
            span: expr.span,
        },
        ExprKind::Call { callee, args, .. } => Expr {
            kind: ExprKind::Call {
                callee: alloc::boxed::Box::new(subst_attr_expr(callee, subst, owner)),
                args: args
                    .iter()
                    .map(|a| super::ast::CallArg {
                        name: a.name.clone(),
                        name_expr: a
                            .name_expr
                            .as_ref()
                            .map(|e| subst_attr_expr(e, subst, owner)),
                        value: subst_attr_expr(&a.value, subst, owner),
                        is_splat: a.is_splat,
                        span: a.span,
                        text: a.text.clone(),
                    })
                    .collect(),
                trailing_body: None,
                is_pure_call: false,
            },
            span: expr.span,
        },
        ExprKind::Cast { ty, expr: sub } => Expr {
            kind: ExprKind::Cast {
                ty: ty.clone(),
                expr: alloc::boxed::Box::new(subst_attr_expr(sub, subst, owner)),
            },
            span: expr.span,
        },
        ExprKind::InitList(elems) => Expr {
            kind: ExprKind::InitList(
                elems
                    .iter()
                    .map(|el| super::ast::InitElem {
                        designator: el.designator.clone(),
                        is_splat: el.is_splat,
                        value: subst_attr_expr(&el.value, subst, owner),
                        span: el.span,
                    })
                    .collect(),
            ),
            span: expr.span,
        },
        ExprKind::TypedInit { ty, elems } => Expr {
            kind: ExprKind::TypedInit {
                ty: ty.clone(),
                elems: elems
                    .iter()
                    .map(|el| super::ast::InitElem {
                        designator: el.designator.clone(),
                        is_splat: el.is_splat,
                        value: subst_attr_expr(&el.value, subst, owner),
                        span: el.span,
                    })
                    .collect(),
            },
            span: expr.span,
        },
        ExprKind::VectorLit(elems) => Expr {
            kind: ExprKind::VectorLit(
                elems
                    .iter()
                    .map(|e| subst_attr_expr(e, subst, owner))
                    .collect(),
            ),
            span: expr.span,
        },
        ExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        } => Expr {
            kind: ExprKind::Ternary {
                cond: alloc::boxed::Box::new(subst_attr_expr(cond, subst, owner)),
                then_expr: alloc::boxed::Box::new(subst_attr_expr(then_expr, subst, owner)),
                else_expr: alloc::boxed::Box::new(subst_attr_expr(else_expr, subst, owner)),
            },
            span: expr.span,
        },
        ExprKind::CtTernary {
            cond,
            then_expr,
            else_expr,
        } => Expr {
            kind: ExprKind::CtTernary {
                cond: alloc::boxed::Box::new(subst_attr_expr(cond, subst, owner)),
                then_expr: alloc::boxed::Box::new(subst_attr_expr(then_expr, subst, owner)),
                else_expr: alloc::boxed::Box::new(subst_attr_expr(else_expr, subst, owner)),
            },
            span: expr.span,
        },
        ExprKind::Elvis { lhs, rhs } => Expr {
            kind: ExprKind::Elvis {
                lhs: alloc::boxed::Box::new(subst_attr_expr(lhs, subst, owner)),
                rhs: alloc::boxed::Box::new(subst_attr_expr(rhs, subst, owner)),
            },
            span: expr.span,
        },
        ExprKind::Field { base, name } => Expr {
            kind: ExprKind::Field {
                base: alloc::boxed::Box::new(subst_attr_expr(base, subst, owner)),
                name: name.clone(),
            },
            span: expr.span,
        },
        ExprKind::Index {
            base,
            index,
            from_end,
        } => Expr {
            kind: ExprKind::Index {
                base: alloc::boxed::Box::new(subst_attr_expr(base, subst, owner)),
                index: alloc::boxed::Box::new(subst_attr_expr(index, subst, owner)),
                from_end: *from_end,
            },
            span: expr.span,
        },
        _ => expr.clone(),
    }
}

pub(crate) fn section_defines_symbol(sec: &ModuleSection, sym: &str) -> bool {
    fn decls_define(decls: &[TopDecl], sym: &str) -> bool {
        for d in decls {
            match d {
                TopDecl::Struct(s) if s.name == sym => return true,
                TopDecl::Enum(e) if e.name == sym => return true,
                TopDecl::Bitstruct(b) if b.name == sym => return true,
                TopDecl::Typedef(t) if t.name == sym => return true,
                TopDecl::Alias(a) if a.name == sym => return true,
                TopDecl::Interface(i) if i.name == sym => return true,
                TopDecl::Fn(f) if f.receiver_type.is_none() && f.name == sym => return true,
                TopDecl::Macro(m) if m.receiver_type.is_none() && m.name == sym => return true,
                TopDecl::Const(c) if c.name == sym => return true,
                TopDecl::GlobalVar(g) if g.name == sym => return true,
                TopDecl::FaultDef(fd) if fd.names.iter().any(|(n, _)| n == sym) => return true,
                TopDecl::CtIf(ci) => {
                    if decls_define(&ci.then_decls, sym) || decls_define(&ci.else_decls, sym) {
                        return true;
                    }
                }
                TopDecl::CtSwitch { cases, default, .. }
                    if cases.iter().any(|(_, ds)| decls_define(ds, sym))
                        || decls_define(default, sym) =>
                {
                    return true;
                }
                _ => {}
            }
        }
        false
    }
    decls_define(&sec.decls, sym)
}

pub(crate) fn attr_string(attrs: &[Attribute], name: &str) -> Option<String> {
    let a = attrs.iter().find(|a| a.name == name)?;
    if let Some(arg) = a.args.first()
        && let super::ast::ExprKind::StringLit(bytes) = &arg.kind
    {
        return String::from_utf8(bytes.clone()).ok();
    }
    None
}

pub(crate) fn mangle_sym(module: &str, name: &str) -> String {
    let clean = module.replace("::", "_");
    format!("__c3_{clean}_{name}")
}

pub(crate) fn mangle_method(module: &str, recv: &str, name: &str) -> String {
    let cm = module.replace("::", "_");
    let cr: String = recv
        .chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect();
    format!("__c3_{cm}_{cr}_{name}")
}

pub(crate) fn module_inclusion_match(a: &str, b: &str) -> bool {
    if a == b {
        return true;
    }
    let (long, short) = if a.len() > b.len() { (a, b) } else { (b, a) };
    long.starts_with(short) && long.as_bytes()[short.len()..].starts_with(b"::")
}

pub(crate) fn const_val_eq(a: &ConstVal, b: &ConstVal) -> bool {
    match (a, b) {
        (ConstVal::Int(x), ConstVal::Uint(y)) => *x >= 0 && (*x as u128) == *y,
        (ConstVal::Uint(x), ConstVal::Int(y)) => *y >= 0 && *x == (*y as u128),
        _ => a == b,
    }
}

pub(crate) fn const_is_truthy(v: &ConstVal) -> bool {
    match v {
        ConstVal::Bool(b) => *b,
        ConstVal::Int(n) => *n != 0,
        ConstVal::Uint(n) => *n != 0,
        ConstVal::Float(f) => *f != 0.0,
        ConstVal::Null => false,
        ConstVal::String(s) => !s.is_empty(),
        ConstVal::Bytes(s) => s.iter().any(|&b| b != 0),
        ConstVal::Fault(f) => *f != 0,
        ConstVal::Typeid(t) => *t != 0,
        ConstVal::List(v) => !v.is_empty(),
        ConstVal::ListItem { value, .. } => const_is_truthy(value),
        ConstVal::GlobalAddr { .. } | ConstVal::GlobalValue { .. } | ConstVal::Fn(_) => true,
        ConstVal::GlobalSlice { len, .. } => *len != 0,
        ConstVal::Member { .. } => true,
    }
}

pub(crate) struct MacroBodyFrame {
    pub params: Vec<String>,
    pub param_types: Vec<Option<TypeId>>,
    pub stmts: Vec<super::ast::Stmt>,
    pub caller_depth: usize,
    pub caller_ret_depth: usize,
    pub caller_owner_depth: usize,
    pub caller_mod: String,
}

#[derive(Clone)]
pub(crate) struct DirectMemberInfo {
    pub name: String,
    pub ty: TypeId,
    pub offset: u64,
    pub is_nested: bool,
    pub is_anonymous: bool,
    pub tags: Tags,
}

fn generic_item_info(decl: &TopDecl) -> Option<(String, Vec<super::ast::GenericParam>, bool)> {
    match decl {
        TopDecl::Struct(s) if !s.generic_params.is_empty() => Some((
            s.name.clone(),
            s.generic_params.clone(),
            has_attr(&s.attrs, "builtin"),
        )),
        TopDecl::Typedef(t) if !t.generic_params.is_empty() => Some((
            t.name.clone(),
            t.generic_params.clone(),
            has_attr(&t.attrs, "builtin"),
        )),
        TopDecl::Alias(a) if !a.generic_params.is_empty() => Some((
            a.name.clone(),
            a.generic_params.clone(),
            has_attr(&a.attrs, "builtin"),
        )),
        TopDecl::Interface(i) if !i.generic_params.is_empty() => Some((
            i.name.clone(),
            i.generic_params.clone(),
            has_attr(&i.attrs, "builtin"),
        )),
        TopDecl::Fn(f) if f.receiver_type.is_none() && !f.generic_params.is_empty() => Some((
            f.name.clone(),
            f.generic_params.clone(),
            has_attr(&f.attrs, "builtin"),
        )),
        TopDecl::Macro(m) if m.receiver_type.is_none() && !m.generic_params.is_empty() => Some((
            m.name.clone(),
            m.generic_params.clone(),
            has_attr(&m.attrs, "builtin"),
        )),
        TopDecl::Const(c) if !c.generic_params.is_empty() => Some((
            c.name.clone(),
            c.generic_params.clone(),
            has_attr(&c.attrs, "builtin"),
        )),
        _ => None,
    }
}

fn method_generic_receiver_name(decl: &TopDecl) -> Option<String> {
    let recv = match decl {
        TopDecl::Fn(f) => f.receiver_type.as_ref()?,
        TopDecl::Macro(m) => m.receiver_type.as_ref()?,
        _ => return None,
    };
    if let super::ast::TypeExprKind::Named { path, generic_args } = &recv.kind
        && generic_args.is_empty()
    {
        return path.last().cloned();
    }
    None
}
