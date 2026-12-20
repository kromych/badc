//! Multi-module semantic analysis, generic instantiation, and macro expansion for C3.

mod builtins;
mod eval;
mod expr;
mod featdef;
mod fold;
pub use featdef::is_builtin_feature;
mod safety;
mod stmt;
mod types_resolve;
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

use crate::c5::target::Target;

use super::ast::{
    AliasDecl, Attribute, BitstructDecl, ConstDecl, ContractClause, EnumDecl, FnDecl,
    InterfaceDecl, MacroDecl, ModuleFile, ModuleSection, StructDecl, TopDecl, TypeExpr,
    TypedefDecl, VarDecl,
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

/// A named input module unit fed to semantic analysis.
#[derive(Debug, Clone)]
pub struct SourceUnit {
    pub default_module: String,
    pub file_name: String,
    /// When true (auto-discovered imports during per-file `-c` emission), `@export`
    /// items are imported as external declarations instead of re-emitted.
    pub external_only: bool,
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
    pub is_stdlib: bool,
    pub is_noreturn: bool,
    pub is_nodiscard: bool,
    pub is_maydiscard: bool,
    pub is_test: bool,
    pub init_priority: Option<Option<u32>>,
    pub is_finalizer: bool,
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
    pub inout_mode: super::ast::ParamInOutMode,
}

#[derive(Debug, Clone)]
pub(crate) struct GlobalInfo {
    pub id: GlobalId,
    pub name: String,
    pub link_name: String,
    pub ty: TypeId,
    pub is_const: bool,
    pub is_tlocal: bool,
    pub is_extern: bool,
    pub is_exported: bool,
    pub is_external_linkage: bool,
    pub is_nostrip: bool,
    pub is_stdlib: bool,
    pub qualified_name: String,
    pub source_file: u32,
    pub local: Option<crate::c3::hir::StaticLocal>,
    pub artificial: bool,
    /// The checked initializer of a constant, which constant expressions
    /// read its members from.
    pub const_init: Option<TypedExpr>,
}

pub(crate) fn is_stdlib_module_name(m: &str) -> bool {
    m == "std" || m.starts_with("std::") || m == "libc" || m.starts_with("libc::")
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
    pub consts: BTreeMap<String, (TypeId, ConstVal)>,
    pub faults: BTreeMap<String, FaultId>,
    pub globals: BTreeMap<String, GlobalId>,
    pub fns: BTreeMap<String, FnId>,
    pub macros: BTreeMap<String, MacroDecl>,
    pub fn_aliases: BTreeMap<String, (Vec<String>, Vec<super::ast::GenericArg>)>,
    pub expr_aliases: BTreeMap<String, super::ast::Expr>,
    pub item_vis: BTreeMap<String, (Visibility, usize)>,
    pub local_vis: BTreeSet<(usize, String)>,
    pub local_types: BTreeMap<(usize, String), TypeId>,
    pub local_consts: BTreeMap<(usize, String), (TypeId, ConstVal)>,
    pub local_globals: BTreeMap<(usize, String), GlobalId>,
    pub local_fns: BTreeMap<(usize, String), FnId>,
    pub local_macros: BTreeMap<(usize, String), MacroDecl>,
}

pub(crate) type ModuleScope = CowBox<ModuleScopeInner>;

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
            consts: BTreeMap::new(),
            faults: BTreeMap::new(),
            globals: BTreeMap::new(),
            fns: BTreeMap::new(),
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
    pub methods: Vec<(usize, TopDecl)>,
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
    /// The levels the `-W` options give the cataloged warnings.
    pub diag: crate::diag::Config,
    pub runtime_checks: bool,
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
            diag: crate::diag::Config::default(),
            runtime_checks: true,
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
    let mut a = Analyzer::new(target, cfg);
    a.run(units);
    let warnings = a.diag.take();
    if a.errors.is_empty() {
        (Ok(a.finish()), warnings)
    } else {
        (Err(a.errors), warnings)
    }
}

pub(crate) type MethodVisEntry = (String, Visibility, usize);
pub(crate) type MacroMethodEntry = (String, usize, MacroDecl);
pub(crate) type PendingCtExpand = (
    String,
    usize,
    Vec<super::ast::ImportDecl>,
    Vec<Attribute>,
    super::ast::Expr,
    Span,
);
pub(crate) type FnCallMeta = (String, Vec<Option<String>>, Vec<Option<super::ast::Expr>>);

