//! Multi-pass semantic analysis, name/module resolution, layout computation,
//! constant evaluation, type checking, and match exhaustiveness checking.

mod async_lower;
mod body;
mod builtin_methods;
mod closures;
mod collect;
mod const_eval;
pub(crate) mod core_prelude;
mod derive;
mod drops;
pub(crate) mod exhaustiveness;
pub(crate) mod generics;
pub(crate) mod infer_cx;
mod resolve;
pub(crate) mod std_prelude;
mod track_caller;

use alloc::collections::{BTreeMap, BTreeSet, VecDeque};
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use hashbrown::{HashMap, HashSet};

use crate::c5::codegen::Target;

use super::ast::*;
use super::diag::{Phase, RustError};
use super::hir::*;
use super::span::{LineMap, Span};
use super::types::*;

use const_eval::ConstVal;
use derive::PendingDerive;
use generics::*;
use resolve::{compute_link_name, has_attr, parse_inline_attrs, parse_repr_attrs};
pub(crate) use resolve::{
    has_derive, has_derive_const, strip_impl_trait_to_infer, type_expr_has_impl_trait,
};

#[derive(Debug, Clone)]
pub struct SourceFile {
    pub name: String,
    pub path: String,
    pub ast: Crate,
    pub line_map: LineMap,
}

#[derive(Debug, Clone)]
pub struct SemaConfig {
    pub target: Target,
    pub test_mode: bool,
    pub freestanding: bool,
    /// Integer arithmetic panics on overflow.
    pub overflow_checks: bool,
    pub library: super::LibrarySources,
    pub child_files: BTreeMap<(FileId, String), FileId>,
    pub extern_crates: BTreeMap<String, FileId>,
    pub extern_crate_deps: BTreeMap<(Option<String>, String), String>,
}

impl Default for SemaConfig {
    fn default() -> Self {
        Self {
            target: Target::host(),
            test_mode: false,
            freestanding: false,
            overflow_checks: true,
            library: super::LibrarySources::default(),
            child_files: BTreeMap::new(),
            extern_crates: BTreeMap::new(),
            extern_crate_deps: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct FnSig {
    pub name: String,
    pub link_name: String,
    pub is_exported: bool,
    pub is_c_abi: bool,
    pub is_inline: bool,
    pub is_always_inline: bool,
    pub is_noinline: bool,
    pub is_cold: bool,
    pub self_param: Option<(bool /*is_ref*/, bool /*is_mut*/)>,
    pub params: Vec<TypeId>,
    pub ret: TypeId,
    pub rpit_sig: Option<RpitFnSig>,
    pub is_rpit: bool,
    pub needs_rpit_body: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct ExternFnSig {
    pub id: ExternFnId,
    pub name: String,
    pub link_name: String,
    pub params: Vec<TypeId>,
    pub ret: TypeId,
    pub is_variadic: bool,
    pub link_lib: Option<String>,
    pub link_kind: Option<String>,
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ModuleScope {
    pub path_prefix: String,
    pub crate_root: usize,
    pub parent: Option<usize>,
    pub is_transparent_scope: bool,
    pub submodules: HashMap<String, usize>,
    pub types: HashMap<String, TypeId>,
    pub consts: HashMap<String, (ConstVal, TypeId)>,
    pub statics: HashMap<String, (GlobalId, TypeId)>,
    pub fns: HashMap<String, FnId>,
    pub extern_fns: HashMap<String, ExternFnId>,
    pub enum_variants: HashMap<String, (TypeId, usize)>,
    pub generic_types: HashMap<String, GenericTypeId>,
    pub generic_fns: HashMap<String, GenericFnId>,
    pub generic_enum_variants: HashMap<String, (GenericTypeId, usize)>,
    pub traits: HashMap<String, TraitId>,
    pub private_consts: HashSet<String>,
    pub private_submodules: HashSet<String>,
    pub private_types: HashSet<String>,
    pub private_generic_types: HashSet<String>,
    pub explicit_types: HashSet<String>,
    pub explicit_generic_types: HashSet<String>,
}

impl ModuleScope {
    #[inline]
    pub(crate) fn total_exported_len(&self) -> usize {
        self.types.len()
            + self.fns.len()
            + self.extern_fns.len()
            + self.consts.len()
            + self.statics.len()
            + self.enum_variants.len()
            + self.generic_types.len()
            + self.generic_fns.len()
            + self.generic_enum_variants.len()
            + self.submodules.len()
            + self.traits.len()
    }
}

#[derive(Debug, Clone)]
pub(super) struct PendingStruct {
    mod_id: usize,
    ty_id: TypeId,
    decl: StructDecl,
    repr: Repr,
}

#[derive(Debug, Clone)]
pub(super) struct PendingUnion {
    mod_id: usize,
    ty_id: TypeId,
    decl: UnionDecl,
    repr: Repr,
}

#[derive(Debug, Clone)]
pub(super) struct PendingEnum {
    mod_id: usize,
    ty_id: TypeId,
    decl: EnumDecl,
    repr: Repr,
}

#[derive(Debug, Clone)]
pub(super) struct PendingTypeAlias {
    mod_id: usize,
    name: String,
    ty: TypeExpr,
    is_priv: bool,
}

#[derive(Debug, Clone)]
pub(super) struct PendingConst {
    mod_id: usize,
    file: FileId,
    self_ty: Option<TypeId>,
    decl: ConstDecl,
}

#[derive(Debug, Clone)]
pub(super) struct PendingStatic {
    mod_id: usize,
    global_id: GlobalId,
    decl: StaticDecl,
    is_extern: bool,
}

#[derive(Debug, Clone)]
pub(crate) struct PendingFn {
    pub(super) mod_id: usize,
    pub(super) file: FileId,
    pub(super) origin_file: Option<String>,
    pub(super) self_ty: Option<TypeId>,
    pub(super) impl_trait_id: Option<TraitId>,
    pub(super) fn_id: FnId,
    pub(super) decl: FnDecl,
    pub(super) subst: Option<SubstEnv>,
    pub(super) enclosing_generics: Vec<GenericParam>,
}

pub(crate) fn extract_origin_file_attr(attrs: &[Attr]) -> Option<String> {
    attrs.iter().find_map(|a| {
        if a.path.len() == 1
            && a.path[0] == "__badc_origin_file"
            && let AttrArgs::EqStr(s) = &a.args
        {
            Some(s.clone())
        } else {
            None
        }
    })
}

#[derive(Debug, Clone)]
pub(super) struct PendingExternFn {
    mod_id: usize,
    id: ExternFnId,
    decl: FnDecl,
    attrs: Vec<Attr>,
    block_attrs: Vec<Attr>,
}

#[derive(Debug, Clone)]
pub(super) struct PendingGlobalAsm {
    pub(super) mod_id: usize,
    pub(super) file: FileId,
    pub(super) templates: Vec<String>,
    pub(super) operands: Vec<AsmOperandSpec>,
    pub(super) options: AsmOptions,
    pub(super) span: Span,
}

#[derive(Debug, Clone)]
pub(super) struct PendingImpl {
    mod_id: usize,
    file: FileId,
    block: ImplBlock,
}

#[derive(Debug, Clone)]
pub(super) struct PendingUse {
    mod_id: usize,
    tree: UseTree,
    is_pub: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum ImplTargetHead {
    Concrete(TypeId),
    Generic(GenericTypeId),
    Ref,
    Ptr,
    Slice,
    Array,
    Tuple(usize),
    FnPtr,
    DynTrait,
    Unresolved,
    Blanket,
}

#[derive(Hash, PartialEq, Eq)]
pub(crate) struct TypeNameRef<'a>(pub TypeId, pub &'a str);

impl hashbrown::Equivalent<(TypeId, String)> for TypeNameRef<'_> {
    #[inline]
    fn equivalent(&self, key: &(TypeId, String)) -> bool {
        self.0 == key.0 && self.1 == key.1.as_str()
    }
}

#[derive(Hash, PartialEq, Eq)]
pub(crate) struct GidNameRef<'a>(pub GenericTypeId, pub &'a str);

impl hashbrown::Equivalent<(GenericTypeId, String)> for GidNameRef<'_> {
    #[inline]
    fn equivalent(&self, key: &(GenericTypeId, String)) -> bool {
        self.0 == key.0 && self.1 == key.1.as_str()
    }
}

#[derive(Hash, PartialEq, Eq)]
pub(crate) struct NameHeadRef<'a>(pub &'a str, pub ImplTargetHead);

impl hashbrown::Equivalent<(String, ImplTargetHead)> for NameHeadRef<'_> {
    #[inline]
    fn equivalent(&self, key: &(String, ImplTargetHead)) -> bool {
        self.1 == key.1 && self.0 == key.0.as_str()
    }
}

#[derive(Hash, PartialEq, Eq)]
pub(crate) struct TraitMethodKeyRef<'a>(
    pub TypeId,
    pub &'a str,
    pub Option<TraitId>,
    pub &'a [TypeId],
    pub bool,
);

impl hashbrown::Equivalent<TraitMethodCacheKey> for TraitMethodKeyRef<'_> {
    #[inline]
    fn equivalent(&self, key: &TraitMethodCacheKey) -> bool {
        self.0 == key.0
            && self.2 == key.2
            && self.4 == key.4
            && self.1 == key.1.as_str()
            && self.3 == key.3.as_slice()
    }
}

#[derive(Hash, PartialEq, Eq)]
pub(crate) struct AssocTypeKeyRef<'a>(
    pub TypeId,
    pub Option<TraitId>,
    pub &'a [TypeId],
    pub &'a str,
);

impl hashbrown::Equivalent<AssocTypeKey> for AssocTypeKeyRef<'_> {
    #[inline]
    fn equivalent(&self, key: &AssocTypeKey) -> bool {
        self.0 == key.0 && self.1 == key.1 && self.3 == key.3.as_str() && self.2 == key.2.as_slice()
    }
}

#[derive(Hash, PartialEq, Eq)]
pub(crate) struct TypeTraitArgsRef<'a>(pub TypeId, pub TraitId, pub &'a [TypeId]);

impl hashbrown::Equivalent<(TypeId, TraitId, Vec<TypeId>)> for TypeTraitArgsRef<'_> {
    #[inline]
    fn equivalent(&self, key: &(TypeId, TraitId, Vec<TypeId>)) -> bool {
        self.0 == key.0 && self.1 == key.1 && self.2 == key.2.as_slice()
    }
}

#[derive(Hash, PartialEq, Eq)]
pub(crate) struct LocalTraitMethodRef<'a>(pub TypeId, pub TraitId, pub &'a str);

impl hashbrown::Equivalent<(TypeId, TraitId, String)> for LocalTraitMethodRef<'_> {
    #[inline]
    fn equivalent(&self, key: &(TypeId, TraitId, String)) -> bool {
        self.0 == key.0 && self.1 == key.1 && self.2 == key.2.as_str()
    }
}

pub(crate) type TraitImplMethodBuckets = (Vec<usize>, Vec<usize>, Vec<usize>);
pub(crate) type AssocTypeKey = (TypeId, Option<TraitId>, Vec<TypeId>, String);
pub(crate) type AssocTypeCache = (usize, HashMap<AssocTypeKey, Option<TypeId>>);
pub(crate) type AssocConstCache =
    BTreeMap<(TypeId, usize, String, Vec<TypeId>), (ConstVal, TypeId)>;
pub(crate) type GenericMethodCache = (
    usize,
    HashMap<(TypeId, String), Option<(usize, SubstEnv, usize)>>,
);
pub(crate) type TraitMethodCacheKey = (TypeId, String, Option<TraitId>, Vec<TypeId>, bool);
pub(crate) type TraitMethodCache = (
    usize,
    HashMap<TraitMethodCacheKey, Option<(usize, SubstEnv)>>,
);
pub(crate) type TypeImplsTraitCache = (usize, HashMap<(TypeId, TraitId, Vec<TypeId>), bool>);
pub(crate) type TypeImplsTraitNoArgsCache = (usize, HashMap<(TypeId, TraitId), bool>);

pub(crate) struct DeferredAsyncConst {
    pub(crate) gid: GlobalId,
    pub(crate) expr: Expr,
    pub(crate) ty: TypeId,
    pub(crate) mod_id: usize,
    pub(crate) self_ty: Option<TypeId>,
    pub(crate) subst: Option<SubstEnv>,
}

#[derive(Default)]
pub(crate) struct CoreIds {
    pub(crate) string_ty: Option<TypeId>,
    pub(crate) vec_gid: Option<GenericTypeId>,
    pub(crate) option_gid: Option<GenericTypeId>,
    pub(crate) result_gid: Option<GenericTypeId>,
    pub(crate) borrow: Option<TraitId>,
    pub(crate) borrow_mut: Option<TraitId>,
    pub(crate) clone: Option<TraitId>,
    pub(crate) partial_eq: Option<TraitId>,
    pub(crate) from: Option<TraitId>,
    pub(crate) into: Option<TraitId>,
    pub(crate) try_from: Option<TraitId>,
    pub(crate) try_into: Option<TraitId>,
    pub(crate) as_ref: Option<TraitId>,
    pub(crate) as_mut: Option<TraitId>,
    pub(crate) default: Option<TraitId>,
    pub(crate) debug: Option<TraitId>,
    pub(crate) pointer: Option<TraitId>,
    pub(crate) future: Option<TraitId>,
    pub(crate) into_future: Option<TraitId>,
    pub(crate) io_write: Option<TraitId>,
    pub(crate) extend: Option<TraitId>,
    pub(crate) from_iterator: Option<TraitId>,
    pub(crate) into_iterator: Option<TraitId>,
    pub(crate) iterator: Option<TraitId>,
    pub(crate) deref: Option<TraitId>,
    pub(crate) deref_mut: Option<TraitId>,
    pub(crate) fn_trait: Option<TraitId>,
    pub(crate) fn_mut: Option<TraitId>,
    pub(crate) fn_once: Option<TraitId>,
    pub(crate) index: Option<TraitId>,
    pub(crate) index_mut: Option<TraitId>,
    pub(crate) from_str: Option<TraitId>,
}

