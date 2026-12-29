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
mod registers;
mod requests;
mod resolve;
pub(crate) mod scope;
pub(crate) mod std_prelude;
mod symbols;
mod testing;
mod type_names;
mod typeck;
mod value;

use crate::hash::{HashMap, HashSet};
use crate::rust::parser::{has_descriptors, has_std};
use alloc::collections::{BTreeMap, BTreeSet};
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
use super::links::NativeLinks;
use super::lints::AllowedLints;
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
    /// The target features that all code has.
    pub features: BTreeSet<&'static str>,
}

impl Default for SemaConfig {
    fn default() -> Self {
        Self {
            target: Target::host(),
            test_mode: false,
            freestanding: false,
            overflow_checks: true,
            unwinds: true,
            features: BTreeSet::new(),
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
    /// Its name for itself, as in `module_path!`.
    pub name: String,
    /// The root modules of the crate itself, of the library, of the crates that it names, and of
    /// those that they name.
    pub dependencies: BTreeSet<usize>,
    /// The unstable features that it turns on.
    pub features: BTreeSet<String>,
    pub is_no_std: bool,
    /// Whether something else than its function `main` starts the program.
    pub is_no_main: bool,
    pub edition: Edition,
    pub limit: RecursionLimit,
    pub allowed_lints: AllowedLints,
}

impl CrateInfo {
    /// Whether it can use the items of the crate `owner` that need the unstable feature `feature`.
    pub fn can_use(&self, feature: &str, owner: &Self) -> bool {
        core::ptr::eq(self, owner) || self.features.contains(feature)
    }
}

/// What has the block whose items are in a scope of their own.
#[derive(Debug, Clone, Default)]
pub(crate) enum BlockOwner {
    /// Another block; or the scope is that of a module.
    #[default]
    Nothing,
    /// The item with this name.
    Item(String),
    /// A function of an impl.
    Method {
        /// The text of the type.
        ty: String,
        /// The path of the trait at the impl.
        of_trait: Option<Vec<String>>,
        name: String,
    },
}

#[derive(Debug, Clone, Default)]
pub(crate) struct ModuleScope {
    pub path_prefix: String,
    pub crate_root: usize,
    pub parent: Option<usize>,
    pub names: scope::Names,
    /// Whether it is a block, which sees also the names around it.
    pub is_transparent_scope: bool,
    /// Whether it or a module around it has the attribute `no_implicit_prelude`.
    pub has_no_prelude: bool,
    pub owner: BlockOwner,
}

#[derive(Debug, Clone)]
pub(super) struct PendingGlobalAsm {
    pub(super) mod_id: usize,
    pub(super) asm: Rc<NakedAsmExpr>,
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
    places: HashMap<FnId, usize>,
}

impl Completed {
    pub fn push(&mut self, f: HirFn) {
        let before = self.places.insert(f.id, self.fns.len());
        assert!(before.is_none(), "`{}` is lowered twice", f.symbol());
        self.fns.push(f);
    }
    /// The function `id`, which is lowered.
    fn function(&self, id: FnId) -> &HirFn {
        &self.fns[self.places[&id]]
    }
    fn find(&self, id: FnId) -> Option<&HirFn> {
        self.places.get(&id).map(|&i| &self.fns[i])
    }
    /// The same, which stays without a body until `bring_back`.
    fn take_out(&mut self, id: FnId) -> HirFn {
        self.fns[self.places[&id]].take()
    }
    fn bring_back(&mut self, f: HirFn) {
        let place = self.places[&f.id];
        self.fns[place] = f;
    }
    fn retain(&mut self, keep: impl Fn(&HirFn) -> bool) {
        self.fns.retain(keep);
        self.places = self.fns.iter().map(|f| f.id).zip(0..).collect();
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
    /// The instances with `Demands::Checked`.
    pub(crate) checked_fns: BTreeSet<FnId>,
    /// Library functions with `#[rustc_inherit_overflow_checks]`.
    inherit_overflow_fns: BTreeSet<FnId>,
    /// The functions that the compiler expands at the call.
    intrinsic_fns: BTreeMap<FnId, String>,
    pub(crate) extern_fns: Vec<HirExternFn>,
    pub(crate) globals: Vec<HirGlobal>,
    pub(crate) entry_fn: Option<FnId>,
    pub(crate) native_links: NativeLinks,
    pub(crate) errors: Vec<RustError>,
    /// The errors of the bodies of the crate after the first one of each.
    pub(crate) more_errors: Vec<RustError>,
    /// The functions that have no body because of an error, which counts if the program refers
    /// to the function.
    refused: Vec<(FnId, RustError)>,
    /// Whether the bodies of all crates are checked to show their errors, and those of the body
    /// at hand.
    pub(crate) is_surveyed: bool,
    pub(crate) surveyed: Vec<RustError>,
    #[cfg(feature = "std")]
    stats_start: Option<std::time::Instant>,

    pub(crate) core_mod_id: Option<usize>,
    /// The module of the library that is the crate `proc_macro`. A program has `core`, `alloc`,
    /// and `std` as one, and this only if one of its crates names it.
    proc_macro: Option<usize>,
    /// The modules of the library whose names crates of an edition have in scope.
    preludes: HashMap<Edition, usize>,
    /// By the root modules.
    crates: HashMap<usize, Rc<CrateInfo>>,
    pub(crate) extern_crates: HashMap<String, usize>,
    /// By the root modules.
    pub(crate) extern_names: HashMap<usize, ExternNames>,
    pub(crate) has_extern_std: bool,
    /// Whether options tell which crates know which others. Another name of a crate is only
    /// taken for want of a better one then.
    has_crate_names: bool,
    pub(crate) has_extern_alloc: bool,
    pub(crate) traits: Vec<TraitTemplate>,
    pub(crate) trait_impls: Vec<TraitImplTemplate>,
    /// The scope of the items of a block, by the scope around the block.
    pub(crate) block_mods: HashMap<(usize, BlockId), usize>,
    pub(crate) pending_derives: Vec<PendingDerive>,

    pub(crate) generic_types: Vec<alloc::rc::Rc<GenericTypeTemplate>>,
    pub(crate) generic_fns: Vec<GenericFnTemplate>,
    pub(crate) generic_impls: Vec<GenericImplTemplate>,
    pub(crate) mono_types: HashMap<(GenericTypeId, Vec<MonoArg>), TypeId>,
    pub(crate) mono_type_origin: HashMap<TypeId, (GenericTypeId, Vec<MonoArg>)>,
    pub(crate) requests: requests::Requests,
    /// An instance has a type beyond the limit of nested types.
    pub(crate) nests_too_deep: bool,
    pub(crate) completed_hir_fns: Completed,
    /// The functions whose drops are explicit.
    finished: constant::Queries<FnId, ()>,
    /// Whether something needed a constant that is being evaluated, or the size of a coroutine
    /// whose function is being lowered. The errors that follow from that need not be final.
    is_premature: core::cell::Cell<bool>,
    /// The types and items of the body checker.
    pub(crate) tys: typeck::ty::TyTable,
    pub(crate) defs: typeck::defs::DefTable,
    pub(crate) bodies: typeck::owner::Bodies,
    /// The declarations of the structs, unions, and enums without generics.
    pub(crate) plain_types: HashMap<TypeId, alloc::rc::Rc<GenericTypeTemplate>>,
    /// The types of the library that lack the parameter for an allocator, their last one.
    // TODO: allocators other than the global one.
    pub(crate) allocating: HashSet<GenericTypeId>,
    /// The types with the attribute `fundamental`, which are what they point to for the orphan
    /// rules (Reference, `items.impl.trait.fundamental`).
    pub(crate) fundamental: HashSet<typeck::ty::AdtId>,
    /// The types with the attribute `non_exhaustive`.
    pub(crate) non_exhaustive: HashSet<typeck::ty::AdtId>,
    /// The functions of coroutines, by their states.
    future_fns: BTreeMap<TypeId, async_lower::FutureFns>,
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
    /// Whether a crate uses `std`, which has a panic handler.
    pub(crate) has_std: bool,
    /// The functions of the library that report the failures of operators.
    pub(crate) checks: BTreeMap<Check, FnId>,
    args: Option<[GlobalId; 2]>,
    pub(crate) unwind: Option<HirUnwind>,
    pub(crate) frames: Option<HirFrames>,
    /// See [`HirProgram::method_places`].
    pub(crate) method_places: HashMap<Span, Span>,
    /// The static with `#[global_allocator]`.
    pub(crate) allocator: Option<GlobalId>,
    pub(crate) file_asm: Vec<HirNakedAsm>,
    next_label_id: u32,
}

/// Checks the crates of `graph` and lowers the functions that the first one needs.
pub fn analyze(graph: CrateGraph, config: SemaConfig) -> Result<HirProgram, Vec<RustError>> {
    let sema = Sema::new(Rc::clone(&graph.sources), config);
    sema.run(graph).map_err(|mut errors| {
        let mut seen = HashSet::default();
        errors.retain(|e| seen.insert(e.clone()));
        errors.sort_by_key(|e| (e.is_consequence, e.span.start()));
        errors
    })
}

impl Sema {
    fn new(sources: Rc<SourceMap>, config: SemaConfig) -> Self {
        Self {
            sources,
            types: TypeTable::new(Word::of(config.target)),
            config,
            modules: Vec::new(),
            fn_sigs: Vec::new(),
            track_caller_fns: BTreeSet::new(),
            checked_fns: BTreeSet::new(),
            inherit_overflow_fns: BTreeSet::new(),
            intrinsic_fns: BTreeMap::new(),
            extern_fns: Vec::new(),
            globals: Vec::new(),
            entry_fn: None,
            native_links: NativeLinks::default(),
            errors: Vec::new(),
            more_errors: Vec::new(),
            refused: Vec::new(),
            is_surveyed: cfg!(feature = "codegen_test")
                && std::env::var_os("BADC_RUST_SURVEY").is_some(),
            surveyed: Vec::new(),
            #[cfg(feature = "std")]
            stats_start: std::env::var_os("BADC_RUST_STATS")
                .is_some()
                .then(std::time::Instant::now),
            core_mod_id: None,
            proc_macro: None,
            preludes: HashMap::default(),
            crates: HashMap::default(),
            extern_crates: HashMap::default(),
            extern_names: HashMap::default(),
            has_extern_std: false,
            has_crate_names: false,
            has_extern_alloc: false,
            traits: Vec::new(),
            trait_impls: Vec::new(),
            block_mods: HashMap::default(),
            pending_derives: Vec::new(),
            generic_types: Vec::new(),
            generic_fns: Vec::new(),
            generic_impls: Vec::new(),
            mono_types: HashMap::default(),
            mono_type_origin: HashMap::default(),
            requests: requests::Requests::default(),
            nests_too_deep: false,
            completed_hir_fns: Completed::default(),
            finished: HashMap::default(),
            is_premature: core::cell::Cell::new(false),
            tys: typeck::ty::TyTable::new(),
            defs: typeck::defs::DefTable::default(),
            bodies: typeck::owner::Bodies::default(),
            plain_types: HashMap::default(),
            allocating: HashSet::default(),
            fundamental: HashSet::default(),
            non_exhaustive: HashSet::default(),
            future_fns: BTreeMap::new(),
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
            has_std: false,
            checks: BTreeMap::new(),
            args: None,
            unwind: None,
            frames: None,
            method_places: HashMap::default(),
            allocator: None,
            file_asm: Vec::new(),
            next_label_id: 1,
        }
    }

    pub(crate) fn fresh_label_id(&mut self) -> LabelId {
        let id = LabelId(self.next_label_id);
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

    pub(crate) fn is_vis_accessible(&self, vis: Vis, def_mod: usize, use_mod: usize) -> bool {
        self.reaches(self.reach_of(def_mod, vis), use_mod)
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
        self.check_known_impls();
        self.report_refused();
        self.no_errors()?;
        self.log_phase("lowered");
        super::process::trim_heap();
        self.prune().map_err(|e| vec![e])?;
        self.no_errors()?;
        self.elaborate_all_drops().map_err(|e| vec![e])?;
        self.report_refused();
        self.no_errors()?;
        self.log_phase("destructors");
        let laid_out = self.lay_out_futures();
        #[cfg(feature = "codegen_test")]
        self.show_frames();
        laid_out.map_err(|e| vec![e])?;
        self.report_refused();
        self.no_errors()?;
        self.log_phase("futures");
        self.lay_out_named_types();
        self.log_phase("named types");
        self.name_functions().map_err(|e| vec![e])?;
        let hir_fns = self.all_functions();
        self.errors = self.check_symbols(&hir_fns);
        self.no_errors()?;
        let location_ty = self.location_ty();
        let asked_early = self.types.take_asked_early();
        let asked_early = asked_early.map(|ty| self.types.type_name(ty));
        if let Some(name) = asked_early {
            let msg = format!("internal error: the size of `{name}` was used before it was known");
            return Err(vec![RustError::new(Phase::Sema, Span::DUMMY, msg)]);
        }
        let checked = hir_fns.iter().filter(|f| self.checks_overflow(f));
        let overflow_checked = checked.map(|f| f.id).collect();
        let own = self.crates.get(&0).filter(|own| !own.is_no_main);
        let lacks_main = own.filter(|_| self.entry_fn.is_none());
        let lacks_main = lacks_main.map(|own| own.name.clone());
        Ok(HirProgram {
            types: self.types,
            fns: hir_fns,
            extern_fns: self.extern_fns,
            globals: self.globals,
            vtables: self.vtables,
            entry_fn: self.entry_fn,
            lacks_main,
            panic_handler: self.panic_handler,
            file_asm: self.file_asm,
            sources: self.sources,
            overflow_checked,
            checks: self.checks,
            args: self.args,
            unwind: self.unwind,
            frames: self.frames,
            method_places: self.method_places,
            location_ty,
            tracked: self.track_caller_fns,
            native_links: self.native_links.into_all(),
        })
    }

    /// Whether the arithmetic of the function panics where the result does not fit its type.
    fn checks_overflow(&self, f: &HirFn) -> bool {
        let in_library = || self.sources.origin(f.span) == Origin::Library;
        self.config.overflow_checks && (self.inherit_overflow_fns.contains(&f.id) || !in_library())
    }

    /// Finds the features and the dependencies of the crates. Without a list the dependencies are
    /// the crates that a path of the crate can name.
    fn declare_crates(&mut self, crates: &[(usize, Crate)]) {
        let library = self.core_mod_id;
        let mut named: HashMap<usize, Vec<usize>> = HashMap::default();
        for (root, krate) in crates {
            let names = krate.path_roots.iter();
            let used = names.filter_map(|n| self.resolve_extern_crate(*root, n));
            let known = self.extern_names.get(root).filter(|n| n.is_complete);
            let known = known.into_iter().flat_map(|n| n.roots.values().copied());
            named.insert(*root, used.chain(known).chain(library).collect());
        }
        for (root, krate) in crates {
            let mut reached = BTreeSet::from([*root]);
            let mut open = Vec::from([*root]);
            while let Some(next) = open.pop() {
                let deps = named.get(&next).into_iter().flatten();
                open.extend(deps.filter(|&&d| reached.insert(d)));
            }
            let info = CrateInfo {
                name: krate.name.clone(),
                dependencies: reached,
                features: features_of(&krate.attrs),
                is_no_std: has_attr(&krate.attrs, "no_std"),
                is_no_main: has_attr(&krate.attrs, "no_main"),
                edition: krate.edition,
                limit: krate.limit,
                allowed_lints: krate.allowed_lints,
            };
            if !krate.is_for_host && !info.is_no_std {
                self.has_std = true;
                if !has_std(self.config.target) {
                    self.errors.push(self.missing_std(Span::DUMMY, &info.name));
                }
            }
            self.crates.insert(*root, Rc::new(info));
            self.modules[*root].has_no_prelude = has_attr(&krate.attrs, "no_implicit_prelude");
        }
        // What other crates implement does not concern the library.
        if let Some(root) = library {
            let info = CrateInfo {
                name: String::from("core"),
                dependencies: self.proc_macro.into_iter().chain([root]).collect(),
                features: BTreeSet::new(),
                is_no_std: false,
                is_no_main: true,
                edition: Edition::default(),
                limit: RecursionLimit::default(),
                allowed_lints: AllowedLints::default(),
            };
            self.crates.insert(root, Rc::new(info));
        }
    }

    fn missing_std(&self, span: Span, name: &str) -> RustError {
        let target = self.config.target.id_str();
        let message = alloc::format!(
            "can't find crate for `std`: the target {target} has none, and the crate `{name}` \
             needs it without `#![no_std]`"
        );
        RustError::new(Phase::Sema, span, message)
    }

    pub(crate) fn is_library(&self, krate: &Rc<CrateInfo>) -> bool {
        let library = self.core_mod_id.and_then(|root| self.crates.get(&root));
        library.is_some_and(|l| Rc::ptr_eq(l, krate))
    }

    /// The module of the library with the names that are in scope in the module `mod_id`.
    pub(crate) fn prelude_of(&self, mod_id: usize) -> Option<usize> {
        if self.modules[mod_id].has_no_prelude {
            return None;
        }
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

        self.has_crate_names = !crate_names.is_empty();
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
            self.native_links.give(root, krate.links);
            self.collect_module_items(root, krate.items);
        }
        self.log_phase("collect");
        self.declare_program();
        self.no_errors()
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
        let mut cfg = CfgContext {
            debug_assertions: self.config.overflow_checks,
            unwinds: self.config.unwinds,
            ..CfgContext::for_target(self.config.target)
        };
        // What the library asks for. A program cannot.
        let target = self.config.target;
        for (flag, is_set) in [
            ("has_std", has_std(target)),
            ("has_descriptors", has_descriptors(target)),
        ] {
            if is_set {
                cfg.flags.insert(flag.into());
            }
        }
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
            self.proc_macro = Some(m);
        }
    }

    /// The crate with which the impls of the module `mod_id` become part of a program.
    fn crate_with(&self, mod_id: usize) -> usize {
        let of = self.proc_macro.filter(|&m| self.is_inside(mod_id, m));
        of.unwrap_or(self.modules[mod_id].crate_root)
    }
}

/// Whether `a` has no effect after parsing: documentation, lint levels, and most marks of
/// stability, which are most of the attributes.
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
                | "rustc_const_stable"
                | "rustc_const_unstable"
        )
    )
}

