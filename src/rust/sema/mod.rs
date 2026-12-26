//! Multi-pass semantic analysis, name/module resolution, layout computation,
//! constant evaluation, type checking, and match exhaustiveness checking.

mod adt;
mod asm;
mod async_lower;
mod collect;
mod constant;
pub(crate) mod core_prelude;
mod declare;
mod derive;
mod drops;
mod duplicates;
pub(crate) mod generics;
mod interpret;
mod lower;
mod reach;
mod requests;
mod resolve;
pub(crate) mod scope;
pub(crate) mod std_prelude;
mod symbols;
mod testing;
mod typeck;
mod value;

use crate::hash::{HashMap, HashSet};
use crate::rust::call_kind::CallKind;
use alloc::collections::{BTreeMap, BTreeSet, VecDeque};
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;
use core::cell::RefCell;

use crate::badc_codegen::target::Target;

use super::ast::*;
use super::diag::{Phase, RustError};
use super::hir::*;
use super::limit::RecursionLimit;
use super::span::{Edition, Origin, SourceMap, Span};
use super::types::*;
use super::{CfgContext, CrateGraph, MacroImports, MacroNames, ParseEnv};

use derive::PendingDerive;
use generics::*;
pub(crate) use resolve::{has_derive, has_derive_const, type_expr_has_impl_trait};

#[derive(Debug, Clone)]
pub struct SemaConfig {
    pub target: Target,
    pub test_mode: bool,
    pub freestanding: bool,
    /// Integer arithmetic panics on overflow.
    pub overflow_checks: bool,
    /// A panic runs the destructors of the frames that it leaves; else it ends the program.
    pub unwinds: bool,
}