pub(crate) struct Sema {
    pub(crate) files: Vec<SourceFile>,
    pub(crate) child_fid_uses: Vec<u32>,
    pub(crate) config: SemaConfig,
    pub(crate) types: TypeTable,
    pub(crate) modules: Vec<ModuleScope>,
    pub(crate) fn_sigs: Vec<FnSig>,
    pub(crate) track_caller_fns: BTreeSet<FnId>,
    /// Library functions with `#[rustc_inherit_overflow_checks]`.
    inherit_overflow_fns: BTreeSet<FnId>,
    pub(crate) extern_fns: Vec<ExternFnSig>,
    pub(crate) globals: Vec<HirGlobal>,
    pub(crate) inherent_methods: HashMap<(TypeId, String), FnId>,
    pub(crate) inherent_method_vis: HashMap<FnId, (Vis, usize)>,
    pub(crate) inherent_methods_by_name: HashMap<String, Vec<(TypeId, FnId)>>,
    pub(crate) inherent_consts: HashMap<(TypeId, String), (ConstVal, TypeId)>,
    pub(crate) inherent_consts_by_gid: HashMap<(GenericTypeId, String), Option<TypeId>>,
    pub(crate) entry_fn: Option<FnId>,
    pub(crate) tests: Vec<HirTest>,
    pub(crate) native_links: Vec<(String, Option<String>)>,
    pub(crate) errors: Vec<RustError>,
    #[cfg(feature = "std")]
    stats_start: Option<std::time::Instant>,

    pub(crate) core_mod_id: Option<usize>,
    builtin_method_decls: Option<Rc<Vec<TraitDecl>>>,
    pub(crate) prelude_mod_id: Option<usize>,
    pub(crate) core_ids: CoreIds,
    pub(crate) extern_crates: HashMap<String, usize>,
    pub(crate) crate_root_deps: HashMap<usize, HashMap<String, usize>>,
    pub(crate) has_extern_std: bool,
    pub(crate) has_extern_alloc: bool,
    pub(crate) glob_sync_lens: HashMap<(usize, usize, bool), usize>,
    pub(crate) traits: Vec<TraitTemplate>,
    pub(crate) traits_by_method_name: HashMap<String, Vec<(usize, usize)>>,
    pub(crate) traits_by_const_name: HashMap<String, Vec<TraitId>>,
    pub(crate) traits_index_len: usize,
    pub(crate) trait_impls: Vec<TraitImplTemplate>,
    pub(crate) trait_impl_method_index: HashMap<String, TraitImplMethodBuckets>,
    pub(crate) trait_impl_concrete_methods: HashMap<(TypeId, String), Vec<usize>>,
    pub(crate) trait_impl_method_by_head: HashMap<(String, ImplTargetHead), Vec<usize>>,
    pub(crate) trait_impl_by_generic_target: HashMap<(GenericTypeId, String), Vec<usize>>,
    pub(crate) trait_impl_const_index: HashMap<String, (Vec<usize>, Vec<usize>)>,
    pub(crate) trait_impl_const_by_head: HashMap<(String, ImplTargetHead), Vec<usize>>,
    pub(crate) trait_impl_assoc_type_index: HashMap<String, (Vec<usize>, Vec<usize>)>,
    pub(crate) trait_impl_assoc_by_head: HashMap<(String, ImplTargetHead), Vec<usize>>,
    pub(crate) trait_impls_by_trait: HashMap<TraitId, Vec<usize>>,
    pub(crate) trait_impls_by_trait_head: HashMap<(TraitId, ImplTargetHead), Vec<usize>>,
    /// The impls for concrete types, by the head of the type without its arguments.
    pub(crate) trait_concrete_impls_by_shape: HashMap<(TraitId, ImplTargetHead), Vec<usize>>,
    pub(crate) trait_fn_bound_blanket_impls: HashMap<TraitId, Vec<usize>>,
    pub(crate) trait_fn_bound_blanket_by_method: HashMap<String, Vec<usize>>,
    pub(crate) trait_impl_index_len: usize,
    pub(crate) trait_impl_method_cache: TraitMethodCache,
    pub(crate) type_impls_trait_cache: TypeImplsTraitCache,
    pub(crate) type_impls_trait_cache_noargs: TypeImplsTraitNoArgsCache,
    pub(crate) trait_impl_active: Vec<(TypeId, TraitId, Vec<TypeId>)>,
    pub(crate) trait_impl_active_noargs: Vec<(TypeId, TraitId)>,
    pub(crate) trait_depth_limit_hit: bool,
    pub(crate) trait_cycle_hit: bool,
    pub(crate) assoc_type_active: Vec<(TypeId, usize, String)>,
    pub(crate) deduce_assoc_depth: u32,
    pub(crate) assoc_type_cache: AssocTypeCache,
    pub(crate) assoc_const_active: Vec<(TypeId, usize, String, Vec<TypeId>)>,
    pub(crate) assoc_const_cache: AssocConstCache,
    pub(crate) const_fns: BTreeMap<FnId, (usize, Option<TypeId>, Rc<FnDecl>)>,
    pub(crate) const_fn_substs: BTreeMap<FnId, SubstEnv>,
    pub(crate) const_env: Vec<BTreeMap<String, (ConstVal, TypeId)>>,
    pub(crate) const_untyped_arrays: BTreeSet<(usize, String)>,
    pub(crate) const_fn_ret_ty: Vec<TypeId>,
    pub(crate) const_eval_depth: u32,
    pub(crate) const_eval_touched_async: bool,
    pub(crate) async_layouts_finalized: bool,
    pub(crate) deferred_async_consts: Vec<DeferredAsyncConst>,
    pub(crate) deferred_async_const_cache: BTreeMap<(TypeId, String), GlobalId>,
    pub(crate) static_vals: BTreeMap<GlobalId, ConstVal>,
    pub(crate) local_item_types: BTreeMap<(FileId, Option<TypeId>, Span, Span, String), TypeId>,
    pub(crate) local_generic_types:
        BTreeMap<(FileId, usize, Span, Span, String, usize), GenericTypeId>,
    pub(crate) local_traits: BTreeMap<(FileId, Span, String), TraitId>,
    pub(crate) local_impl_spans: BTreeSet<(FileId, Option<TypeId>, Span, Span, String)>,
    pub(crate) derived_partial_eq: BTreeSet<TypeId>,
    pub(crate) derived_clone_impls: BTreeSet<usize>,
    pub(crate) tait_types: HashSet<TypeId>,
    pub(crate) struct_field_defaults: HashMap<(TypeId, String), (Expr, usize)>,
    pub(crate) allow_tait: bool,
    pub(crate) pending_derives: Vec<PendingDerive>,

    pub(crate) generic_types: Vec<alloc::rc::Rc<GenericTypeTemplate>>,
    pub(crate) generic_fns: Vec<GenericFnTemplate>,
    pub(crate) generic_impls: Vec<GenericImplTemplate>,
    pub(crate) generic_impl_method_index: HashMap<String, Vec<(usize, usize)>>,
    pub(crate) generic_impl_by_gid_method: HashMap<(GenericTypeId, String), Vec<(usize, usize)>>,
    pub(crate) generic_impls_by_gid: HashMap<GenericTypeId, Vec<usize>>,
    pub(crate) generic_impl_const_index: HashMap<String, Vec<(usize, usize)>>,
    pub(crate) generic_impl_const_cache: HashMap<(TypeId, String), (ConstVal, TypeId)>,
    pub(crate) generic_impl_index_len: usize,
    pub(crate) generic_impl_method_cache: GenericMethodCache,
    pub(crate) mono_types: HashMap<(GenericTypeId, Vec<MonoArg>), TypeId>,
    pub(crate) mono_type_origin: HashMap<TypeId, (GenericTypeId, Vec<MonoArg>)>,
    pub(crate) opaque_alias_underlying: HashMap<TypeId, TypeId>,
    pub(crate) fn_ret_assoc_bounds: HashMap<FnId, (TypeId, Vec<TraitId>, Vec<TraitId>)>,
    pub(crate) mono_fns: HashMap<(MonoFnKey, Vec<MonoArg>), FnId>,
    pub(crate) mono_worklist: VecDeque<PendingFn>,
    pub(crate) discarded_pending_fns: BTreeMap<FnId, PendingFn>,
    pub(crate) pending_rpit_fns: BTreeMap<FnId, PendingFn>,
    pub(crate) completed_hir_fns: Vec<HirFn>,
    pub(crate) closures: BTreeMap<TypeId, ClosureInfo>,
    pub(crate) fn_def_zst_types: BTreeMap<FnId, TypeId>,
    pub(crate) next_closure_id: usize,
    pub(crate) async_futures: BTreeMap<TypeId, async_lower::AsyncFutureInfo>,
    pub(crate) async_cancel_drops:
        BTreeMap<FnId, BTreeMap<LocalId, drops::elaborate::LocalDropInfo>>,
    pub(crate) subst_stack: Vec<SubstEnv>,
    pub(crate) vtables: Vec<HirVtable>,
    pub(crate) vtable_concrete_tys: Vec<TypeId>,
    pub(crate) pruned_vtables_keep: Option<Vec<bool>>,
    pub(crate) vtable_cache: HashMap<(TypeId, TypeId), VtableId>,
    pub(crate) vtable_in_progress: BTreeSet<(TypeId, TypeId)>,
    pub(crate) fn_ptr_vtable_shims: BTreeMap<(TypeId, bool), FnId>,
    pub(crate) ctor_fn_cache: HashMap<(TypeId, Option<usize>), FnId>,
    pub(crate) drop_trait_id: Option<TraitId>,
    pub(crate) local_trait_impl_methods: HashMap<(TypeId, TraitId, String), FnId>,
    pub(crate) needs_drop_cache: HashMap<TypeId, bool>,
    pub(crate) bitwise_clone_cache: HashMap<TypeId, bool>,
    pub(crate) drop_glue_cache: HashMap<TypeId, FnId>,
    pub(crate) drop_glue_fn_ids: HashSet<FnId>,
    pub(crate) resolved_layouts: HashSet<TypeId>,
    pub(crate) unit_struct_tys: HashSet<TypeId>,
    pub(crate) layouts_resolved: bool,

    pending_structs: Vec<PendingStruct>,
    pending_unions: Vec<PendingUnion>,
    pending_enums: Vec<PendingEnum>,
    pending_aliases: Vec<PendingTypeAlias>,
    pub(super) pending_alias_names: BTreeSet<(usize, String)>,
    pub(super) pending_use_names: BTreeSet<(usize, String)>,
    pending_consts: Vec<PendingConst>,
    pending_statics: Vec<PendingStatic>,
    pending_fns: Vec<PendingFn>,
    pending_extern_fns: Vec<PendingExternFn>,
    pending_impls: Vec<PendingImpl>,
    pending_impl_const_fns: HashMap<String, Vec<usize>>,
    pending_impl_const_fns_len: usize,
    pub(crate) traits_by_method: HashMap<String, Vec<TraitId>>,
    pub(crate) traits_by_assoc_type: HashMap<String, Vec<TraitId>>,
    traits_item_index_len: usize,
    mod_in_scope_traits_cache: HashMap<usize, (usize, usize, alloc::rc::Rc<HashSet<TraitId>>)>,
    pending_uses: Vec<PendingUse>,
    pending_global_asms: Vec<PendingGlobalAsm>,
    pub(crate) panic_handler: Option<FnId>,
    pub(crate) global_allocator_static: Option<GlobalId>,
    pub(crate) global_allocator: Option<HirGlobalAllocator>,
    pub(crate) file_asm: Vec<HirGlobalAsm>,
    next_label_id: u32,
}

type FieldList = Vec<(String, TypeId)>;
type VariantSpec = (String, i128, bool, FieldList);

struct SemaReachResult {
    visited_fns: Vec<bool>,
    visited_tys: Vec<bool>,
    visited_vtables: Vec<bool>,
    visited_globals: Vec<bool>,
    resurrected: Vec<FnId>,
    rpits: Vec<FnId>,
}

pub fn analyze(files: Vec<SourceFile>, config: SemaConfig) -> Result<HirProgram, Vec<RustError>> {
    let mut sema = Sema::new(files, config);
    sema.run()
}