/// Drops the attributes that have no effect after parsing.
fn strip(attrs: &mut Vec<Attr>) {
    attrs.retain(|a| !is_informational_attr(a));
    if attrs.is_empty() {
        *attrs = Vec::new();
    }
}

fn strip_fields(kind: &mut StructKind) {
    match kind {
        StructKind::Unit => {}
        StructKind::Tuple(fields) => fields.iter_mut().for_each(|f| strip(&mut f.attrs)),
        StructKind::Named(fields) => fields.iter_mut().for_each(|f| strip(&mut f.attrs)),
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
    let imports = names.borrow().macro_imports(&sources.expansions);
    Ok((texts, imports))
}

fn strip_informational_attrs(items: &mut [Item]) {
    for item in items {
        BlockItems::visit_mut(&mut item.blocks, &mut strip_informational_attrs);
        let mut attrs = core::mem::take(&mut item.attrs).into_vec();
        strip(&mut attrs);
        item.attrs = attrs.into();
        match &mut item.kind {
            ItemKind::Mod(md) => strip_informational_attrs(&mut md.items),
            ItemKind::Impl(imp) => strip_informational_attrs(&mut imp.items),
            ItemKind::ExternBlock(block) => {
                for item in &mut block.items {
                    let mut attrs = core::mem::take(&mut item.attrs).into_vec();
                    strip(&mut attrs);
                    item.attrs = attrs.into();
                }
            }
            ItemKind::Adt(d) => match &mut d.body {
                AdtBody::Struct(kind) => strip_fields(kind),
                AdtBody::Enum(variants) => {
                    for v in variants {
                        strip(&mut v.attrs);
                        strip_fields(&mut v.kind);
                    }
                }
                AdtBody::Union(fields) => fields.iter_mut().for_each(|f| strip(&mut f.attrs)),
            },
            _ => {}
        }
    }
}
