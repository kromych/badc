//! Multi-pass semantic analysis, name/module resolution, layout computation,
//! constant evaluation, type checking, and match exhaustiveness checking.

mod async_lower;
mod body;
mod closures;
mod collect;
mod const_eval;
pub(crate) mod core_prelude;
mod derive;
mod drops;
pub(crate) mod exhaustiveness;
pub(crate) mod generics;
mod resolve;
pub(crate) mod std_prelude;

use alloc::collections::{BTreeMap, BTreeSet, VecDeque};
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use hashbrown::HashMap;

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
pub(crate) use resolve::{has_derive, strip_impl_trait_to_infer, type_expr_has_impl_trait};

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
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ModuleScope {
    pub path_prefix: String,
    pub crate_root: usize,
    pub parent: Option<usize>,
    pub is_transparent_scope: bool,
    pub submodules: BTreeMap<String, usize>,
    pub types: BTreeMap<String, TypeId>,
    pub consts: BTreeMap<String, (ConstVal, TypeId)>,
    pub statics: BTreeMap<String, (GlobalId, TypeId)>,
    pub fns: BTreeMap<String, FnId>,
    pub extern_fns: BTreeMap<String, ExternFnId>,
    pub enum_variants: BTreeMap<String, (TypeId, usize)>,
    pub generic_types: BTreeMap<String, GenericTypeId>,
    pub generic_fns: BTreeMap<String, GenericFnId>,
    pub generic_enum_variants: BTreeMap<String, (GenericTypeId, usize)>,
    pub traits: BTreeMap<String, TraitId>,
    pub private_consts: BTreeSet<String>,
    pub private_submodules: BTreeSet<String>,
    pub private_generic_types: BTreeSet<String>,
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
    span: Span,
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
    pub(super) self_ty: Option<TypeId>,
    pub(super) fn_id: FnId,
    pub(super) decl: FnDecl,
    pub(super) subst: Option<SubstEnv>,
    pub(super) enclosing_generics: Vec<GenericParam>,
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

pub(crate) struct Sema {
    pub(crate) files: Vec<SourceFile>,
    pub(crate) config: SemaConfig,
    pub(crate) types: TypeTable,
    pub(crate) modules: Vec<ModuleScope>,
    pub(crate) fn_sigs: Vec<FnSig>,
    pub(crate) extern_fns: Vec<ExternFnSig>,
    pub(crate) globals: Vec<HirGlobal>,
    pub(crate) inherent_methods: BTreeMap<(TypeId, String), FnId>,
    pub(crate) inherent_methods_by_name: HashMap<String, Vec<(TypeId, FnId)>>,
    pub(crate) inherent_consts: BTreeMap<(TypeId, String), (ConstVal, TypeId)>,
    pub(crate) entry_fn: Option<FnId>,
    pub(crate) tests: Vec<HirTest>,
    pub(crate) native_links: Vec<(String, Option<String>)>,
    pub(crate) errors: Vec<RustError>,

    pub(crate) core_mod_id: Option<usize>,
    pub(crate) prelude_mod_id: Option<usize>,
    pub(crate) extern_crates: BTreeMap<String, usize>,
    pub(crate) crate_root_deps: BTreeMap<usize, BTreeMap<String, usize>>,
    pub(crate) traits: Vec<TraitTemplate>,
    pub(crate) traits_by_method_name: HashMap<String, Vec<(usize, usize)>>,
    pub(crate) traits_index_len: usize,
    pub(crate) trait_impls: Vec<TraitImplTemplate>,
    pub(crate) trait_impl_method_index: BTreeMap<String, TraitImplMethodBuckets>,
    pub(crate) trait_impl_concrete_methods: HashMap<(TypeId, String), Vec<usize>>,
    pub(crate) trait_impl_method_by_head: HashMap<(String, ImplTargetHead), Vec<usize>>,
    pub(crate) trait_impl_by_generic_target: HashMap<(GenericTypeId, String), Vec<usize>>,
    pub(crate) trait_impl_const_index: BTreeMap<String, (Vec<usize>, Vec<usize>)>,
    pub(crate) trait_impl_const_by_head: HashMap<(String, ImplTargetHead), Vec<usize>>,
    pub(crate) trait_impl_assoc_type_index: BTreeMap<String, (Vec<usize>, Vec<usize>)>,
    pub(crate) trait_impl_assoc_by_head: HashMap<(String, ImplTargetHead), Vec<usize>>,
    pub(crate) trait_impls_by_trait: BTreeMap<TraitId, Vec<usize>>,
    pub(crate) trait_impls_by_trait_head: HashMap<(TraitId, ImplTargetHead), Vec<usize>>,
    pub(crate) trait_fn_bound_blanket_impls: BTreeMap<TraitId, Vec<usize>>,
    pub(crate) trait_fn_bound_blanket_by_method: BTreeMap<String, Vec<usize>>,
    pub(crate) trait_impl_index_len: usize,
    pub(crate) trait_impl_method_cache: TraitMethodCache,
    pub(crate) type_impls_trait_cache: TypeImplsTraitCache,
    pub(crate) type_impls_trait_cache_noargs: TypeImplsTraitNoArgsCache,
    pub(crate) trait_depth_limit_hit: bool,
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
    pub(crate) local_generic_types: BTreeMap<(FileId, Span, String), GenericTypeId>,
    pub(crate) local_traits: BTreeMap<(FileId, Span, String), TraitId>,
    pub(crate) local_impl_spans: BTreeSet<(FileId, Option<TypeId>, Span, Span, String)>,
    pub(crate) derived_partial_eq: BTreeSet<TypeId>,
    pub(crate) derived_clone_impls: BTreeSet<usize>,
    pub(crate) pending_derives: Vec<PendingDerive>,

    pub(crate) generic_types: Vec<GenericTypeTemplate>,
    pub(crate) generic_fns: Vec<GenericFnTemplate>,
    pub(crate) generic_impls: Vec<GenericImplTemplate>,
    pub(crate) generic_impl_method_index: BTreeMap<String, Vec<(usize, usize)>>,
    pub(crate) generic_impl_by_gid_method: HashMap<(GenericTypeId, String), Vec<(usize, usize)>>,
    pub(crate) generic_impls_by_gid: HashMap<GenericTypeId, Vec<usize>>,
    pub(crate) generic_impl_const_index: BTreeMap<String, Vec<(usize, usize)>>,
    pub(crate) generic_impl_index_len: usize,
    pub(crate) generic_impl_method_cache: GenericMethodCache,
    pub(crate) mono_types: BTreeMap<(GenericTypeId, Vec<MonoArg>), TypeId>,
    pub(crate) mono_type_origin: BTreeMap<TypeId, (GenericTypeId, Vec<MonoArg>)>,
    pub(crate) mono_fns: BTreeMap<(MonoFnKey, Vec<MonoArg>), FnId>,
    pub(crate) mono_worklist: VecDeque<PendingFn>,
    pub(crate) pending_rpit_fns: BTreeMap<FnId, PendingFn>,
    pub(crate) completed_hir_fns: Vec<HirFn>,
    pub(crate) closures: BTreeMap<TypeId, ClosureInfo>,
    pub(crate) next_closure_id: usize,
    pub(crate) async_futures: BTreeMap<TypeId, async_lower::AsyncFutureInfo>,
    pub(crate) async_cancel_drops:
        BTreeMap<FnId, BTreeMap<LocalId, drops::elaborate::LocalDropInfo>>,
    pub(crate) subst_stack: Vec<SubstEnv>,
    pub(crate) vtables: Vec<HirVtable>,
    pub(crate) vtable_concrete_tys: Vec<TypeId>,
    pub(crate) vtable_cache: BTreeMap<(TypeId, TypeId), VtableId>,
    pub(crate) vtable_in_progress: BTreeSet<(TypeId, TypeId)>,
    pub(crate) fn_ptr_vtable_shims: BTreeMap<(TypeId, bool), FnId>,
    pub(crate) ctor_fn_cache: BTreeMap<(TypeId, Option<usize>), FnId>,
    pub(crate) drop_trait_id: Option<TraitId>,
    pub(crate) local_trait_impl_methods: BTreeMap<(TypeId, TraitId, String), FnId>,
    pub(crate) needs_drop_cache: HashMap<TypeId, bool>,
    pub(crate) bitwise_clone_cache: BTreeMap<TypeId, bool>,
    pub(crate) drop_glue_cache: BTreeMap<TypeId, FnId>,
    pub(crate) drop_glue_fn_ids: BTreeSet<FnId>,
    pub(crate) resolved_layouts: BTreeSet<TypeId>,
    pub(crate) layouts_resolved: bool,

    pending_structs: Vec<PendingStruct>,
    pending_unions: Vec<PendingUnion>,
    pending_enums: Vec<PendingEnum>,
    pending_aliases: Vec<PendingTypeAlias>,
    pending_consts: Vec<PendingConst>,
    pending_statics: Vec<PendingStatic>,
    pending_fns: Vec<PendingFn>,
    pending_extern_fns: Vec<PendingExternFn>,
    pending_impls: Vec<PendingImpl>,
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

pub fn analyze(files: Vec<SourceFile>, config: SemaConfig) -> Result<HirProgram, Vec<RustError>> {
    let mut sema = Sema::new(files, config);
    sema.run()
}

impl Sema {
    fn new(files: Vec<SourceFile>, config: SemaConfig) -> Self {
        Self {
            files,
            config,
            types: TypeTable::new(),
            modules: Vec::new(),
            fn_sigs: Vec::new(),
            extern_fns: Vec::new(),
            globals: Vec::new(),
            inherent_methods: BTreeMap::new(),
            inherent_methods_by_name: HashMap::new(),
            inherent_consts: BTreeMap::new(),
            entry_fn: None,
            tests: Vec::new(),
            native_links: Vec::new(),
            errors: Vec::new(),
            core_mod_id: None,
            prelude_mod_id: None,
            extern_crates: BTreeMap::new(),
            crate_root_deps: BTreeMap::new(),
            traits: Vec::new(),
            traits_by_method_name: HashMap::new(),
            traits_index_len: 0,
            trait_impls: Vec::new(),
            trait_impl_method_index: BTreeMap::new(),
            trait_impl_concrete_methods: HashMap::new(),
            trait_impl_method_by_head: HashMap::new(),
            trait_impl_by_generic_target: HashMap::new(),
            trait_impl_const_index: BTreeMap::new(),
            trait_impl_const_by_head: HashMap::new(),
            trait_impl_assoc_type_index: BTreeMap::new(),
            trait_impl_assoc_by_head: HashMap::new(),
            trait_impls_by_trait: BTreeMap::new(),
            trait_impls_by_trait_head: HashMap::new(),
            trait_fn_bound_blanket_impls: BTreeMap::new(),
            trait_fn_bound_blanket_by_method: BTreeMap::new(),
            trait_impl_index_len: 0,
            trait_impl_method_cache: (0, HashMap::new()),
            type_impls_trait_cache: (0, HashMap::new()),
            type_impls_trait_cache_noargs: (0, HashMap::new()),
            trait_depth_limit_hit: false,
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
            pending_derives: Vec::new(),
            generic_types: Vec::new(),
            generic_fns: Vec::new(),
            generic_impls: Vec::new(),
            generic_impl_method_index: BTreeMap::new(),
            generic_impl_by_gid_method: HashMap::new(),
            generic_impls_by_gid: HashMap::new(),
            generic_impl_const_index: BTreeMap::new(),
            generic_impl_index_len: 0,
            generic_impl_method_cache: (0, HashMap::new()),
            mono_types: BTreeMap::new(),
            mono_type_origin: BTreeMap::new(),
            mono_fns: BTreeMap::new(),
            mono_worklist: VecDeque::new(),
            pending_rpit_fns: BTreeMap::new(),
            completed_hir_fns: Vec::new(),
            closures: BTreeMap::new(),
            next_closure_id: 0,
            async_futures: BTreeMap::new(),
            async_cancel_drops: BTreeMap::new(),
            subst_stack: Vec::new(),
            vtables: Vec::new(),
            vtable_concrete_tys: Vec::new(),
            vtable_cache: BTreeMap::new(),
            vtable_in_progress: BTreeSet::new(),
            fn_ptr_vtable_shims: BTreeMap::new(),
            ctor_fn_cache: BTreeMap::new(),
            drop_trait_id: None,
            local_trait_impl_methods: BTreeMap::new(),
            needs_drop_cache: HashMap::new(),
            bitwise_clone_cache: BTreeMap::new(),
            drop_glue_cache: BTreeMap::new(),
            drop_glue_fn_ids: BTreeSet::new(),
            resolved_layouts: BTreeSet::new(),
            layouts_resolved: false,
            pending_structs: Vec::new(),
            pending_unions: Vec::new(),
            pending_enums: Vec::new(),
            pending_aliases: Vec::new(),
            pending_consts: Vec::new(),
            pending_statics: Vec::new(),
            pending_fns: Vec::new(),
            pending_extern_fns: Vec::new(),
            pending_impls: Vec::new(),
            pending_uses: Vec::new(),
            pending_global_asms: Vec::new(),
            panic_handler: None,
            global_allocator_static: None,
            global_allocator: None,
            file_asm: Vec::new(),
            next_label_id: 1,
        }
    }

    pub(crate) fn fresh_label_id(&mut self) -> u32 {
        let id = self.next_label_id;
        self.next_label_id += 1;
        id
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
        if let alloc::collections::btree_map::Entry::Vacant(e) =
            self.inherent_methods.entry((ty, name.clone()))
        {
            e.insert(fid);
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
            self.traits_index_len = 0;
        }
        for ti in self.traits_index_len..cur_len {
            for (ii, it) in self.traits[ti].decl.items.iter().enumerate() {
                if let TraitItem::Fn(f) = it {
                    self.traits_by_method_name
                        .entry(f.name.clone())
                        .or_default()
                        .push((ti, ii));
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

    fn run(&mut self) -> Result<HirProgram, Vec<RustError>> {
        if self.files.is_empty() {
            return Err(vec![RustError::new(
                Phase::Sema,
                Span::DUMMY,
                "no source files to analyze",
            )]);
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

        // Pass 1: resolve `use` imports (iterative fixed-point for chained uses).
        self.resolve_uses();

        // Pass 1b: register trait impl templates early so associated types like
        // `<MyFlags as PublicFlags>::Internal` can be projected during type-alias
        // and struct-layout resolution.
        self.register_trait_impls();

        // Pass 1c: preliminarily evaluate simple module-level `const` items (e.g.
        // `const ALPHABET_LEN: usize = 64`) so `[T; CONST]` works in struct layouts.
        self.resolve_consts_prelim();
        self.resolve_uses();

        // Pass 2: resolve type aliases (interleaved with prelim consts; aliases that
        // depend on struct layouts or const methods finish during Pass 3).
        self.resolve_type_aliases_prelim();

        // Pass 2b: evaluate module-level `const` items whose types depend on
        // resolved type aliases (e.g. `const IFNAMSIZ: c_int = 16`), plus early
        // inherent `const` items (e.g. `impl S { const ENABLE: bool = ...; }`)
        // that struct field arrays may reference via `Self::ENABLE` in Pass 3.
        self.resolve_impl_consts_prelim();
        self.resolve_consts_prelim();
        self.resolve_uses();

        // Pass 3: resolve struct, union, and enum layouts (iterative to support
        // structs/enums containing other value structs/enums in any declaration order).
        self.resolve_type_layouts();
        self.layouts_resolved = true;
        self.needs_drop_cache.clear();

        // Re-run `use` imports now that enum variants are populated (for `use Color::*;`).
        self.resolve_uses();

        // Pass 4: resolve `impl` targets and register inherent & trait methods/consts.
        self.resolve_impl_headers();
        self.resolve_concrete_trait_impl_targets();

        // Pass 4b: preliminarily evaluate inherent associated consts (e.g.
        // `Group::WIDTH = size_of::<Self>()`) before Pass 5 resolves fn signatures.
        self.resolve_consts_prelim();
        self.resolve_uses();

        // Synthesize `#[derive(...)]` trait impls for derived structs/enums.
        self.synthesize_all_derived_impls();

        // Pass 5: resolve function & extern function signatures.
        self.resolve_fn_sigs();

        // Pass 6: evaluate `const` items (iterative for consts referencing consts).
        self.resolve_consts();

        // Re-run `use` imports so imported `const` values propagate.
        self.resolve_uses();

        // Pass 7: resolve and evaluate `static` items.
        self.resolve_statics();

        // Re-run `use` imports so imported `static` items get their resolved types.
        self.resolve_uses();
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

        // Pass 8: type-check all concrete, monomorphized, RPIT, and closure bodies into HIR.
        let pending_fns = core::mem::take(&mut self.pending_fns);
        for pf in pending_fns {
            let fpath = self.files[pf.file.0 as usize].path.clone();
            match self.check_fn_body(pf) {
                Ok(hf) => self.completed_hir_fns.push(hf),
                Err(mut e) => {
                    if e.file.is_none() {
                        e.file = Some(fpath);
                    }
                    self.errors.push(e);
                }
            }
        }
        loop {
            while let Some(pf) = self.mono_worklist.pop_front() {
                let fpath = self.files[pf.file.0 as usize].path.clone();
                let subst = pf.subst.clone();
                let fn_name_for_err = pf.decl.name.clone();
                let res = if let Some(s) = subst.clone() {
                    self.push_subst(s);
                    let r = self.check_fn_body(pf);
                    self.pop_subst();
                    r
                } else {
                    self.check_fn_body(pf)
                };
                match res {
                    Ok(hf) => self.completed_hir_fns.push(hf),
                    Err(mut e) => {
                        if e.file.is_none() {
                            e.file = Some(fpath.clone());
                        }
                        self.attach_mono_err_ctx(&mut e, &fpath, &fn_name_for_err, subst.as_ref());
                        self.errors.push(e);
                    }
                }
            }
            let next_rpit = self.pending_rpit_fns.keys().next().copied();
            if let Some(fid) = next_rpit {
                if let Err(e) = self.ensure_rpit_fn_checked(fid) {
                    self.errors.push(e);
                }
            } else {
                break;
            }
        }

        if !self.errors.is_empty() {
            return Err(core::mem::take(&mut self.errors));
        }

        // Release raw parsed AST items before drop elaboration and async finalization.
        for sf in &mut self.files {
            sf.ast.items = Vec::new();
            sf.ast.attrs = Vec::new();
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

        // Pass 9.5: finalize async State layouts (fixed-point), vtable sizes, and cancellation Drops.
        let pre_async_fin_fns = self.completed_hir_fns.len();
        if let Err(e) = self.finalize_all_async_fns() {
            self.errors.push(e);
        }
        if !self.errors.is_empty() {
            return Err(core::mem::take(&mut self.errors));
        }
        if !self.mono_worklist.is_empty() || !self.pending_rpit_fns.is_empty() {
            if let Err(e) = self.elaborate_pending_drops_from(pre_async_fin_fns) {
                self.errors.push(e);
            }
            if !self.errors.is_empty() {
                return Err(core::mem::take(&mut self.errors));
            }
        }

        let mut hir_fns = core::mem::take(&mut self.completed_hir_fns);
        hir_fns.sort_by_key(|f| f.id.0);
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
            hir_fns.sort_by_key(|f| f.id.0);
        }
        debug_assert!(
            hir_fns
                .iter()
                .enumerate()
                .all(|(i, f)| f.id.0 as usize == i),
            "HirFn IDs must form a dense 0..N sequence"
        );

        let extern_fns: Vec<HirExternFn> = self
            .extern_fns
            .iter()
            .map(|e| HirExternFn {
                id: e.id,
                name: e.name.clone(),
                link_name: e.link_name.clone(),
                params: e.params.clone(),
                ret: e.ret,
                is_variadic: e.is_variadic,
                link_lib: e.link_lib.clone(),
            })
            .collect();

        let debug_sources: Vec<(String, LineMap)> = self
            .files
            .iter()
            .map(|f| (f.path.clone(), f.line_map.clone()))
            .collect();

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
            native_links: core::mem::take(&mut self.native_links),
        })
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
                    kind: HirExprKind::Panic {
                        fmt: Some(String::from("unreachable discarded mono fn")),
                        args: Vec::new(),
                    },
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
        for pf in dropped {
            self.push_discarded_hir_fn(pf.fn_id, pf.file, pf.decl.span);
        }
    }

    pub(super) fn attach_mono_err_ctx(
        &self,
        e: &mut RustError,
        fpath: &str,
        fn_name: &str,
        subst: Option<&SubstEnv>,
    ) {
        if (fpath == "<core>" || fpath == "<std>")
            && let Some(s) = subst
        {
            let mut ctx = String::new();
            for &ty in s.types.values() {
                if let Some(cinfo) = self.closures.get(&ty)
                    && let Some(hf) = self
                        .completed_hir_fns
                        .iter()
                        .find(|h| h.id == cinfo.call_fn)
                {
                    let sf = &self.files[hf.file.0 as usize];
                    let lc = sf.line_map.line_col(hf.span.start);
                    ctx = format!(" (in `{fn_name}` via {}:{})", sf.path, lc.line);
                    break;
                }
            }
            if ctx.is_empty() {
                let mut parts = Vec::new();
                for (k, &ty) in &s.types {
                    parts.push(format!("{k}={}", self.types.type_name(ty)));
                }
                if !parts.is_empty() {
                    ctx = format!(" (in `{fn_name}`<{}>)", parts.join(", "));
                }
            }
            if !ctx.is_empty() {
                e.message.push_str(&ctx);
            }
        }
    }

    fn load_builtin_core(&mut self) {
        let src = core_prelude::CORE_LIB_SRC;
        let cfg = crate::rust::parser::CfgContext::for_target(self.config.target);
        let Ok(ast) = crate::rust::parser::parse_with_cfg(src, "<core>", &cfg) else {
            return;
        };
        let core_file = FileId(self.files.len() as u32);
        let items = ast.items.clone();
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
        let std_src = std_prelude::STD_LIB_SRC;
        match crate::rust::parser::parse_with_cfg(std_src, "<std>", &cfg) {
            Ok(std_ast) => {
                let std_file = FileId(self.files.len() as u32);
                let std_items = std_ast.items.clone();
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
    }
}