impl Sema {
    fn new(files: Vec<SourceFile>, config: SemaConfig) -> Self {
        Self {
            files,
            child_fid_uses: Vec::new(),
            config,
            types: TypeTable::new(),
            modules: Vec::new(),
            fn_sigs: Vec::new(),
            track_caller_fns: BTreeSet::new(),
            inherit_overflow_fns: BTreeSet::new(),
            extern_fns: Vec::new(),
            globals: Vec::new(),
            inherent_methods: HashMap::new(),
            inherent_method_vis: HashMap::new(),
            inherent_methods_by_name: HashMap::new(),
            inherent_consts: HashMap::new(),
            inherent_consts_by_gid: HashMap::new(),
            entry_fn: None,
            tests: Vec::new(),
            native_links: Vec::new(),
            errors: Vec::new(),
            #[cfg(feature = "std")]
            stats_start: std::env::var_os("BADC_RUST_STATS")
                .is_some()
                .then(std::time::Instant::now),
            core_mod_id: None,
            builtin_method_decls: None,
            prelude_mod_id: None,
            core_ids: CoreIds::default(),
            extern_crates: HashMap::new(),
            crate_root_deps: HashMap::new(),
            has_extern_std: false,
            has_extern_alloc: false,
            glob_sync_lens: HashMap::new(),
            traits: Vec::new(),
            traits_by_method_name: HashMap::new(),
            traits_by_const_name: HashMap::new(),
            traits_index_len: 0,
            trait_impls: Vec::new(),
            trait_impl_method_index: HashMap::new(),
            trait_impl_concrete_methods: HashMap::new(),
            trait_impl_method_by_head: HashMap::new(),
            trait_impl_by_generic_target: HashMap::new(),
            trait_impl_const_index: HashMap::new(),
            trait_impl_const_by_head: HashMap::new(),
            trait_impl_assoc_type_index: HashMap::new(),
            trait_impl_assoc_by_head: HashMap::new(),
            trait_impls_by_trait: HashMap::new(),
            trait_impls_by_trait_head: HashMap::new(),
            trait_concrete_impls_by_shape: HashMap::new(),
            trait_fn_bound_blanket_impls: HashMap::new(),
            trait_fn_bound_blanket_by_method: HashMap::new(),
            trait_impl_index_len: 0,
            trait_impl_method_cache: (0, HashMap::new()),
            type_impls_trait_cache: (0, HashMap::new()),
            type_impls_trait_cache_noargs: (0, HashMap::new()),
            trait_impl_active: Vec::new(),
            trait_impl_active_noargs: Vec::new(),
            trait_depth_limit_hit: false,
            trait_cycle_hit: false,
            assoc_type_active: Vec::new(),
            deduce_assoc_depth: 0,
            assoc_type_cache: (0, HashMap::new()),
            assoc_const_active: Vec::new(),
            assoc_const_cache: BTreeMap::new(),
            const_fns: BTreeMap::new(),
            const_fn_substs: BTreeMap::new(),
            const_env: Vec::new(),
            const_untyped_arrays: BTreeSet::new(),
            const_fn_ret_ty: Vec::new(),
            const_eval_depth: 0,
            const_eval_touched_async: false,
            async_layouts_finalized: false,
            deferred_async_consts: Vec::new(),
            deferred_async_const_cache: BTreeMap::new(),
            static_vals: BTreeMap::new(),
            local_item_types: BTreeMap::new(),
            local_generic_types: BTreeMap::new(),
            local_traits: BTreeMap::new(),
            local_impl_spans: BTreeSet::new(),
            derived_partial_eq: BTreeSet::new(),
            derived_clone_impls: BTreeSet::new(),
            tait_types: HashSet::new(),
            struct_field_defaults: HashMap::new(),
            allow_tait: false,
            pending_derives: Vec::new(),
            generic_types: Vec::new(),
            generic_fns: Vec::new(),
            generic_impls: Vec::new(),
            generic_impl_method_index: HashMap::new(),
            generic_impl_by_gid_method: HashMap::new(),
            generic_impls_by_gid: HashMap::new(),
            generic_impl_const_index: HashMap::new(),
            generic_impl_const_cache: HashMap::new(),
            generic_impl_index_len: 0,
            generic_impl_method_cache: (0, HashMap::new()),
            mono_types: HashMap::new(),
            mono_type_origin: HashMap::new(),
            opaque_alias_underlying: HashMap::new(),
            fn_ret_assoc_bounds: HashMap::new(),
            mono_fns: HashMap::new(),
            mono_worklist: VecDeque::new(),
            discarded_pending_fns: BTreeMap::new(),
            pending_rpit_fns: BTreeMap::new(),
            completed_hir_fns: Vec::new(),
            closures: BTreeMap::new(),
            fn_def_zst_types: BTreeMap::new(),
            next_closure_id: 0,
            async_futures: BTreeMap::new(),
            async_cancel_drops: BTreeMap::new(),
            subst_stack: Vec::new(),
            vtables: Vec::new(),
            vtable_concrete_tys: Vec::new(),
            pruned_vtables_keep: None,
            vtable_cache: HashMap::new(),
            vtable_in_progress: BTreeSet::new(),
            fn_ptr_vtable_shims: BTreeMap::new(),
            ctor_fn_cache: HashMap::new(),
            drop_trait_id: None,
            local_trait_impl_methods: HashMap::new(),
            needs_drop_cache: HashMap::new(),
            bitwise_clone_cache: HashMap::new(),
            drop_glue_cache: HashMap::new(),
            drop_glue_fn_ids: HashSet::new(),
            resolved_layouts: HashSet::new(),
            unit_struct_tys: HashSet::new(),
            layouts_resolved: false,
            pending_structs: Vec::new(),
            pending_unions: Vec::new(),
            pending_enums: Vec::new(),
            pending_aliases: Vec::new(),
            pending_alias_names: BTreeSet::new(),
            pending_use_names: BTreeSet::new(),
            pending_consts: Vec::new(),
            pending_statics: Vec::new(),
            pending_fns: Vec::new(),
            pending_extern_fns: Vec::new(),
            pending_impls: Vec::new(),
            pending_impl_const_fns: HashMap::new(),
            pending_impl_const_fns_len: 0,
            traits_by_method: HashMap::new(),
            traits_by_assoc_type: HashMap::new(),
            traits_item_index_len: 0,
            mod_in_scope_traits_cache: HashMap::new(),
            pending_uses: Vec::new(),
            pending_global_asms: Vec::new(),
            panic_handler: None,
            global_allocator_static: None,
            global_allocator: None,
            file_asm: Vec::new(),
            next_label_id: 1,
        }
    }

    pub(super) fn is_pending_unit_struct(&self, tid: TypeId) -> bool {
        self.unit_struct_tys.contains(&tid)
    }

    pub(crate) fn fresh_label_id(&mut self) -> u32 {
        let id = self.next_label_id;
        self.next_label_id += 1;
        id
    }

    #[inline]
    pub(crate) fn get_inherent_method(&self, ty: TypeId, name: &str) -> Option<FnId> {
        self.inherent_methods.get(&TypeNameRef(ty, name)).copied()
    }

    #[inline]
    pub(crate) fn get_inherent_const(&self, ty: TypeId, name: &str) -> Option<&(ConstVal, TypeId)> {
        self.inherent_consts.get(&TypeNameRef(ty, name))
    }

    #[inline]
    pub(crate) fn sync_trait_item_indices(&mut self) {
        if self.traits.len() < self.traits_item_index_len {
            self.traits_by_method.clear();
            self.traits_by_assoc_type.clear();
            self.traits_item_index_len = 0;
            self.mod_in_scope_traits_cache.clear();
        }
        while self.traits_item_index_len < self.traits.len() {
            let idx = self.traits_item_index_len;
            self.traits_item_index_len += 1;
            let tid = TraitId(idx as u32);
            for it in &self.traits[idx].decl.items {
                match it {
                    TraitItem::Fn(f) => {
                        let list = self.traits_by_method.entry(f.name.clone()).or_default();
                        if !list.contains(&tid) {
                            list.push(tid);
                        }
                    }
                    TraitItem::Type { name, .. } => {
                        let list = self.traits_by_assoc_type.entry(name.clone()).or_default();
                        if !list.contains(&tid) {
                            list.push(tid);
                        }
                    }
                    TraitItem::Const { .. } => {}
                }
            }
        }
    }

    #[inline]
    pub(crate) fn invalidate_mod_in_scope_traits(&mut self, mod_id: usize) {
        let mut cur = mod_id;
        while cur < self.modules.len() {
            self.mod_in_scope_traits_cache.remove(&cur);
            if !self.modules[cur].is_transparent_scope {
                break;
            }
            match self.modules[cur].parent {
                Some(p) => cur = p,
                None => break,
            }
        }
    }

    /// Returns all traits directly visible in `mod_id`, walking outward through
    /// transparent lexical block modules to the enclosing real module.
    pub(crate) fn local_scope_traits(&self, mod_id: usize) -> Vec<TraitId> {
        let mut out = Vec::new();
        let mut cur = mod_id;
        loop {
            for &tid in self.modules[cur].traits.values() {
                if !out.contains(&tid) {
                    out.push(tid);
                }
            }
            if !self.modules[cur].is_transparent_scope {
                break;
            }
            match self.modules[cur].parent {
                Some(p) => cur = p,
                None => break,
            }
        }
        out
    }

    pub(crate) fn mod_in_scope_traits(&mut self, mod_id: usize) -> alloc::rc::Rc<HashSet<TraitId>> {
        let mut base = mod_id;
        let mut extra_tids: Vec<TraitId> = Vec::new();
        while self.modules[base].is_transparent_scope {
            for &tid in self.modules[base].traits.values() {
                if !extra_tids.contains(&tid) {
                    extra_tids.push(tid);
                }
            }
            if let Some(p) = self.modules[base].parent {
                base = p;
            } else {
                break;
            }
        }
        let traits_len = self.modules[base].traits.len();
        let prelude_len = self
            .prelude_mod_id
            .map_or(0, |pmid| self.modules[pmid].traits.len());
        let base_set = if let Some((clen, plen, cached)) = self.mod_in_scope_traits_cache.get(&base)
            && *clen == traits_len
            && *plen == prelude_len
        {
            alloc::rc::Rc::clone(cached)
        } else {
            let mut set = HashSet::new();
            let mut seeds: Vec<TraitId> = self.modules[base].traits.values().copied().collect();
            if let Some(pmid) = self.prelude_mod_id {
                seeds.extend(self.modules[pmid].traits.values().copied());
            }
            for tid in seeds {
                for stid in self.collect_supertraits(tid) {
                    set.insert(stid);
                }
            }
            let rc = alloc::rc::Rc::new(set);
            self.mod_in_scope_traits_cache
                .insert(base, (traits_len, prelude_len, alloc::rc::Rc::clone(&rc)));
            rc
        };
        if extra_tids.is_empty() {
            return base_set;
        }
        let mut merged = (*base_set).clone();
        for tid in extra_tids {
            for stid in self.collect_supertraits(tid) {
                merged.insert(stid);
            }
        }
        alloc::rc::Rc::new(merged)
    }

    pub(crate) fn sync_pending_impl_const_fns(&mut self) {
        if self.pending_impls.len() < self.pending_impl_const_fns_len {
            self.pending_impl_const_fns.clear();
            self.pending_impl_const_fns_len = 0;
        }
        while self.pending_impl_const_fns_len < self.pending_impls.len() {
            let pi = self.pending_impl_const_fns_len;
            self.pending_impl_const_fns_len += 1;
            let block = &self.pending_impls[pi].block;
            if block.trait_path.is_some() || !block.generics.is_empty() {
                continue;
            }
            for it in &block.items {
                if let ItemKind::Fn(f) = &it.kind
                    && f.is_const
                {
                    self.pending_impl_const_fns
                        .entry(f.name.clone())
                        .or_default()
                        .push(pi);
                }
            }
        }
    }

    pub(crate) fn contains_inherent_const(&self, ty: TypeId, name: &str) -> bool {
        self.inherent_consts.contains_key(&TypeNameRef(ty, name))
    }

    pub(crate) fn insert_inherent_const(
        &mut self,
        ty: TypeId,
        name: String,
        val: (ConstVal, TypeId),
    ) {
        if let Some(&(gid, _)) = self.mono_type_origin.get(&ty) {
            match self.inherent_consts_by_gid.get_mut(&GidNameRef(gid, &name)) {
                Some(slot) => {
                    if *slot != Some(ty) {
                        *slot = None;
                    }
                }
                None => {
                    self.inherent_consts_by_gid
                        .insert((gid, name.clone()), Some(ty));
                }
            }
        }
        self.inherent_consts.insert((ty, name), val);
    }

    #[inline]
    pub(crate) fn lookup_unique_gid_inherent_const(
        &self,
        gid: GenericTypeId,
        name: &str,
    ) -> Option<(ConstVal, TypeId)> {
        let cty = (*self.inherent_consts_by_gid.get(&GidNameRef(gid, name))?)?;
        self.inherent_consts.get(&TypeNameRef(cty, name)).cloned()
    }

    pub(crate) fn enclosing_non_transparent_mod(&self, mut mod_id: usize) -> usize {
        while mod_id < self.modules.len() && self.modules[mod_id].is_transparent_scope {
            match self.modules[mod_id].parent {
                Some(p) => mod_id = p,
                None => break,
            }
        }
        mod_id
    }

    pub(crate) fn is_vis_accessible(&self, vis: &Vis, def_mod: usize, use_mod: usize) -> bool {
        let def_real = self.enclosing_non_transparent_mod(def_mod);
        let use_real = self.enclosing_non_transparent_mod(use_mod);
        let is_descendant = |ancestor: usize, mut cur: usize| -> bool {
            loop {
                if cur == ancestor {
                    return true;
                }
                match self.modules[cur].parent {
                    Some(p) => cur = p,
                    None => return false,
                }
            }
        };
        match vis {
            Vis::Pub => true,
            Vis::PubCrate => self.modules[use_real].crate_root == self.modules[def_real].crate_root,
            Vis::PubSuper => {
                let target = self.modules[def_real]
                    .parent
                    .map(|p| self.enclosing_non_transparent_mod(p))
                    .unwrap_or(def_real);
                is_descendant(target, use_real)
            }
            Vis::Private => is_descendant(def_real, use_real),
        }
    }

    pub(crate) fn is_inherent_method_visible(&self, fid: FnId, use_mod: usize) -> bool {
        match self.inherent_method_vis.get(&fid) {
            Some((vis, def_mod)) => self.is_vis_accessible(vis, *def_mod, use_mod),
            None => true,
        }
    }

    pub(crate) fn insert_inherent_method(&mut self, ty: TypeId, name: String, fid: FnId) {
        let prev = self.inherent_methods.insert((ty, name.clone()), fid);
        let list = self.inherent_methods_by_name.entry(name).or_default();
        if prev.is_some()
            && let Some(entry) = list.iter_mut().find(|(t, _)| *t == ty)
        {
            entry.1 = fid;
            return;
        }
        list.push((ty, fid));
    }

    pub(crate) fn insert_inherent_method_if_vacant(&mut self, ty: TypeId, name: String, fid: FnId) {
        if !self.inherent_methods.contains_key(&TypeNameRef(ty, &name)) {
            self.inherent_methods.insert((ty, name.clone()), fid);
            self.inherent_methods_by_name
                .entry(name)
                .or_default()
                .push((ty, fid));
        }
    }