pub(crate) struct Analyzer {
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
    pub(crate) generic_inst_args: BTreeMap<String, Vec<ConstVal>>,
    pub(crate) struct_direct_members: BTreeMap<TypeId, Vec<DirectMemberInfo>>,
    pub(crate) anon_sub_types: BTreeSet<TypeId>,
    pub(crate) faults: Vec<FaultInfo>,
    pub(crate) fn_sigs: Vec<FnSig>,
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
    pub(crate) fn_tags: CowBox<BTreeMap<FnId, Vec<Attribute>>>,
    /// Expanded `@tag("key", val)` attributes attached to struct/bitstruct fields.
    pub(crate) field_tags: BTreeMap<(TypeId, usize), Vec<Attribute>>,
    /// Concrete method declarations indexed by method name during Pass 3 (before Pass 4 registers
    /// all methods), so `$defined(T.copy)` in module-level consts sees declared methods on `T`.
    #[allow(clippy::type_complexity)]
    pub(crate) pending_pass2_methods:
        BTreeMap<String, Vec<(String, usize, Vec<Attribute>, TopDecl)>>,
    /// User-defined attribute macros (`attrmacro @Foo(x) = @cname(x), ...;`).
    pub(crate) attr_defs: BTreeMap<String, super::ast::AttrDefDecl>,
    pub(crate) operators: CowBox<BTreeMap<(TypeId, OperatorKind), Vec<FnId>>>,
    pub(crate) symmetric_ops: CowBox<BTreeMap<(TypeId, OperatorKind), Vec<FnId>>>,
    #[allow(clippy::type_complexity)]
    pub(crate) macro_operators:
        BTreeMap<(TypeId, OperatorKind, bool), Vec<(String, usize, MacroDecl)>>,
    pub(crate) globals: Vec<GlobalInfo>,
    pub(crate) global_inits: Vec<Option<GlobalInit>>,
    pub(crate) typed_fns: Vec<TypedFn>,
    pub(crate) pending_fn_bodies: Vec<(String, usize, FnId, FnDecl)>,
    pub(crate) pending_structs: Vec<(String, usize, TypeId, StructDecl)>,
    pub(crate) all_resolved_structs: Vec<ResolvedStructRecord>,
    pub(crate) all_resolved_struct_tids: BTreeSet<TypeId>,
    pub(crate) layout_dependent_consts: Vec<ResolvedConstRecord>,
    pub(crate) structs_need_fixpoint: bool,
    pub(crate) pending_interfaces: Vec<(String, usize, TypeId, InterfaceDecl)>,
    pub(crate) pending_ct_asserts: Vec<(
        String,
        usize,
        super::ast::Expr,
        Option<super::ast::Expr>,
        Span,
    )>,
    pub(crate) struct_interfaces: Vec<(String, TypeId, Vec<TypeExpr>, Span)>,
    pub(crate) used_iface_impls: BTreeSet<(TypeId, TypeId)>,
    pub(crate) pending_ct_echos: Vec<(String, usize, super::ast::Expr, Span)>,
    pub(crate) pending_ct_expands: Vec<PendingCtExpand>,
    pub(crate) global_tags: BTreeMap<GlobalId, Vec<Attribute>>,
    pub(crate) local_tags: BTreeMap<super::hir::LocalId, Vec<Attribute>>,
    pub(crate) type_tags: BTreeMap<TypeId, Vec<Attribute>>,
    pub(crate) param_tags: BTreeMap<(FnId, usize), Vec<Attribute>>,
    pub(crate) fn_typeof_cache: BTreeMap<FnId, TypeId>,
    pub(crate) fn_type_origin: BTreeMap<TypeId, FnId>,
    pub(crate) iface_method_typeof_cache: BTreeMap<(TypeId, String), TypeId>,
    pub(crate) iface_method_type_origin: BTreeMap<TypeId, (TypeId, String)>,
    pub(crate) param_struct_cache: BTreeMap<u64, TypeId>,
    pub(crate) fn_type_param_names: BTreeMap<TypeId, Vec<String>>,
    pub(crate) pass4_complete: bool,
    pub(crate) pending_aliases: Vec<(String, usize, AliasDecl)>,
    pub(crate) pending_typedefs: Vec<(String, usize, TypeId, TypedefDecl)>,
    pub(crate) pending_bitstructs: Vec<(String, usize, TypeId, BitstructDecl)>,
    pub(crate) pending_consts: Vec<(String, usize, ConstDecl)>,
    pub(crate) pending_globals: Vec<(String, usize, GlobalId, VarDecl)>,
    pub(crate) pending_enums: Vec<(String, usize, TypeId, EnumDecl)>,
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
    pub(crate) runtime_checks: bool,
    pub(crate) in_addr_of_deref: bool,
    pub(crate) cur_mod: String,
    pub(crate) cur_unit_idx: usize,
    /// Outermost macro call-site `(span, caller_module, caller_unit_idx)` so `$$LINE`/`$$FILE`/`$$MODULE`
    /// expand to the caller's location even through nested macro calls.
    pub(crate) macro_call_site: Option<(Span, String, usize)>,
    /// True while checking a global or static-local initializer (so temporary storage
    /// for `&&expr` and slice literals lives in static `.data` instead of a stack frame).
    pub(crate) in_global_init: bool,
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
    pub(crate) last_ct_ret_ty: Option<TypeId>,
    /// Hygienic `#expr` macro parameter frames.
    pub(crate) macro_expr_frames: Vec<BTreeMap<String, Option<MacroExprBinding>>>,
    /// Trailing `@body` macro blocks with caller scope, return, module, and owner-stack depths.
    pub(crate) macro_body_frames: Vec<MacroBodyFrame>,
    /// Variadic macro extra arguments (`$vacount`, `$vaarg`, `$vasplat`).
    pub(crate) macro_va_frames: Vec<MacroVaFrame>,
    /// Active macro return targets so `return` anywhere inside a macro returns from the macro.
    pub(crate) macro_ret_stack: Vec<MacroReturnTarget>,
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
    /// Cached static backing globals for aggregate/slice `const` declarations so addresses stay stable.
    pub(crate) const_backing_globals: BTreeMap<(String, String), GlobalId>,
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
    pub(crate) weak_globals: BTreeMap<(String, String), (TypeId, Span, u32, bool)>,
    pub(crate) weak_consts: BTreeMap<(String, String), (bool, Span, u32, bool)>,
    pub(crate) weak_fns: BTreeMap<(String, String), (FnId, Span, u32, bool)>,
    pub(crate) weak_type_aliases: BTreeMap<(String, String), (String, String)>,
    pub(crate) declared_mod_types: BTreeSet<(String, String)>,
    pub(crate) all_aliases: Vec<(String, usize, AliasDecl, Vec<Attribute>)>,
    pub(crate) pending_tag_value_checks: Vec<(String, usize, super::ast::Expr, Span)>,
    pub(crate) fatal_errors: Vec<C3Error>,
    pub(crate) nopadding_types: BTreeSet<TypeId>,
    pub(crate) fam_struct_types: BTreeSet<TypeId>,
    pub(crate) validated_struct_tids: BTreeSet<TypeId>,
    pub(crate) pending_array_elem_checks: Vec<(usize, TypeId, Span)>,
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
    pub(crate) evaluating_global: Option<GlobalId>,
    pub(crate) evaluating_local_init: Option<LocalId>,
    pub(crate) macro_unbound_ellipsis_params: BTreeSet<String>,
    pub(crate) macro_unbound_frames: Vec<BTreeSet<String>>,
    pub(crate) macro_bound_frames: Vec<BTreeSet<String>>,
    pub(crate) in_addr_of_operand: u32,
    pub(crate) in_write_lhs: u32,
    pub(crate) fn_type_call_meta: BTreeMap<TypeId, FnCallMeta>,
    pub(crate) fn_raw_opt_returns: BTreeMap<FnId, (String, Vec<super::ast::Expr>)>,
    pub(crate) fn_format_attrs: BTreeMap<FnId, Vec<super::ast::Attribute>>,
    pub(crate) alias_opt_returns: BTreeMap<(String, String), Vec<super::ast::Expr>>,
    pub(crate) switch_nextcases: Vec<(u32, Vec<(TypedExpr, Span)>)>,
    pub(crate) lifted_opt_call_spans: BTreeSet<Span>,
    pub(crate) in_unevaluated_context: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct PendingGenericDocContract {
    pub inst_mod: String,
    pub tenv: BTreeMap<String, TypeId>,
    pub cenv: BTreeMap<String, ConstVal>,
    pub ctenv: BTreeMap<String, TypeId>,
    pub docs: super::ast::DocContractSpec,
    pub call_span: Span,
    pub call_unit_idx: usize,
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
pub(crate) struct ResolvedConstRecord {
    pub mname: String,
    pub uidx: usize,
    pub decl: ConstDecl,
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

#[derive(Debug, Clone)]
pub(crate) struct MacroVaFrame {
    pub args: Vec<super::ast::Expr>,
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
    fn new(target: Target, cfg: &SemaConfig) -> Self {
        let mut a = Self {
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
            attr_defs: BTreeMap::new(),
            operators: CowBox::default(),
            symmetric_ops: CowBox::default(),
            macro_operators: BTreeMap::new(),
            globals: Vec::new(),
            global_inits: Vec::new(),
            typed_fns: Vec::new(),
            pending_fn_bodies: Vec::new(),
            pending_structs: Vec::new(),
            all_resolved_structs: Vec::new(),
            all_resolved_struct_tids: BTreeSet::new(),
            layout_dependent_consts: Vec::new(),
            structs_need_fixpoint: false,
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
            pending_globals: Vec::new(),
            pending_enums: Vec::new(),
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
            runtime_checks: cfg.runtime_checks,
            in_addr_of_deref: false,
            cur_mod: String::new(),
            cur_unit_idx: 0,
            macro_call_site: None,
            in_global_init: false,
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
            last_ct_ret_ty: None,
            macro_expr_frames: Vec::new(),
            macro_body_frames: Vec::new(),
            macro_va_frames: Vec::new(),
            macro_ret_stack: Vec::new(),
            macro_owner_stack: Vec::new(),
            macro_scope_floors: Vec::new(),
            ct_var_env: BTreeMap::new(),
            ct_var_types: BTreeMap::new(),
            ct_untyped_vars: BTreeSet::new(),
            ct_type_env: BTreeMap::new(),
            lambda_ct_envs: BTreeMap::new(),
            lambda_cache: BTreeMap::new(),
            const_backing_globals: BTreeMap::new(),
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
            evaluating_global: None,
            evaluating_local_init: None,
            macro_unbound_ellipsis_params: BTreeSet::new(),
            macro_unbound_frames: Vec::new(),
            macro_bound_frames: Vec::new(),
            in_addr_of_operand: 0,
            in_write_lhs: 0,
            fn_type_call_meta: BTreeMap::new(),
            fn_raw_opt_returns: BTreeMap::new(),
            fn_format_attrs: BTreeMap::new(),
            alias_opt_returns: BTreeMap::new(),
            switch_nextcases: Vec::new(),
            lifted_opt_call_spans: BTreeSet::new(),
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
            Target::LinuxX64 | Target::WindowsX64 => {
                self.features.insert(String::from("X86_64"));
            }
            Target::MacOSAarch64 | Target::LinuxAarch64 | Target::WindowsAarch64 => {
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
            if let Some(ad) = self.attr_defs.get(&a.name) {
                let mut subst: BTreeMap<&str, &super::ast::Expr> = BTreeMap::new();
                for (p, arg) in ad.params.iter().zip(a.args.iter()) {
                    subst.insert(p.as_str(), arg);
                }
                let mut body_expanded = Vec::with_capacity(ad.body.len());
                for ba in &ad.body {
                    let args = ba.args.iter().map(|e| subst_attr_expr(e, &subst)).collect();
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
        let expanded = self.expand_attrs(attrs);
        for a in &expanded {
            if a.name == "feat" && !a.args.is_empty() {
                let any_ok = a.args.iter().any(|arg| self.eval_feature_expr(arg));
                if !any_ok {
                    return false;
                }
            }
            if a.name == "if"
                && let Some(cond) = a.args.first()
                && let Some(cv) = self.eval_const_expr(cond)
                && !const_is_truthy(&cv)
            {
                return false;
            }
        }
        true
    }

    /// The value of a `$if` condition. A condition that does not fold to a
    /// constant is an error, a path in it that names nothing reported as
    /// such, and takes the `$else` branch.
    pub(crate) fn ct_if_condition(&mut self, cond: &super::ast::Expr) -> bool {
        use super::ast::ExprKind;
        let err_mark = self.errors.len();
        if let Some(v) = self.eval_const_expr(cond) {
            return const_is_truthy(&v);
        }
        let mut operands = alloc::vec![cond];
        while let Some(e) = operands.pop() {
            match &e.kind {
                ExprKind::Unary { expr, .. } => operands.push(expr),
                ExprKind::Binary { lhs, rhs, .. } => operands.extend([&**lhs, &**rhs]),
                ExprKind::Path {
                    segments,
                    generic_args,
                } => {
                    let _ = self.check_path_expr(segments, generic_args, e.span);
                }
                _ => {}
            }
        }
        if self.errors.len() == err_mark {
            let _ = self.check_expr(cond, None);
        }
        if self.errors.len() == err_mark {
            self.err(
                cond.span,
                "Compile time evaluation requires a compile time constant value.",
            );
        }
        false
    }

    /// Evaluate `@if(...)` attributes returning `Some(true)` if all hold, `Some(false)` if any
    /// definitely fails, or `None` if a condition cannot yet be evaluated.
    pub(crate) fn eval_if_attrs_status(&mut self, attrs: &[Attribute]) -> Option<bool> {
        let expanded = self.expand_attrs(attrs);
        let mut unknown = false;
        for a in &expanded {
            if a.name == "feat" && !a.args.is_empty() {
                let any_ok = a.args.iter().any(|arg| self.eval_feature_expr(arg));
                if !any_ok {
                    return Some(false);
                }
            }
            if a.name == "if"
                && let Some(cond) = a.args.first()
            {
                let err_mark = self.errors.len();
                let res = self.eval_const_expr(cond);
                if self.errors.len() > err_mark {
                    self.errors.truncate(err_mark);
                    unknown = true;
                } else if let Some(cv) = res {
                    if !const_is_truthy(&cv) {
                        return Some(false);
                    }
                } else {
                    unknown = true;
                }
            }
        }
        if unknown { None } else { Some(true) }
    }

    fn register_free_macro(
        &mut self,
        mname: &str,
        m: super::ast::MacroDecl,
        sec_attrs: &[Attribute],
    ) {
        let is_weak = has_attr(&m.attrs, "weak") || has_attr(sec_attrs, "weak");
        if is_weak
            && self
                .modules
                .get(mname)
                .and_then(|s| s.macros.get(&m.name))
                .is_some_and(|existing| !has_attr(&existing.attrs, "weak"))
        {
            return;
        }
        let vis = visibility_of(&m.attrs, sec_attrs);
        self.record_vis(mname, &m.name, &m.attrs, sec_attrs);
        self.macro_units
            .insert((String::from(mname), m.name.clone()), self.cur_unit_idx);
        if has_attr(&m.attrs, "builtin") {
            self.prelude_macro_origin
                .insert(m.name.clone(), String::from(mname));
            self.macro_units.insert(
                (String::from("__prelude__"), m.name.clone()),
                self.cur_unit_idx,
            );
            self.modules
                .get_mut("__prelude__")
                .unwrap()
                .macros
                .insert(m.name.clone(), m.clone());
        }
        let scope = self.modules.get_mut(mname).unwrap();
        if vis == Visibility::Local {
            scope
                .local_macros
                .insert((self.cur_unit_idx, m.name.clone()), m.clone());
            scope.macros.entry(m.name.clone()).or_insert(m);
        } else {
            scope.macros.insert(m.name.clone(), m);
        }
    }

    fn check_pending_ct_asserts(&mut self) {
        let asserts = core::mem::take(&mut self.pending_ct_asserts);
        let saved_mod = self.cur_mod.clone();
        let saved_unit = self.cur_unit_idx;
        for (mname, uidx, cond, msg, span) in asserts {
            self.cur_mod = mname;
            self.cur_unit_idx = uidx;
            let err_before = self.errors.len();
            match self.eval_const_expr(&cond) {
                Some(v) if !const_is_truthy(&v) => {
                    let m = msg
                        .as_ref()
                        .and_then(|e| self.eval_const_expr(e))
                        .and_then(|cv| match cv {
                            ConstVal::String(b) => String::from_utf8(b).ok(),
                            _ => None,
                        })
                        .unwrap_or_else(|| String::from("$assert failed"));
                    self.err(span, m);
                }
                None if self.errors.len() == err_before => {
                    self.err(
                        cond.span,
                        "Compile time evaluation requires a compile time constant value.",
                    );
                }
                _ => {}
            }
        }
        let echos = core::mem::take(&mut self.pending_ct_echos);
        for (mname, uidx, expr, _span) in echos {
            self.cur_mod = mname;
            self.cur_unit_idx = uidx;
            let _ = self.eval_const_expr(&expr);
        }
        self.cur_mod = saved_mod;
        self.cur_unit_idx = saved_unit;
    }

    fn expand_pending_ct_expands(
        &mut self,
        concrete_sections: &mut Vec<(usize, String, ModuleSection)>,
    ) {
        for _ in 0..8 {
            let expands = core::mem::take(&mut self.pending_ct_expands);
            if expands.is_empty() {
                break;
            }
            for (mname, uidx, imports, attrs, expr, span) in expands {
                self.cur_mod = mname.clone();
                self.cur_unit_idx = uidx;
                self.in_top_level_ct_expand = true;
                let expand_res = self.eval_const_expr(&expr);
                self.in_top_level_ct_expand = false;
                let Some(ConstVal::String(bytes)) = expand_res else {
                    self.err(span, "$expand requires a compile-time string");
                    continue;
                };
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
            self.index_pending_pass2_methods(concrete_sections);
            self.resolve_pending_types_and_consts();
        }
    }

    fn seed_builtin_aliases(&mut self) {
        // C3's built-in prelude types: `String = char[]`, `ZString = char*`, `WString = ushort*`.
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

    pub(crate) fn err(&mut self, span: Span, msg: impl Into<String>) {
        let mut e = C3Error::new(Phase::Sema, span, msg);
        if let Some(fname) = self.unit_files.get(self.cur_unit_idx)
            && !fname.is_empty()
        {
            e = e.with_file(fname.clone());
        }
        self.errors.push(e);
    }

    /// Reports the cataloged warning `code` at `span` in the current unit, at
    /// the level the `-W` options give it.
    pub(crate) fn warn(&mut self, code: crate::diag::Code, span: Span, msg: impl Into<String>) {
        let ui = self.cur_unit_idx;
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
            is_stdlib: is_stdlib_module_name(&self.cur_mod),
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
        for _ in 0..16 {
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
        let mut raw_consts: Vec<(usize, String, ConstDecl)> = Vec::new();
        for (unit_idx, mname, sec) in sections {
            self.cur_unit_idx = *unit_idx;
            self.cur_mod = mname.clone();
            for decl in &sec.decls {
                match decl {
                    TopDecl::Enum(e)
                        if !has_attr(&e.attrs, "if") && self.feat_attrs_enabled(&e.attrs) =>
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
                            if e.backing
                                .as_ref()
                                .is_none_or(|t| self.can_resolve_type_silently(t))
                            {
                                self.set_enum_backing_layout(mname, tid, e);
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
                        self.attr_defs.insert(ad.name.clone(), ad.clone());
                    }
                    TopDecl::Const(c)
                        if c.generic_params.is_empty()
                            && !has_attr(&c.attrs, "if")
                            && self.feat_attrs_enabled(&c.attrs) =>
                    {
                        raw_consts.push((*unit_idx, mname.clone(), c.clone()));
                    }
                    _ => {}
                }
            }
        }
        // Fixpoint evaluation of scalar constants (handles forward refs like NATIVE_STACKTRACE).
        let mut remaining = raw_consts;
        for _ in 0..8 {
            let mut next = Vec::new();
            let mut progressed = false;
            for (unit_idx, mname, c) in remaining {
                if matches!(
                    c.value.kind,
                    super::ast::ExprKind::InitList(_)
                        | super::ast::ExprKind::TypedInit { .. }
                        | super::ast::ExprKind::VectorLit(_)
                ) || c.ty.as_ref().is_some_and(|t| {
                    matches!(
                        t.kind,
                        super::ast::TypeExprKind::InferredArray(_)
                            | super::ast::TypeExprKind::InferredVector(_)
                    )
                }) {
                    continue;
                }
                self.cur_unit_idx = unit_idx;
                self.cur_mod = mname.clone();
                let err_mark = self.errors.len();
                let eval_res = self.eval_const_typed(&c.value);
                if self.errors.len() > err_mark {
                    self.errors.truncate(err_mark);
                    next.push((unit_idx, mname, c));
                    continue;
                }
                if let Some((eval_ty, val)) = eval_res {
                    let ty =
                        c.ty.as_ref()
                            .filter(|t| self.can_resolve_type_silently(t))
                            .map(|t| self.resolve_const_type(t, &c.value, Some(&val)))
                            .unwrap_or(eval_ty);
                    if has_attr(&c.attrs, "builtin") {
                        self.modules
                            .get_mut("__prelude__")
                            .unwrap()
                            .consts
                            .insert(c.name.clone(), (ty, val.clone()));
                    }
                    self.modules
                        .get_mut(&mname)
                        .unwrap()
                        .consts
                        .insert(c.name.clone(), (ty, val));
                    progressed = true;
                } else {
                    next.push((unit_idx, mname, c));
                }
            }
            remaining = next;
            if !progressed || remaining.is_empty() {
                break;
            }
        }
    }

    fn run(&mut self, units: &[SourceUnit]) {
        self.unit_files = units.iter().map(|u| u.file_name.clone()).collect();
        self.unit_external_only = units.iter().map(|u| u.external_only).collect();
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
                                self.attr_defs.insert(ad.name.clone(), ad.clone());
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
        self.index_pending_pass2_methods(&concrete_sections);

        // Pass 3: resolve aliases, typedefs, enums, bitstructs, struct layouts, interfaces, consts.
        self.resolve_pending_types_and_consts();
        self.expand_pending_ct_expands(&mut concrete_sections);
        self.pending_pass2_methods.clear();

        // Pass 4: register globals and function signatures (including methods and operators).
        for (unit_idx, mname, sec) in &concrete_sections {
            self.cur_unit_idx = *unit_idx;
            self.register_section_pass2(mname, sec);
        }
        self.pass4_complete = true;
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

    fn index_pending_pass2_methods(
        &mut self,
        concrete_sections: &[(usize, String, ModuleSection)],
    ) {
        self.pending_pass2_methods.clear();
        for (unit_idx, mname, sec) in concrete_sections {
            self.cur_mod = mname.clone();
            self.cur_unit_idx = *unit_idx;
            let decls = self.flatten_ct_top_decls_inner(&sec.decls, true);
            for decl in decls {
                if generic_item_info(&decl).is_some() {
                    continue;
                }
                if let Some(base_tname) = method_generic_receiver_name(&decl)
                    && self
                        .generic_items
                        .contains_key(&(mname.clone(), base_tname))
                {
                    continue;
                }
                let method_name = match &decl {
                    TopDecl::Fn(f) if f.receiver_type.is_some() => Some(f.name.clone()),
                    TopDecl::Macro(m) if m.receiver_type.is_some() => Some(m.name.clone()),
                    _ => None,
                };
                if let Some(name) = method_name {
                    self.pending_pass2_methods.entry(name).or_default().push((
                        mname.clone(),
                        *unit_idx,
                        sec.attrs.clone(),
                        decl,
                    ));
                }
            }
        }
    }

    /// On-demand registration of Pass-4 methods during Pass-3 `$defined(T.method)` probes so
    /// generic module constants (e.g. `HashMap::COPY_KEYS = types::implements_copy(String)`) see
    /// methods declared on concrete types before Pass 4 runs.
    pub(crate) fn ensure_pending_method_registered(&mut self, tid: TypeId, method_name: &str) {
        if self.pending_pass2_methods.is_empty() || !self.in_defined_probe {
            return;
        }
        if self.find_method_for_type(tid, method_name).is_some()
            || self.has_macro_method_for_type(tid, method_name)
        {
            return;
        }
        let Some(candidates) = self.pending_pass2_methods.get(method_name).cloned() else {
            return;
        };
        let mut target_tys = alloc::vec![tid];
        let mut cur = tid;
        for _ in 0..16 {
            if let super::types::TypeKind::Distinct { inner, .. } = self.types.get(cur).kind {
                if !target_tys.contains(&inner) {
                    target_tys.push(inner);
                }
                cur = inner;
            } else {
                break;
            }
        }
        for (_, anc) in self.types.inline_ancestors(tid) {
            if !target_tys.contains(&anc) {
                target_tys.push(anc);
            }
            let u = self.types.unwrap_distinct(anc);
            if !target_tys.contains(&u) {
                target_tys.push(u);
            }
        }
        let saved_mod = self.cur_mod.clone();
        let saved_unit = self.cur_unit_idx;
        for (mname, uidx, sec_attrs, decl) in candidates {
            self.cur_mod = mname.clone();
            self.cur_unit_idx = uidx;
            let recv_ty = match &decl {
                TopDecl::Fn(f) => f.receiver_type.as_ref(),
                TopDecl::Macro(m) => m.receiver_type.as_ref(),
                _ => None,
            };
            let Some(recv_te) = recv_ty else {
                continue;
            };
            let err_mark = self.errors.len();
            if !self.can_resolve_type_silently(recv_te) {
                self.errors.truncate(err_mark);
                continue;
            }
            let rtid = self.resolve_type(recv_te);
            if self.errors.len() > err_mark || !target_tys.contains(&rtid) {
                self.errors.truncate(err_mark);
                continue;
            }
            let synth_sec = ModuleSection {
                name: Vec::new(),
                generic_params: Vec::new(),
                attrs: sec_attrs,
                doc_contracts: None,
                imports: Vec::new(),
                decls: alloc::vec![decl],
                span: Span::new(0, 0),
            };
            self.register_section_pass2(&mname, &synth_sec);
            self.errors.truncate(err_mark);
        }
        self.cur_mod = saved_mod;
        self.cur_unit_idx = saved_unit;
    }

    pub(crate) fn find_method_for_type(
        &self,
        concrete_ty: TypeId,
        method_name: &str,
    ) -> Option<(FnId, u64)> {
        let base_concrete = self.types.unwrap_distinct(concrete_ty);
        if let Some(&fid) = self
            .methods
            .get(&(concrete_ty, String::from(method_name)))
            .or_else(|| {
                self.methods
                    .get(&(base_concrete, String::from(method_name)))
            })
        {
            return Some((fid, 0));
        }
        for (off, anc_ty) in self.types.inline_ancestors(concrete_ty) {
            let anc_base = self.types.unwrap_distinct(anc_ty);
            if let Some(&fid) = self
                .methods
                .get(&(anc_ty, String::from(method_name)))
                .or_else(|| self.methods.get(&(anc_base, String::from(method_name))))
            {
                return Some((fid, off));
            }
        }
        None
    }

    pub(crate) fn type_implements_interface(
        &self,
        concrete_ty: TypeId,
        iface_ty: TypeId,
    ) -> Result<(), String> {
        let Some(il) = self.types.interface_layout(iface_ty) else {
            return Ok(());
        };
        for m in &il.methods {
            if m.is_optional {
                continue;
            }
            let Some((fid, _)) = self.find_method_for_type(concrete_ty, &m.name) else {
                return Err(format!(
                    "type `{}` does not implement interface `{}`: missing method `{}`",
                    self.types.type_name(concrete_ty),
                    il.name,
                    m.name
                ));
            };
            let sig = &self.fn_sigs[fid.0 as usize];
            let impl_args = sig.params.len().saturating_sub(1);
            if impl_args != m.params.len() {
                return Err(format!(
                    "type `{}` method `{}` takes {} arg(s), interface `{}` expects {}",
                    self.types.type_name(concrete_ty),
                    m.name,
                    impl_args,
                    il.name,
                    m.params.len()
                ));
            }
            if sig.ret != m.ret {
                return Err(format!(
                    "type `{}` method `{}` returns `{}`, interface `{}` expects `{}`",
                    self.types.type_name(concrete_ty),
                    m.name,
                    self.types.type_name(sig.ret),
                    il.name,
                    self.types.type_name(m.ret)
                ));
            }
            for (i, (&exp_p, got_p)) in m.params.iter().zip(sig.params.iter().skip(1)).enumerate() {
                if got_p.ty != exp_p {
                    return Err(format!(
                        "type `{}` method `{}` param {} has type `{}`, interface `{}` expects `{}`",
                        self.types.type_name(concrete_ty),
                        m.name,
                        i + 1,
                        self.types.type_name(got_p.ty),
                        il.name,
                        self.types.type_name(exp_p)
                    ));
                }
            }
        }
        Ok(())
    }

    fn verify_declared_interfaces(&mut self) {
        let decls = core::mem::take(&mut self.struct_interfaces);
        for (mname, stid, ifaces, span) in decls {
            self.cur_mod = mname;
            for te in ifaces {
                let itid = self.resolve_type(&te);
                if self.types.is_interface(itid) {
                    if let Err(msg) = self.type_implements_interface(stid, itid) {
                        self.err(span, msg);
                    } else {
                        self.used_iface_impls.insert((stid, itid));
                    }
                } else {
                    self.err(
                        te.span,
                        format!("`{}` is not an interface", self.types.type_name(itid)),
                    );
                }
            }
        }
    }

    fn insert_mod_type(
        &mut self,
        mname: &str,
        name: String,
        tid: TypeId,
        item_attrs: &[Attribute],
        sec_attrs: &[Attribute],
    ) {
        let vis = visibility_of(item_attrs, sec_attrs);
        let m = self.modules.get_mut(mname).unwrap();
        if vis == Visibility::Local {
            m.local_types.insert((self.cur_unit_idx, name.clone()), tid);
            m.types.entry(name.clone()).or_insert(tid);
        } else {
            m.types.insert(name.clone(), tid);
        }
        let is_core_prelude_override = (mname == "std::core::string"
            && matches!(name.as_str(), "String" | "ZString" | "WString"))
            || (mname == "std::core::mem::alloc" && name == "Allocator");
        if has_attr(item_attrs, "builtin") || is_core_prelude_override {
            self.modules
                .get_mut("__prelude__")
                .unwrap()
                .types
                .insert(name.clone(), tid);
        }
        self.record_vis(mname, &name, item_attrs, sec_attrs);
    }

    fn resolve_const_type(
        &mut self,
        ty_ast: &TypeExpr,
        init_expr: &super::ast::Expr,
        eval_val: Option<&ConstVal>,
    ) -> TypeId {
        let is_syntactically_empty = match &init_expr.kind {
            super::ast::ExprKind::InitList(elems)
            | super::ast::ExprKind::TypedInit { elems, .. } => elems.is_empty(),
            super::ast::ExprKind::VectorLit(elems) => elems.is_empty(),
            super::ast::ExprKind::StringLit(b) | super::ast::ExprKind::BytesLit(b) => b.is_empty(),
            _ => false,
        };
        match &ty_ast.kind {
            super::ast::TypeExprKind::InferredArray(elem_te) => {
                let elem_ty = self.resolve_type(elem_te);
                let raw_len = self.infer_const_seq_len(init_expr, elem_ty, false, eval_val);
                let len = if raw_len == 0 && eval_val.is_none() && !is_syntactically_empty {
                    0
                } else {
                    self.check_inferred_seq_len(raw_len, false, ty_ast.span)
                };
                self.types.make_array(elem_ty, len)
            }
            super::ast::TypeExprKind::InferredVector(elem_te) => {
                let elem_ty = self.resolve_type(elem_te);
                let raw_len = self.infer_const_seq_len(init_expr, elem_ty, true, eval_val);
                let len = if raw_len == 0 && eval_val.is_none() && !is_syntactically_empty {
                    0
                } else {
                    self.check_inferred_seq_len(raw_len, true, ty_ast.span)
                };
                self.types.make_vector(elem_ty, len)
            }
            _ => self.resolve_type(ty_ast),
        }
    }

    fn infer_const_seq_len(
        &mut self,
        init_expr: &super::ast::Expr,
        elem_ty: TypeId,
        is_vec: bool,
        eval_val: Option<&ConstVal>,
    ) -> u64 {
        match &init_expr.kind {
            super::ast::ExprKind::BytesLit(b) | super::ast::ExprKind::StringLit(b) => {
                if is_vec {
                    b.len() as u64
                } else {
                    let esz = self.types.size_of(elem_ty).max(1);
                    (b.len() as u64) / esz
                }
            }
            super::ast::ExprKind::Cast { expr: inner, .. } => {
                self.infer_const_seq_len(inner, elem_ty, is_vec, eval_val)
            }
            super::ast::ExprKind::InitList(_)
            | super::ast::ExprKind::TypedInit { .. }
            | super::ast::ExprKind::VectorLit(_) => self.infer_init_array_len(init_expr),
            _ => match eval_val {
                Some(ConstVal::Bytes(b)) | Some(ConstVal::String(b)) => {
                    if is_vec {
                        b.len() as u64
                    } else {
                        let esz = self.types.size_of(elem_ty).max(1);
                        (b.len() as u64) / esz
                    }
                }
                Some(ConstVal::List(items)) => items.len() as u64,
                _ => self.infer_init_array_len(init_expr),
            },
        }
    }

    fn insert_mod_const(
        &mut self,
        mname: &str,
        unit_idx: usize,
        c: &ConstDecl,
        ty: TypeId,
        mut val: ConstVal,
    ) {
        if let ConstVal::String(ref b) = val
            && let Some((elem, len)) = self.types.array_info(ty)
            && !self.types.is_vector(ty)
            && self.types.int_info(elem).is_some_and(|(bits, _)| bits == 8)
            && (b.len() as u64) <= len
        {
            let mut padded = b.clone();
            padded.resize(len as usize, 0);
            val = ConstVal::Bytes(padded);
        }
        let is_local = self
            .modules
            .get(mname)
            .is_some_and(|m| m.local_vis.contains(&(unit_idx, c.name.clone())));
        if has_attr(&c.attrs, "builtin") {
            self.modules
                .get_mut("__prelude__")
                .unwrap()
                .consts
                .insert(c.name.clone(), (ty, val.clone()));
        }
        let m = self.modules.get_mut(mname).unwrap();
        if is_local {
            m.local_consts
                .insert((unit_idx, c.name.clone()), (ty, val.clone()));
            m.consts.entry(c.name.clone()).or_insert((ty, val));
        } else {
            m.consts.insert(c.name.clone(), (ty, val));
        }
    }

    pub(crate) fn register_section_pass1(&mut self, mname: &str, sec: &ModuleSection) {
        self.cur_mod = String::from(mname);
        self.record_raw_imports(mname, &sec.imports);
        self.record_unit_section_imports(mname, self.cur_unit_idx, sec);
        let scope = self
            .modules
            .entry(String::from(mname))
            .or_insert_with(ModuleScope::new);
        let prelude_name = String::from("__prelude__");
        if !scope.imports.contains(&prelude_name) {
            scope.imports.push(prelude_name);
        }
        for imp in &sec.imports {
            let p = imp.path.join("::");
            if !scope.imports.contains(&p) {
                scope.imports.push(p);
            }
        }
        let decls = self.flatten_ct_top_decls_inner(&sec.decls, true);
        for decl in decls {
            if let Some((item_name, gparams, is_builtin)) = generic_item_info(&decl) {
                if is_builtin {
                    self.builtin_generic_items
                        .insert(item_name.clone(), String::from(mname));
                }
                self.generic_items.insert(
                    (String::from(mname), item_name),
                    GenericItemTemplate {
                        unit_idx: self.cur_unit_idx,
                        generic_params: gparams,
                        imports: sec.imports.clone(),
                        sec_attrs: sec.attrs.clone(),
                        decl,
                        methods: Vec::new(),
                    },
                );
                continue;
            }
            match decl {
                TopDecl::Struct(s) => {
                    let packed = has_attr(&s.attrs, "packed");
                    let tid = self.types.alloc_struct_placeholder(
                        format!("{mname}::{}", s.name),
                        s.is_union,
                        packed,
                    );
                    self.record_declared_mod_type(
                        mname,
                        &s.name,
                        &s.attrs,
                        &sec.attrs,
                        Some(tid),
                        true,
                        s.span,
                    );
                    self.insert_mod_type(mname, s.name.clone(), tid, &s.attrs, &sec.attrs);
                    if !s.interfaces.is_empty() {
                        self.struct_interfaces.push((
                            String::from(mname),
                            tid,
                            s.interfaces.clone(),
                            s.span,
                        ));
                    }
                    self.pending_structs
                        .push((String::from(mname), self.cur_unit_idx, tid, s));
                }
                TopDecl::Interface(iface) => {
                    let tid = self
                        .types
                        .add_interface_placeholder(format!("{mname}::{}", iface.name));
                    self.record_declared_mod_type(
                        mname,
                        &iface.name,
                        &iface.attrs,
                        &sec.attrs,
                        Some(tid),
                        false,
                        iface.span,
                    );
                    self.insert_mod_type(mname, iface.name.clone(), tid, &iface.attrs, &sec.attrs);
                    self.pending_interfaces.push((
                        String::from(mname),
                        self.cur_unit_idx,
                        tid,
                        iface,
                    ));
                }
                TopDecl::Enum(e) => {
                    self.record_declared_mod_type(
                        mname, &e.name, &e.attrs, &sec.attrs, None, false, e.span,
                    );
                    let vis = visibility_of(&e.attrs, &sec.attrs);
                    if vis != Visibility::Local
                        && self
                            .modules
                            .get(mname)
                            .and_then(|m| m.types.get(&e.name))
                            .is_some()
                    {
                        continue;
                    }
                    if vis == Visibility::Local
                        && self.modules.get(mname).is_some_and(|m| {
                            m.local_types
                                .contains_key(&(self.cur_unit_idx, e.name.clone()))
                        })
                    {
                        continue;
                    }
                    let placeholder = self.types.add_enum(super::types::EnumLayout {
                        name: format!("{mname}::{}", e.name),
                        backing: TypeId::INT,
                        is_constset: e.is_constset,
                        is_inline_backing: e.is_inline_backing,
                        assoc_fields: Vec::new(),
                        variants: Vec::new(),
                    });
                    self.insert_mod_type(mname, e.name.clone(), placeholder, &e.attrs, &sec.attrs);
                    self.pending_enums.push((
                        String::from(mname),
                        self.cur_unit_idx,
                        placeholder,
                        e,
                    ));
                }
                TopDecl::FaultDef(f) => {
                    let ext_only = self
                        .unit_external_only
                        .get(self.cur_unit_idx)
                        .copied()
                        .unwrap_or(false);
                    let decl_builtin = has_attr(&f.attrs, "builtin");
                    for (idx, (fname, fsp)) in f.names.into_iter().enumerate() {
                        let iattrs = f.item_attrs.get(idx).map(|v| v.as_slice()).unwrap_or(&[]);
                        if !self.attrs_enabled(iattrs) {
                            continue;
                        }
                        if !ext_only
                            && !self.in_defined_probe
                            && !self.generic_inst_mods.contains(mname)
                            && self
                                .modules
                                .get(mname)
                                .is_some_and(|m| m.faults.contains_key(&fname))
                        {
                            self.err(fsp, format!("Duplicate definition of fault `{fname}`."));
                        }
                        let fid = FaultId(self.faults.len() as u32 + 1);
                        self.faults.push(FaultInfo {
                            id: fid,
                            name: fname.clone(),
                            qualified: format!("{mname}::{fname}"),
                        });
                        self.modules
                            .get_mut(mname)
                            .unwrap()
                            .faults
                            .insert(fname.clone(), fid);
                        if decl_builtin || has_attr(iattrs, "builtin") {
                            self.modules
                                .get_mut("__prelude__")
                                .unwrap()
                                .faults
                                .insert(fname.clone(), fid);
                        }
                        self.record_vis(mname, &fname, &f.attrs, &sec.attrs);
                    }
                }
                TopDecl::Alias(al) => {
                    self.record_vis(mname, &al.name, &al.attrs, &sec.attrs);
                    self.all_aliases.push((
                        String::from(mname),
                        self.cur_unit_idx,
                        al.clone(),
                        sec.attrs.clone(),
                    ));
                    if !matches!(al.target, super::ast::AliasTarget::Module(_)) {
                        self.pending_aliases
                            .push((String::from(mname), self.cur_unit_idx, al));
                    }
                }
                TopDecl::Typedef(td) => {
                    let placeholder = self.types.add_distinct(
                        format!("{mname}::{}", td.name),
                        TypeId::VOID,
                        td.is_inline,
                    );
                    self.record_declared_mod_type(
                        mname,
                        &td.name,
                        &td.attrs,
                        &sec.attrs,
                        Some(placeholder),
                        true,
                        td.span,
                    );
                    self.insert_mod_type(
                        mname,
                        td.name.clone(),
                        placeholder,
                        &td.attrs,
                        &sec.attrs,
                    );
                    self.unresolved_typedef_ids.insert(placeholder);
                    self.pending_typedefs.push((
                        String::from(mname),
                        self.cur_unit_idx,
                        placeholder,
                        td,
                    ));
                }
                TopDecl::Bitstruct(bs) => {
                    let placeholder = self
                        .types
                        .alloc_bitstruct_placeholder(format!("{mname}::{}", bs.name));
                    self.record_declared_mod_type(
                        mname,
                        &bs.name,
                        &bs.attrs,
                        &sec.attrs,
                        Some(placeholder),
                        true,
                        bs.span,
                    );
                    self.insert_mod_type(
                        mname,
                        bs.name.clone(),
                        placeholder,
                        &bs.attrs,
                        &sec.attrs,
                    );
                    if !bs.interfaces.is_empty() {
                        self.struct_interfaces.push((
                            String::from(mname),
                            placeholder,
                            bs.interfaces.clone(),
                            bs.span,
                        ));
                    }
                    self.pending_bitstructs.push((
                        String::from(mname),
                        self.cur_unit_idx,
                        placeholder,
                        bs,
                    ));
                }
                TopDecl::Const(c) => {
                    self.record_vis(mname, &c.name, &c.attrs, &sec.attrs);
                    if self.check_const_weak_validation(mname, &c, &sec.attrs) {
                        self.pending_consts
                            .push((String::from(mname), self.cur_unit_idx, c));
                    }
                }
                TopDecl::Macro(m) => {
                    if m.receiver_type.is_none() && !has_attr(&m.attrs, "if") {
                        self.check_macro_decl_validation(mname, &m, &sec.attrs);
                        self.register_free_macro(mname, m, &sec.attrs);
                    }
                }
                TopDecl::AttrDef(ad) => {
                    self.attr_defs.insert(ad.name.clone(), ad);
                }
                TopDecl::CtAssert { cond, msg, span } => {
                    self.pending_ct_asserts.push((
                        String::from(mname),
                        self.cur_unit_idx,
                        cond,
                        msg,
                        span,
                    ));
                }
                TopDecl::CtError { msg, span } => {
                    let m = self
                        .eval_const_expr(&msg)
                        .and_then(|cv| match cv {
                            ConstVal::String(b) => String::from_utf8(b).ok(),
                            _ => None,
                        })
                        .unwrap_or_else(|| String::from("$error"));
                    self.err(span, m);
                }
                TopDecl::CtEcho { expr, span } => {
                    self.pending_ct_echos.push((
                        String::from(mname),
                        self.cur_unit_idx,
                        expr,
                        span,
                    ));
                }
                TopDecl::CtExpand { expr, span } => {
                    self.pending_ct_expands.push((
                        String::from(mname),
                        self.cur_unit_idx,
                        sec.imports.clone(),
                        sec.attrs.clone(),
                        expr,
                        span,
                    ));
                }
                _ => {}
            }
        }
    }

    fn can_resolve_type_silently(&self, te: &TypeExpr) -> bool {
        use super::ast::TypeExprKind;
        match &te.kind {
            TypeExprKind::Prim(_) => true,
            TypeExprKind::Ptr(i)
            | TypeExprKind::Slice(i)
            | TypeExprKind::Array(i, _)
            | TypeExprKind::InferredArray(i)
            | TypeExprKind::Vector(i, _)
            | TypeExprKind::InferredVector(i)
            | TypeExprKind::Optional(i)
            | TypeExprKind::Simd(i) => self.can_resolve_type_silently(i),
            TypeExprKind::FnPtr { ret, params, .. } => {
                self.can_resolve_type_silently(ret)
                    && params.iter().all(|p| self.can_resolve_type_silently(p))
            }
            TypeExprKind::Named { path, generic_args } => {
                if !generic_args.is_empty() {
                    return true;
                }
                if path.len() == 1 {
                    let n = &path[0];
                    self.ct_type_env.contains_key(n)
                        || self.generic_type_env.contains_key(n)
                        || self.lookup_type_in_scope(n).is_some()
                } else {
                    let p = path[..path.len() - 1].join("::");
                    let leaf = path.last().unwrap();
                    self.lookup_type_qualified_with_mod(&p, leaf).is_some()
                }
            }
            TypeExprKind::Typeof(_) => false,
            _ => true,
        }
    }

    fn install_type_alias(&mut self, mname: &str, name: String, tid: TypeId, is_builtin: bool) {
        if is_builtin {
            self.modules
                .get_mut("__prelude__")
                .unwrap()
                .types
                .insert(name.clone(), tid);
        }
        self.modules.get_mut(mname).unwrap().types.insert(name, tid);
    }

    fn resolve_pending_interfaces(&mut self) {
        let ifaces = core::mem::take(&mut self.pending_interfaces);
        let mut iface_parents: Vec<(String, usize, TypeId, Vec<TypeExpr>)> = Vec::new();
        for (mname, uidx, tid, idecl) in ifaces {
            self.cur_mod = mname.clone();
            self.cur_unit_idx = uidx;
            let mut methods = Vec::new();
            for m in &idecl.methods {
                let ret = self.resolve_type(&m.ret);
                let mut params = Vec::new();
                let mut param_sigs = Vec::new();
                for (i, p) in m.params.iter().enumerate() {
                    if i == 0 && (p.ty.is_none() || p.name.as_deref() == Some("self")) {
                        continue;
                    }
                    let base =
                        p.ty.as_ref()
                            .map(|t| self.resolve_type(t))
                            .unwrap_or(TypeId::VOID_PTR);
                    let (pty, vararg_elem) = if p.is_vararg_typed {
                        (self.types.make_slice(base), Some(base))
                    } else if p.is_ref {
                        (self.types.make_ptr(base), None)
                    } else {
                        (base, None)
                    };
                    params.push(pty);
                    param_sigs.push(FnParamSig {
                        name: p.name.clone(),
                        ty: pty,
                        default: p.default.clone(),
                        vararg_elem,
                        is_vararg_untyped: p.is_vararg_untyped,
                        inout_mode: super::ast::ParamInOutMode::Any,
                    });
                }
                self.iface_method_params
                    .insert((tid, m.name.clone()), (mname.clone(), param_sigs));
                methods.push(InterfaceMethodSig {
                    name: m.name.clone(),
                    params,
                    ret,
                    is_optional: has_attr(&m.attrs, "optional"),
                });
            }
            self.types.finish_interface(
                tid,
                InterfaceLayout {
                    name: format!("{mname}::{}", idecl.name),
                    parents: Vec::new(),
                    methods,
                },
            );
            if !idecl.parents.is_empty() {
                iface_parents.push((mname, uidx, tid, idecl.parents));
            }
        }
        for _ in 0..8 {
            let mut changed = false;
            for (mname, uidx, tid, parents) in &iface_parents {
                self.cur_mod = mname.clone();
                self.cur_unit_idx = *uidx;
                let mut parent_ids = Vec::new();
                let mut parent_methods = Vec::new();
                for pte in parents {
                    let ptid = self.resolve_type(pte);
                    let up = self.types.underlying_repr(ptid);
                    parent_ids.push(up);
                    if let Some(pl) = self.types.interface_layout(up) {
                        for &anc in &pl.parents {
                            if !parent_ids.contains(&anc) {
                                parent_ids.push(anc);
                            }
                        }
                        for pm in &pl.methods {
                            parent_methods.push((up, pm.clone()));
                        }
                    }
                }
                if let Some(il) = self.types.interface_layout(*tid).cloned() {
                    let mut combined_parents = il.parents;
                    let mut local_changed = false;
                    for pid in parent_ids {
                        if !combined_parents.contains(&pid) {
                            combined_parents.push(pid);
                            local_changed = true;
                        }
                    }
                    let mut combined = il.methods;
                    for (ptid, pm) in parent_methods {
                        if !combined.iter().any(|m| m.name == pm.name) {
                            if let Some(pinfo) = self
                                .iface_method_params
                                .get(&(ptid, pm.name.clone()))
                                .cloned()
                            {
                                self.iface_method_params
                                    .insert((*tid, pm.name.clone()), pinfo);
                            }
                            combined.push(pm);
                            local_changed = true;
                        }
                    }
                    if local_changed {
                        self.types.finish_interface(
                            *tid,
                            InterfaceLayout {
                                name: il.name,
                                parents: combined_parents,
                                methods: combined,
                            },
                        );
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
    }

    pub(crate) fn resolve_pending_types_and_consts(&mut self) {
        // Set enum backing layouts first (only when backing type is already resolvable) so enum
        // variant values & `from_ordinal` work in aliases & consts without premature unknown-type errors.
        let enums = core::mem::take(&mut self.pending_enums);
        for (mname, uidx, tid, edecl) in &enums {
            self.cur_mod = mname.clone();
            self.cur_unit_idx = *uidx;
            if edecl
                .backing
                .as_ref()
                .is_none_or(|t| self.can_resolve_type_silently(t))
            {
                self.set_enum_backing_layout(mname, *tid, edecl);
            }
        }

        // Install path aliases immediately, then resolve type/cond/const-type aliases and scalar
        // consts together in a fixpoint loop so mutual dependencies (`env::WIN32`, `CLong -> Time_t`,
        // forward-referenced consts) resolve in dependency order.
        let aliases = core::mem::take(&mut self.pending_aliases);
        let mut rem_aliases = Vec::new();
        for (mname, uidx, al) in aliases {
            match al.target {
                super::ast::AliasTarget::Path { path, generic_args } => {
                    if has_attr(&al.attrs, "builtin") {
                        let qpath = if path.len() == 1 {
                            let mut segs: Vec<String> =
                                mname.split("::").map(String::from).collect();
                            segs.push(path[0].clone());
                            segs
                        } else {
                            path.clone()
                        };
                        self.modules
                            .get_mut("__prelude__")
                            .unwrap()
                            .fn_aliases
                            .insert(al.name.clone(), (qpath, generic_args.clone()));
                    }
                    self.modules
                        .get_mut(&mname)
                        .unwrap()
                        .fn_aliases
                        .insert(al.name, (path, generic_args));
                }
                super::ast::AliasTarget::Expr(expr) => {
                    if has_attr(&al.attrs, "builtin") {
                        self.modules
                            .get_mut("__prelude__")
                            .unwrap()
                            .expr_aliases
                            .insert(al.name.clone(), expr.clone());
                    }
                    self.modules
                        .get_mut(&mname)
                        .unwrap()
                        .expr_aliases
                        .insert(al.name, expr);
                }
                _ => rem_aliases.push((mname, uidx, al)),
            }
        }
        let mut rem_consts = core::mem::take(&mut self.pending_consts);
        for _ in 0..10 {
            let mut progressed = false;
            let mut next_aliases = Vec::new();
            for (mname, uidx, al) in rem_aliases {
                self.cur_mod = mname.clone();
                self.cur_unit_idx = uidx;
                if let Some(ref dc) = al.doc_contracts
                    && !dc.opt_returns.is_empty()
                {
                    self.alias_opt_returns
                        .insert((mname.clone(), al.name.clone()), dc.opt_returns.clone());
                }
                let if_status = self.eval_if_attrs_status(&al.attrs);
                if if_status == Some(false) {
                    continue;
                }
                if if_status.is_none() {
                    next_aliases.push((mname, uidx, al));
                    continue;
                }
                let is_builtin = has_attr(&al.attrs, "builtin");
                let err_mark = self.errors.len();
                let resolved = match &al.target {
                    super::ast::AliasTarget::Type(ty_expr) => {
                        if matches!(ty_expr.kind, super::ast::TypeExprKind::Typeof(_))
                            || self.can_resolve_type_silently(ty_expr)
                        {
                            Some(self.resolve_type(ty_expr))
                        } else {
                            None
                        }
                    }
                    super::ast::AliasTarget::CondType {
                        cond,
                        then_ty,
                        else_ty,
                    } => {
                        if let Some(cv) = self.eval_const_expr(cond) {
                            let chosen = if const_is_truthy(&cv) {
                                then_ty
                            } else {
                                else_ty
                            };
                            if self.can_resolve_type_silently(chosen) {
                                Some(self.resolve_type(chosen))
                            } else {
                                None
                            }
                        } else {
                            None
                        }
                    }
                    super::ast::AliasTarget::ConstType(expr) => {
                        if let Some(ConstVal::Typeid(raw)) = self.eval_const_expr(expr) {
                            self.find_type_by_stable_id(raw)
                        } else {
                            None
                        }
                    }
                    super::ast::AliasTarget::Path { .. }
                    | super::ast::AliasTarget::Expr(_)
                    | super::ast::AliasTarget::Module(_) => None,
                };
                if self.errors.len() > err_mark {
                    self.errors.truncate(err_mark);
                    next_aliases.push((mname, uidx, al));
                } else if let Some(tid) = resolved {
                    self.record_weak_type_alias_early(&mname, &al);
                    self.install_type_alias(&mname, al.name, tid, is_builtin);
                    progressed = true;
                } else {
                    next_aliases.push((mname, uidx, al));
                }
            }
            rem_aliases = next_aliases;

            let mut next_consts = Vec::new();
            for (mname, uidx, c) in rem_consts {
                if (c.ty.is_some()
                    && matches!(
                        c.value.kind,
                        super::ast::ExprKind::InitList(_)
                            | super::ast::ExprKind::TypedInit { .. }
                            | super::ast::ExprKind::VectorLit(_)
                    ))
                    || (c.ty.as_ref().is_some_and(|t| {
                        matches!(
                            t.kind,
                            super::ast::TypeExprKind::InferredArray(_)
                                | super::ast::TypeExprKind::InferredVector(_)
                        )
                    }) && !self.pending_structs.is_empty())
                {
                    next_consts.push((mname, uidx, c));
                    continue;
                }
                self.cur_mod = mname.clone();
                self.cur_unit_idx = uidx;
                let ty_ready =
                    c.ty.as_ref()
                        .is_none_or(|t| self.can_resolve_type_silently(t));
                let err_mark = self.errors.len();
                let eval_res = if ty_ready {
                    let typed_enum = c.ty.as_ref().and_then(|t| {
                        let resolved = self.resolve_type(t);
                        let unw = self.types.unwrap_distinct(resolved);
                        matches!(self.types.get(unw).kind, super::types::TypeKind::Enum(_))
                            .then_some(resolved)
                    });
                    if let Some(ety) = typed_enum {
                        self.eval_const_for_type(&c.value, ety).map(|v| (ety, v))
                    } else {
                        self.eval_const_typed(&c.value)
                    }
                } else {
                    None
                };
                if self.errors.len() > err_mark {
                    self.errors.truncate(err_mark);
                    next_consts.push((mname, uidx, c));
                } else if let Some((eval_ty, val)) = eval_res {
                    let ty =
                        c.ty.as_ref()
                            .map(|t| self.resolve_const_type(t, &c.value, Some(&val)))
                            .unwrap_or(eval_ty);
                    self.insert_mod_const(&mname, uidx, &c, ty, val);
                    self.record_layout_const(&mname, uidx, &c);
                    progressed = true;
                } else {
                    next_consts.push((mname, uidx, c));
                }
            }
            rem_consts = next_consts;
            if !progressed || (rem_aliases.is_empty() && rem_consts.is_empty()) {
                break;
            }
        }
        // Partition remaining aliases: defer `$Typeof(...)` aliases until after interfaces finish
        // (e.g. `alias WriteFn = $Typeof(OutStream.write);`) and finalize all other aliases now.
        let mut typeof_aliases = Vec::new();
        for (mname, uidx, al) in rem_aliases {
            self.cur_mod = mname.clone();
            self.cur_unit_idx = uidx;
            if !self.attrs_enabled(&al.attrs) {
                continue;
            }
            if matches!(
                al.target,
                super::ast::AliasTarget::Type(super::ast::TypeExpr {
                    kind: super::ast::TypeExprKind::Typeof(_)
                        | super::ast::TypeExprKind::CtTypefrom(_),
                    ..
                })
            ) {
                typeof_aliases.push((mname, uidx, al));
                continue;
            }
            let is_builtin = has_attr(&al.attrs, "builtin");
            let tid = match &al.target {
                super::ast::AliasTarget::Type(ty_expr) => self.resolve_type(ty_expr),
                super::ast::AliasTarget::CondType {
                    cond,
                    then_ty,
                    else_ty,
                } => {
                    let chosen = if self
                        .eval_const_expr(cond)
                        .is_some_and(|cv| const_is_truthy(&cv))
                    {
                        then_ty
                    } else {
                        else_ty
                    };
                    self.resolve_type(chosen)
                }
                super::ast::AliasTarget::ConstType(expr) => match self.eval_const_expr(expr) {
                    Some(ConstVal::Typeid(raw)) => {
                        self.find_type_by_stable_id(raw).unwrap_or(TypeId::INT)
                    }
                    _ => TypeId::INT,
                },
                super::ast::AliasTarget::Path { .. }
                | super::ast::AliasTarget::Expr(_)
                | super::ast::AliasTarget::Module(_) => continue,
            };
            self.record_weak_type_alias_early(&mname, &al);
            self.install_type_alias(&mname, al.name, tid, is_builtin);
        }

        self.resolve_pending_typedefs();

        // Final scalar const pass (now that all aliases & typedefs exist); defer aggregate consts.
        let mut deferred_consts = Vec::new();
        for (mname, uidx, c) in rem_consts {
            self.cur_mod = mname.clone();
            self.cur_unit_idx = uidx;
            let is_agg_init = (c.ty.is_some()
                && matches!(
                    c.value.kind,
                    super::ast::ExprKind::InitList(_)
                        | super::ast::ExprKind::TypedInit { .. }
                        | super::ast::ExprKind::VectorLit(_)
                ))
                || (c.ty.as_ref().is_some_and(|t| {
                    matches!(
                        t.kind,
                        super::ast::TypeExprKind::InferredArray(_)
                            | super::ast::TypeExprKind::InferredVector(_)
                    )
                }) && !self.pending_structs.is_empty());
            let has_later_types = !self.pending_bitstructs.is_empty()
                || !self.pending_structs.is_empty()
                || !enums.is_empty();
            let err_mark = self.errors.len();
            let mut eval_res = if !is_agg_init {
                let typed_enum = c.ty.as_ref().and_then(|t| {
                    let resolved = self.resolve_type(t);
                    let unw = self.types.unwrap_distinct(resolved);
                    matches!(self.types.get(unw).kind, super::types::TypeKind::Enum(_))
                        .then_some(resolved)
                });
                if let Some(ety) = typed_enum {
                    self.eval_const_for_type(&c.value, ety).map(|v| (ety, v))
                } else {
                    self.eval_const_typed(&c.value)
                }
            } else {
                None
            };
            if has_later_types && self.errors.len() > err_mark {
                self.errors.truncate(err_mark);
                eval_res = None;
            }
            if let Some((eval_ty, val)) = eval_res {
                let ty =
                    c.ty.as_ref()
                        .map(|t| self.resolve_const_type(t, &c.value, Some(&val)))
                        .unwrap_or(eval_ty);
                self.insert_mod_const(&mname, uidx, &c, ty, val);
                self.record_layout_const(&mname, uidx, &c);
            } else {
                deferred_consts.push((mname, uidx, None::<TypeId>, c));
            }
        }

        // Resolve bitstructs before structs so structs containing bitstructs get exact sizes.
        let bitstructs = core::mem::take(&mut self.pending_bitstructs);
        for (mname, uidx, tid, bs) in bitstructs {
            self.cur_mod = mname.clone();
            self.cur_unit_idx = uidx;
            self.finish_bitstruct_layout(&mname, tid, &bs);
        }

        // Re-run enum backing layouts in case an enum's backing type was an alias/typedef just resolved.
        for (mname, uidx, tid, edecl) in &enums {
            self.cur_mod = mname.clone();
            self.cur_unit_idx = *uidx;
            self.set_enum_backing_layout(mname, *tid, edecl);
        }

        // Resolve interface method signatures before `$Typeof(Iface.method)` aliases & structs.
        self.resolve_pending_interfaces();

        // Now resolve deferred `$Typeof(...)` / `$Typefrom(...)` aliases.
        for (mname, uidx, al) in typeof_aliases {
            self.cur_mod = mname.clone();
            self.cur_unit_idx = uidx;
            let is_builtin = has_attr(&al.attrs, "builtin");
            let err_mark = self.errors.len();
            if let super::ast::AliasTarget::Type(ref ty_expr) = al.target {
                let tid = self.resolve_type(ty_expr);
                if !self.pass4_complete && self.errors.len() > err_mark {
                    self.errors.truncate(err_mark);
                    self.pending_aliases.push((mname, uidx, al));
                } else {
                    self.install_type_alias(&mname, al.name, tid, is_builtin);
                }
            }
        }

        self.resolve_pending_structs_fixpoint();
        let retry_after_enums = self.resolve_deferred_consts(deferred_consts, !enums.is_empty());

        // Finish enum variants and associated values now that struct layouts are complete.
        for (mname, uidx, tid, edecl) in enums {
            self.cur_mod = mname.clone();
            self.cur_unit_idx = uidx;
            let err_mark = self.errors.len();
            self.finish_enum_layout(&mname, tid, &edecl);
            if !self.pass4_complete
                && !edecl.assoc_params.is_empty()
                && self.errors.len() > err_mark
            {
                self.errors.truncate(err_mark);
                self.pending_enums.push((mname, uidx, tid, edecl));
            }
        }
        if !retry_after_enums.is_empty() {
            let _ = self.resolve_deferred_consts(retry_after_enums, false);
        }
    }

    fn resolve_deferred_consts(
        &mut self,
        deferred_consts: Vec<(String, usize, Option<TypeId>, ConstDecl)>,
        defer_unresolved_for_enums: bool,
    ) -> Vec<(String, usize, Option<TypeId>, ConstDecl)> {
        let (typed_deferred, untyped_deferred): (Vec<_>, Vec<_>) = deferred_consts
            .into_iter()
            .partition(|(_, _, _, c)| c.ty.is_some());
        let mut queue: Vec<(String, usize, Option<TypeId>, ConstDecl)> =
            typed_deferred.into_iter().chain(untyped_deferred).collect();
        for _ in 0..4 {
            if queue.is_empty() {
                return Vec::new();
            }
            let mut next_queue = Vec::new();
            let mut progressed = false;
            for (mname, uidx, cty, c) in queue {
                self.cur_mod = mname.clone();
                self.cur_unit_idx = uidx;
                let err_mark = self.errors.len();
                let pre_eval = if c.ty.as_ref().is_some_and(|t| {
                    matches!(
                        t.kind,
                        super::ast::TypeExprKind::InferredArray(_)
                            | super::ast::TypeExprKind::InferredVector(_)
                    )
                }) {
                    self.eval_const_typed(&c.value)
                } else {
                    None
                };
                let ty = if let Some(ref ty_ast) = c.ty {
                    if let Some((et, ref ev)) = pre_eval
                        && let Some((_, n)) = self.types.array_info(et)
                        && n > 0
                    {
                        match &ty_ast.kind {
                            super::ast::TypeExprKind::InferredArray(elem_te) => {
                                let elem_ty = self.resolve_type(elem_te);
                                if !matches!(ev, ConstVal::Bytes(_) | ConstVal::String(_)) {
                                    self.types.make_array(elem_ty, n)
                                } else {
                                    self.resolve_const_type(ty_ast, &c.value, Some(ev))
                                }
                            }
                            super::ast::TypeExprKind::InferredVector(elem_te) => {
                                let elem_ty = self.resolve_type(elem_te);
                                if !matches!(ev, ConstVal::Bytes(_) | ConstVal::String(_)) {
                                    self.types.make_vector(elem_ty, n)
                                } else {
                                    self.resolve_const_type(ty_ast, &c.value, Some(ev))
                                }
                            }
                            _ => self.resolve_const_type(ty_ast, &c.value, Some(ev)),
                        }
                    } else {
                        self.resolve_const_type(ty_ast, &c.value, pre_eval.as_ref().map(|(_, v)| v))
                    }
                } else {
                    cty.unwrap_or_else(|| self.resolve_type_or_expr_type(&c.value))
                };
                if self.errors.len() > err_mark {
                    self.errors.truncate(err_mark);
                    next_queue.push((mname, uidx, None, c));
                    continue;
                }
                let eval_val = self.eval_const_for_type(&c.value, ty);
                if let Some(val) = eval_val
                    && self.errors.len() == err_mark
                {
                    self.insert_mod_const(&mname, uidx, &c, ty, val);
                    progressed = true;
                } else {
                    let keep_ct_err = !defer_unresolved_for_enums
                        && self.errors[err_mark..]
                            .iter()
                            .any(|e| e.message.contains("cannot be evaluated at compile time"));
                    if !keep_ct_err {
                        self.errors.truncate(err_mark);
                    }
                    next_queue.push((mname, uidx, Some(ty), c));
                }
            }
            queue = next_queue;
            if !progressed {
                break;
            }
        }
        if defer_unresolved_for_enums {
            return queue;
        }
        let mut active: Vec<bool> = alloc::vec![true; queue.len()];
        loop {
            let mut active_by_mod: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
            for (idx, (mname, _, _, c)) in queue.iter().enumerate() {
                if active[idx] {
                    active_by_mod
                        .entry(mname.clone())
                        .or_default()
                        .insert(c.name.clone());
                }
            }
            let mut pruned = false;
            for (idx, (mname, _, _, c)) in queue.iter().enumerate() {
                if active[idx] {
                    let has_dep = active_by_mod
                        .get(mname)
                        .is_some_and(|names| self.expr_mentions_any_name(&c.value, names));
                    if !has_dep {
                        active[idx] = false;
                        pruned = true;
                    }
                }
            }
            if !pruned {
                break;
            }
        }
        for (idx, (mname, uidx, cty, c)) in queue.into_iter().enumerate() {
            self.cur_mod = mname.clone();
            self.cur_unit_idx = uidx;
            if !self.pass4_complete && (active[idx] || cty.is_none()) {
                self.pending_consts.push((mname, uidx, c));
                continue;
            }
            if self.pass4_complete && active[idx] {
                self.err(
                    c.value.span,
                    "This looks like the initialization of the variable was circular.",
                );
            }
            let ty = if active[idx] && cty.is_none() && c.ty.is_none() {
                TypeId::INT
            } else {
                cty.unwrap_or_else(|| {
                    c.ty.as_ref()
                        .map(|t| self.resolve_const_type(t, &c.value, None))
                        .unwrap_or_else(|| self.resolve_type_or_expr_type(&c.value))
                })
            };
            let gid = GlobalId(self.globals.len() as u32);
            let link_name = mangle_sym(&mname, &c.name);
            let is_ext = self.unit_external_only.get(uidx).copied().unwrap_or(false);
            self.globals.push(GlobalInfo {
                id: gid,
                name: c.name.clone(),
                link_name,
                ty,
                is_const: true,
                is_tlocal: false,
                is_extern: is_ext,
                is_exported: false,
                is_external_linkage: false,
                is_nostrip: false,
                is_stdlib: is_stdlib_module_name(&mname),
                qualified_name: format!("{mname}::{}", c.name),
                source_file: uidx as u32,
                local: None,
                artificial: false,
                const_init: None,
            });
            self.global_inits.push(None);
            let is_local = self
                .modules
                .get(&mname)
                .is_some_and(|m| m.local_vis.contains(&(uidx, c.name.clone())));
            let is_builtin = has_attr(&c.attrs, "builtin");
            let m = self
                .modules
                .entry(mname.clone())
                .or_insert_with(ModuleScope::new);
            if is_local {
                m.local_globals.insert((uidx, c.name.clone()), gid);
            } else {
                m.globals.insert(c.name.clone(), gid);
            }
            if is_builtin {
                self.modules
                    .entry(String::from("__prelude__"))
                    .or_insert_with(ModuleScope::new)
                    .globals
                    .insert(c.name.clone(), gid);
            }
            if !is_ext {
                self.pending_globals.push((
                    mname,
                    uidx,
                    gid,
                    VarDecl {
                        ty: c.ty,
                        name: c.name,
                        init: Some(c.value),
                        is_const: true,
                        is_static: false,
                        is_tlocal: false,
                        is_extern: false,
                        no_init: false,
                        attrs: c.attrs,
                        span: c.span,
                    },
                ));
            }
        }
        Vec::new()
    }

    fn resolve_pending_typedefs(&mut self) {
        // Resolve distinct typedefs before interfaces & structs; refresh layouts after structs.
        let typedefs = core::mem::take(&mut self.pending_typedefs);
        let mut resolved_typedefs: Vec<(TypeId, Span, String, bool, bool, Option<u64>)> =
            Vec::new();
        for (mname, uidx, tid, td) in typedefs {
            self.cur_mod = mname.clone();
            self.cur_unit_idx = uidx;
            self.check_type_tag_self_ref(&td.name, &td.attrs);
            let inner = self.resolve_type(&td.target);
            let explicit_align = self.eval_align_attr(&td.attrs, td.span);
            let is_constinit = has_attr(&td.attrs, "constinit");
            let ttags = self.collect_tag_attrs(&td.attrs);
            if !ttags.is_empty() {
                self.type_tags.insert(tid, ttags);
            }
            self.types
                .finish_distinct(tid, inner, td.is_inline, is_constinit, explicit_align);
            self.unresolved_typedef_ids.remove(&tid);
            resolved_typedefs.push((
                tid,
                td.span,
                td.name.clone(),
                td.is_inline,
                is_constinit,
                explicit_align,
            ));
            if !td.interfaces.is_empty() {
                self.struct_interfaces
                    .push((mname.clone(), tid, td.interfaces, td.span));
            }
        }
        // Detect and break cyclic or optional `typedef` definitions (`typedef A = A[2];`, `typedef A = int?;`).
        for (tid, span, name, is_inline, is_constinit, explicit_align) in resolved_typedefs {
            if let super::types::TypeKind::Distinct { inner, .. } = self.types.get(tid).kind
                && self.types.is_optional(inner)
            {
                self.err(span, "An optional type cannot be used as a typedef target.");
                self.types.finish_distinct(
                    tid,
                    self.types.unwrap_optional(inner),
                    is_inline,
                    is_constinit,
                    explicit_align,
                );
                continue;
            }
            if self.type_has_value_cycle(tid) {
                self.err(span, format!("cyclic typedef `{name}`"));
                self.types.finish_distinct(
                    tid,
                    TypeId::INT,
                    is_inline,
                    is_constinit,
                    explicit_align,
                );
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
        let lifted_saved = self.lifted_opt_call_spans.clone();
        let modules_saved = self.modules.clone();
        let gen_inst_saved = self.generic_instances.clone();
        let gen_mods_saved = self.generic_inst_mods.clone();
        let gen_item_saved = self.generic_item_instances.clone();
        let gen_orig_saved = self.generic_inst_origin.clone();
        let gen_args_saved = self.generic_inst_args.clone();
        let methods_saved = self.methods.clone();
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
        let cback_saved = self.const_backing_globals.clone();
        let lam_cache_saved = self.lambda_cache.clone();
        let lam_envs_saved = self.lambda_ct_envs.clone();
        let ct_var_saved = self.ct_var_env.clone();
        let ct_var_ty_saved = self.ct_var_types.clone();
        let ct_untyped_saved = self.ct_untyped_vars.clone();
        let ct_type_saved = self.ct_type_env.clone();
        let ct_uiv_saved = self.ct_uninit_vars.clone();
        let ct_uit_saved = self.ct_uninit_types.clone();
        let saved_global_init = self.in_global_init;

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
        self.lifted_opt_call_spans = lifted_saved;
        self.modules = modules_saved;
        self.generic_instances = gen_inst_saved;
        self.generic_inst_mods = gen_mods_saved;
        self.generic_item_instances = gen_item_saved;
        self.generic_inst_origin = gen_orig_saved;
        self.generic_inst_args = gen_args_saved;
        self.methods = methods_saved;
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
        self.next_lambda_id = next_lam;
        self.const_backing_globals = cback_saved;
        self.lambda_cache = lam_cache_saved;
        self.lambda_ct_envs = lam_envs_saved;
        self.ct_var_env = ct_var_saved;
        self.ct_var_types = ct_var_ty_saved;
        self.ct_untyped_vars = ct_untyped_saved;
        self.ct_type_env = ct_type_saved;
        self.ct_uninit_vars = ct_uiv_saved;
        self.ct_uninit_types = ct_uit_saved;
        self.in_global_init = saved_global_init;

        (out, ok)
    }

    /// Type-check an unevaluated expression (`$typeof`, `$sizeof`, `$alignof`), keeping legitimate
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
        let lifted_saved = self.lifted_opt_call_spans.clone();
        let next_lbl = self.next_label_id;
        let saved_uneval = core::mem::replace(&mut self.in_unevaluated_context, true);
        let saved_ginit = core::mem::replace(&mut self.in_global_init, false);

        let out = f(self);

        self.in_global_init = saved_ginit;
        self.in_unevaluated_context = saved_uneval;
        self.cur_locals.truncate(loc_mark);
        self.scopes = scopes_saved;
        self.local_const_vals = lconst_saved;
        self.local_tags = ltags_saved;
        self.local_inout = linout_saved;
        self.const_locals = cloc_saved;
        self.temp_stack_locals = tstack_saved;
        self.unwrapped_opt_locals = unwrap_saved;
        self.lifted_opt_call_spans = lifted_saved;
        self.next_label_id = next_lbl;
        out
    }

    fn resolve_pending_structs_fixpoint(&mut self) {
        if self.generic_limit_exceeded
            || (self.pending_structs.is_empty()
                && (self.generic_depth > 0 || !self.structs_need_fixpoint))
        {
            return;
        }
        let start_idx = if self.generic_depth == 0 {
            0
        } else {
            self.all_resolved_structs.len()
        };
        let saved_mod = self.cur_mod.clone();
        let saved_unit = self.cur_unit_idx;
        let saved_tenv = self.generic_type_env.clone();
        let saved_cenv = self.generic_const_env.clone();
        let saved_ctenv = self.generic_const_types.clone();
        for pass in 0..16 {
            self.generic_type_env = saved_tenv.clone();
            self.generic_const_env = saved_cenv.clone();
            self.generic_const_types = saved_ctenv.clone();
            while !self.pending_structs.is_empty() {
                let batch = core::mem::take(&mut self.pending_structs);
                for (mname, uidx, tid, decl) in batch {
                    self.cur_mod = mname.clone();
                    self.cur_unit_idx = uidx;
                    self.finish_struct_layout(&mname, tid, &decl);
                    if self.all_resolved_struct_tids.insert(tid) {
                        self.structs_need_fixpoint = true;
                        self.all_resolved_structs.push(ResolvedStructRecord {
                            mname,
                            uidx,
                            tid,
                            decl,
                            generic_type_env: self.generic_type_env.clone(),
                            generic_const_env: self.generic_const_env.clone(),
                            generic_const_types: self.generic_const_types.clone(),
                        });
                    }
                }
            }
            self.types.refresh_distinct_layouts();
            let mut changed = false;
            let count = self.all_resolved_structs.len();
            for i in start_idx..count {
                let rec = self.all_resolved_structs[i].clone();
                let prev_sz = self.types.size_of(rec.tid);
                let prev_al = self.types.align_of(rec.tid);
                let prev_offs: Vec<u64> = match &self.types.get(rec.tid).kind {
                    super::types::TypeKind::Struct(sl) => {
                        sl.fields.iter().map(|f| f.offset).collect()
                    }
                    _ => Vec::new(),
                };
                self.cur_mod = rec.mname.clone();
                self.cur_unit_idx = rec.uidx;
                self.generic_type_env = rec.generic_type_env;
                self.generic_const_env = rec.generic_const_env;
                self.generic_const_types = rec.generic_const_types;
                let err_mark = self.errors.len();
                self.finish_struct_layout(&rec.mname, rec.tid, &rec.decl);
                if (pass > 0 || start_idx == 0) && self.errors.len() > err_mark {
                    self.errors.truncate(err_mark);
                }
                let new_sz = self.types.size_of(rec.tid);
                let new_al = self.types.align_of(rec.tid);
                let new_offs: Vec<u64> = match &self.types.get(rec.tid).kind {
                    super::types::TypeKind::Struct(sl) => {
                        sl.fields.iter().map(|f| f.offset).collect()
                    }
                    _ => Vec::new(),
                };
                if new_sz != prev_sz || new_al != prev_al || new_offs != prev_offs {
                    changed = true;
                }
            }
            self.types.refresh_distinct_layouts();
            if self.generic_depth == 0 && !self.layout_dependent_consts.is_empty() {
                let const_recs = self.layout_dependent_consts.clone();
                for crec in const_recs {
                    self.cur_mod = crec.mname.clone();
                    self.cur_unit_idx = crec.uidx;
                    self.generic_type_env = crec.generic_type_env;
                    self.generic_const_env = crec.generic_const_env;
                    self.generic_const_types = crec.generic_const_types;
                    let prev_val = self
                        .modules
                        .get(&crec.mname)
                        .and_then(|m| {
                            m.local_consts
                                .get(&(crec.uidx, crec.decl.name.clone()))
                                .or_else(|| m.consts.get(&crec.decl.name))
                        })
                        .map(|(_, v)| v.clone());
                    let err_mark = self.errors.len();
                    if let Some((eval_ty, val)) = self.eval_const_typed(&crec.decl.value) {
                        if self.errors.len() > err_mark {
                            self.errors.truncate(err_mark);
                            continue;
                        }
                        if prev_val.as_ref() != Some(&val) {
                            let ty = crec
                                .decl
                                .ty
                                .as_ref()
                                .map(|t| self.resolve_const_type(t, &crec.decl.value, Some(&val)))
                                .unwrap_or(eval_ty);
                            self.insert_mod_const(&crec.mname, crec.uidx, &crec.decl, ty, val);
                            changed = true;
                        }
                    } else if self.errors.len() > err_mark {
                        self.errors.truncate(err_mark);
                    }
                }
            }
            if self.generic_limit_exceeded || (!changed && self.pending_structs.is_empty()) {
                break;
            }
        }
        if self.generic_depth == 0 {
            self.structs_need_fixpoint = false;
        }
        self.generic_type_env = saved_tenv;
        self.generic_const_env = saved_cenv;
        self.generic_const_types = saved_ctenv;
        self.cur_mod = saved_mod;
        self.cur_unit_idx = saved_unit;
        self.validate_resolved_structs(start_idx);
    }

    fn record_layout_const(&mut self, mname: &str, uidx: usize, c: &ConstDecl) {
        if self.generic_depth > 0 || expr_may_depend_on_layout(&c.value) {
            self.structs_need_fixpoint = true;
            self.layout_dependent_consts.push(ResolvedConstRecord {
                mname: String::from(mname),
                uidx,
                decl: c.clone(),
                generic_type_env: self.generic_type_env.clone(),
                generic_const_env: self.generic_const_env.clone(),
                generic_const_types: self.generic_const_types.clone(),
            });
        }
    }

    pub(crate) fn register_section_pass2(&mut self, mname: &str, sec: &ModuleSection) {
        self.cur_mod = String::from(mname);
        let decls = self.flatten_ct_top_decls(&sec.decls);
        for decl in decls {
            if generic_item_info(&decl).is_some() {
                continue;
            }
            if let Some(base_tname) = method_generic_receiver_name(&decl)
                && self
                    .generic_items
                    .contains_key(&(String::from(mname), base_tname))
            {
                continue;
            }
            match decl {
                TopDecl::Typedef(_) | TopDecl::Bitstruct(_) | TopDecl::Interface(_) => {}
                TopDecl::Macro(m) => {
                    self.check_macro_decl_validation(mname, &m, &sec.attrs);
                    if let Some(ref recv_ty) = m.receiver_type {
                        let rtid = self.resolve_type(recv_ty);
                        self.check_receiver_method_and_operator_rules(
                            rtid, &m.name, &m.attrs, m.span,
                        );
                        let vis = visibility_of(&m.attrs, &[]);
                        if vis != Visibility::Public {
                            self.method_vis.insert(
                                (rtid, m.name.clone()),
                                (String::from(mname), vis, self.cur_unit_idx),
                            );
                        }
                        self.try_register_macro_operator_fn(mname, &m, &sec.attrs);
                        for a in &m.attrs {
                            if matches!(a.name.as_str(), "operator" | "operator_s" | "operator_r")
                                && let Some(op_str) = a.args.first().and_then(|e| match &e.kind {
                                    super::ast::ExprKind::StringLit(b) => {
                                        core::str::from_utf8(b).ok()
                                    }
                                    _ => None,
                                })
                                && let Some(ok) = parse_operator_kind(op_str, m.params.len())
                            {
                                if a.name != "operator_r" {
                                    self.macro_operators
                                        .entry((rtid, ok, false))
                                        .or_default()
                                        .push((String::from(mname), self.cur_unit_idx, m.clone()));
                                }
                                if matches!(a.name.as_str(), "operator_s" | "operator_r") {
                                    self.macro_operators
                                        .entry((rtid, ok, true))
                                        .or_default()
                                        .push((String::from(mname), self.cur_unit_idx, m.clone()));
                                }
                            }
                        }
                        self.macro_methods.insert(
                            (rtid, m.name.clone()),
                            (String::from(mname), self.cur_unit_idx, m),
                        );
                    } else if has_attr(&m.attrs, "if") {
                        self.register_free_macro(mname, m, &sec.attrs);
                    }
                }
                TopDecl::GlobalVar(gv) => {
                    let ty = gv
                        .ty
                        .as_ref()
                        .map(|t| {
                            if let Some(ref init_e) = gv.init {
                                self.resolve_const_type(t, init_e, None)
                            } else {
                                self.resolve_type(t)
                            }
                        })
                        .unwrap_or(TypeId::INT);
                    let gv_attrs = self.expand_attrs(&gv.attrs);
                    if !self.check_global_var_validation(mname, &gv, &gv_attrs, &sec.attrs, ty) {
                        continue;
                    }
                    let gid = GlobalId(self.globals.len() as u32);
                    let links = self.link_names(&gv_attrs, &sec.attrs);
                    if !links.is_empty() {
                        self.global_links.insert(gid, links);
                    }
                    let is_exported = has_attr(&gv_attrs, "export");
                    let vis = visibility_of(&gv_attrs, &sec.attrs);
                    let is_tu_public = vis == Visibility::Public
                        && !mname.starts_with("std::")
                        && !self.generic_inst_mods.contains(mname);
                    let ext_only = self
                        .unit_external_only
                        .get(self.cur_unit_idx)
                        .copied()
                        .unwrap_or(false);
                    let is_extern = gv.is_extern || (ext_only && (is_exported || is_tu_public));
                    let link_name = self
                        .eval_attr_string(&gv_attrs, "cname")
                        .or_else(|| self.eval_attr_string(&gv_attrs, "extern"))
                        .or_else(|| self.eval_attr_string(&gv_attrs, "export"))
                        .unwrap_or_else(|| {
                            if gv.is_extern || is_exported {
                                gv.name.clone()
                            } else {
                                mangle_sym(mname, &gv.name)
                            }
                        });
                    self.globals.push(GlobalInfo {
                        id: gid,
                        name: gv.name.clone(),
                        link_name,
                        ty,
                        is_const: gv.is_const,
                        is_tlocal: gv.is_tlocal,
                        is_extern,
                        is_exported: is_exported && !ext_only,
                        is_external_linkage: !ext_only && is_tu_public && !is_extern,
                        is_nostrip: has_attr(&gv_attrs, "nostrip"),
                        is_stdlib: is_stdlib_module_name(mname),
                        qualified_name: format!("{mname}::{}", gv.name),
                        source_file: self.cur_unit_idx as u32,
                        local: None,
                        artificial: false,
                        const_init: None,
                    });
                    let gtags: Vec<Attribute> = gv_attrs
                        .iter()
                        .filter(|a| a.name == "tag")
                        .cloned()
                        .collect();
                    if !gtags.is_empty() {
                        self.global_tags.insert(gid, gtags);
                    }
                    self.global_inits.push(None);
                    self.record_vis(mname, &gv.name, &gv_attrs, &sec.attrs);
                    let prev_replaced = if vis != Visibility::Local {
                        self.modules
                            .get(mname)
                            .and_then(|ms| ms.globals.get(&gv.name).copied())
                    } else {
                        None
                    };
                    if let Some(prev_gid) = prev_replaced {
                        self.globals[prev_gid.0 as usize].is_external_linkage = false;
                        self.globals[prev_gid.0 as usize].is_exported = false;
                        self.globals[prev_gid.0 as usize].link_name =
                            format!("__weak_replaced_g_{}", prev_gid.0);
                    }
                    let mscope = self.modules.get_mut(mname).unwrap();
                    if vis == Visibility::Local {
                        mscope
                            .local_globals
                            .insert((self.cur_unit_idx, gv.name.clone()), gid);
                        mscope.globals.entry(gv.name.clone()).or_insert(gid);
                    } else {
                        mscope.globals.insert(gv.name.clone(), gid);
                    }
                    if has_attr(&gv_attrs, "builtin") {
                        self.modules
                            .get_mut("__prelude__")
                            .unwrap()
                            .globals
                            .insert(gv.name.clone(), gid);
                    }
                    if !is_extern {
                        self.pending_globals.push((
                            String::from(mname),
                            self.cur_unit_idx,
                            gid,
                            gv,
                        ));
                    }
                }
                TopDecl::Fn(f) => {
                    self.register_fn_sig(mname, f, &sec.attrs);
                }
                _ => {}
            }
        }
    }

    fn try_register_macro_operator_fn(
        &mut self,
        mname: &str,
        m: &MacroDecl,
        sec_attrs: &[Attribute],
    ) {
        let Some(ref recv_ty) = m.receiver_type else {
            return;
        };
        let has_op_attr = m
            .attrs
            .iter()
            .any(|a| matches!(a.name.as_str(), "operator" | "operator_s" | "operator_r"));
        if !has_op_attr || m.body_param.is_some() || m.is_variadic {
            return;
        }
        let mut fn_params = Vec::with_capacity(m.params.len());
        for (pi, mp) in m.params.iter().enumerate() {
            if !matches!(
                mp.kind,
                super::ast::MacroParamKind::Normal | super::ast::MacroParamKind::Ref
            ) || mp.is_vararg_typed
            {
                return;
            }
            let is_ref = matches!(mp.kind, super::ast::MacroParamKind::Ref);
            let pty = if let Some(ref t) = mp.ty {
                Some(t.clone())
            } else if pi == 0 {
                None
            } else {
                // Untyped non-self param cannot be lowered to a monomorphic fn without knowing its type.
                return;
            };
            fn_params.push(super::ast::Param {
                ty: pty,
                name: Some(mp.name.clone()),
                is_ref,
                is_vararg_typed: false,
                is_vararg_untyped: false,
                attrs: Vec::new(),
                default: mp.default.clone(),
                span: mp.span,
            });
        }
        let ret = if let Some(ref rt) = m.ret {
            rt.clone()
        } else {
            let is_eq = m.attrs.iter().any(|a| {
                matches!(a.name.as_str(), "operator" | "operator_s" | "operator_r")
                    && a.args.first().is_some_and(|e| {
                        matches!(
                            &e.kind,
                            super::ast::ExprKind::StringLit(b) if b == b"==" || b == b"!="
                        )
                    })
            });
            if is_eq {
                TypeExpr {
                    kind: super::ast::TypeExprKind::Prim(super::ast::PrimType::Bool),
                    span: m.span,
                }
            } else {
                return;
            }
        };
        let synth = FnDecl {
            name: format!("__macop_{}", m.name),
            receiver_type: Some(recv_ty.clone()),
            generic_params: Vec::new(),
            ret,
            params: fn_params,
            is_variadic: false,
            is_extern: false,
            attrs: m.attrs.clone(),
            contracts: Vec::new(),
            doc_contracts: None,
            ref_params: Vec::new(),
            body: Some(m.body.clone()),
            span: m.span,
        };
        self.register_fn_sig(mname, synth, sec_attrs);
    }

    fn register_fn_sig(&mut self, mname: &str, f: FnDecl, sec_attrs: &[Attribute]) {
        let ret = self.resolve_type(&f.ret);
        let receiver = f.receiver_type.as_ref().map(|r| self.resolve_type(r));
        let mut params = Vec::new();
        for p in &f.params {
            let (pty, vararg_elem) = if let Some(ref ty_expr) = p.ty {
                let base = self.resolve_type(ty_expr);
                if p.is_vararg_typed {
                    (self.types.make_slice(base), Some(base))
                } else if p.is_ref {
                    (self.types.make_ptr(base), None)
                } else {
                    (base, None)
                }
            } else if let Some(recv) = receiver {
                let t = if p.is_ref {
                    self.types.make_ptr(recv)
                } else {
                    recv
                };
                (t, None)
            } else {
                (TypeId::VOID_PTR, None)
            };
            let inout_mode = p
                .name
                .as_deref()
                .and_then(|pn| {
                    f.doc_contracts
                        .as_ref()
                        .and_then(|dc| dc.params.iter().find(|cp| cp.name == pn).map(|cp| cp.mode))
                })
                .unwrap_or(super::ast::ParamInOutMode::Any);
            params.push(FnParamSig {
                name: p.name.clone(),
                ty: pty,
                default: p.default.clone(),
                vararg_elem,
                is_vararg_untyped: p.is_vararg_untyped,
                inout_mode,
            });
        }

        let ext_only = self
            .unit_external_only
            .get(self.cur_unit_idx)
            .copied()
            .unwrap_or(false);
        let f_attrs = self.expand_attrs(&f.attrs);
        let is_exported = has_attr(&f_attrs, "export");
        let vis = visibility_of(&f_attrs, sec_attrs);
        let is_tu_public = vis == Visibility::Public
            && !mname.starts_with("std::")
            && !self.generic_inst_mods.contains(mname);
        let is_extern_effective =
            f.is_extern || f.body.is_none() || (ext_only && (is_exported || is_tu_public));
        let is_noreturn = has_attr(&f_attrs, "noreturn");
        let is_test = (has_attr(&f_attrs, "test")
            || (has_attr(sec_attrs, "test")
                && receiver.is_none()
                && params.is_empty()
                && !is_extern_effective
                && !has_attr(&f_attrs, "private")
                && !has_attr(&f_attrs, "local")
                && (ret == TypeId::VOID || self.types.unwrap_optional(ret) == TypeId::VOID)))
            && !ext_only;
        let init_priority = if has_attr(&f_attrs, "init") && !ext_only {
            Some(attr_int(&f_attrs, "init").map(|v| v as u32))
        } else {
            None
        };
        let is_finalizer = has_attr(&f_attrs, "finalizer") && !ext_only;
        let is_main = receiver.is_none() && f.name == "main" && !is_extern_effective && !ext_only;

        let link_name = self
            .eval_attr_string(&f_attrs, "cname")
            .or_else(|| self.eval_attr_string(&f_attrs, "extern"))
            .or_else(|| self.eval_attr_string(&f_attrs, "export"))
            .unwrap_or_else(|| {
                if f.is_extern || f.body.is_none() || is_exported {
                    f.name.clone()
                } else if is_main {
                    String::from("__c3_user_main")
                } else if let Some(recv) = receiver {
                    mangle_method(mname, &self.types.type_name(recv), &f.name)
                } else {
                    mangle_sym(mname, &f.name)
                }
            });

        let skip_benchtest_body = !ext_only
            && (((has_attr(&f_attrs, "test")
                || (has_attr(sec_attrs, "test") && receiver.is_none()))
                && !self.features.contains("TESTING"))
                || ((has_attr(&f_attrs, "benchmark")
                    || (has_attr(sec_attrs, "benchmark") && receiver.is_none()))
                    && !self.features.contains("BENCHMARK")));

        let is_nodiscard = has_attr(&f_attrs, "nodiscard");
        let is_maydiscard = has_attr(&f_attrs, "maydiscard");
        let opt_returns = f
            .doc_contracts
            .as_ref()
            .filter(|dc| !dc.opt_returns.is_empty())
            .map(|dc| self.resolve_doc_opt_returns(&dc.opt_returns));
        let requires: Vec<ContractClause> = f
            .contracts
            .iter()
            .filter(|c| !c.is_ensure)
            .cloned()
            .collect();
        let fid = FnId(self.fn_sigs.len() as u32);
        if let Some(ref dc) = f.doc_contracts
            && !dc.opt_returns.is_empty()
        {
            self.fn_raw_opt_returns
                .insert(fid, (String::from(mname), dc.opt_returns.clone()));
        }
        if f_attrs.iter().any(|a| a.name == "format") {
            self.fn_format_attrs.insert(fid, f_attrs.clone());
        }
        let sig = FnSig {
            is_extern: is_extern_effective,
            module: String::from(mname),
            name: f.name.clone(),
            link_name: link_name.clone(),
            params: params.clone(),
            is_variadic: f.is_variadic,
            ret,
            is_exported: is_exported && !ext_only && !skip_benchtest_body,
            is_external_linkage: !ext_only
                && is_tu_public
                && !is_extern_effective
                && !is_main
                && !skip_benchtest_body,
            is_nostrip: has_attr(&f_attrs, "nostrip"),
            is_stdlib: is_stdlib_module_name(mname),
            is_noreturn,
            is_nodiscard,
            is_maydiscard,
            is_test,
            init_priority,
            is_finalizer,
            opt_returns,
            requires,
        };
        self.fn_sigs.push(sig);
        if let Some(recv) = receiver {
            self.check_receiver_method_and_operator_rules(recv, &f.name, &f_attrs, f.span);
        }
        self.check_fn_decl_validation(mname, &f, &f_attrs, sec_attrs, receiver, ret, &params, fid);
        let tags: Vec<Attribute> = f_attrs
            .iter()
            .filter(|a| a.name == "tag")
            .cloned()
            .collect();
        if !tags.is_empty() {
            self.fn_tags.insert(fid, tags);
        }
        for (pi, p) in f.params.iter().enumerate() {
            if !p.attrs.is_empty() {
                let ptags = self.collect_tag_attrs(&p.attrs);
                if !ptags.is_empty() {
                    self.param_tags.insert((fid, pi), ptags);
                }
            }
        }

        let is_weak = has_attr(&f_attrs, "weak") || has_attr(sec_attrs, "weak");
        if let Some(recv) = receiver {
            if !is_weak || !self.methods.contains_key(&(recv, f.name.clone())) {
                self.methods.insert((recv, f.name.clone()), fid);
            }
            if !f.name.starts_with("__macop_") {
                let order = self.method_order.entry(recv).or_default();
                if !order.contains(&f.name) {
                    order.push(f.name.clone());
                }
            }
            let vis = visibility_of(&f_attrs, &[]);
            if vis != Visibility::Public {
                self.method_vis.insert(
                    (recv, f.name.clone()),
                    (String::from(mname), vis, self.cur_unit_idx),
                );
            }
            for attr in &f_attrs {
                let is_sym = matches!(attr.name.as_str(), "operator_s" | "operator_r");
                if (attr.name == "operator" || is_sym)
                    && let Some(arg) = attr.args.first()
                    && let super::ast::ExprKind::StringLit(bytes) = &arg.kind
                    && let Ok(op_str) = core::str::from_utf8(bytes)
                    && let Some(opk) = parse_operator_kind(op_str, params.len())
                {
                    if !ext_only && !self.in_defined_probe && !is_weak {
                        let existing = if attr.name == "operator_r" {
                            self.symmetric_ops.get(&(recv, opk))
                        } else {
                            self.operators.get(&(recv, opk))
                        };
                        if let Some(existing) = existing {
                            let p1_ty = params
                                .get(1)
                                .map(|p| self.types.unwrap_inline_distinct(p.ty));
                            let dup = existing.iter().any(|&efid| {
                                let esig = &self.fn_sigs[efid.0 as usize];
                                esig.params.len() == params.len()
                                    && esig
                                        .params
                                        .get(1)
                                        .map(|p| self.types.unwrap_inline_distinct(p.ty))
                                        == p1_ty
                            });
                            if dup {
                                self.err(attr.span, "This operator is already defined.");
                            }
                        }
                    }
                    if attr.name != "operator_r" {
                        self.operators.entry((recv, opk)).or_default().push(fid);
                    }
                    if is_sym {
                        self.symmetric_ops.entry((recv, opk)).or_default().push(fid);
                    }
                }
            }
        } else {
            let skip_weak_overwrite = is_weak
                && vis != Visibility::Local
                && self
                    .modules
                    .get(mname)
                    .and_then(|m| m.fns.get(&f.name))
                    .is_some();
            if skip_weak_overwrite {
                return;
            }
            if !is_weak
                && vis != Visibility::Local
                && let Some(&(wfid, _, wcnt, _)) =
                    self.weak_fns.get(&(String::from(mname), f.name.clone()))
                && wcnt > 0
            {
                self.fn_sigs[wfid.0 as usize].is_external_linkage = false;
                self.fn_sigs[wfid.0 as usize].is_exported = false;
                self.fn_sigs[wfid.0 as usize].link_name = format!("__weak_replaced_f_{}", wfid.0);
            }
            self.record_vis(mname, &f.name, &f_attrs, sec_attrs);
            if has_attr(&f_attrs, "builtin") {
                self.modules
                    .get_mut("__prelude__")
                    .unwrap()
                    .fns
                    .insert(f.name.clone(), fid);
            }
            let mscope = self.modules.get_mut(mname).unwrap();
            if vis == Visibility::Local {
                mscope
                    .local_fns
                    .insert((self.cur_unit_idx, f.name.clone()), fid);
                mscope.fns.entry(f.name.clone()).or_insert(fid);
            } else {
                mscope.fns.insert(f.name.clone(), fid);
            }
        }

        if is_extern_effective {
            self.extern_fns.push(ExternFnInfo {
                id: fid,
                name: f.name.clone(),
                link_name,
                params: params.iter().map(|p| p.ty).collect(),
                ret,
                is_variadic: f.is_variadic,
                is_noreturn,
            });
        } else if !skip_benchtest_body {
            if is_main && self.entry_fn.is_none() {
                self.entry_fn = Some(fid);
                self.entry_kind = classify_entry_kind(&self.types, ret, &params);
            }
            self.pending_fn_bodies
                .push((String::from(mname), self.cur_unit_idx, fid, f));
        }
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
                        TopDecl::Fn(_) | TopDecl::GlobalVar(_) | TopDecl::Macro(_)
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
                        (self.eval_const_expr(&ct.cond)).is_some_and(|v| const_is_truthy(&v))
                    } else {
                        self.ct_if_condition(&ct.cond)
                    };
                    let branch = if take_then {
                        &ct.then_decls
                    } else {
                        &ct.else_decls
                    };
                    out.extend(self.flatten_ct_top_decls_inner(branch, defer_pass2_if));
                }
                TopDecl::CtSwitch {
                    expr,
                    cases,
                    default,
                    span,
                } => {
                    if !defer_pass2_if {
                        self.validate_ct_switch(expr.as_ref(), cases, *span);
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

    fn collect_generic_item_methods(
        &mut self,
        mname: &str,
        decls: &[TopDecl],
        out: &mut Vec<(String, TopDecl)>,
    ) {
        for d in decls {
            match d {
                TopDecl::CtIf(ct) => {
                    let take_then = self
                        .eval_const_expr(&ct.cond)
                        .map(|v| const_is_truthy(&v))
                        .unwrap_or(false);
                    let branch = if take_then {
                        &ct.then_decls
                    } else {
                        &ct.else_decls
                    };
                    self.collect_generic_item_methods(mname, branch, out);
                }
                TopDecl::CtSwitch {
                    expr,
                    cases,
                    default,
                    ..
                } => {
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
                    self.collect_generic_item_methods(mname, branch, out);
                }
                _ => {
                    if generic_item_info(d).is_some() {
                        continue;
                    }
                    let attrs = match d {
                        TopDecl::Fn(x) => &x.attrs[..],
                        TopDecl::Macro(x) => &x.attrs[..],
                        _ => continue,
                    };
                    if !self.feat_attrs_enabled(attrs) {
                        continue;
                    }
                    if let Some(base_tname) = method_generic_receiver_name(d)
                        && self
                            .generic_items
                            .contains_key(&(String::from(mname), base_tname.clone()))
                    {
                        out.push((base_tname, d.clone()));
                    }
                }
            }
        }
    }

    fn attach_generic_item_methods(
        &mut self,
        concrete_sections: &[(usize, String, ModuleSection)],
    ) {
        for (unit_idx, mname, sec) in concrete_sections {
            self.cur_unit_idx = *unit_idx;
            self.cur_mod = mname.clone();
            let mut found = Vec::new();
            self.collect_generic_item_methods(mname, &sec.decls, &mut found);
            for (base_tname, decl) in found {
                if let Some(tmpl) = self.generic_items.get_mut(&(mname.clone(), base_tname)) {
                    tmpl.methods.push((*unit_idx, decl));
                }
            }
        }
    }

    fn bind_generic_args(
        &mut self,
        label: &str,
        gparams: &[super::ast::GenericParam],
        args: &[super::ast::GenericArg],
        span: Span,
    ) -> Option<BoundGenericArgs> {
        if args.len() != gparams.len() {
            self.err(
                span,
                format!(
                    "generic `{label}` expects {} argument(s), got {}",
                    gparams.len(),
                    args.len()
                ),
            );
            return None;
        }
        let mut key_parts = Vec::with_capacity(args.len());
        let mut ordered_vals = Vec::with_capacity(args.len());
        let mut new_type_env = BTreeMap::new();
        let mut new_const_env = BTreeMap::new();
        let mut new_const_types = BTreeMap::new();
        for (gp, arg) in gparams.iter().zip(args.iter()) {
            if gp.is_type {
                let tid = match arg {
                    super::ast::GenericArg::Type(te) => self.resolve_type(te),
                    super::ast::GenericArg::Expr(e) => self.resolve_type_or_expr_type(e),
                };
                let stid = self.types.stable_typeid(tid);
                key_parts.push(format!("T{stid:016x}"));
                ordered_vals.push(ConstVal::Typeid(stid));
                new_type_env.insert(gp.name.clone(), tid);
            } else {
                let (cty, val) = match arg {
                    super::ast::GenericArg::Expr(e) => self
                        .eval_const_typed(e)
                        .unwrap_or((TypeId::INT, ConstVal::Int(0))),
                    super::ast::GenericArg::Type(te) => {
                        if let super::ast::TypeExprKind::Named { path, .. } = &te.kind {
                            let fake = if path.len() == 1 {
                                super::ast::Expr {
                                    kind: super::ast::ExprKind::Ident(path[0].clone()),
                                    span: te.span,
                                }
                            } else {
                                super::ast::Expr {
                                    kind: super::ast::ExprKind::Path {
                                        segments: path.clone(),
                                        generic_args: Vec::new(),
                                    },
                                    span: te.span,
                                }
                            };
                            self.eval_const_typed(&fake)
                                .unwrap_or((TypeId::INT, ConstVal::Int(0)))
                        } else {
                            self.err(
                                span,
                                format!("expected constant argument for `{}`", gp.name),
                            );
                            (TypeId::INT, ConstVal::Int(0))
                        }
                    }
                };
                key_parts.push(format!("C{val:?}"));
                ordered_vals.push(val.clone());
                new_const_env.insert(gp.name.clone(), val);
                new_const_types.insert(gp.name.clone(), cty);
            }
        }
        Some(BoundGenericArgs {
            types: new_type_env,
            consts: new_const_env,
            const_types: new_const_types,
            key_parts,
            ordered_vals,
        })
    }

    fn save_pending_queues(&mut self) -> PendingQueues {
        PendingQueues {
            aliases: core::mem::take(&mut self.pending_aliases),
            typedefs: core::mem::take(&mut self.pending_typedefs),
            consts: core::mem::take(&mut self.pending_consts),
            bitstructs: core::mem::take(&mut self.pending_bitstructs),
            enums: core::mem::take(&mut self.pending_enums),
            structs: core::mem::take(&mut self.pending_structs),
            interfaces: core::mem::take(&mut self.pending_interfaces),
        }
    }

    fn restore_pending_queues(&mut self, saved: PendingQueues) {
        self.pending_aliases = saved.aliases;
        self.pending_typedefs = saved.typedefs;
        self.pending_consts = saved.consts;
        self.pending_bitstructs = saved.bitstructs;
        self.pending_enums = saved.enums;
        self.pending_structs = saved.structs;
        self.pending_interfaces = saved.interfaces;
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

    /// Instantiate a generic module template `base_mod{args}`, scoping to the
    /// parameter-name group defining `sym` when a module has distinct generic sections
    /// (e.g. `std::collections::set <Value>` vs `std::collections::set <TreeValue>`).
    pub(crate) fn instantiate_generic_module_for_symbol(
        &mut self,
        base_mod: &str,
        sym: Option<&str>,
        args: &[super::ast::GenericArg],
        span: Span,
    ) -> Option<String> {
        let tmpl = self.generic_templates.get(base_mod)?.clone();
        let mut matching: Vec<(usize, ModuleSection)> = tmpl
            .sections
            .into_iter()
            .filter(|(_, s)| s.generic_params.len() == args.len())
            .collect();
        if matching.is_empty() {
            let expected = self
                .generic_templates
                .get(base_mod)
                .and_then(|t| t.sections.first())
                .map(|(_, s)| s.generic_params.len())
                .unwrap_or(0);
            self.err(
                span,
                format!(
                    "generic module `{base_mod}` expects {expected} argument(s), got {}",
                    args.len()
                ),
            );
            return None;
        }
        let param_sig = |s: &ModuleSection| -> Vec<(String, bool)> {
            s.generic_params
                .iter()
                .map(|p| (p.name.clone(), p.is_type))
                .collect()
        };
        let first_sig = param_sig(&matching[0].1);
        let has_multi_groups = matching.iter().any(|(_, s)| param_sig(s) != first_sig);
        let group_tag = if has_multi_groups
            && let Some(target_sym) = sym
            && let Some((_, chosen)) = matching
                .iter()
                .find(|(_, s)| section_defines_symbol(s, target_sym))
        {
            let chosen_sig = param_sig(chosen);
            let tag = chosen
                .generic_params
                .iter()
                .map(|p| p.name.as_str())
                .collect::<Vec<_>>()
                .join("_");
            matching.retain(|(_, s)| param_sig(s) == chosen_sig);
            Some(tag)
        } else {
            None
        };
        let bound_first =
            self.bind_generic_args(base_mod, &matching[0].1.generic_params, args, span)?;
        let inst_key = match &group_tag {
            Some(g) => format!("{base_mod}::{g}<{}>", bound_first.key_parts.join(",")),
            None => format!("{base_mod}<{}>", bound_first.key_parts.join(",")),
        };
        if let Some(existing) = self.generic_instances.get(&inst_key) {
            return Some(existing.clone());
        }
        if self.generic_limit_exceeded || self.generic_depth >= 32 {
            if !self.generic_limit_exceeded {
                self.generic_limit_exceeded = true;
                self.err(
                    span,
                    format!("generic instantiation depth limit exceeded for `{base_mod}`"),
                );
            }
            return None;
        }
        self.generic_depth += 1;
        let inst_mod = match &group_tag {
            Some(g) => format!("{base_mod}__{g}__{}", bound_first.key_parts.join("_")),
            None => format!("{base_mod}__{}", bound_first.key_parts.join("_")),
        };
        self.generic_instances.insert(inst_key, inst_mod.clone());
        self.generic_inst_mods.insert(inst_mod.clone());
        self.generic_inst_origin
            .insert(inst_mod.clone(), (String::from(base_mod), matching[0].0));
        self.generic_inst_args
            .insert(inst_mod.clone(), bound_first.ordered_vals);

        let saved_mod = self.cur_mod.clone();
        let saved_unit = self.cur_unit_idx;
        let saved_pending = self.save_pending_queues();
        let saved_tenv = self.generic_type_env.clone();
        let saved_cenv = self.generic_const_env.clone();
        let saved_ctenv = self.generic_const_types.clone();

        // Bind each section's own parameter names (they match in arity; may differ in spelling).
        let mut bound_sections = Vec::new();
        for (uidx, sec) in matching {
            if let Some(bound) = self.bind_generic_args(base_mod, &sec.generic_params, args, span) {
                bound_sections.push((uidx, sec, bound.types, bound.consts, bound.const_types));
            }
        }
        let saved_ct_types = core::mem::take(&mut self.ct_type_env);
        let saved_ct_vars = core::mem::take(&mut self.ct_var_env);
        let saved_ct_var_tys = core::mem::take(&mut self.ct_var_types);
        let saved_ct_untyped = core::mem::take(&mut self.ct_untyped_vars);
        let inst_scope = self
            .modules
            .entry(inst_mod.clone())
            .or_insert_with(ModuleScope::new);
        let base_s = String::from(base_mod);
        if !inst_scope.imports.contains(&base_s) {
            inst_scope.imports.push(base_s);
        }
        for (_, _, sec_t, sec_c, sec_ct) in &bound_sections {
            for (name, &tid) in sec_t {
                self.modules
                    .get_mut(&inst_mod)
                    .unwrap()
                    .types
                    .insert(name.clone(), tid);
            }
            for (name, val) in sec_c {
                let cty = sec_ct
                    .get(name)
                    .copied()
                    .unwrap_or_else(|| self.const_default_type(val));
                self.modules
                    .get_mut(&inst_mod)
                    .unwrap()
                    .consts
                    .insert(name.clone(), (cty, val.clone()));
            }
        }

        let mut enabled_sections = Vec::new();
        for (uidx, sec, tenv, cenv, ctenv) in bound_sections {
            self.cur_unit_idx = uidx;
            self.cur_mod = inst_mod.clone();
            self.generic_type_env = tenv;
            self.generic_const_env = cenv;
            self.generic_const_types = ctenv;
            self.record_raw_imports(&inst_mod, &sec.imports);
            self.expand_imports_for_module(&inst_mod);
            if !self.attrs_enabled(&sec.attrs) {
                continue;
            }
            self.register_section_pass1(&inst_mod, &sec);
            enabled_sections.push((
                uidx,
                sec,
                self.generic_type_env.clone(),
                self.generic_const_env.clone(),
                self.generic_const_types.clone(),
            ));
        }
        self.expand_imports_for_module(&inst_mod);
        let mut merged_tenv = BTreeMap::new();
        let mut merged_cenv = BTreeMap::new();
        let mut merged_ctenv = BTreeMap::new();
        for (_, _, tenv, cenv, ctenv) in &enabled_sections {
            for (k, &v) in tenv {
                merged_tenv.insert(k.clone(), v);
            }
            for (k, v) in cenv {
                merged_cenv.insert(k.clone(), v.clone());
            }
            for (k, &v) in ctenv {
                merged_ctenv.insert(k.clone(), v);
            }
        }
        self.generic_type_env = merged_tenv;
        self.generic_const_env = merged_cenv;
        self.generic_const_types = merged_ctenv;
        self.resolve_pending_types_and_consts();
        for (uidx, sec, tenv, cenv, ctenv) in enabled_sections {
            self.cur_unit_idx = uidx;
            self.generic_type_env = tenv.clone();
            self.generic_const_env = cenv.clone();
            self.generic_const_types = ctenv.clone();
            if let Some(ref docs) = sec.doc_contracts {
                self.pending_generic_doc_contracts
                    .push(PendingGenericDocContract {
                        inst_mod: inst_mod.clone(),
                        tenv,
                        cenv,
                        ctenv,
                        docs: (**docs).clone(),
                        call_span: span,
                        call_unit_idx: saved_unit,
                    });
            }
            self.register_section_pass2(&inst_mod, &sec);
        }

        self.generic_type_env = saved_tenv;
        self.generic_const_env = saved_cenv;
        self.generic_const_types = saved_ctenv;
        self.ct_type_env = saved_ct_types;
        self.ct_var_env = saved_ct_vars;
        self.ct_var_types = saved_ct_var_tys;
        self.ct_untyped_vars = saved_ct_untyped;
        self.restore_pending_queues(saved_pending);
        self.cur_mod = saved_mod;
        self.cur_unit_idx = saved_unit;
        self.generic_depth = self.generic_depth.saturating_sub(1);
        Some(inst_mod)
    }

    /// Instantiate an item-level generic declaration (`struct Foo <T>`, `typedef Foo <T>`,
    /// `alias Foo <T>`, `fn ... foo(...) <T>`, `macro ... <T>`) and its attached methods.
    pub(crate) fn instantiate_generic_item(
        &mut self,
        owner_mod: &str,
        item_name: &str,
        args: &[super::ast::GenericArg],
        span: Span,
    ) -> Option<String> {
        let tmpl = self
            .generic_items
            .get(&(String::from(owner_mod), String::from(item_name)))?
            .clone();
        let bound = self.bind_generic_args(item_name, &tmpl.generic_params, args, span)?;
        self.instantiate_generic_item_with_bound(owner_mod, item_name, tmpl, bound, span)
    }

    pub(crate) fn instantiate_generic_item_with_types(
        &mut self,
        owner_mod: &str,
        item_name: &str,
        inferred: &BTreeMap<String, TypeId>,
        span: Span,
    ) -> Option<String> {
        let tmpl = self
            .generic_items
            .get(&(String::from(owner_mod), String::from(item_name)))?
            .clone();
        let mut key_parts = Vec::with_capacity(tmpl.generic_params.len());
        let mut ordered_vals = Vec::with_capacity(tmpl.generic_params.len());
        let mut types = BTreeMap::new();
        for gp in &tmpl.generic_params {
            if !gp.is_type {
                return None;
            }
            let &tid = inferred.get(&gp.name)?;
            let stid = self.types.stable_typeid(tid);
            key_parts.push(format!("T{stid:016x}"));
            ordered_vals.push(ConstVal::Typeid(stid));
            types.insert(gp.name.clone(), tid);
        }
        let bound = BoundGenericArgs {
            types,
            consts: BTreeMap::new(),
            const_types: BTreeMap::new(),
            key_parts,
            ordered_vals,
        };
        self.instantiate_generic_item_with_bound(owner_mod, item_name, tmpl, bound, span)
    }

    fn instantiate_generic_item_with_bound(
        &mut self,
        owner_mod: &str,
        item_name: &str,
        tmpl: GenericItemTemplate,
        bound: BoundGenericArgs,
        span: Span,
    ) -> Option<String> {
        let (new_type_env, new_const_env, new_const_types, key_parts, ordered_vals) = (
            bound.types,
            bound.consts,
            bound.const_types,
            bound.key_parts,
            bound.ordered_vals,
        );
        let inst_key = format!("{owner_mod}::{item_name}<{}>", key_parts.join(","));
        if let Some(existing) = self.generic_item_instances.get(&inst_key) {
            return Some(existing.clone());
        }
        if self.generic_limit_exceeded || self.generic_depth >= 32 {
            if !self.generic_limit_exceeded {
                self.generic_limit_exceeded = true;
                self.err(
                    span,
                    format!("generic instantiation depth limit exceeded for `{item_name}`"),
                );
            }
            return None;
        }
        self.generic_depth += 1;
        let inst_mod = format!("{owner_mod}::{item_name}__{}", key_parts.join("_"));
        self.generic_item_instances
            .insert(inst_key, inst_mod.clone());
        self.generic_inst_mods.insert(inst_mod.clone());
        self.generic_inst_origin
            .insert(inst_mod.clone(), (String::from(owner_mod), tmpl.unit_idx));
        self.generic_inst_args
            .insert(inst_mod.clone(), ordered_vals);

        let saved_mod = self.cur_mod.clone();
        let saved_unit = self.cur_unit_idx;
        let saved_pending = self.save_pending_queues();
        let saved_tenv = core::mem::replace(&mut self.generic_type_env, new_type_env.clone());
        let saved_cenv = core::mem::replace(&mut self.generic_const_env, new_const_env.clone());
        let saved_ctenv =
            core::mem::replace(&mut self.generic_const_types, new_const_types.clone());
        let saved_ct_types = core::mem::take(&mut self.ct_type_env);
        let saved_ct_vars = core::mem::take(&mut self.ct_var_env);
        let saved_ct_var_tys = core::mem::take(&mut self.ct_var_types);
        let saved_ct_untyped = core::mem::take(&mut self.ct_untyped_vars);

        // Inherit sibling items and imports from the owning module.
        let (owner_imports, owner_pub_imports) = self
            .modules
            .get(owner_mod)
            .map(|m| (m.imports.clone(), m.public_imports.clone()))
            .unwrap_or_default();
        let inst_scope = self
            .modules
            .entry(inst_mod.clone())
            .or_insert_with(ModuleScope::new);
        let owner_s = String::from(owner_mod);
        if !inst_scope.imports.contains(&owner_s) {
            inst_scope.imports.push(owner_s);
        }
        for imp in owner_imports {
            if !inst_scope.imports.contains(&imp) {
                inst_scope.imports.push(imp);
            }
        }
        for pimp in owner_pub_imports {
            if !inst_scope.public_imports.contains(&pimp) {
                inst_scope.public_imports.push(pimp);
            }
        }
        for (name, &tid) in &new_type_env {
            inst_scope.types.insert(name.clone(), tid);
        }
        for (name, val) in &new_const_env {
            let cty = new_const_types
                .get(name)
                .copied()
                .unwrap_or_else(|| self.const_default_type(val));
            self.modules
                .get_mut(&inst_mod)
                .unwrap()
                .consts
                .insert(name.clone(), (cty, val.clone()));
        }

        let item_docs = match &tmpl.decl {
            TopDecl::Struct(s) => s.doc_contracts.clone(),
            TopDecl::Fn(f) => f.doc_contracts.clone(),
            TopDecl::Macro(m) => m.doc_contracts.clone(),
            _ => None,
        };
        let stripped_decl = strip_decl_generic_params(tmpl.decl);
        let synth_sec = ModuleSection {
            name: Vec::new(),
            generic_params: Vec::new(),
            attrs: tmpl.sec_attrs,
            doc_contracts: None,
            imports: tmpl.imports,
            decls: alloc::vec![stripped_decl],
            span,
        };
        self.cur_unit_idx = tmpl.unit_idx;
        self.register_section_pass1(&inst_mod, &synth_sec);
        self.expand_imports_for_module(&inst_mod);
        self.resolve_pending_types_and_consts();
        if let Some(docs) = item_docs {
            self.pending_generic_doc_contracts
                .push(PendingGenericDocContract {
                    inst_mod: inst_mod.clone(),
                    tenv: new_type_env.clone(),
                    cenv: new_const_env.clone(),
                    ctenv: new_const_types.clone(),
                    docs: *docs,
                    call_span: span,
                    call_unit_idx: saved_unit,
                });
        }
        self.register_section_pass2(&inst_mod, &synth_sec);

        for (m_uidx, m_decl) in tmpl.methods {
            let method_sec = ModuleSection {
                name: Vec::new(),
                generic_params: Vec::new(),
                attrs: Vec::new(),
                doc_contracts: None,
                imports: Vec::new(),
                decls: alloc::vec![m_decl],
                span,
            };
            self.cur_unit_idx = m_uidx;
            self.register_section_pass2(&inst_mod, &method_sec);
        }

        self.generic_type_env = saved_tenv;
        self.generic_const_env = saved_cenv;
        self.generic_const_types = saved_ctenv;
        self.ct_type_env = saved_ct_types;
        self.ct_var_env = saved_ct_vars;
        self.ct_var_types = saved_ct_var_tys;
        self.ct_untyped_vars = saved_ct_untyped;
        self.restore_pending_queues(saved_pending);
        self.cur_mod = saved_mod;
        self.cur_unit_idx = saved_unit;
        self.generic_depth = self.generic_depth.saturating_sub(1);
        Some(inst_mod)
    }

    pub(crate) fn eval_attr_int(&mut self, attrs: &[Attribute], name: &str) -> Option<i128> {
        let a = attrs.iter().find(|a| a.name == name)?;
        let arg = a.args.first()?;
        self.eval_const_int(arg)
    }

    pub(crate) fn eval_align_attr(&mut self, attrs: &[Attribute], span: Span) -> Option<u64> {
        let raw = self.eval_attr_int(attrs, "align")?;
        if raw <= 0 || raw > (1i128 << 29) || !(raw as u64).is_power_of_two() {
            self.err(
                span,
                format!("alignment `{raw}` must be a positive power of two"),
            );
            return None;
        }
        Some(raw as u64)
    }

    pub(crate) fn infer_init_array_len(&mut self, init: &super::ast::Expr) -> u64 {
        match &init.kind {
            super::ast::ExprKind::InitList(elems) => self.infer_init_elems_len(elems),
            super::ast::ExprKind::TypedInit { elems, .. } => self.infer_init_elems_len(elems),
            super::ast::ExprKind::StringLit(bytes) | super::ast::ExprKind::BytesLit(bytes) => {
                bytes.len() as u64
            }
            super::ast::ExprKind::Cast { expr, .. } => self.infer_init_array_len(expr),
            super::ast::ExprKind::BuiltinCall { name, args }
                if matches!(name.as_str(), "wstr16" | "wstr32") =>
            {
                let s = args
                    .first()
                    .and_then(|a| self.eval_const_string(a))
                    .unwrap_or_default();
                let nul = args
                    .get(1)
                    .and_then(|a| self.eval_const_expr(a))
                    .map(|cv| const_is_truthy(&cv))
                    .unwrap_or(true);
                let base = if name == "wstr16" {
                    s.encode_utf16().count()
                } else {
                    s.chars().count()
                };
                (base + usize::from(nul)) as u64
            }
            super::ast::ExprKind::Call { callee, args, .. } => {
                if let super::ast::ExprKind::Ident(ref name) = callee.kind
                    && let Some(bname) = name.strip_prefix("$$")
                    && matches!(bname, "wstr16" | "wstr32")
                {
                    let s = args
                        .first()
                        .and_then(|a| self.eval_const_string(&a.value))
                        .unwrap_or_default();
                    let nul = args
                        .get(1)
                        .and_then(|a| self.eval_const_expr(&a.value))
                        .map(|cv| const_is_truthy(&cv))
                        .unwrap_or(true);
                    let base = if bname == "wstr16" {
                        s.encode_utf16().count()
                    } else {
                        s.chars().count()
                    };
                    return (base + usize::from(nul)) as u64;
                }
                0
            }
            super::ast::ExprKind::Ident(name) if name.starts_with('$') => {
                match self.ct_var_env.get(name) {
                    Some(ConstVal::List(items)) => items.len() as u64,
                    Some(ConstVal::String(b) | ConstVal::Bytes(b)) => b.len() as u64,
                    _ => 0,
                }
            }
            _ => 0,
        }
    }

    pub(crate) fn infer_init_elems_len(&mut self, elems: &[super::ast::InitElem]) -> u64 {
        let mut cursor = 0u64;
        let mut max_len = 0u64;
        for el in elems {
            match &el.designator {
                Some(super::ast::Designator::Index(idx_e)) => {
                    if let Some(i) = self.eval_const_int(idx_e)
                        && i >= 0
                    {
                        cursor = u64::try_from(i).unwrap_or(u64::MAX);
                    }
                    cursor = cursor.saturating_add(1);
                }
                Some(super::ast::Designator::IndexRange(_, hi_e)) => {
                    if let Some(hi) = self.eval_const_int(hi_e)
                        && hi >= 0
                    {
                        cursor = u64::try_from(hi).unwrap_or(u64::MAX).saturating_add(1);
                    } else {
                        cursor = cursor.saturating_add(1);
                    }
                }
                _ if el.is_splat => {
                    let splat_len = if let Some((sty, scv)) = self.eval_const_typed(&el.value) {
                        if let Some((_, n)) = self.types.array_info(sty)
                            && n > 0
                        {
                            n
                        } else {
                            match scv {
                                ConstVal::List(items) => items.len() as u64,
                                ConstVal::String(b) | ConstVal::Bytes(b) => b.len() as u64,
                                _ => 1,
                            }
                        }
                    } else {
                        1
                    };
                    cursor = cursor.saturating_add(splat_len);
                }
                _ => {
                    cursor = cursor.saturating_add(1);
                }
            }
            if cursor > max_len {
                max_len = cursor;
            }
        }
        max_len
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
        if self.in_global_init {
            let gid = GlobalId(self.globals.len() as u32);
            let mod_clean = self.cur_mod.replace("::", "_");
            let link_name = format!("__c3_{prefix}_{mod_clean}_{}", gid.0);
            self.globals.push(GlobalInfo {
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
                is_stdlib: is_stdlib_module_name(&self.cur_mod),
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

fn classify_entry_kind(types: &TypeTable, ret: TypeId, params: &[FnParamSig]) -> EntryKind {
    let is_void = ret == TypeId::VOID;
    match params.len() {
        0 => {
            if is_void {
                EntryKind::VoidNoArgs
            } else {
                EntryKind::IntNoArgs
            }
        }
        1 if types.is_slice(params[0].ty) => {
            if is_void {
                EntryKind::VoidSliceArgs
            } else {
                EntryKind::IntSliceArgs
            }
        }
        2 => {
            if is_void {
                EntryKind::VoidCArgs
            } else {
                EntryKind::IntCArgs
            }
        }
        _ => {
            if is_void {
                EntryKind::VoidNoArgs
            } else {
                EntryKind::IntNoArgs
            }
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
) -> super::ast::Expr {
    use super::ast::{Expr, ExprKind};
    match &expr.kind {
        ExprKind::Ident(name) => {
            if let Some(rep) = subst.get(name.as_str()) {
                return (*rep).clone();
            }
            expr.clone()
        }
        ExprKind::Binary { op, lhs, rhs } => Expr {
            kind: ExprKind::Binary {
                op: *op,
                lhs: alloc::boxed::Box::new(subst_attr_expr(lhs, subst)),
                rhs: alloc::boxed::Box::new(subst_attr_expr(rhs, subst)),
            },
            span: expr.span,
        },
        ExprKind::Unary { op, expr: inner } => Expr {
            kind: ExprKind::Unary {
                op: *op,
                expr: alloc::boxed::Box::new(subst_attr_expr(inner, subst)),
            },
            span: expr.span,
        },
        ExprKind::Call { callee, args, .. } => Expr {
            kind: ExprKind::Call {
                callee: alloc::boxed::Box::new(subst_attr_expr(callee, subst)),
                args: args
                    .iter()
                    .map(|a| super::ast::CallArg {
                        name: a.name.clone(),
                        name_expr: a.name_expr.as_ref().map(|e| subst_attr_expr(e, subst)),
                        value: subst_attr_expr(&a.value, subst),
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
                expr: alloc::boxed::Box::new(subst_attr_expr(sub, subst)),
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
                        value: subst_attr_expr(&el.value, subst),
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
                        value: subst_attr_expr(&el.value, subst),
                        span: el.span,
                    })
                    .collect(),
            },
            span: expr.span,
        },
        ExprKind::VectorLit(elems) => Expr {
            kind: ExprKind::VectorLit(elems.iter().map(|e| subst_attr_expr(e, subst)).collect()),
            span: expr.span,
        },
        ExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        } => Expr {
            kind: ExprKind::Ternary {
                cond: alloc::boxed::Box::new(subst_attr_expr(cond, subst)),
                then_expr: alloc::boxed::Box::new(subst_attr_expr(then_expr, subst)),
                else_expr: alloc::boxed::Box::new(subst_attr_expr(else_expr, subst)),
            },
            span: expr.span,
        },
        ExprKind::CtTernary {
            cond,
            then_expr,
            else_expr,
        } => Expr {
            kind: ExprKind::CtTernary {
                cond: alloc::boxed::Box::new(subst_attr_expr(cond, subst)),
                then_expr: alloc::boxed::Box::new(subst_attr_expr(then_expr, subst)),
                else_expr: alloc::boxed::Box::new(subst_attr_expr(else_expr, subst)),
            },
            span: expr.span,
        },
        ExprKind::Elvis { lhs, rhs } => Expr {
            kind: ExprKind::Elvis {
                lhs: alloc::boxed::Box::new(subst_attr_expr(lhs, subst)),
                rhs: alloc::boxed::Box::new(subst_attr_expr(rhs, subst)),
            },
            span: expr.span,
        },
        ExprKind::Field { base, name } => Expr {
            kind: ExprKind::Field {
                base: alloc::boxed::Box::new(subst_attr_expr(base, subst)),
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
                base: alloc::boxed::Box::new(subst_attr_expr(base, subst)),
                index: alloc::boxed::Box::new(subst_attr_expr(index, subst)),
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

pub(crate) fn attr_int(attrs: &[Attribute], name: &str) -> Option<i128> {
    let a = attrs.iter().find(|a| a.name == name)?;
    if let Some(arg) = a.args.first()
        && let super::ast::ExprKind::IntLit(v, _) = &arg.kind
    {
        return Some(*v as i128);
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
        ConstVal::GlobalAddr { .. } | ConstVal::GlobalValue(_) | ConstVal::Fn(_) => true,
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
    pub tags: Vec<Attribute>,
}

struct BoundGenericArgs {
    types: BTreeMap<String, TypeId>,
    consts: BTreeMap<String, ConstVal>,
    const_types: BTreeMap<String, TypeId>,
    key_parts: Vec<String>,
    ordered_vals: Vec<ConstVal>,
}

struct PendingQueues {
    aliases: Vec<(String, usize, AliasDecl)>,
    typedefs: Vec<(String, usize, TypeId, TypedefDecl)>,
    consts: Vec<(String, usize, ConstDecl)>,
    bitstructs: Vec<(String, usize, TypeId, BitstructDecl)>,
    enums: Vec<(String, usize, TypeId, EnumDecl)>,
    structs: Vec<(String, usize, TypeId, StructDecl)>,
    interfaces: Vec<(String, usize, TypeId, InterfaceDecl)>,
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

fn strip_decl_generic_params(decl: TopDecl) -> TopDecl {
    match decl {
        TopDecl::Struct(mut s) => {
            s.generic_params.clear();
            TopDecl::Struct(s)
        }
        TopDecl::Typedef(mut t) => {
            t.generic_params.clear();
            TopDecl::Typedef(t)
        }
        TopDecl::Alias(mut a) => {
            a.generic_params.clear();
            TopDecl::Alias(a)
        }
        TopDecl::Interface(mut i) => {
            i.generic_params.clear();
            TopDecl::Interface(i)
        }
        TopDecl::Fn(mut f) => {
            f.generic_params.clear();
            TopDecl::Fn(f)
        }
        TopDecl::Macro(mut m) => {
            m.generic_params.clear();
            TopDecl::Macro(m)
        }
        TopDecl::Const(mut c) => {
            c.generic_params.clear();
            TopDecl::Const(c)
        }
        other => other,
    }
}

fn expr_may_depend_on_layout(expr: &super::ast::Expr) -> bool {
    use super::ast::ExprKind;
    match &expr.kind {
        ExprKind::TypeProp { prop, .. } => {
            matches!(
                prop.as_str(),
                "size" | "alignment" | "membersof" | "sizeof" | "alignof"
            )
        }
        ExprKind::CtSizeof(_) | ExprKind::CtAlignof(_) => true,
        ExprKind::Unary { expr: sub, .. }
        | ExprKind::Cast { expr: sub, .. }
        | ExprKind::Field { base: sub, .. }
        | ExprKind::ForceUnwrap(sub) => expr_may_depend_on_layout(sub),
        ExprKind::Binary { lhs, rhs, .. } => {
            expr_may_depend_on_layout(lhs) || expr_may_depend_on_layout(rhs)
        }
        ExprKind::Ternary {
            cond,
            then_expr,
            else_expr,
        } => {
            expr_may_depend_on_layout(cond)
                || expr_may_depend_on_layout(then_expr)
                || expr_may_depend_on_layout(else_expr)
        }
        ExprKind::Call { callee, args, .. } => {
            expr_may_depend_on_layout(callee)
                || args.iter().any(|a| expr_may_depend_on_layout(&a.value))
        }
        _ => false,
    }
}