impl Default for SemaConfig {
    fn default() -> Self {
        Self {
            target: Target::host(),
            test_mode: false,
            freestanding: false,
            overflow_checks: true,
            unwinds: true,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct FnSig {
    pub head: Rc<FnHead>,
    pub params: Vec<TypeId>,
    pub ret: TypeId,
}

impl FnSig {
    pub fn new(head: FnHead, params: Vec<TypeId>, ret: TypeId) -> Self {
        Self {
            head: Rc::new(head),
            params,
            ret,
        }
    }

    /// The signature of a function that only this program calls.
    pub fn internal(name: &str, params: Vec<TypeId>, ret: TypeId) -> Self {
        Self::new(FnHead::internal(name), params, ret)
    }

    pub fn inline(mut self, inline: Inline) -> Self {
        Rc::make_mut(&mut self.head).inline = inline;
        self
    }
}

#[derive(Debug, Clone)]
pub(crate) struct ExternFnSig {
    pub id: ExternFnId,
    pub name: String,
    pub link_name: String,
    pub params: Vec<TypeId>,
    pub ret: TypeId,
    pub call: CallKind,
    pub link_lib: Option<String>,
    pub link_kind: Option<String>,
    /// See `HirExternFn::is_system`.
    pub is_system: bool,
}

/// The names of other crates in one crate, with their root modules.
#[derive(Debug, Default)]
pub(crate) struct ExternNames {
    pub roots: HashMap<String, usize>,
    /// There are no others.
    pub is_complete: bool,
}

/// What concerns a crate as a whole.
#[derive(Debug)]
pub(crate) struct CrateInfo {
    /// The root modules of the crate itself, of the library, of the crates that it names, and of
    /// those that they name.
    pub dependencies: BTreeSet<usize>,
    /// The unstable features that it turns on.
    pub features: BTreeSet<String>,
    pub edition: Edition,
    pub limit: RecursionLimit,
}

impl CrateInfo {
    /// Whether it can use the items of the crate `owner` that need the unstable feature `feature`.
    pub fn can_use(&self, feature: &str, owner: &Self) -> bool {
        core::ptr::eq(self, owner) || self.features.contains(feature)
    }
}

/// The impl of which a function has a block.
#[derive(Debug, Clone, Default)]
pub(crate) enum ImplOf {
    /// The block is in another item, or in another block.
    #[default]
    Nothing,
    Type,
    /// The trait, by its path at the impl.
    Trait(Vec<String>),
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ModuleScope {
    pub path_prefix: String,
    pub crate_root: usize,
    pub parent: Option<usize>,
    pub names: scope::Names,
    /// Whether it is a block, which sees also the names around it.
    pub is_transparent_scope: bool,
    pub impl_of: ImplOf,
}

#[derive(Debug, Clone)]
pub(super) struct PendingGlobalAsm {
    pub(super) mod_id: usize,
    pub(super) asm: NakedAsmExpr,
    pub(super) span: Span,
}

#[derive(Debug, Clone)]
pub(super) struct PendingImpl {
    mod_id: usize,
    block: ImplBlock,
}

/// The functions whose bodies are lowered. None is there twice.
#[derive(Default)]
pub(crate) struct Completed {
    fns: Vec<HirFn>,
    ids: HashSet<FnId>,
}

impl Completed {
    pub fn push(&mut self, f: HirFn) {
        let is_new = self.ids.insert(f.id);
        assert!(is_new, "`{}` is lowered twice", f.symbol());
        self.fns.push(f);
    }
    pub fn has(&self, id: FnId) -> bool {
        self.ids.contains(&id)
    }
    fn retain(&mut self, keep: impl Fn(&HirFn) -> bool) {
        self.fns.retain(keep);
        self.ids = self.fns.iter().map(|f| f.id).collect();
    }
    fn take(&mut self) -> Vec<HirFn> {
        core::mem::take(self).fns
    }
}

impl core::ops::Deref for Completed {
    type Target = [HirFn];
    fn deref(&self) -> &[HirFn] {
        &self.fns
    }
}
impl core::ops::DerefMut for Completed {
    fn deref_mut(&mut self) -> &mut [HirFn] {
        &mut self.fns
    }
}

pub(crate) struct Sema {
    pub(crate) sources: Rc<SourceMap>,
    pub(crate) config: SemaConfig,
    pub(crate) types: TypeTable,
    pub(crate) modules: Vec<ModuleScope>,
    pub(crate) fn_sigs: Vec<FnSig>,
    pub(crate) track_caller_fns: BTreeSet<FnId>,
    /// Library functions with `#[rustc_inherit_overflow_checks]`.
    inherit_overflow_fns: BTreeSet<FnId>,
    /// The functions that the compiler expands at the call.
    intrinsic_fns: BTreeMap<FnId, String>,
    pub(crate) extern_fns: Vec<ExternFnSig>,
    pub(crate) globals: Vec<HirGlobal>,
    pub(crate) entry_fn: Option<FnId>,
    pub(crate) native_links: Vec<(String, Option<String>)>,
    pub(crate) errors: Vec<RustError>,
    /// The errors of the bodies of the crate after the first one of each.
    pub(crate) more_errors: Vec<RustError>,
    /// Whether the bodies of all crates are checked to show their errors, and those of the body
    /// at hand.
    pub(crate) is_surveyed: bool,
    pub(crate) surveyed: Vec<RustError>,
    #[cfg(feature = "std")]
    stats_start: Option<std::time::Instant>,

    pub(crate) core_mod_id: Option<usize>,
    /// The modules of the library whose names crates of an edition have in scope.
    preludes: HashMap<Edition, usize>,
    /// By the root modules.
    crates: HashMap<usize, Rc<CrateInfo>>,
    pub(crate) extern_crates: HashMap<String, usize>,
    /// By the root modules.
    pub(crate) extern_names: HashMap<usize, ExternNames>,
    pub(crate) has_extern_std: bool,
    pub(crate) has_extern_alloc: bool,
    pub(crate) traits: Vec<TraitTemplate>,
    pub(crate) trait_impls: Vec<TraitImplTemplate>,
    pub(crate) const_eval_touched_async: bool,
    pub(crate) async_layouts_finalized: bool,
    /// The scope of the items of a block, by the scope around the block.
    pub(crate) block_mods: HashMap<(usize, BlockId), usize>,
    pub(crate) pending_derives: Vec<PendingDerive>,

    pub(crate) generic_types: Vec<alloc::rc::Rc<GenericTypeTemplate>>,
    pub(crate) generic_fns: Vec<GenericFnTemplate>,
    pub(crate) generic_impls: Vec<GenericImplTemplate>,
    pub(crate) mono_types: HashMap<(GenericTypeId, Vec<MonoArg>), TypeId>,
    pub(crate) mono_type_origin: HashMap<TypeId, (GenericTypeId, Vec<MonoArg>)>,
    pub(crate) requests: requests::Requests,
    pub(crate) completed_hir_fns: Completed,
    /// The types and items of the body checker.
    pub(crate) tys: typeck::ty::TyTable,
    pub(crate) defs: typeck::defs::DefTable,
    pub(crate) bodies: typeck::owner::Bodies,
    /// The declarations of the structs, unions, and enums without generics.
    pub(crate) plain_types: HashMap<TypeId, alloc::rc::Rc<GenericTypeTemplate>>,
    /// The types of the library that lack the parameter for an allocator, their last one.
    // TODO: allocators other than the global one.
    pub(crate) allocating: HashSet<GenericTypeId>,
    /// The types with the attribute `non_exhaustive`.
    pub(crate) non_exhaustive: HashSet<typeck::ty::AdtId>,
    pub(crate) async_futures: BTreeMap<TypeId, async_lower::AsyncFutureInfo>,
    pub(crate) vtables: Vec<HirVtable>,
    /// How many there were when it became known which of them the program refers to, and those.
    pub(crate) used_vtables: Option<(usize, reach::Bits)>,
    pub(crate) vtable_cache: HashMap<(TypeId, TypeId), VtableId>,
    pub(crate) drop_trait_id: Option<TraitId>,
    pub(crate) needs_drop_cache: HashMap<TypeId, bool>,
    /// The answers of `is_copy`.
    copy_cache: HashMap<TypeId, bool>,
    /// The answers of `has_open_end`.
    open_ends: HashMap<GenericTypeId, bool>,
    pub(crate) drop_glue_cache: HashMap<TypeId, FnId>,
    pub(crate) drop_glue_fn_ids: HashSet<FnId>,
    /// The types whose parts something has asked for.
    type_parts: constant::Queries<TypeId, ()>,
    pub(crate) constants: constant::Constants,
    /// The values of the discriminants that enums declare, by the indices of the variants.
    discriminants: constant::Queries<(TypeId, usize), i128>,
    /// The declarations of the extern functions, by their ids.
    pub(crate) extern_decls: Vec<(usize, Rc<FnDecl>)>,
    roles: Vec<(generics::GenericFnId, declare::Role)>,
    pending_impls: Vec<PendingImpl>,
    /// The traits that declare a function or a constant of the name.
    pub(crate) traits_by_item: HashMap<String, Vec<TraitId>>,
    traits_item_index_len: usize,
    imports: Vec<scope::Import>,
    /// The names of all macros, for the imports that name one.
    macro_imports: MacroImports,
    pending_global_asms: Vec<PendingGlobalAsm>,
    pub(crate) panic_handler: Option<FnId>,
    /// The functions of the library that report the failures of operators.
    pub(crate) checks: BTreeMap<Check, FnId>,
    args: Option<[GlobalId; 2]>,
    pub(crate) unwind: Option<HirUnwind>,
    pub(crate) global_allocator_static: Option<GlobalId>,
    pub(crate) global_allocator: Option<HirGlobalAllocator>,
    pub(crate) file_asm: Vec<HirNakedAsm>,
    next_label_id: u32,
}

/// Checks the crates of `graph` and lowers the functions that the first one needs.
pub fn analyze(graph: CrateGraph, config: SemaConfig) -> Result<HirProgram, Vec<RustError>> {
    let sema = Sema::new(Rc::clone(&graph.sources), config);
    sema.run(graph).map_err(|mut errors| {
        let mut seen = HashSet::default();
        errors.retain(|e| seen.insert(e.clone()));
        errors
    })
}

impl Sema {
    fn new(sources: Rc<SourceMap>, config: SemaConfig) -> Self {
        Self {
            sources,
            config,
            types: TypeTable::new(),
            modules: Vec::new(),
            fn_sigs: Vec::new(),
            track_caller_fns: BTreeSet::new(),
            inherit_overflow_fns: BTreeSet::new(),
            intrinsic_fns: BTreeMap::new(),
            extern_fns: Vec::new(),
            globals: Vec::new(),
            entry_fn: None,
            native_links: Vec::new(),
            errors: Vec::new(),
            more_errors: Vec::new(),
            is_surveyed: cfg!(feature = "codegen_test")
                && std::env::var_os("BADC_RUST_SURVEY").is_some(),
            surveyed: Vec::new(),
            #[cfg(feature = "std")]
            stats_start: std::env::var_os("BADC_RUST_STATS")
                .is_some()
                .then(std::time::Instant::now),
            core_mod_id: None,
            preludes: HashMap::default(),
            crates: HashMap::default(),
            extern_crates: HashMap::default(),
            extern_names: HashMap::default(),
            has_extern_std: false,
            has_extern_alloc: false,
            traits: Vec::new(),
            trait_impls: Vec::new(),
            const_eval_touched_async: false,
            async_layouts_finalized: false,
            block_mods: HashMap::default(),
            pending_derives: Vec::new(),
            generic_types: Vec::new(),
            generic_fns: Vec::new(),
            generic_impls: Vec::new(),
            mono_types: HashMap::default(),
            mono_type_origin: HashMap::default(),
            requests: requests::Requests::default(),
            completed_hir_fns: Completed::default(),
            tys: typeck::ty::TyTable::new(),
            defs: typeck::defs::DefTable::default(),
            bodies: typeck::owner::Bodies::default(),
            plain_types: HashMap::default(),
            allocating: HashSet::default(),
            non_exhaustive: HashSet::default(),
            async_futures: BTreeMap::new(),
            vtables: Vec::new(),
            used_vtables: None,
            vtable_cache: HashMap::default(),
            drop_trait_id: None,
            needs_drop_cache: HashMap::default(),
            copy_cache: HashMap::default(),
            open_ends: HashMap::default(),
            drop_glue_cache: HashMap::default(),
            drop_glue_fn_ids: HashSet::default(),
            type_parts: constant::Queries::default(),
            constants: constant::Constants::default(),
            discriminants: HashMap::default(),
            extern_decls: Vec::new(),
            roles: Vec::new(),
            pending_impls: Vec::new(),
            traits_by_item: HashMap::default(),
            traits_item_index_len: 0,
            imports: Vec::new(),
            macro_imports: MacroImports::default(),
            pending_global_asms: Vec::new(),
            panic_handler: None,
            checks: BTreeMap::new(),
            args: None,
            unwind: None,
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

    #[inline]
    pub(crate) fn sync_trait_item_indices(&mut self) {
        if self.traits.len() < self.traits_item_index_len {
            self.traits_by_item.clear();
            self.traits_item_index_len = 0;
        }
        while self.traits_item_index_len < self.traits.len() {
            let idx = self.traits_item_index_len;
            self.traits_item_index_len += 1;
            let tid = TraitId(idx as u32);
            for it in &self.traits[idx].decl.items {
                let name = match it {
                    TraitItem::Fn(f) => &f.name,
                    TraitItem::Const { name, .. } => name,
                    TraitItem::Type { .. } => continue,
                };
                let list = self.traits_by_item.entry(name.clone()).or_default();
                if !list.contains(&tid) {
                    list.push(tid);
                }
            }
        }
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

    /// Reports the time and the table sizes after a phase when `BADC_RUST_STATS` is set.
    #[cfg(feature = "std")]
    fn log_phase(&self, name: &str) {
        if let Some(t0) = self.stats_start {
            let rss_mib = super::process::memory_mib();
            std::eprintln!(
                "rust-sema-phase: {name} t={:.1}ms rss={rss_mib}MiB mods={} types={} traits={} impls={} fns={}",
                t0.elapsed().as_secs_f64() * 1000.0,
                self.modules.len(),
                self.types.len(),
                self.traits.len(),
                self.trait_impls.len() + self.generic_impls.len(),
                self.completed_hir_fns.len(),
            );
        }
    }

    #[cfg(not(feature = "std"))]
    fn log_phase(&self, _name: &str) {}

    /// The errors so far, if there are any.
    fn no_errors(&mut self) -> Result<(), Vec<RustError>> {
        self.errors.append(&mut self.more_errors);
        match self.errors.is_empty() {
            true => Ok(()),
            false => Err(core::mem::take(&mut self.errors)),
        }
    }

    /// The limit for what the code of all crates makes together. Each can rely on the default.
    pub(crate) fn limit(&self) -> RecursionLimit {
        self.crate_of(0).limit.max(RecursionLimit::default())
    }

    fn run(mut self, graph: CrateGraph) -> Result<HirProgram, Vec<RustError>> {
        self.declare_items(graph)?;
        self.no_errors()?;
        #[cfg(feature = "codegen_test")]
        self.survey();
        let errors = self.check_own_bodies();
        if !errors.is_empty() {
            return Err(errors);
        }
        self.log_phase("bodies");
        self.lower_program();
        self.no_errors()?;
        self.log_phase("lowered");
        super::process::trim_heap();
        self.prune().map_err(|e| vec![e])?;
        self.no_errors()?;
        self.elaborate_all_drops().map_err(|e| vec![e])?;
        self.no_errors()?;
        loop {
            let done = self.completed_hir_fns.len();
            self.finalize_all_async_fns().map_err(|e| vec![e])?;
            self.no_errors()?;
            // The futures and their destructors can need more functions.
            let needs_more = !self.requests.is_empty()
                || self.request_reached()
                || self.completed_hir_fns.len() > done;
            if !needs_more {
                break;
            }
            self.elaborate_pending_drops_from(done)
                .map_err(|e| vec![e])?;
            self.no_errors()?;
            let new = &self.completed_hir_fns[done..];
            if new.iter().all(|f| f.async_meta.is_none()) {
                break;
            }
        }
        self.log_phase("destructors and futures");
        self.lay_out_named_types();
        self.log_phase("named types");
        let hir_fns = self.all_functions();
        let location_ty = self.location_ty();
        let asked_early = self.types.take_asked_early();
        let asked_early = asked_early.map(|ty| self.types.type_name(ty));
        if let Some(name) = asked_early {
            let msg = format!("internal error: the size of `{name}` was used before it was known");
            return Err(vec![RustError::new(Phase::Sema, Span::DUMMY, msg)]);
        }
        let extern_fns: Vec<HirExternFn> = (self.extern_fns)
            .into_iter()
            .map(|e| HirExternFn {
                id: e.id,
                name: e.name,
                link_name: e.link_name,
                params: e.params,
                ret: e.ret,
                call: e.call,
                link_lib: e.link_lib,
                link_kind: e.link_kind,
                is_system: e.is_system,
            })
            .collect();

        let overflow_checked = hir_fns
            .iter()
            .filter(|f| {
                let in_library = || self.sources.origin(f.span) == Origin::Library;
                self.config.overflow_checks
                    && (self.inherit_overflow_fns.contains(&f.id) || !in_library())
            })
            .map(|f| f.id)
            .collect();
        Ok(HirProgram {
            types: self.types,
            fns: hir_fns,
            extern_fns,
            globals: self.globals,
            vtables: self.vtables,
            entry_fn: self.entry_fn,
            panic_handler: self.panic_handler,
            global_allocator: self.global_allocator,
            file_asm: self.file_asm,
            sources: self.sources,
            overflow_checked,
            checks: self.checks,
            args: self.args,
            unwind: self.unwind,
            location_ty,
            tracked: self.track_caller_fns,
            native_links: self.native_links,
        })
    }

    /// Finds the features and the dependencies of the crates. Without a list the dependencies are
    /// the crates that a path of the crate can name.
    fn declare_crates(&mut self, crates: &[(usize, Crate)]) {
        let library = self.core_mod_id;
        let mut named: HashMap<usize, Vec<usize>> = HashMap::default();
        for (root, krate) in crates {
            let found = match self.extern_names.get(root) {
                Some(names) if names.is_complete => names.roots.values().copied().collect(),
                _ => {
                    let names = krate.path_roots.iter();
                    let found = names.filter_map(|n| self.resolve_extern_crate(*root, n));
                    found.collect::<Vec<usize>>()
                }
            };
            named.insert(*root, found.into_iter().chain(library).collect());
        }
        for (root, krate) in crates {
            let mut reached = BTreeSet::from([*root]);
            let mut open = Vec::from([*root]);
            while let Some(next) = open.pop() {
                let deps = named.get(&next).into_iter().flatten();
                open.extend(deps.filter(|&&d| reached.insert(d)));
            }
            let info = CrateInfo {
                dependencies: reached,
                features: resolve::features_of(&krate.attrs),
                edition: krate.edition,
                limit: krate.limit,
            };
            self.crates.insert(*root, Rc::new(info));
        }
        // What other crates implement does not concern the library.
        if let Some(root) = library {
            let info = CrateInfo {
                dependencies: BTreeSet::from([root]),
                features: BTreeSet::new(),
                edition: Edition::default(),
                limit: RecursionLimit::default(),
            };
            self.crates.insert(root, Rc::new(info));
        }
    }

    pub(crate) fn is_library(&self, krate: &Rc<CrateInfo>) -> bool {
        let library = self.core_mod_id.and_then(|root| self.crates.get(&root));
        library.is_some_and(|l| Rc::ptr_eq(l, krate))
    }

    /// The module with the names that are in scope in all modules of a crate.
    pub(crate) fn prelude_of(&self, mod_id: usize) -> Option<usize> {
        let edition = self.crate_of(mod_id).edition;
        self.preludes.get(&edition).copied()
    }

    /// The crate that the module `mod_id` is in.
    pub(crate) fn crate_of(&self, mod_id: usize) -> &Rc<CrateInfo> {
        &self.crates[&self.modules[mod_id].crate_root]
    }

    /// Collects the items of every crate and resolves everything except function bodies.
    fn declare_items(&mut self, graph: CrateGraph) -> Result<(), Vec<RustError>> {
        let CrateGraph {
            crates,
            extern_crates,
            crate_names,
            macro_imports,
            ..
        } = graph;
        self.macro_imports = macro_imports;
        let mut errors = Vec::new();
        let mut crates = crates;
        for krate in &mut crates {
            // Drop doc comments, lints, and other non-semantic attributes once so
            // sema never clones or drops them during monomorphization and trait resolution.
            strip_informational_attrs(&mut krate.items);
            duplicates::check(&krate.items, &mut errors);
        }
        if !errors.is_empty() {
            return Err(errors);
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
        if !self.errors.is_empty() {
            return Err(core::mem::take(&mut self.errors));
        }

        // Two names of one crate, such as a renamed dependency has, share its root module.
        let mut roots: Vec<Option<usize>> = vec![None; crates.len()];
        roots[0] = Some(0);
        for (name, index) in extern_crates {
            self.has_extern_std |= name == "std";
            self.has_extern_alloc |= name == "alloc";
            let root = roots[index].unwrap_or_else(|| {
                let root = self.modules.len();
                self.modules.push(ModuleScope {
                    path_prefix: name.clone(),
                    crate_root: root,
                    parent: None,
                    ..Default::default()
                });
                root
            });
            roots[index] = Some(root);
            if root == 0 {
                self.extern_crates.entry(name).or_insert(0);
            } else {
                self.extern_crates.insert(name, root);
            }
        }

        for (owner, names) in crate_names {
            self.has_extern_std |= names.known.contains_key("std");
            self.has_extern_alloc |= names.known.contains_key("alloc");
            let owner = match owner {
                None => Some(0),
                Some(name) => self.extern_crates.get(&name).copied(),
            };
            let Some(owner) = owner else { continue };
            let known = names.known.into_iter();
            let roots = known.filter_map(|(name, of)| Some((name, *self.extern_crates.get(&of)?)));
            let roots: Vec<_> = roots.collect();
            let own = self.extern_names.entry(owner).or_default();
            own.roots.extend(roots);
            own.is_complete |= names.is_complete;
        }

        // The primary crate comes last.
        let mut crates: Vec<(usize, Crate)> = roots
            .into_iter()
            .zip(crates)
            .filter_map(|(root, krate)| Some((root?, krate)))
            .collect();
        self.declare_crates(&crates);
        crates.rotate_left(1);
        for (root, krate) in crates {
            self.collect_module_items(root, krate.items);
        }
        self.log_phase("collect");
        self.declare_program();
        self.no_errors()
    }

    pub(crate) fn type_contains_async_future(&self, ty: TypeId) -> bool {
        let futures = &self.async_futures;
        !futures.is_empty() && self.types.holds(ty, |ty| futures.contains_key(&ty))
    }

    /// The function `id` with this body. The rest is in its signature.
    pub(crate) fn hir_fn(
        &self,
        id: FnId,
        params: Vec<LocalId>,
        locals: Vec<HirLocal>,
        body: HirBlock,
        span: Span,
    ) -> HirFn {
        let sig = &self.fn_sigs[id.0 as usize];
        let typed = |p: LocalId| (p, locals[p.0 as usize].ty);
        HirFn {
            params: params.into_iter().map(typed).collect(),
            locals,
            body,
            ..HirFn::without_body(id, Rc::clone(&sig.head), sig.ret, span)
        }
    }

    fn load_builtin_core(&mut self) {
        let core_mod = self.modules.len();
        self.modules.push(ModuleScope {
            path_prefix: String::from("core"),
            crate_root: core_mod,
            parent: None,
            ..Default::default()
        });
        self.core_mod_id = Some(core_mod);
        let cfg = CfgContext {
            debug_assertions: self.config.overflow_checks,
            unwinds: self.config.unwinds,
            ..CfgContext::for_target(self.config.target)
        };
        match parse_library(&self.sources, &cfg) {
            Ok((texts, imports)) => {
                self.macro_imports.extend(imports);
                for mut text in texts {
                    strip_informational_attrs(&mut text.items);
                    self.collect_module_items(core_mod, text.items);
                }
            }
            Err(errors) => self.errors.extend(errors),
        }
        if let Some(prelude) = self.own_module(core_mod, "prelude") {
            let of = |edition: Edition| {
                let name = format!("rust_{edition}");
                Some((edition, self.own_module(prelude, &name)?))
            };
            self.preludes = Edition::ALL.into_iter().filter_map(of).collect();
        }
        if let Some(m) = self.own_module(core_mod, "proc_macro") {
            let name = String::from("proc_macro");
            self.extern_crates.entry(name).or_insert(m);
        }
    }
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

/// The parsed texts of the bundled library, which are the parts of one crate, and the names of
/// all macros in them.
fn parse_library(
    sources: &SourceMap,
    cfg: &CfgContext,
) -> Result<(Vec<Crate>, MacroImports), Vec<RustError>> {
    let names = RefCell::new(MacroNames::new(sources)?);
    let mut texts = Vec::new();
    let names_of_texts: &[&str] = &[SourceMap::CORE, SourceMap::STD];
    for name in names_of_texts {
        let Some(source) = sources.named(name) else {
            continue;
        };
        let mut env = ParseEnv::new(sources, &names, cfg);
        env.part = Origin::Library.into();
        names.borrow_mut().set_std(env.root);
        texts.push(env.parse(&source)?);
    }
    let imports = names.borrow().macro_imports();
    Ok((texts, imports))
}

fn strip_informational_attrs(items: &mut [Item]) {
    for item in items {
        BlockItems::visit_mut(&mut item.blocks, &mut strip_informational_attrs);
        if !item.attrs.is_empty() {
            item.attrs.retain(|a| !is_informational_attr(a));
            if item.attrs.is_empty() {
                item.attrs = Vec::new();
            }
        }
        match &mut item.kind {
            ItemKind::Mod(md) => strip_informational_attrs(&mut md.items),
            ItemKind::Impl(imp) => strip_informational_attrs(&mut imp.items),
            ItemKind::ExternBlock(eb) => strip_informational_attrs(&mut eb.items),
            ItemKind::Adt(d) => match &mut d.body {
                AdtBody::Struct(kind) => strip_struct_kind_attrs(kind),
                AdtBody::Enum(variants) => {
                    for v in variants {
                        v.attrs = Vec::new();
                        strip_struct_kind_attrs(&mut v.kind);
                    }
                }
                AdtBody::Union(fields) => fields.iter_mut().for_each(|f| f.attrs = Vec::new()),
            },
            _ => {}
        }
    }
}