    pub(crate) fn sync_traits_method_index(&mut self) {
        let cur_len = self.traits.len();
        if self.traits_index_len == cur_len {
            return;
        }
        if self.traits_index_len > cur_len {
            self.traits_by_method_name.clear();
            self.traits_by_const_name.clear();
            self.traits_index_len = 0;
        }
        for ti in self.traits_index_len..cur_len {
            let tid = TraitId(ti as u32);
            for (ii, it) in self.traits[ti].decl.items.iter().enumerate() {
                match it {
                    TraitItem::Fn(f) => {
                        self.traits_by_method_name
                            .entry(f.name.clone())
                            .or_default()
                            .push((ti, ii));
                    }
                    TraitItem::Const { name, .. } => {
                        let list = self.traits_by_const_name.entry(name.clone()).or_default();
                        if list.last() != Some(&tid) {
                            list.push(tid);
                        }
                    }
                    TraitItem::Type { .. } => {}
                }
            }
        }
        self.traits_index_len = cur_len;
    }

    pub(crate) fn unwrap_generic_type_alias(&self, mut gid: GenericTypeId) -> GenericTypeId {
        for _ in 0..8 {
            let tpl = &self.generic_types[gid.0 as usize];
            if let GenericTypeKind::Alias(TypeExpr {
                kind: TypeExprKind::Path { segs, .. },
                ..
            }) = &tpl.kind
                && let Some(next_gid) = self.resolve_generic_type_path(segs, tpl.mod_id)
                && next_gid != gid
            {
                gid = next_gid;
                continue;
            }
            break;
        }
        gid
    }

    /// Reports the time and the table sizes after a phase when `BADC_RUST_STATS` is set.
    #[cfg(feature = "std")]
    fn log_phase(&self, name: &str) {
        if let Some(t0) = self.stats_start {
            let rss_mib = current_rss_mib();
            std::eprintln!(
                "rust-sema-phase: {name} t={:.1}ms rss={rss_mib}MiB mods={} types={} traits={} timpls={} gimpls={} gfns={} pfns={} mono_fns={} hir_fns={} caches={}/{}/{}/{}/{}",
                t0.elapsed().as_secs_f64() * 1000.0,
                self.modules.len(),
                self.types.len(),
                self.traits.len(),
                self.trait_impls.len(),
                self.generic_impls.len(),
                self.generic_fns.len(),
                self.pending_fns.len(),
                self.mono_fns.len(),
                self.completed_hir_fns.len(),
                self.trait_impl_method_cache.1.len(),
                self.generic_impl_method_cache.1.len(),
                self.type_impls_trait_cache_noargs.1.len(),
                self.type_impls_trait_cache.1.len(),
                self.assoc_type_cache.1.len(),
            );
        }
    }

    #[cfg(not(feature = "std"))]
    fn log_phase(&self, _name: &str) {}

    fn run(&mut self) -> Result<HirProgram, Vec<RustError>> {
        self.declare_items()?;

        // Pass 8: type-check primary-crate and root concrete bodies eagerly; defer
        // non-exported `<core>`/`<std>`/`--extern` concrete bodies to demand-driven
        // resurrection so unused dependency code is never type-checked or monomorphized.
        let pending_fns = core::mem::take(&mut self.pending_fns);
        let mut eager_pending = Vec::new();
        for pf in pending_fns {
            let is_primary = self.modules[pf.mod_id].crate_root == 0;
            let is_root = is_primary
                || self.entry_fn == Some(pf.fn_id)
                || self.panic_handler == Some(pf.fn_id)
                || self.tests.iter().any(|t| t.fn_id == pf.fn_id)
                || self
                    .global_allocator
                    .is_some_and(|ga| ga.alloc_fn == pf.fn_id || ga.dealloc_fn == pf.fn_id)
                || self
                    .file_asm
                    .iter()
                    .any(|ga| ga.sym_fns.contains(&pf.fn_id))
                || self.fn_sigs[pf.fn_id.0 as usize].is_exported
                || pf
                    .decl
                    .body
                    .as_deref()
                    .is_some_and(block_has_used_or_link_section_static);
            if is_root {
                eager_pending.push(pf);
            } else {
                self.discarded_pending_fns.insert(pf.fn_id, pf);
            }
        }
        for pf in eager_pending {
            self.check_pending_fn(pf);
        }
        self.log_phase("pending_fns");
        loop {
            self.drain_mono_and_rpit();
            if !self.resurrect_all_reachable_discarded_fns() {
                break;
            }
        }
        self.log_phase("mono");

        if !self.errors.is_empty() {
            return Err(core::mem::take(&mut self.errors));
        }

        // Release raw parsed AST items and heavy lookup caches before drop elaboration and async finalization.
        for sf in &mut self.files {
            sf.ast.items = Vec::new();
            sf.ast.attrs = Vec::new();
        }
        self.clear_lookup_caches();
        maybe_trim_heap();
        self.log_phase("post_mono_trim");

        // Pass 8.2: for non-library builds (binaries/tests/freestanding), compute exact
        // reachability (including drop glue for all reachable types) and prune unreachable
        // HIR bodies and vtables before async flattening, drop elaboration, and track_caller
        // rewriting so dead dependency functions never inflate memory or compile time.
        if let Err(e) = self.prune_pre_drop_unreachable() {
            self.errors.push(e);
        }
        if !self.errors.is_empty() {
            return Err(core::mem::take(&mut self.errors));
        }

        // Pass 8.5: flatten nested `.await` points in async coroutine bodies before drop elaboration.
        self.flatten_all_async_awaits();

        // Pass 9: synthesize `Drop` glue and elaborate automatic scope-exit drops & drop flags.
        if let Err(e) = self.elaborate_all_drops() {
            self.errors.push(e);
        }
        if !self.errors.is_empty() {
            return Err(core::mem::take(&mut self.errors));
        }

        // Pass 9.5: finalize async State layouts (fixed-point), vtable sizes, and cancellation Drops,
        // iterating if drop elaboration or resurrection instantiates additional async functions.
        for _ in 0..8 {
            let pre_async_fin_fns = self.completed_hir_fns.len();
            if let Err(e) = self.finalize_all_async_fns() {
                self.errors.push(e);
            }
            if !self.errors.is_empty() {
                return Err(core::mem::take(&mut self.errors));
            }
            let has_primary_rpit = self
                .pending_rpit_fns
                .values()
                .any(|pf| self.modules[pf.mod_id].crate_root == 0);
            if !self.mono_worklist.is_empty()
                || has_primary_rpit
                || self.resurrect_all_reachable_discarded_fns()
                || self.completed_hir_fns.len() > pre_async_fin_fns
            {
                if let Err(e) = self.elaborate_pending_drops_from(pre_async_fin_fns) {
                    self.errors.push(e);
                }
                if !self.errors.is_empty() {
                    return Err(core::mem::take(&mut self.errors));
                }
                if self.completed_hir_fns[pre_async_fin_fns..]
                    .iter()
                    .any(|f| f.async_meta.is_some())
                {
                    continue;
                }
            }
            break;
        }

        self.flush_discarded_pending_fns();
        self.log_phase("post_async_drops");
        let mut hir_fns = core::mem::take(&mut self.completed_hir_fns);
        hir_fns.sort_unstable_by_key(|f| f.id.0);
        if hir_fns.len() < self.fn_sigs.len() {
            let mut present = vec![false; self.fn_sigs.len()];
            for f in &hir_fns {
                present[f.id.0 as usize] = true;
            }
            for (idx, &has) in present.iter().enumerate() {
                if !has {
                    self.push_discarded_hir_fn(FnId(idx as u32), FileId(0), Span::DUMMY);
                }
            }
            hir_fns.extend(core::mem::take(&mut self.completed_hir_fns));
            hir_fns.sort_unstable_by_key(|f| f.id.0);
        }
        debug_assert!(
            hir_fns
                .iter()
                .enumerate()
                .all(|(i, f)| f.id.0 as usize == i),
            "HirFn IDs must form a dense 0..N sequence"
        );

        self.rewrite_track_caller_calls(&mut hir_fns);
        self.log_phase("post_track_caller");

        let extern_fns: Vec<HirExternFn> = core::mem::take(&mut self.extern_fns)
            .into_iter()
            .map(|e| HirExternFn {
                id: e.id,
                name: e.name,
                link_name: e.link_name,
                params: e.params,
                ret: e.ret,
                is_variadic: e.is_variadic,
                link_lib: e.link_lib,
                link_kind: e.link_kind,
            })
            .collect();

        let overflow_checked = hir_fns
            .iter()
            .filter(|f| {
                let in_library = matches!(
                    self.files[f.file.0 as usize].path.as_str(),
                    "<core>" | "<std>"
                );
                self.config.overflow_checks
                    && (!in_library || self.inherit_overflow_fns.contains(&f.id))
            })
            .map(|f| f.id)
            .collect();
        let debug_sources: Vec<(String, LineMap)> = core::mem::take(&mut self.files)
            .into_iter()
            .map(|f| (f.path, f.line_map))
            .collect();

        self.release_sema_tables();
        maybe_trim_heap();
        self.log_phase("done");

        Ok(HirProgram {
            types: core::mem::take(&mut self.types),
            fns: hir_fns,
            extern_fns,
            globals: core::mem::take(&mut self.globals),
            vtables: core::mem::take(&mut self.vtables),
            entry_fn: self.entry_fn,
            panic_handler: self.panic_handler,
            global_allocator: self.global_allocator,
            file_asm: core::mem::take(&mut self.file_asm),
            tests: core::mem::take(&mut self.tests),
            debug_sources,
            overflow_checked,
            native_links: core::mem::take(&mut self.native_links),
        })
    }

    /// Collects the items of every crate and resolves everything except function bodies.
    fn declare_items(&mut self) -> Result<(), Vec<RustError>> {
        if self.files.is_empty() {
            return Err(vec![RustError::new(
                Phase::Sema,
                Span::DUMMY,
                "no source files to analyze",
            )]);
        }

        // Count references to each parsed FileId so single-use child files can
        // move their AST items out during `collect` instead of cloning and
        // retaining full raw ASTs through monomorphization.
        self.child_fid_uses = vec![0; self.files.len()];
        if !self.child_fid_uses.is_empty() {
            self.child_fid_uses[0] = 1;
        }
        for &fid in self.config.extern_crates.values() {
            if let Some(slot) = self.child_fid_uses.get_mut(fid.0 as usize) {
                *slot = slot.saturating_add(1);
            }
        }
        for &fid in self.config.child_files.values() {
            if let Some(slot) = self.child_fid_uses.get_mut(fid.0 as usize) {
                *slot = slot.saturating_add(1);
            }
        }

        // Drop doc comments, lints, and other non-semantic attributes once so
        // sema never clones or drops them during monomorphization and trait resolution.
        for sf in &mut self.files {
            sf.ast.attrs = Vec::new();
            strip_informational_attrs(&mut sf.ast.items);
        }

        // Create root module (id 0) for the primary crate.
        self.modules.push(ModuleScope {
            path_prefix: String::new(),
            crate_root: 0,
            parent: None,
            ..Default::default()
        });

        // Inject built-in `core` library crate and prelude.
        self.load_builtin_core();

        // Collect any `--extern name=path` dependency crates as top-level crate roots.
        // Multiple `--extern` names pointing to the same `FileId` (e.g. Cargo dep renames)
        // share a single module root so their types and traits unify.
        let ext_list: Vec<(String, FileId)> = self
            .config
            .extern_crates
            .iter()
            .map(|(k, &v)| (k.clone(), v))
            .collect();
        let mut ext_fid_to_mod: BTreeMap<FileId, usize> = BTreeMap::new();
        let mut ext_roots_to_collect: Vec<(usize, FileId)> = Vec::new();
        for (cname, fid) in ext_list {
            if fid == FileId(0) {
                self.extern_crates.entry(cname).or_insert(0);
                continue;
            }
            if cname == "std" {
                self.has_extern_std = true;
            } else if cname == "alloc" {
                self.has_extern_alloc = true;
            }
            if let Some(&existing_mod_id) = ext_fid_to_mod.get(&fid) {
                self.extern_crates.insert(cname, existing_mod_id);
                continue;
            }
            let ext_mod_id = self.modules.len();
            self.modules.push(ModuleScope {
                path_prefix: cname.clone(),
                crate_root: ext_mod_id,
                parent: None,
                ..Default::default()
            });
            ext_fid_to_mod.insert(fid, ext_mod_id);
            self.extern_crates.insert(cname, ext_mod_id);
            ext_roots_to_collect.push((ext_mod_id, fid));
        }

        // Populate per-crate-root extern dependency overrides before collecting any items.
        let dep_edges: Vec<(Option<String>, String, String)> = self
            .config
            .extern_crate_deps
            .iter()
            .map(|((owner, alias), target)| (owner.clone(), alias.clone(), target.clone()))
            .collect();
        for (owner, alias, target) in dep_edges {
            if alias == "std" {
                self.has_extern_std = true;
            } else if alias == "alloc" {
                self.has_extern_alloc = true;
            }
            let owner_root = match owner {
                None => Some(0usize),
                Some(ref cname) => self.extern_crates.get(cname).copied(),
            };
            if let (Some(root_mod), Some(&target_mod)) =
                (owner_root, self.extern_crates.get(&target))
            {
                self.crate_root_deps
                    .entry(root_mod)
                    .or_default()
                    .insert(alias, target_mod);
            }
        }

        for (ext_mod_id, fid) in ext_roots_to_collect {
            let ext_items = core::mem::take(&mut self.files[fid.0 as usize].ast.items);
            self.collect_module_items(ext_mod_id, fid, &ext_items);
        }

        let root_items = core::mem::take(&mut self.files[0].ast.items);
        self.collect_module_items(0, FileId(0), &root_items);
        self.log_phase("collect");

        // Pass 1: resolve `use` imports (iterative fixed-point for chained uses).
        self.resolve_uses();
        self.populate_core_ids();

        // Pass 1b: register trait impl templates early so associated types like
        // `<MyFlags as PublicFlags>::Internal` can be projected during type-alias
        // and struct-layout resolution.
        self.register_trait_impls();

        // Pass 1c: resolve simple type aliases before evaluating prelim consts so
        // module-local type aliases (e.g. `type HRESULT = i32;`) shadow ancestor
        // imports when const types are resolved.
        self.resolve_type_aliases_prelim();

        // Pass 2: preliminarily evaluate simple module-level `const` items (e.g.
        // `const ALPHABET_LEN: usize = 64`) so `[T; CONST]` works in struct layouts,
        // plus any remaining type aliases that depended on those consts.
        self.resolve_impl_consts_prelim();
        self.resolve_consts_prelim();
        self.resolve_uses();
        if !self.pending_aliases.is_empty() {
            self.resolve_type_aliases_prelim();
            self.resolve_impl_consts_prelim();
            self.resolve_consts_prelim();
            self.resolve_uses();
        }
        self.log_phase("pass1-2");

        // Pass 3: resolve struct, union, and enum layouts (iterative to support
        // structs/enums containing other value structs/enums in any declaration order).
        self.resolve_type_layouts();
        self.log_phase("layouts");
        self.layouts_resolved = true;
        self.needs_drop_cache.clear();
        self.assoc_type_cache.1.clear();
        // Refresh any nominal generic TAIT (`OpaqueAlias`) instantiated before layouts
        // stabilized (e.g. `Erased<Option<&OsStr>>` whose `size_of::<Option<&OsStr>>()`
        // requires `OsStr`'s unsized tail layout to be finalized first).
        let opaque_ids: Vec<TypeId> = self.opaque_alias_underlying.keys().copied().collect();
        for ty_id in opaque_ids {
            if let Some((gid, mono_args)) = self.mono_type_origin.get(&ty_id).cloned()
                && let tpl = self.generic_types[gid.0 as usize].clone()
                && let generics::GenericTypeKind::OpaqueAlias(target_ty) = &tpl.kind
                && let Ok(subst) = self.build_subst_env(&tpl.generics, &mono_args, tpl.mod_id)
            {
                self.push_subst(subst);
                let resolved = self.resolve_type(target_ty, tpl.mod_id, None);
                self.pop_subst();
                if let Ok(new_underlying) = resolved {
                    self.opaque_alias_underlying.insert(ty_id, new_underlying);
                    let repr = Repr {
                        is_transparent: true,
                        ..Repr::default()
                    };
                    let (fields, size, align) = self.types.layout_fields_with_tail_pin(
                        &[(String::from("0"), new_underlying)],
                        repr,
                        false,
                    );
                    if let TypeKind::Struct(st) = self.types.get_mut(ty_id) {
                        let st = Rc::make_mut(st);
                        st.fields = fields;
                        st.size = size;
                        st.align = align;
                    }
                }
            }
        }

        // Re-run `use` imports now that enum variants are populated (for `use Color::*;`).
        self.resolve_uses();

        // Pass 4: resolve `impl` targets and register inherent & trait methods/consts.
        self.resolve_impl_headers();
        self.resolve_concrete_trait_impl_targets();
        self.log_phase("impl_headers");

        // Pass 4b: preliminarily evaluate inherent associated consts (e.g.
        // `Group::WIDTH = size_of::<Self>()`) before Pass 5 resolves fn signatures.
        self.resolve_consts_prelim();
        self.resolve_uses();

        // Synthesize `#[derive(...)]` trait impls for derived structs/enums.
        self.synthesize_all_derived_impls();
        self.log_phase("derives");

        // Pass 5: resolve function & extern function signatures.
        self.resolve_fn_sigs();
        self.log_phase("fn_sigs");

        // Pass 6: evaluate `const` items (iterative for consts referencing consts).
        self.resolve_consts();

        // Re-run `use` imports so imported `const` values propagate.
        self.resolve_uses();
        self.log_phase("consts");

        // Pass 7: resolve and evaluate `static` items.
        self.resolve_statics();

        // Re-run `use` imports so imported `static` items get their resolved types.
        self.resolve_uses();
        self.log_phase("statics");
        if self.entry_fn.is_none()
            && let Some(&fid) = self.modules[0].fns.get("main")
            && self.fn_sigs[fid.0 as usize].params.is_empty()
        {
            self.entry_fn = Some(fid);
        }

        // Lower module-level `core::arch::global_asm!` items after consts/statics/fns resolve.
        self.lower_global_asms();
        self.resolve_global_allocator();

        if !self.errors.is_empty() {
            return Err(core::mem::take(&mut self.errors));
        }
        Ok(())
    }

    /// Records the attributes of a function that change how its calls or body are compiled.
    pub(crate) fn record_fn_attrs(&mut self, id: FnId, attrs: &[Attr]) {
        if has_attr(attrs, "track_caller") {
            self.track_caller_fns.insert(id);
        }
        if has_attr(attrs, "rustc_inherit_overflow_checks") {
            self.inherit_overflow_fns.insert(id);
        }
    }

    pub(crate) fn type_contains_async_future(&self, ty: TypeId) -> bool {
        fn walk(sema: &Sema, ty: TypeId, depth: u32) -> bool {
            if depth > 32 {
                return false;
            }
            if sema.async_futures.contains_key(&ty) {
                return true;
            }
            match sema.types.get(ty) {
                TypeKind::Struct(st) => st.fields.iter().any(|f| walk(sema, f.ty, depth + 1)),
                TypeKind::Union(un) => un.fields.iter().any(|f| walk(sema, f.ty, depth + 1)),
                TypeKind::Enum(en) => en
                    .variants
                    .iter()
                    .any(|v| v.fields.iter().any(|f| walk(sema, f.ty, depth + 1))),
                TypeKind::Tuple(tt) => tt.elems.iter().any(|&e| walk(sema, e, depth + 1)),
                TypeKind::Array { elem, .. } => walk(sema, *elem, depth + 1),
                _ => false,
            }
        }
        if self.async_futures.is_empty() {
            return false;
        }
        walk(self, ty, 0)
    }

    #[allow(clippy::too_many_arguments)]
    pub(crate) fn register_deferred_async_const(
        &mut self,
        cache_key: Option<(TypeId, String)>,
        provisional: &ConstVal,
        ty: TypeId,
        expr: Expr,
        mod_id: usize,
        self_ty: Option<TypeId>,
        subst: Option<SubstEnv>,
        span: Span,
    ) -> GlobalId {
        if let Some(ref key) = cache_key
            && let Some(&gid) = self.deferred_async_const_cache.get(key)
        {
            return gid;
        }
        let sz = self.types.size_of(ty) as usize;
        let mut bytes = vec![0u8; sz.max(1)];
        let mut relocs = Vec::new();
        provisional.encode(&self.types, ty, 0, &mut bytes, &mut relocs);
        let gid = GlobalId(self.globals.len() as u32);
        let name = format!("__rs_async_const_{}", gid.0);
        self.globals.push(HirGlobal {
            id: gid,
            name: name.clone(),
            link_name: name,
            ty,
            is_mut: false,
            is_extern: false,
            is_exported: false,
            is_thread_local: false,
            is_used: false,
            link_section: None,
            init: HirGlobalInit::Bytes { bytes, relocs },
            file: FileId(0),
            span,
        });
        if let Some(key) = cache_key {
            self.deferred_async_const_cache.insert(key, gid);
        }
        self.deferred_async_consts.push(DeferredAsyncConst {
            gid,
            expr,
            ty,
            mod_id,
            self_ty,
            subst,
        });
        gid
    }

    pub(crate) fn push_discarded_hir_fn(&mut self, fid: FnId, file: FileId, span: Span) {
        let sig = &self.fn_sigs[fid.0 as usize];
        let mut params = Vec::with_capacity(sig.params.len());
        let mut locals = Vec::with_capacity(sig.params.len());
        for (i, &pty) in sig.params.iter().enumerate() {
            let lid = LocalId(i as u32);
            params.push((lid, pty));
            locals.push(HirLocal {
                id: lid,
                name: format!("__p{i}"),
                ty: pty,
                is_mut: false,
                is_param: true,
                span,
            });
        }
        self.completed_hir_fns.push(HirFn {
            id: fid,
            name: sig.name.clone(),
            link_name: format!("__rs_discarded_{}", fid.0),
            is_exported: false,
            is_c_abi: false,
            is_inline: false,
            is_always_inline: false,
            is_noinline: false,
            is_cold: false,
            params,
            ret: sig.ret,
            locals,
            body: HirBlock {
                stmts: Vec::new(),
                tail: Some(Box::new(HirExpr {
                    kind: HirExprKind::Panic(Box::new(HirPanic {
                        fmt: Some(format!(
                            "unreachable discarded mono fn: {} (id={})",
                            sig.name, fid.0
                        )),
                        args: Vec::new(),
                    })),
                    ty: TY_NEVER,
                    span,
                })),
                ty: TY_NEVER,
                span,
            },
            async_meta: None,
            file,
            span,
        });
    }

    pub(crate) fn discard_mono_worklist_from(&mut self, wl_snap: usize) {
        if self.mono_worklist.len() <= wl_snap {
            return;
        }
        let dropped: Vec<PendingFn> = self.mono_worklist.drain(wl_snap..).collect();
        let dropped_ids: alloc::collections::BTreeSet<FnId> =
            dropped.iter().map(|pf| pf.fn_id).collect();
        self.mono_fns.retain(|_, fid| !dropped_ids.contains(fid));
        self.drop_glue_cache
            .retain(|_, fid| !dropped_ids.contains(fid));
        self.ctor_fn_cache
            .retain(|_, fid| !dropped_ids.contains(fid));
        self.fn_ptr_vtable_shims
            .retain(|_, fid| !dropped_ids.contains(fid));
        self.local_trait_impl_methods
            .retain(|_, fid| !dropped_ids.contains(fid));
        for fid in &dropped_ids {
            self.pending_rpit_fns.remove(fid);
        }
        let vtables = &self.vtables;
        self.vtable_cache.retain(|_, vid| {
            let Some(vt) = vtables.get(vid.0 as usize) else {
                return false;
            };
            let drop_bad = vt.drop_fn.is_some_and(|f| dropped_ids.contains(&f));
            let method_bad = vt
                .methods
                .iter()
                .any(|m| m.is_some_and(|f| dropped_ids.contains(&f)));
            !drop_bad && !method_bad
        });
        for pf in dropped {
            self.discarded_pending_fns.insert(pf.fn_id, pf);
        }
    }

    pub(crate) fn flush_discarded_pending_fns(&mut self) {
        let remaining = core::mem::take(&mut self.discarded_pending_fns);
        for (_, pf) in remaining {
            self.push_discarded_hir_fn(pf.fn_id, pf.file, pf.decl.span);
        }
    }

    /// Re-enqueue any previously discarded monomorphized functions that are
    /// transitively reachable from the surviving pass-2 HIR of a rechecked
    /// block (for example via closures or async futures reused across passes).
    pub(crate) fn resurrect_discarded_fns_in_block(
        &mut self,
        stmts: &[HirStmt],
        tail: Option<&HirExpr>,
    ) {
        let _ = self.resurrect_discarded_fns_inner(Some((stmts, tail)));
    }

    /// Re-enqueue any previously discarded monomorphized functions that remain
    /// transitively reachable from completed HIR functions, globals, vtables,
    /// or closures before flushing genuinely unreachable discards.
    pub(crate) fn resurrect_all_reachable_discarded_fns(&mut self) -> bool {
        self.resurrect_discarded_fns_inner(None)
    }

    fn resurrect_discarded_fns_inner(
        &mut self,
        block: Option<(&[HirStmt], Option<&HirExpr>)>,
    ) -> bool {
        if self.discarded_pending_fns.is_empty() && self.pending_rpit_fns.is_empty() {
            return false;
        }
        let reach = self.compute_sema_reachability(block, true, &[]);
        self.apply_resurrected(reach.resurrected, reach.rpits)
    }

    fn apply_resurrected(&mut self, to_resurrect: Vec<FnId>, rpit_to_check: Vec<FnId>) -> bool {
        let mut any = !to_resurrect.is_empty();
        for fid in to_resurrect {
            if let Some(pf) = self.discarded_pending_fns.remove(&fid) {
                self.mono_worklist.push_back(pf);
            }
        }
        for fid in rpit_to_check {
            if self.pending_rpit_fns.contains_key(&fid) {
                any = true;
                if let Err(e) = self.ensure_rpit_fn_checked(fid) {
                    self.pending_rpit_fns.remove(&fid);
                    self.fn_sigs[fid.0 as usize].needs_rpit_body = false;
                    self.errors.push(e);
                }
            }
        }
        any
    }

    fn drain_mono_worklist_for_prune(&mut self) -> bool {
        let mut ran = false;
        while let Some(pf) = self.mono_worklist.pop_front() {
            ran = true;
            self.check_pending_fn(pf);
        }
        ran
    }

    fn prune_pre_drop_unreachable(&mut self) -> Result<(), RustError> {
        let is_lib = self.entry_fn.is_none()
            && !self.config.test_mode
            && !self.config.freestanding
            && self.panic_handler.is_none();
        if is_lib {
            return Ok(());
        }
        let mut extra_roots: Vec<FnId> = Vec::new();
        if let Some(core_mid) = self.core_mod_id
            && let Some(&panic_mid) = self.modules[core_mid].submodules.get("panic")
        {
            if let Some(&loc_ty) = self.modules[panic_mid].types.get("Location")
                && let Some(cf) = self.get_inherent_method(loc_ty, "caller")
            {
                extra_roots.push(cf);
            }
            if let Some(&sf) = self.modules[panic_mid].fns.get("__badc_caller_loc_swap") {
                extra_roots.push(sf);
            }
            if let Some(&gf) = self.modules[panic_mid].fns.get("__badc_caller_loc_get") {
                extra_roots.push(gf);
            }
        }
        let mut processed_drop_tys = vec![false; self.types.len()];
        let final_reach = loop {
            let reach = self.compute_sema_reachability(None, false, &extra_roots);
            let mut progress = self.apply_resurrected(reach.resurrected, reach.rpits);
            if self.drain_mono_worklist_for_prune() {
                progress = true;
            }
            if processed_drop_tys.len() < self.types.len() {
                processed_drop_tys.resize(self.types.len(), false);
            }
            let pre_extra = extra_roots.len();
            for (ty_idx, &is_reached) in reach.visited_tys.iter().enumerate() {
                if !is_reached || processed_drop_tys[ty_idx] {
                    continue;
                }
                processed_drop_tys[ty_idx] = true;
                let tid = TypeId(ty_idx as u32);
                if self.type_needs_drop(tid)
                    && let Some(df) = self.get_or_create_drop_glue(tid, Span::DUMMY)?
                {
                    extra_roots.push(df);
                }
            }
            if extra_roots.len() > pre_extra {
                progress = true;
            }
            if self.drain_mono_worklist_for_prune() {
                progress = true;
            }
            if !self.errors.is_empty() || !progress {
                break (
                    reach.visited_fns,
                    reach.visited_vtables,
                    reach.visited_globals,
                );
            }
        };
        if !self.errors.is_empty() {
            return Ok(());
        }
        let (visited_fns, visited_vtables, visited_globals) = final_reach;
        let total_fns = self.completed_hir_fns.len();
        let mut kept_fns = 0usize;
        for hf in &mut self.completed_hir_fns {
            if visited_fns.get(hf.id.0 as usize).copied().unwrap_or(false) {
                kept_fns += 1;
            } else {
                hf.body.stmts = Vec::new();
                hf.body.tail = None;
                hf.locals = Vec::new();
                hf.async_meta = None;
            }
        }
        for (gid, g) in self.globals.iter_mut().enumerate() {
            if !g.is_extern && !visited_globals.get(gid).copied().unwrap_or(false) {
                g.init = HirGlobalInit::Zero;
            }
        }
        let total_vts = self.vtables.len();
        let kept_vts = visited_vtables.iter().filter(|&&b| b).count();
        self.pruned_vtables_keep = Some(visited_vtables);
        self.clear_lookup_caches();
        maybe_trim_heap();
        #[cfg(feature = "std")]
        if let Some(t0) = self.stats_start {
            std::eprintln!(
                "rust-sema-phase: pre_drop_prune t={:.1}ms rss={}MiB kept_fns={kept_fns}/{total_fns} kept_vts={kept_vts}/{total_vts}",
                t0.elapsed().as_secs_f64() * 1000.0,
                current_rss_mib(),
            );
        }
        #[cfg(not(feature = "std"))]
        let _ = (kept_fns, total_fns, kept_vts, total_vts);
        Ok(())
    }

    fn compute_sema_reachability(
        &mut self,
        block: Option<(&[HirStmt], Option<&HirExpr>)>,
        include_all_completed: bool,
        extra_fn_roots: &[FnId],
    ) -> SemaReachResult {
        let future_tid = self.core_future_trait_id();
        let drop_tid = self.drop_trait_id();

        struct Resurrector<'a> {
            sema: &'a Sema,
            future_tid: Option<TraitId>,
            drop_tid: Option<TraitId>,
            visited_tys: Vec<bool>,
            visited_vtables: Vec<bool>,
            visited_globals: Vec<bool>,
            visited_fns: Vec<bool>,
            fn_queue: VecDeque<FnId>,
        }

        impl<'a> Resurrector<'a> {
            #[inline]
            fn mark(bits: &mut Vec<bool>, idx: usize) -> bool {
                if idx >= bits.len() {
                    bits.resize(idx + 1, false);
                }
                if bits[idx] {
                    false
                } else {
                    bits[idx] = true;
                    true
                }
            }

            fn enqueue_fn(&mut self, fid: FnId) {
                if Self::mark(&mut self.visited_fns, fid.0 as usize) {
                    self.fn_queue.push_back(fid);
                }
            }

            fn visit_type(&mut self, ty: TypeId) {
                if !Self::mark(&mut self.visited_tys, ty.0 as usize) {
                    return;
                }
                if let Some(cinfo) = self.sema.closures.get(&ty) {
                    self.enqueue_fn(cinfo.call_fn);
                    if let Some(p) = cinfo.plain_fn {
                        self.enqueue_fn(p);
                    }
                }
                if self.sema.async_futures.contains_key(&ty) {
                    if let Some(ftid) = self.future_tid
                        && let Some(&fid) = self.sema.local_trait_impl_methods.get(&(
                            ty,
                            ftid,
                            String::from("poll"),
                        ))
                    {
                        self.enqueue_fn(fid);
                    }
                    if let Some(dtid) = self.drop_tid
                        && let Some(&fid) = self.sema.local_trait_impl_methods.get(&(
                            ty,
                            dtid,
                            String::from("drop"),
                        ))
                    {
                        self.enqueue_fn(fid);
                    }
                }
                match self.sema.types.get(ty) {
                    TypeKind::Ref { inner, .. }
                    | TypeKind::Ptr { inner, .. }
                    | TypeKind::Slice(inner)
                    | TypeKind::Array { elem: inner, .. } => {
                        let inner = *inner;
                        self.visit_type(inner);
                    }
                    TypeKind::Tuple(tup) => {
                        let elems = tup.elems.clone();
                        for e in elems {
                            self.visit_type(e);
                        }
                    }
                    TypeKind::Struct(st) => {
                        let fields: Vec<TypeId> = st.fields.iter().map(|f| f.ty).collect();
                        for fty in fields {
                            self.visit_type(fty);
                        }
                    }
                    TypeKind::Union(un) => {
                        let fields: Vec<TypeId> = un.fields.iter().map(|f| f.ty).collect();
                        for fty in fields {
                            self.visit_type(fty);
                        }
                    }
                    TypeKind::Enum(en) => {
                        let fields: Vec<TypeId> = en
                            .variants
                            .iter()
                            .flat_map(|v| v.fields.iter().map(|f| f.ty))
                            .collect();
                        for fty in fields {
                            self.visit_type(fty);
                        }
                    }
                    TypeKind::FnPtr(fp) => {
                        let params = fp.params.clone();
                        let ret = fp.ret;
                        for p in params {
                            self.visit_type(p);
                        }
                        self.visit_type(ret);
                    }
                    _ => {}
                }
            }

            fn visit_vtable(&mut self, vid: VtableId) {
                if !Self::mark(&mut self.visited_vtables, vid.0 as usize) {
                    return;
                }
                if let Some(&cty) = self.sema.vtable_concrete_tys.get(vid.0 as usize) {
                    self.visit_type(cty);
                }
                if let Some(vt) = self.sema.vtables.get(vid.0 as usize) {
                    if let Some(df) = vt.drop_fn {
                        self.enqueue_fn(df);
                    }
                    for &m in &vt.methods {
                        if let Some(mf) = m {
                            self.enqueue_fn(mf);
                        }
                    }
                    for &sv in &vt.super_vtables {
                        if let Some(svid) = sv {
                            self.visit_vtable(svid);
                        }
                    }
                }
            }

            fn visit_relocs(&mut self, relocs: &[HirReloc]) {
                for r in relocs {
                    match r {
                        HirReloc::Fn { target, .. } => self.enqueue_fn(*target),
                        HirReloc::Vtable { target, .. } => self.visit_vtable(*target),
                        HirReloc::Global { target, .. } => self.visit_global(*target),
                        HirReloc::Bytes { sub_relocs, .. } => self.visit_relocs(sub_relocs),
                        HirReloc::ExternFn { .. } => {}
                    }
                }
            }

            fn visit_global(&mut self, gid: GlobalId) {
                if !Self::mark(&mut self.visited_globals, gid.0 as usize) {
                    return;
                }
                if let Some(g) = self.sema.globals.get(gid.0 as usize) {
                    self.visit_type(g.ty);
                    if let HirGlobalInit::Bytes { relocs, .. } = &g.init {
                        self.visit_relocs(relocs);
                    }
                }
            }

            fn visit_pat(&mut self, pat: &HirPat) {
                self.visit_type(pat.ty);
                match &pat.kind {
                    HirPatKind::Binding { subpat, .. } => {
                        if let Some(sp) = subpat {
                            self.visit_pat(sp);
                        }
                    }
                    HirPatKind::EnumVariant(ev) => {
                        for (_, p) in &ev.fields {
                            self.visit_pat(p);
                        }
                    }
                    HirPatKind::Struct { fields } => {
                        for (_, p) in fields {
                            self.visit_pat(p);
                        }
                    }
                    HirPatKind::Tuple { elems } | HirPatKind::Array { elems } => {
                        for (_, p) in elems {
                            self.visit_pat(p);
                        }
                    }
                    HirPatKind::Slice(sp) => {
                        for p in &sp.prefix {
                            self.visit_pat(p);
                        }
                        for p in &sp.suffix {
                            self.visit_pat(p);
                        }
                    }
                    HirPatKind::Deref(p) => self.visit_pat(p),
                    HirPatKind::Or(ps) => {
                        for p in ps {
                            self.visit_pat(p);
                        }
                    }
                    HirPatKind::Wildcard
                    | HirPatKind::IntLit(_)
                    | HirPatKind::FloatLit(_)
                    | HirPatKind::BoolLit(_)
                    | HirPatKind::StrLit(_)
                    | HirPatKind::ByteStrLit(_)
                    | HirPatKind::IntRange(_)
                    | HirPatKind::FloatRange { .. } => {}
                }
            }

            fn visit_stmt(&mut self, stmt: &HirStmt) {
                match stmt {
                    HirStmt::Let { pat, init, .. } => {
                        self.visit_pat(pat);
                        if let Some(e) = init {
                            self.visit_expr(e);
                        }
                    }
                    HirStmt::Expr { expr, .. } => self.visit_expr(expr),
                    HirStmt::StorageDead { .. } => {}
                }
            }

            fn visit_block(&mut self, blk: &HirBlock) {
                self.visit_type(blk.ty);
                for s in &blk.stmts {
                    self.visit_stmt(s);
                }
                if let Some(t) = &blk.tail {
                    self.visit_expr(t);
                }
            }

            fn visit_expr(&mut self, expr: &HirExpr) {
                self.visit_type(expr.ty);
                match &expr.kind {
                    HirExprKind::Unit
                    | HirExprKind::IntLit(_)
                    | HirExprKind::FloatLit(_)
                    | HirExprKind::BoolLit(_)
                    | HirExprKind::CharLit(_)
                    | HirExprKind::StrLit(_)
                    | HirExprKind::ByteStrLit(_)
                    | HirExprKind::Local(_)
                    | HirExprKind::ExternFnRef(_)
                    | HirExprKind::Continue { .. } => {}
                    HirExprKind::SizeOf(t) | HirExprKind::AlignOf(t) => self.visit_type(*t),
                    HirExprKind::Global(gid) => self.visit_global(*gid),
                    HirExprKind::FnRef(fid) => self.enqueue_fn(*fid),
                    HirExprKind::ConstBytes(cb) => self.visit_relocs(&cb.relocs),
                    HirExprKind::Block { block, .. } | HirExprKind::Loop { body: block, .. } => {
                        self.visit_block(block);
                    }
                    HirExprKind::If {
                        cond,
                        then_blk,
                        else_expr,
                    } => {
                        self.visit_expr(cond);
                        self.visit_block(then_blk);
                        if let Some(e) = else_expr {
                            self.visit_expr(e);
                        }
                    }
                    HirExprKind::Match(m) => {
                        self.visit_expr(&m.scrutinee);
                        for arm in &m.arms {
                            self.visit_pat(&arm.pat);
                            if let Some(g) = &arm.guard {
                                self.visit_expr(g);
                            }
                            self.visit_expr(&arm.body);
                        }
                    }
                    HirExprKind::Break { value, .. } | HirExprKind::Return { value } => {
                        if let Some(v) = value {
                            self.visit_expr(v);
                        }
                    }
                    HirExprKind::Unary { expr: e, .. }
                    | HirExprKind::Cast { expr: e }
                    | HirExprKind::DynUpcast { expr: e, .. }
                    | HirExprKind::Transmute(e)
                    | HirExprKind::UnionInit { value: e, .. }
                    | HirExprKind::ArrayRepeat { value: e, .. }
                    | HirExprKind::Field { base: e, .. }
                    | HirExprKind::UnionField { base: e, .. }
                    | HirExprKind::ArrayToSlice { array_ptr: e, .. }
                    | HirExprKind::DropBoxDyn { ptr: e, .. }
                    | HirExprKind::SliceLen(e)
                    | HirExprKind::SlicePtr(e) => self.visit_expr(e),
                    HirExprKind::Binary { lhs, rhs, .. }
                    | HirExprKind::Assign { lhs, rhs }
                    | HirExprKind::CompoundAssign { lhs, rhs, .. }
                    | HirExprKind::Index {
                        base: lhs,
                        index: rhs,
                    }
                    | HirExprKind::MakeSlice { ptr: lhs, len: rhs }
                    | HirExprKind::PtrWrite {
                        dst: lhs, val: rhs, ..
                    } => {
                        self.visit_expr(lhs);
                        self.visit_expr(rhs);
                    }
                    HirExprKind::AssertEq(ae) => {
                        self.visit_expr(&ae.lhs);
                        self.visit_expr(&ae.rhs);
                    }
                    HirExprKind::CallDirect { callee, args } => {
                        self.enqueue_fn(*callee);
                        for a in args {
                            self.visit_expr(a);
                        }
                    }
                    HirExprKind::CallExtern { args, .. }
                    | HirExprKind::TupleInit(args)
                    | HirExprKind::ArrayInit(args) => {
                        for a in args {
                            self.visit_expr(a);
                        }
                    }
                    HirExprKind::FormatPrint(fp) => {
                        for a in &fp.args {
                            self.visit_expr(a);
                        }
                    }
                    HirExprKind::Panic(p) => {
                        for a in &p.args {
                            self.visit_expr(a);
                        }
                    }
                    HirExprKind::CallIndirect(ci) => {
                        self.visit_expr(&ci.callee);
                        for a in &ci.args {
                            self.visit_expr(a);
                        }
                    }
                    HirExprKind::UnsizeToDyn { expr: e, vtable } => {
                        self.visit_expr(e);
                        self.visit_vtable(*vtable);
                    }
                    HirExprKind::DynMethodCall(dmc) => {
                        self.visit_expr(&dmc.receiver);
                        for a in &dmc.args {
                            self.visit_expr(a);
                        }
                        self.visit_type(dmc.self_param_ty);
                        for &p in &dmc.param_tys {
                            self.visit_type(p);
                        }
                        self.visit_type(dmc.ret_ty);
                    }
                    HirExprKind::StructInit { fields } => {
                        for (_, e) in fields {
                            self.visit_expr(e);
                        }
                    }
                    HirExprKind::EnumInit(ei) => {
                        for (_, e) in &ei.fields {
                            self.visit_expr(e);
                        }
                    }
                    HirExprKind::Slice {
                        base, start, end, ..
                    } => {
                        self.visit_expr(base);
                        if let Some(s) = start {
                            self.visit_expr(s);
                        }
                        if let Some(e) = end {
                            self.visit_expr(e);
                        }
                    }
                    HirExprKind::AtomicOp(ao) => {
                        if let Some(p) = &ao.ptr {
                            self.visit_expr(p);
                        }
                        if let Some(v) = &ao.val {
                            self.visit_expr(v);
                        }
                        if let Some(v2) = &ao.val2 {
                            self.visit_expr(v2);
                        }
                        self.visit_type(ao.elem_ty);
                    }
                    HirExprKind::Await(aw) => {
                        self.visit_expr(&aw.into_fut);
                        self.visit_type(aw.fut_ty);
                        self.visit_type(aw.poll_ret_ty);
                        if let Some(f) = aw.poll_fn {
                            self.enqueue_fn(f);
                        }
                    }
                    HirExprKind::BuiltinInt { lhs, rhs, .. }
                    | HirExprKind::BuiltinFloat { lhs, rhs, .. } => {
                        self.visit_expr(lhs);
                        if let Some(r) = rhs {
                            self.visit_expr(r);
                        }
                    }
                    HirExprKind::NakedAsm(na) => {
                        for &f in &na.sym_fns {
                            self.enqueue_fn(f);
                        }
                        for &g in &na.sym_globals {
                            self.visit_global(g);
                        }
                    }
                    HirExprKind::InlineAsm(asm) => {
                        for op in &asm.operands {
                            match op {
                                HirAsmOperand::In { expr: e, .. } => self.visit_expr(e),
                                HirAsmOperand::Out { place, ty, .. } => {
                                    self.visit_type(*ty);
                                    if let Some(p) = place {
                                        self.visit_expr(p);
                                    }
                                }
                                HirAsmOperand::InOut {
                                    in_expr,
                                    out_place,
                                    ty,
                                    ..
                                } => {
                                    self.visit_type(*ty);
                                    self.visit_expr(in_expr);
                                    if let Some(p) = out_place {
                                        self.visit_expr(p);
                                    }
                                }
                            }
                        }
                        for lbl in &asm.labels {
                            self.visit_block(lbl);
                        }
                        for &f in &asm.sym_fns {
                            self.enqueue_fn(f);
                        }
                        for &g in &asm.sym_globals {
                            self.visit_global(g);
                        }
                    }
                }
            }
        }

        let mut hir_by_id: HashMap<FnId, usize> =
            HashMap::with_capacity(self.completed_hir_fns.len());
        for (idx, hf) in self.completed_hir_fns.iter().enumerate() {
            hir_by_id.insert(hf.id, idx);
        }

        {
            let mut primary_files: BTreeSet<FileId> = BTreeSet::new();
            if block.is_none() && include_all_completed {
                let mut fstack = vec![FileId(0)];
                while let Some(fid) = fstack.pop() {
                    if primary_files.insert(fid) {
                        for (&(parent, _), &child) in &self.config.child_files {
                            if parent == fid && !primary_files.contains(&child) {
                                fstack.push(child);
                            }
                        }
                    }
                }
            }
            let mut r = Resurrector {
                sema: self,
                future_tid,
                drop_tid,
                visited_tys: vec![false; self.types.len()],
                visited_vtables: vec![false; self.vtables.len()],
                visited_globals: vec![false; self.globals.len()],
                visited_fns: vec![false; self.fn_sigs.len()],
                fn_queue: VecDeque::new(),
            };
            if let Some((stmts, tail)) = block {
                for s in stmts {
                    r.visit_stmt(s);
                }
                if let Some(t) = tail {
                    r.visit_expr(t);
                }
            } else {
                if include_all_completed {
                    for hf in &self.completed_hir_fns {
                        if !hf.locals.is_empty()
                            || !hf.body.stmts.is_empty()
                            || hf.body.tail.is_some()
                        {
                            r.enqueue_fn(hf.id);
                        }
                    }
                } else {
                    for hf in &self.completed_hir_fns {
                        let is_builtin = self
                            .files
                            .get(hf.file.0 as usize)
                            .is_some_and(|f| f.path == "<core>" || f.path == "<std>");
                        if hf.is_exported || is_builtin {
                            r.enqueue_fn(hf.id);
                        }
                    }
                }
                for &fid in extra_fn_roots {
                    r.enqueue_fn(fid);
                }
                if let Some(ef) = self.entry_fn {
                    r.enqueue_fn(ef);
                }
                if let Some(ph) = self.panic_handler {
                    r.enqueue_fn(ph);
                }
                if include_all_completed || self.config.test_mode {
                    for t in &self.tests {
                        r.enqueue_fn(t.fn_id);
                    }
                }
                if let Some(ga) = self.global_allocator {
                    r.visit_global(ga.global);
                    r.enqueue_fn(ga.alloc_fn);
                    r.enqueue_fn(ga.dealloc_fn);
                }
                for ga in &self.file_asm {
                    for &fid in &ga.sym_fns {
                        r.enqueue_fn(fid);
                    }
                    for &gid in &ga.sym_globals {
                        r.visit_global(gid);
                    }
                }
                for (gid, g) in self.globals.iter().enumerate() {
                    if g.is_exported
                        || g.is_used
                        || g.link_section.is_some()
                        || (include_all_completed && primary_files.contains(&g.file))
                    {
                        r.visit_global(GlobalId(gid as u32));
                    }
                }
            }
            let mut resurrected = Vec::new();
            let mut rpits = Vec::new();
            while let Some(fid) = r.fn_queue.pop_front() {
                if self.discarded_pending_fns.contains_key(&fid) {
                    resurrected.push(fid);
                } else if self.pending_rpit_fns.contains_key(&fid) {
                    rpits.push(fid);
                } else if let Some(&idx) = hir_by_id.get(&fid) {
                    let hf = &self.completed_hir_fns[idx];
                    r.visit_type(hf.ret);
                    for &(_, pty) in &hf.params {
                        r.visit_type(pty);
                    }
                    for loc in &hf.locals {
                        r.visit_type(loc.ty);
                    }
                    if let Some(am) = &hf.async_meta {
                        r.enqueue_fn(am.drop_fn);
                        r.visit_type(am.state_ty);
                        r.visit_type(am.poll_enum_ty);
                        r.visit_type(am.output_ty);
                        for ap in &am.await_points {
                            r.visit_type(ap.fut_ty);
                            if let Some(df) = ap.drop_fn {
                                r.enqueue_fn(df);
                            }
                        }
                    }
                    r.visit_block(&hf.body);
                }
            }
            SemaReachResult {
                visited_fns: r.visited_fns,
                visited_tys: r.visited_tys,
                visited_vtables: r.visited_vtables,
                visited_globals: r.visited_globals,
                resurrected,
                rpits,
            }
        }
    }

    /// Checks the body of `pf` and records the function or its error.
    pub(crate) fn check_pending_fn(&mut self, pf: PendingFn) {
        match self.check_fn_instance(pf) {
            Ok(hf) => self.completed_hir_fns.push(hf),
            Err(e) => self.errors.push(e),
        }
    }

    /// Checks the body of `pf` under its substitution. An error names the file and the instance.
    pub(crate) fn check_fn_instance(&mut self, pf: PendingFn) -> Result<HirFn, RustError> {
        let (origin, file) = (pf.origin_file.clone(), pf.file);
        let instance = pf.subst.clone().map(|s| (pf.decl.name.clone(), s));
        if let Some((_, s)) = &instance {
            self.push_subst(s.clone());
        }
        let checked = self.check_fn_body(pf);
        if instance.is_some() {
            self.pop_subst();
        }
        checked.map_err(|mut e| {
            e.file.get_or_insert_with(|| {
                origin.unwrap_or_else(|| self.files[file.0 as usize].path.clone())
            });
            if let Some((name, s)) = &instance {
                self.attach_mono_err_ctx(&mut e, name, s);
            }
            e
        })
    }

    /// Names the instance of `fn_name` in which `e` was found: the closure among its type
    /// arguments by place, or else all of them.
    fn attach_mono_err_ctx(&self, e: &mut RustError, fn_name: &str, subst: &SubstEnv) {
        let closure = subst.types.values().find_map(|ty| {
            let call_fn = self.closures.get(ty)?.call_fn;
            self.completed_hir_fns.iter().find(|h| h.id == call_fn)
        });
        let ctx = match closure {
            Some(hf) => {
                let sf = &self.files[hf.file.0 as usize];
                let line = sf.line_map.line_col(hf.span.start).line;
                format!(" (in `{fn_name}` via {}:{line})", sf.path)
            }
            None if subst.types.is_empty() => return,
            None => {
                let args = subst.types.iter();
                let args = args.map(|(k, &ty)| format!("{k}={}", self.types.type_name(ty)));
                format!(" (in `{fn_name}`<{}>)", args.collect::<Vec<_>>().join(", "))
            }
        };
        e.message.push_str(&ctx);
    }

    fn load_builtin_core(&mut self) {
        let library = self.config.library.clone();
        let src = &*library.core;
        let cfg = crate::rust::parser::CfgContext::for_target(self.config.target);
        let mut ast = match crate::rust::parser::parse_with_cfg(src, "<core>", &cfg) {
            Ok(ast) => ast,
            Err(e) => {
                self.errors.extend(e);
                return;
            }
        };
        let core_file = FileId(self.files.len() as u32);
        let mut items = core::mem::take(&mut ast.items);
        ast.attrs = Vec::new();
        strip_informational_attrs(&mut items);
        self.files.push(SourceFile {
            name: String::from("core"),
            path: String::from("<core>"),
            ast,
            line_map: LineMap::new(src),
        });
        let core_mod = self.modules.len();
        self.modules.push(ModuleScope {
            path_prefix: String::from("core"),
            crate_root: core_mod,
            parent: None,
            ..Default::default()
        });
        self.core_mod_id = Some(core_mod);
        self.collect_module_items(core_mod, core_file, &items);
        let std_src = &*library.std;
        match crate::rust::parser::parse_with_cfg(std_src, "<std>", &cfg) {
            Ok(mut std_ast) => {
                let std_file = FileId(self.files.len() as u32);
                let mut std_items = core::mem::take(&mut std_ast.items);
                std_ast.attrs = Vec::new();
                strip_informational_attrs(&mut std_items);
                self.files.push(SourceFile {
                    name: String::from("std"),
                    path: String::from("<std>"),
                    ast: std_ast,
                    line_map: LineMap::new(std_src),
                });
                self.collect_module_items(core_mod, std_file, &std_items);
            }
            Err(e) => {
                self.errors.extend(e);
            }
        }
        self.prelude_mod_id = self.modules[core_mod].submodules.get("prelude").copied();
        if !self.extern_crates.contains_key("proc_macro")
            && let Some(&pm_mod) = self.modules[core_mod].submodules.get("proc_macro")
        {
            self.extern_crates
                .insert(String::from("proc_macro"), pm_mod);
        }
        self.populate_core_ids();
    }

    fn populate_core_ids(&mut self) {
        let Some(cm) = self.core_mod_id else {
            return;
        };
        let lookup_trait = |submod: &str, name: &str| -> Option<TraitId> {
            let &sm = self.modules[cm].submodules.get(submod)?;
            self.modules[sm].traits.get(name).copied()
        };
        self.core_ids = CoreIds {
            string_ty: self.modules[cm]
                .submodules
                .get("string")
                .and_then(|&sm| self.modules[sm].types.get("String").copied()),
            vec_gid: self.modules[cm]
                .submodules
                .get("vec")
                .and_then(|&vm| self.modules[vm].generic_types.get("Vec").copied()),
            option_gid: self.modules[cm]
                .submodules
                .get("option")
                .and_then(|&om| self.modules[om].generic_types.get("Option").copied()),
            result_gid: self.modules[cm]
                .submodules
                .get("result")
                .and_then(|&rm| self.modules[rm].generic_types.get("Result").copied()),
            borrow: lookup_trait("borrow", "Borrow"),
            borrow_mut: lookup_trait("borrow", "BorrowMut"),
            clone: lookup_trait("clone", "Clone"),
            partial_eq: lookup_trait("cmp", "PartialEq"),
            from: lookup_trait("convert", "From"),
            into: lookup_trait("convert", "Into"),
            try_from: lookup_trait("convert", "TryFrom"),
            try_into: lookup_trait("convert", "TryInto"),
            as_ref: lookup_trait("convert", "AsRef"),
            as_mut: lookup_trait("convert", "AsMut"),
            default: lookup_trait("default", "Default"),
            debug: lookup_trait("fmt", "Debug"),
            pointer: lookup_trait("fmt", "Pointer"),
            future: lookup_trait("future", "Future"),
            into_future: lookup_trait("future", "IntoFuture"),
            io_write: lookup_trait("io", "Write"),
            extend: lookup_trait("iter", "Extend"),
            from_iterator: lookup_trait("iter", "FromIterator"),
            into_iterator: lookup_trait("iter", "IntoIterator"),
            iterator: lookup_trait("iter", "Iterator"),
            deref: lookup_trait("ops", "Deref"),
            deref_mut: lookup_trait("ops", "DerefMut"),
            fn_trait: lookup_trait("ops", "Fn"),
            fn_mut: lookup_trait("ops", "FnMut"),
            fn_once: lookup_trait("ops", "FnOnce"),
            index: lookup_trait("ops", "Index"),
            index_mut: lookup_trait("ops", "IndexMut"),
            from_str: lookup_trait("str", "FromStr"),
        };
    }

    fn clear_lookup_caches(&mut self) {
        self.trait_impl_method_cache.1 = HashMap::new();
        self.generic_impl_method_cache.1 = HashMap::new();
        self.type_impls_trait_cache.1 = HashMap::new();
        self.type_impls_trait_cache_noargs.1 = HashMap::new();
        self.assoc_type_cache.1 = HashMap::new();
        self.assoc_const_cache = BTreeMap::new();
        self.generic_impl_const_cache = HashMap::new();
    }

    fn release_sema_tables(&mut self) {
        self.clear_lookup_caches();
        self.modules = Vec::new();
        self.fn_sigs = Vec::new();
        self.inherent_methods = HashMap::new();
        self.inherent_methods_by_name = HashMap::new();
        self.inherent_consts = HashMap::new();
        self.inherent_consts_by_gid = HashMap::new();
        self.traits = Vec::new();
        self.traits_by_method_name = HashMap::new();
        self.traits_by_const_name = HashMap::new();
        self.trait_impls = Vec::new();
        self.trait_impl_method_index = HashMap::new();
        self.trait_impl_concrete_methods = HashMap::new();
        self.trait_impl_method_by_head = HashMap::new();
        self.trait_impl_by_generic_target = HashMap::new();
        self.trait_impl_const_index = HashMap::new();
        self.trait_impl_const_by_head = HashMap::new();
        self.trait_impl_assoc_type_index = HashMap::new();
        self.trait_impl_assoc_by_head = HashMap::new();
        self.trait_impls_by_trait = HashMap::new();
        self.trait_impls_by_trait_head = HashMap::new();
        self.trait_concrete_impls_by_shape = HashMap::new();
        self.trait_fn_bound_blanket_impls = HashMap::new();
        self.trait_fn_bound_blanket_by_method = HashMap::new();
        self.generic_types = Vec::new();
        self.generic_fns = Vec::new();
        self.generic_impls = Vec::new();
        self.generic_impl_method_index = HashMap::new();
        self.generic_impl_by_gid_method = HashMap::new();
        self.generic_impls_by_gid = HashMap::new();
        self.generic_impl_const_index = HashMap::new();
        self.mono_types = HashMap::new();
        self.mono_type_origin = HashMap::new();
        self.mono_fns = HashMap::new();
        self.closures = BTreeMap::new();
        self.async_futures = BTreeMap::new();
        self.async_cancel_drops = BTreeMap::new();
        self.const_fns = BTreeMap::new();
        self.const_fn_substs = BTreeMap::new();
        self.struct_field_defaults = HashMap::new();
        self.vtable_cache = HashMap::new();
        self.local_trait_impl_methods = HashMap::new();
        self.needs_drop_cache = HashMap::new();
        self.bitwise_clone_cache = HashMap::new();
        self.drop_glue_cache = HashMap::new();
        self.drop_glue_fn_ids = HashSet::new();
        self.child_fid_uses = Vec::new();
        self.config.child_files = BTreeMap::new();
        self.extern_crates = HashMap::new();
        self.crate_root_deps = HashMap::new();
        self.glob_sync_lens = HashMap::new();
        self.track_caller_fns = BTreeSet::new();
        self.opaque_alias_underlying = HashMap::new();
        self.fn_ret_assoc_bounds = HashMap::new();
        self.mono_worklist = VecDeque::new();
        self.discarded_pending_fns = BTreeMap::new();
        self.pending_rpit_fns = BTreeMap::new();
        self.fn_def_zst_types = BTreeMap::new();
        self.vtable_concrete_tys = Vec::new();
        self.vtable_in_progress = BTreeSet::new();
        self.fn_ptr_vtable_shims = BTreeMap::new();
        self.ctor_fn_cache = HashMap::new();
        self.static_vals = BTreeMap::new();
        self.local_item_types = BTreeMap::new();
        self.local_generic_types = BTreeMap::new();
        self.local_traits = BTreeMap::new();
        self.local_impl_spans = BTreeSet::new();
        self.derived_partial_eq = BTreeSet::new();
        self.derived_clone_impls = BTreeSet::new();
        self.tait_types = HashSet::new();
        self.resolved_layouts = HashSet::new();
        self.unit_struct_tys = HashSet::new();
        self.deferred_async_consts = Vec::new();
        self.deferred_async_const_cache = BTreeMap::new();
        self.pending_derives = Vec::new();
        self.pending_structs = Vec::new();
        self.pending_unions = Vec::new();
        self.pending_enums = Vec::new();
        self.pending_aliases = Vec::new();
        self.pending_alias_names = BTreeSet::new();
        self.pending_use_names = BTreeSet::new();
        self.pending_consts = Vec::new();
        self.pending_statics = Vec::new();
        self.pending_fns = Vec::new();
        self.pending_extern_fns = Vec::new();
        self.pending_impls = Vec::new();
        self.pending_uses = Vec::new();
        self.pending_global_asms = Vec::new();
    }
}

#[cfg(all(feature = "std", target_os = "macos"))]
fn maybe_trim_heap() {
    unsafe extern "C" {
        fn malloc_zone_pressure_relief(zone: *mut core::ffi::c_void, goal: usize) -> usize;
    }
    unsafe {
        let _ = malloc_zone_pressure_relief(core::ptr::null_mut(), 0);
    }
}

#[cfg(all(feature = "std", target_os = "linux", target_env = "gnu"))]
fn maybe_trim_heap() {
    unsafe extern "C" {
        fn malloc_trim(pad: usize) -> core::ffi::c_int;
    }
    unsafe {
        let _ = malloc_trim(0);
    }
}

#[cfg(not(any(
    all(feature = "std", target_os = "macos"),
    all(feature = "std", target_os = "linux", target_env = "gnu")
)))]
fn maybe_trim_heap() {}

#[cfg(all(feature = "std", target_os = "macos"))]
fn current_rss_mib() -> u64 {
    #[repr(C)]
    struct RUsageInfoV4 {
        uuid: [u8; 16],
        user_time: u64,
        system_time: u64,
        pkg_idle_wkups: u64,
        interrupt_wkups: u64,
        pageins: u64,
        wired_size: u64,
        resident_size: u64,
        phys_footprint: u64,
        _rest: [u64; 27],
    }
    unsafe extern "C" {
        fn getpid() -> i32;
        fn proc_pid_rusage(pid: i32, flavor: i32, buffer: *mut RUsageInfoV4) -> i32;
    }
    let mut info = core::mem::MaybeUninit::<RUsageInfoV4>::zeroed();
    let rc = unsafe { proc_pid_rusage(getpid(), 4, info.as_mut_ptr()) };
    if rc == 0 {
        let info = unsafe { info.assume_init() };
        info.phys_footprint / (1024 * 1024)
    } else {
        0
    }
}

#[cfg(all(feature = "std", target_os = "linux"))]
fn current_rss_mib() -> u64 {
    if let Ok(s) = std::fs::read_to_string("/proc/self/statm")
        && let Some(pages_str) = s.split_whitespace().nth(1)
        && let Ok(pages) = pages_str.parse::<u64>()
    {
        return (pages * 4096) / (1024 * 1024);
    }
    0
}

#[cfg(all(feature = "std", not(any(target_os = "macos", target_os = "linux"))))]
fn current_rss_mib() -> u64 {
    0
}

/// Whether `a` has no effect after parsing: documentation, lint levels, and stability, which
/// are most of the attributes.
fn is_informational_attr(a: &Attr) -> bool {
    matches!(
        a.path.first().map(String::as_str),
        Some(
            "doc"
                | "allow"
                | "warn"
                | "deny"
                | "forbid"
                | "expect"
                | "clippy"
                | "rustfmt"
                | "diagnostic"
                | "cfg"
                | "cfg_attr"
                | "must_use"
                | "deprecated"
                | "stable"
                | "unstable"
                | "rustc_const_stable"
                | "rustc_const_unstable"
        )
    )
}

fn strip_struct_kind_attrs(kind: &mut StructKind) {
    match kind {
        StructKind::Unit => {}
        StructKind::Tuple(fs) => {
            for f in fs {
                if !f.attrs.is_empty() {
                    f.attrs = Vec::new();
                }
            }
        }
        StructKind::Named(fs) => {
            for f in fs {
                if !f.attrs.is_empty() {
                    f.attrs = Vec::new();
                }
            }
        }
    }
}

fn strip_informational_attrs(items: &mut [Item]) {
    for item in items {
        if !item.attrs.is_empty() {
            item.attrs.retain(|a| !is_informational_attr(a));
            if item.attrs.is_empty() {
                item.attrs = Vec::new();
            }
        }
        match &mut item.kind {
            ItemKind::Mod(md) => {
                if let Some(sub) = &mut md.items {
                    strip_informational_attrs(sub);
                }
            }
            ItemKind::Impl(imp) => strip_informational_attrs(&mut imp.items),
            ItemKind::ExternBlock(eb) => strip_informational_attrs(&mut eb.items),
            ItemKind::Struct(s) => strip_struct_kind_attrs(&mut s.kind),
            ItemKind::Enum(e) => {
                for v in &mut e.variants {
                    if !v.attrs.is_empty() {
                        v.attrs = Vec::new();
                    }
                    strip_struct_kind_attrs(&mut v.kind);
                }
            }
            ItemKind::Union(u) => {
                for f in &mut u.fields {
                    if !f.attrs.is_empty() {
                        f.attrs = Vec::new();
                    }
                }
            }
            _ => {}
        }
    }
}

fn attr_is_used_or_link_section(attrs: &[Attr]) -> bool {
    attrs.iter().any(|a| {
        a.path.last().is_some_and(|s| {
            matches!(
                s.as_str(),
                "used" | "link_section" | "export_name" | "no_mangle"
            )
        })
    })
}

fn item_has_used_or_link_section_static(item: &Item) -> bool {
    match &item.kind {
        ItemKind::Static(_) => attr_is_used_or_link_section(&item.attrs),
        ItemKind::Const(c) => expr_has_used_or_link_section_static(&c.init),
        ItemKind::Fn(f) => {
            attr_is_used_or_link_section(&item.attrs)
                || f.body
                    .as_deref()
                    .is_some_and(block_has_used_or_link_section_static)
        }
        ItemKind::Mod(__md)
            if let ModDecl {
                items: Some(sub), ..
            } = __md.as_ref() =>
        {
            sub.iter().any(item_has_used_or_link_section_static)
        }
        ItemKind::Impl(imp) => imp.items.iter().any(item_has_used_or_link_section_static),
        _ => false,
    }
}

fn expr_has_used_or_link_section_static(expr: &Expr) -> bool {
    match &expr.kind {
        ExprKind::Block { block, .. } | ExprKind::ConstBlock(block) => {
            block_has_used_or_link_section_static(block)
        }
        ExprKind::If {
            then_blk,
            else_expr,
            ..
        } => {
            block_has_used_or_link_section_static(then_blk)
                || else_expr
                    .as_deref()
                    .is_some_and(expr_has_used_or_link_section_static)
        }
        ExprKind::IfLet(__il) => {
            let IfLetExpr {
                then_blk,
                else_expr,
                ..
            } = __il.as_ref();
            block_has_used_or_link_section_static(then_blk)
                || else_expr
                    .as_deref()
                    .is_some_and(expr_has_used_or_link_section_static)
        }
        ExprKind::Loop { body, .. } => block_has_used_or_link_section_static(body),
        ExprKind::While(__wh) => {
            let WhileExpr { body, .. } = __wh.as_ref();
            block_has_used_or_link_section_static(body)
        }
        ExprKind::WhileLet(__wl) => {
            let WhileLetExpr { body, .. } = __wl.as_ref();
            block_has_used_or_link_section_static(body)
        }
        ExprKind::For(__fe) => {
            let ForExpr { body, .. } = __fe.as_ref();
            block_has_used_or_link_section_static(body)
        }
        ExprKind::Match { arms, .. } => arms
            .iter()
            .any(|a| expr_has_used_or_link_section_static(&a.body)),
        _ => false,
    }
}

fn block_has_used_or_link_section_static(block: &Block) -> bool {
    block.stmts.iter().any(|st| match &st.kind {
        StmtKind::Item(it) => item_has_used_or_link_section_static(it),
        StmtKind::Expr { expr, .. } => expr_has_used_or_link_section_static(expr),
        StmtKind::Let(__ls) => {
            let LetStmt { init, else_blk, .. } = __ls.as_ref();
            init.as_ref()
                .is_some_and(expr_has_used_or_link_section_static)
                || else_blk
                    .as_ref()
                    .is_some_and(block_has_used_or_link_section_static)
        }
    }) || block
        .tail
        .as_deref()
        .is_some_and(expr_has_used_or_link_section_static)
}
