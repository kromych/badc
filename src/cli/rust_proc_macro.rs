//! Self-hosted procedural macro expansion for the Rust CLI driver.
//!
//! Discovers `#[proc_macro_attribute]` and `#[proc_macro_derive]` entrypoints
//! in `--extern` crates, compiles a cached host dispatcher executable using
//! `badc` itself, runs it on invoked items, and splices the parsed AST items
//! back into the module graph before semantic analysis.

use std::cell::RefCell;
use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::UNIX_EPOCH;

use badc::rust::ast::{
    AsmOperandKind, Attr, AttrArgs, AttrMeta, Block, Expr, ExprKind, FieldName, FnParam,
    GenericArg, Item, ItemKind, Stmt, StmtKind, StructKind, TraitItem, TypeExpr, TypeExprKind,
    UseTree, Vis,
};
use badc::rust::{CfgContext, FileId, LineMap, MacroDef, ParseEnv, SourceFile, parse_with_env};

use super::args::Cli;
use super::diag::eprint_diagnostic;

#[derive(Clone, Debug)]
enum ProcMacroKind {
    Attribute,
    Derive { trait_name: String },
    FunctionLike,
}

pub(crate) type DepMap = BTreeMap<Option<String>, BTreeMap<String, String>>;

fn proc_macros_disabled() -> bool {
    std::env::var_os("BADC_NO_PROC_MACRO").is_some()
        || std::env::var("BADC_PM_DEPTH")
            .ok()
            .and_then(|s| s.parse::<u32>().ok())
            .unwrap_or(0)
            >= 4
}

pub(crate) fn build_dep_map(cli: &Cli) -> DepMap {
    let mut map: DepMap = BTreeMap::new();
    for (owner, alias, target) in &cli.front.rust_extern_deps {
        let key = if owner.is_empty() {
            None
        } else {
            Some(owner.clone())
        };
        map.entry(key)
            .or_default()
            .insert(alias.clone(), target.clone());
    }
    map
}

fn resolve_dep_alias<'a>(
    owner: Option<&str>,
    crate_alias: &'a str,
    dep_map: &'a DepMap,
) -> &'a str {
    let key = owner.map(String::from);
    dep_map
        .get(&key)
        .and_then(|m| m.get(crate_alias))
        .map(String::as_str)
        .unwrap_or(crate_alias)
}

/// Build an owner-scoped view of `extern_macros` applying any `--extern-dep` overrides.
/// Returns `None` when the owner has no overrides so callers can borrow `extern_macros` zero-copy.
pub(crate) fn scoped_extern_macros_for(
    owner: Option<&str>,
    extern_macros: &BTreeMap<String, BTreeMap<String, MacroDef>>,
    dep_map: &DepMap,
) -> Option<BTreeMap<String, BTreeMap<String, MacroDef>>> {
    let key = owner.map(String::from);
    let overrides = dep_map.get(&key)?;
    if overrides.is_empty() {
        return None;
    }
    let mut scoped = extern_macros.clone();
    for (alias, target) in overrides {
        if let Some(m) = extern_macros.get(target) {
            scoped.insert(alias.clone(), m.clone());
        }
    }
    Some(scoped)
}

type FuncExpCacheKey = (usize, Option<String>, String);
type PmRequest = (String, String, String);
type OwnerBatch = (Vec<usize>, Vec<PmRequest>, Vec<(String, String)>);

/// Registry for function-like `#[proc_macro]` entrypoints discovered incrementally
/// as `--extern` crates are parsed in topological order.
pub(crate) struct FuncProcMacroRegistry {
    entries: Vec<ProcMacroEntry>,
    qual: BTreeMap<(String, String), usize>,
    mod_qual: BTreeMap<(String, String, String), usize>,
    short: BTreeMap<String, usize>,
    crate_reexports: BTreeMap<(String, String), String>,
    dollar_crate: BTreeMap<usize, String>,
    dep_map: DepMap,
    dispatchers: RefCell<BTreeMap<String, Option<PathBuf>>>,
    expansion_cache: RefCell<BTreeMap<FuncExpCacheKey, String>>,
}

impl FuncProcMacroRegistry {
    pub(crate) fn new(dep_map: DepMap) -> Self {
        Self {
            entries: Vec::new(),
            qual: BTreeMap::new(),
            mod_qual: BTreeMap::new(),
            short: BTreeMap::new(),
            crate_reexports: BTreeMap::new(),
            dollar_crate: BTreeMap::new(),
            dep_map,
            dispatchers: RefCell::new(BTreeMap::new()),
            expansion_cache: RefCell::new(BTreeMap::new()),
        }
    }

    pub(crate) fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub(crate) fn record_crate_alias(&mut self, owner: Option<&str>, alias: &str, target: &str) {
        self.dep_map
            .entry(owner.map(String::from))
            .or_default()
            .insert(String::from(alias), String::from(target));
    }

    pub(crate) fn register_crate(
        &mut self,
        cname: &str,
        root_fid: FileId,
        files: &[SourceFile],
        file_crates: &[Option<String>],
    ) {
        let Some(sf) = files.get(root_fid.0 as usize) else {
            return;
        };
        for item in &sf.ast.items {
            if let ItemKind::Fn(fdecl) = &item.kind {
                let is_fn_pm = item.attrs.iter().any(|a| {
                    matches!(
                        a.path.last().map(String::as_str),
                        Some("proc_macro" | "proc_macro_hack")
                    )
                });
                if is_fn_pm {
                    let idx = self.entries.len();
                    self.entries.push(ProcMacroEntry {
                        pm_crate: String::from(cname),
                        fn_name: fdecl.name.clone(),
                        kind: ProcMacroKind::FunctionLike,
                    });
                    self.qual
                        .insert((String::from(cname), fdecl.name.clone()), idx);
                    self.short.entry(fdecl.name.clone()).or_insert(idx);
                }
            }
        }
        // Propagate `pub use other_crate::pm;` / `pub use other_crate::*;` across all crate modules.
        let mut reexports: Vec<(Option<String>, String, String, Option<String>)> = Vec::new();
        let mut hack_reexports: Vec<(String, String, Option<String>)> = Vec::new();
        for (fid, fc) in file_crates.iter().enumerate() {
            if fc.as_deref() == Some(cname)
                && let Some(csf) = files.get(fid)
            {
                let cur_mod = file_mod_name(&csf.name, fid == root_fid.0 as usize);
                collect_pub_use_reexports_with_mod(
                    &csf.ast.items,
                    cur_mod.as_deref(),
                    &mut reexports,
                );
                collect_proc_macro_hack_reexports_in_items(&csf.ast.items, &mut hack_reexports);
            }
        }
        for (src_crate, src_item, alias) in hack_reexports {
            let resolved_src = resolve_dep_alias(Some(cname), &src_crate, &self.dep_map);
            let exported = alias.unwrap_or_else(|| src_item.clone());
            if let Some(&idx) = self.qual.get(&(String::from(resolved_src), src_item)) {
                self.dollar_crate.insert(idx, String::from(cname));
                self.qual
                    .insert((String::from(cname), exported.clone()), idx);
                self.short.entry(exported).or_insert(idx);
            }
        }
        for (mod_name, src_crate, src_item, alias) in reexports {
            if src_crate.is_empty() {
                if let Some(al) = alias {
                    let target = resolve_dep_alias(Some(cname), &src_item, &self.dep_map);
                    self.crate_reexports
                        .insert((String::from(cname), al), String::from(target));
                }
                continue;
            }
            let resolved_src = resolve_dep_alias(Some(cname), &src_crate, &self.dep_map);
            if src_item == "*" {
                let adds: Vec<_> = self
                    .qual
                    .iter()
                    .filter(|((c, _), _)| c == resolved_src)
                    .map(|((_, n), &idx)| (n.clone(), idx))
                    .collect();
                for (n, v) in adds {
                    if let Some(ref m) = mod_name {
                        self.mod_qual
                            .entry((String::from(cname), m.clone(), n.clone()))
                            .or_insert(v);
                    }
                    self.qual.entry((String::from(cname), n)).or_insert(v);
                }
            } else {
                let is_aliased = alias.is_some();
                let exported = alias.unwrap_or_else(|| src_item.clone());
                if let Some(&idx) = self.qual.get(&(String::from(resolved_src), src_item)) {
                    if let Some(m) = mod_name {
                        self.mod_qual
                            .entry((String::from(cname), m, exported.clone()))
                            .or_insert(idx);
                    }
                    if is_aliased {
                        self.qual
                            .entry((String::from(cname), exported))
                            .or_insert(idx);
                    } else {
                        self.qual.insert((String::from(cname), exported), idx);
                    }
                }
            }
        }
    }

    pub(crate) fn propagate_reexports(
        &mut self,
        extern_crates: &BTreeMap<String, FileId>,
        files: &[SourceFile],
        file_crates: &[Option<String>],
    ) {
        if self.entries.is_empty() {
            return;
        }
        for _ in 0..3 {
            let before = self.qual.len() + self.mod_qual.len() + self.crate_reexports.len();
            for (cname, root_fid) in extern_crates {
                let mut reexports: Vec<(Option<String>, String, String, Option<String>)> =
                    Vec::new();
                let mut hack_reexports: Vec<(String, String, Option<String>)> = Vec::new();
                for (fid, fc) in file_crates.iter().enumerate() {
                    if fc.as_deref() == Some(cname.as_str())
                        && let Some(csf) = files.get(fid)
                    {
                        let cur_mod = file_mod_name(&csf.name, fid == root_fid.0 as usize);
                        collect_pub_use_reexports_with_mod(
                            &csf.ast.items,
                            cur_mod.as_deref(),
                            &mut reexports,
                        );
                        collect_proc_macro_hack_reexports_in_items(
                            &csf.ast.items,
                            &mut hack_reexports,
                        );
                    }
                }
                for (src_crate, src_item, alias) in hack_reexports {
                    let resolved_src = resolve_dep_alias(Some(cname), &src_crate, &self.dep_map);
                    let exported = alias.unwrap_or_else(|| src_item.clone());
                    if let Some(&idx) = self.qual.get(&(String::from(resolved_src), src_item)) {
                        self.dollar_crate
                            .entry(idx)
                            .or_insert_with(|| cname.clone());
                        self.qual
                            .entry((cname.clone(), exported.clone()))
                            .or_insert(idx);
                        self.short.entry(exported).or_insert(idx);
                    }
                }
                for (mod_name, src_crate, src_item, alias) in reexports {
                    if src_crate.is_empty() {
                        if let Some(al) = alias {
                            let target = resolve_dep_alias(Some(cname), &src_item, &self.dep_map);
                            self.crate_reexports
                                .entry((cname.clone(), al))
                                .or_insert_with(|| String::from(target));
                        }
                        continue;
                    }
                    let resolved_src = resolve_dep_alias(Some(cname), &src_crate, &self.dep_map);
                    if src_item == "*" {
                        let adds: Vec<_> = self
                            .qual
                            .iter()
                            .filter(|((c, _), _)| c == resolved_src)
                            .map(|((_, n), &idx)| (n.clone(), idx))
                            .collect();
                        for (n, v) in adds {
                            if let Some(ref m) = mod_name {
                                self.mod_qual
                                    .entry((cname.clone(), m.clone(), n.clone()))
                                    .or_insert(v);
                            }
                            self.qual.entry((cname.clone(), n)).or_insert(v);
                        }
                    } else {
                        let is_aliased = alias.is_some();
                        let exported = alias.unwrap_or_else(|| src_item.clone());
                        if let Some(&idx) = self.qual.get(&(String::from(resolved_src), src_item)) {
                            if let Some(m) = mod_name {
                                self.mod_qual
                                    .entry((cname.clone(), m, exported.clone()))
                                    .or_insert(idx);
                            }
                            if is_aliased {
                                self.qual
                                    .entry((cname.clone(), exported.clone()))
                                    .or_insert(idx);
                            } else {
                                self.qual.insert((cname.clone(), exported.clone()), idx);
                            }
                            self.short.entry(exported).or_insert(idx);
                        }
                    }
                }
            }
            if self.qual.len() + self.mod_qual.len() + self.crate_reexports.len() == before {
                break;
            }
        }
    }

    pub(crate) fn expand(
        &self,
        owner: Option<&str>,
        segs: &[String],
        arg_src: &str,
        cli: &Cli,
        files: &[SourceFile],
        file_crates: &[Option<String>],
    ) -> Option<String> {
        if self.entries.is_empty() || proc_macros_disabled() {
            return None;
        }
        let eff_segs = if segs.first().is_some_and(String::is_empty) {
            &segs[1..]
        } else {
            segs
        };
        let entry_idx = if eff_segs.len() == 1 {
            resolve_short_via_deps(owner, &eff_segs[0], &self.dep_map, &self.qual)
                .or_else(|| self.short.get(&eff_segs[0]).copied())?
        } else if matches!(eff_segs[0].as_str(), "crate" | "self" | "super") {
            let last = eff_segs.last()?.as_str();
            owner
                .and_then(|own| {
                    if eff_segs.len() >= 3
                        && let Some(prev) = eff_segs.get(eff_segs.len() - 2)
                        && let Some(&idx) = self.mod_qual.get(&(
                            String::from(own),
                            prev.clone(),
                            String::from(last),
                        ))
                    {
                        return Some(idx);
                    }
                    self.qual
                        .get(&(String::from(own), String::from(last)))
                        .copied()
                })
                .or_else(|| resolve_short_via_deps(owner, last, &self.dep_map, &self.qual))
                .or_else(|| self.short.get(last).copied())?
        } else {
            let first = resolve_dep_alias(owner, eff_segs.first()?, &self.dep_map);
            let last = eff_segs.last()?.as_str();
            let mod_hit = if eff_segs.len() >= 3
                && let Some(prev) = eff_segs.get(eff_segs.len() - 2)
            {
                self.mod_qual
                    .get(&(String::from(first), prev.clone(), String::from(last)))
                    .copied()
            } else {
                None
            };
            mod_hit
                .or_else(|| {
                    self.qual
                        .get(&(String::from(first), String::from(last)))
                        .copied()
                })
                .or_else(|| {
                    let prev = eff_segs.get(eff_segs.len().checked_sub(2)?)?;
                    if let Some(target_crate) = self
                        .crate_reexports
                        .get(&(String::from(first), prev.clone()))
                        && let Some(&idx) =
                            self.qual.get(&(target_crate.clone(), String::from(last)))
                    {
                        return Some(idx);
                    }
                    let resolved_prev = resolve_dep_alias(owner, prev, &self.dep_map);
                    self.qual
                        .get(&(String::from(resolved_prev), String::from(last)))
                        .copied()
                })?
        };
        let cache_key = (entry_idx, owner.map(String::from), String::from(arg_src));
        if let Some(hit) = self.expansion_cache.borrow().get(&cache_key) {
            return Some(hit.clone());
        }
        let e = &self.entries[entry_idx];
        let bin = {
            let cached = self.dispatchers.borrow().get(&e.pm_crate).cloned();
            if let Some(opt_path) = cached {
                opt_path?
            } else {
                let used: BTreeSet<usize> = self
                    .entries
                    .iter()
                    .enumerate()
                    .filter(|(_, ent)| ent.pm_crate == e.pm_crate)
                    .map(|(i, _)| i)
                    .collect();
                let built = build_or_get_dispatcher(cli, files, file_crates, &self.entries, &used);
                self.dispatchers
                    .borrow_mut()
                    .insert(e.pm_crate.clone(), built.clone());
                built?
            }
        };
        let req_key = format!("{}::{}", e.pm_crate, e.fn_name);
        let extra_envs = caller_crate_envs(cli, owner);
        let outs = invoke_dispatcher(
            &bin,
            &[(req_key, String::new(), String::from(arg_src))],
            &extra_envs,
        )?;
        let mut res = outs.into_iter().next()?;
        if let Some(dc) = self.dollar_crate.get(&entry_idx) {
            let repl = format!("::{dc}");
            res = res.replace("$ crate", &repl).replace("$crate", &repl);
        }
        self.expansion_cache
            .borrow_mut()
            .insert(cache_key, res.clone());
        Some(res)
    }
}

#[derive(Clone, Debug)]
struct ProcMacroEntry {
    pm_crate: String,
    fn_name: String,
    kind: ProcMacroKind,
}

#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord)]
enum AstStep {
    Mod(usize),
    Const(usize),
    Fn(usize),
    Impl(usize),
    ExternBlock(usize),
    TraitFn(usize, usize),
    StmtExpr(usize),
    StmtLetInit(usize),
    StmtLetElse(usize),
    StmtItem(usize),
    BlockTail,
    ExprBlock,
    ExprIfCond,
    ExprIfThen,
    ExprIfElse,
    ExprMatchScrutinee,
    ExprMatchArm(usize),
    ExprLoopBody,
    ExprCallArg(usize),
    ExprMethodRecv,
    ExprMethodArg(usize),
    ExprClosureBody,
    ExprAsyncBody,
    ExprUnary,
    ExprFieldBase,
    ExprBinaryLhs,
    ExprBinaryRhs,
    ExprTupleElem(usize),
    ExprArrayElem(usize),
    ExprReturnVal,
    ExprBreakVal,
    ExprLetScrutinee,
    ExprAssignRhs,
}

#[derive(Clone, Debug)]
struct PendingCall {
    fid: usize,
    ast_path: Vec<AstStep>,
    item_idx: usize,
    entry_idx: usize,
    attr_idx: Option<usize>,
    attr_src: String,
    item_src: String,
    imported: BTreeMap<String, (String, String)>,
}

const BUILTIN_ATTRS: &[&str] = &[
    "allow",
    "automatically_derived",
    "cfg",
    "cfg_attr",
    "cold",
    "crate_name",
    "crate_type",
    "deprecated",
    "derive",
    "doc",
    "expect",
    "export_name",
    "feature",
    "forbid",
    "ignore",
    "inline",
    "link",
    "link_name",
    "link_section",
    "macro_export",
    "macro_use",
    "must_use",
    "no_mangle",
    "no_main",
    "no_std",
    "non_exhaustive",
    "path",
    "proc_macro",
    "proc_macro_attribute",
    "proc_macro_derive",
    "proc_macro_hack",
    "recursion_limit",
    "repr",
    "should_panic",
    "target_feature",
    "test",
    "track_caller",
    "used",
    "warn",
    "deny",
];

const BUILTIN_DERIVES: &[&str] = &[
    "Clone",
    "Copy",
    "Debug",
    "Default",
    "Eq",
    "Hash",
    "Ord",
    "PartialEq",
    "PartialOrd",
];

/// Expand invoked `#[proc_macro_attribute]` and `#[proc_macro_derive]` macros
/// across all non-proc-macro files in the parsed module graph.
#[allow(clippy::too_many_arguments)]
pub(crate) fn expand_proc_macros(
    cli: &Cli,
    cfg: &CfgContext,
    files: &mut [SourceFile],
    file_texts: &[String],
    file_crates: &[Option<String>],
    file_scope_macros: &[BTreeMap<String, MacroDef>],
    extern_crates: &BTreeMap<String, FileId>,
    extern_macros: &BTreeMap<String, BTreeMap<String, MacroDef>>,
    dep_map: &DepMap,
    func_pm: &FuncProcMacroRegistry,
    extra_file_meta: &mut Vec<(String, String, LineMap)>,
) {
    if proc_macros_disabled() || extern_crates.is_empty() {
        return;
    }

    let (entries, pm_crates) = discover_proc_macros(files, extern_crates);
    if entries.is_empty() {
        return;
    }

    let (attr_qual, attr_short, derive_qual, derive_short) =
        build_lookup_tables(&entries, files, file_crates, extern_crates, dep_map);

    // Pass 1: expand `#[proc_macro_attribute]` invocations (replaces item).
    // Allow proc-macro crates to expand attributes defined in OTHER proc-macro
    // crates (nested proc-macros), filtering out only self-crate invocations.
    let mut attr_calls = Vec::new();
    for fid in 0..files.len() {
        let owner = file_crates[fid].as_deref();
        let imported = collect_imported_names(&files[fid].ast.items);
        let mut ast_path = Vec::new();
        collect_attr_calls(
            fid,
            owner,
            &files[fid].ast.items,
            &file_texts[fid],
            &imported,
            dep_map,
            &attr_qual,
            &attr_short,
            &mut ast_path,
            &mut attr_calls,
        );
    }
    attr_calls
        .retain(|c| file_crates[c.fid].as_deref() != Some(entries[c.entry_idx].pm_crate.as_str()));
    let mut pass1_slices: BTreeMap<(usize, Vec<AstStep>, String), String> = BTreeMap::new();
    let mut pass1_extern_macros: Option<BTreeMap<String, BTreeMap<String, MacroDef>>> = None;
    if !attr_calls.is_empty() {
        pass1_extern_macros = run_and_splice(
            cli,
            cfg,
            files,
            file_crates,
            file_scope_macros,
            extern_macros,
            dep_map,
            func_pm,
            &entries,
            &attr_calls,
            true,
            &mut pass1_slices,
            extra_file_meta,
        );
    }

    // Rewrite any macro-expanded `#[pinned_drop] impl PinnedDrop for ...` items that
    // could not be sliced from raw source text during Pass 1.
    for fid in 0..files.len() {
        if file_crates[fid]
            .as_ref()
            .is_some_and(|c| pm_crates.contains(c))
        {
            continue;
        }
        let pp_crate = resolve_dep_alias(file_crates[fid].as_deref(), "pin_project", dep_map);
        rewrite_macro_pinned_drop_items(&mut files[fid].ast.items, pp_crate);
    }

    // Pass 2: expand `#[proc_macro_derive]` invocations (appends items).
    // Run up to 2 rounds so derives on structs/enums generated by another derive
    // (e.g. `#[derive(Refineable)]` emitting `#[derive(serde::Deserialize)] struct *Refinement`)
    // also expand.
    let mut any_derive_ran = false;
    let mut expanded_derives: BTreeSet<(usize, Vec<String>, String, u32, u32, usize)> =
        BTreeSet::new();
    let pass2_ext = pass1_extern_macros.as_ref().unwrap_or(extern_macros);
    for _round in 0..2 {
        let mut derive_calls = Vec::new();
        for fid in 0..files.len() {
            let owner = file_crates[fid].as_deref();
            let imported = collect_imported_names(&files[fid].ast.items);
            let mut ast_path = Vec::new();
            collect_derive_calls(
                fid,
                owner,
                &files[fid].ast.items,
                &file_texts[fid],
                &pass1_slices,
                &imported,
                dep_map,
                &derive_qual,
                &derive_short,
                &mut ast_path,
                &mut derive_calls,
            );
        }
        derive_calls.retain(|c| {
            file_crates[c.fid].as_deref() != Some(entries[c.entry_idx].pm_crate.as_str())
        });
        derive_calls.retain(|c| {
            let (scope, nm, sp_s, sp_e) =
                stable_derive_key(&files[c.fid].ast.items, &c.ast_path, c.item_idx);
            expanded_derives.insert((c.fid, scope, nm, sp_s, sp_e, c.entry_idx))
        });
        if derive_calls.is_empty() {
            break;
        }
        any_derive_ran = true;
        let _ = run_and_splice(
            cli,
            cfg,
            files,
            file_crates,
            file_scope_macros,
            pass2_ext,
            dep_map,
            func_pm,
            &entries,
            &derive_calls,
            false,
            &mut pass1_slices,
            extra_file_meta,
        );
    }
    if any_derive_ran {
        // Pass 3: expand `distributed_slice` attributes emitted inside `#[derive]` expansions
        // (e.g. `#[derive(SavedStateRoot)]` -> `const _: () = { #[linkme::distributed_slice(...)] static ... };`).
        let mut post_attr_calls = Vec::new();
        let mut dist_qual = BTreeMap::new();
        for (k, &v) in &attr_qual {
            if k.1 == "distributed_slice" {
                dist_qual.insert(k.clone(), v);
            }
        }
        let mut dist_short = BTreeMap::new();
        if let Some(&v) = attr_short.get("distributed_slice") {
            dist_short.insert(String::from("distributed_slice"), v);
        }
        if !dist_qual.is_empty() || !dist_short.is_empty() {
            for fid in 0..files.len() {
                if file_crates[fid]
                    .as_ref()
                    .is_some_and(|c| pm_crates.contains(c))
                {
                    continue;
                }
                let owner = file_crates[fid].as_deref();
                let imported = collect_imported_names(&files[fid].ast.items);
                let mut ast_path = Vec::new();
                collect_attr_calls(
                    fid,
                    owner,
                    &files[fid].ast.items,
                    &file_texts[fid],
                    &imported,
                    dep_map,
                    &dist_qual,
                    &dist_short,
                    &mut ast_path,
                    &mut post_attr_calls,
                );
            }
            if !post_attr_calls.is_empty() {
                let mut unused2 = BTreeMap::new();
                let _ = run_and_splice(
                    cli,
                    cfg,
                    files,
                    file_crates,
                    file_scope_macros,
                    pass2_ext,
                    dep_map,
                    func_pm,
                    &entries,
                    &post_attr_calls,
                    true,
                    &mut unused2,
                    extra_file_meta,
                );
            }
        }
    }
}

fn rewrite_macro_pinned_drop_items(items: &mut [Item], pp_crate: &str) {
    for item in items.iter_mut() {
        match &mut item.kind {
            ItemKind::Impl(imp) => {
                if item
                    .attrs
                    .iter()
                    .any(|a| a.path.last().map(String::as_str) == Some("pinned_drop"))
                    && let Some((segs, _)) = &mut imp.trait_path
                    && segs.last().map(String::as_str) == Some("PinnedDrop")
                {
                    item.attrs
                        .retain(|a| a.path.last().map(String::as_str) != Some("pinned_drop"));
                    *segs = vec![
                        String::new(),
                        String::from(pp_crate),
                        String::from("__private"),
                        String::from("PinnedDrop"),
                    ];
                }
            }
            ItemKind::Mod {
                items: Some(inner), ..
            } => rewrite_macro_pinned_drop_items(inner, pp_crate),
            ItemKind::Fn(f) => {
                if let Some(body) = &mut f.body {
                    rewrite_macro_pinned_drop_block(std::rc::Rc::make_mut(body), pp_crate);
                }
            }
            ItemKind::Const(c) => {
                if let ExprKind::Block { block, .. } = &mut c.init.kind {
                    rewrite_macro_pinned_drop_block(block, pp_crate);
                }
            }
            _ => {}
        }
    }
}

fn rewrite_macro_pinned_drop_block(block: &mut Block, pp_crate: &str) {
    for st in &mut block.stmts {
        if let StmtKind::Item(item) = &mut st.kind {
            rewrite_macro_pinned_drop_items(core::slice::from_mut(item), pp_crate);
        }
    }
}

fn discover_proc_macros(
    files: &[SourceFile],
    extern_crates: &BTreeMap<String, FileId>,
) -> (Vec<ProcMacroEntry>, BTreeSet<String>) {
    let mut entries = Vec::new();
    let mut pm_crates = BTreeSet::new();
    for (cname, &root_fid) in extern_crates {
        let Some(sf) = files.get(root_fid.0 as usize) else {
            continue;
        };
        for item in &sf.ast.items {
            let ItemKind::Fn(fdecl) = &item.kind else {
                continue;
            };
            for attr in &item.attrs {
                let last = attr.path.last().map(String::as_str);
                if last == Some("proc_macro_attribute") {
                    if cname == "proc_macro_hack" && fdecl.name == "proc_macro_hack" {
                        continue;
                    }
                    pm_crates.insert(cname.clone());
                    entries.push(ProcMacroEntry {
                        pm_crate: cname.clone(),
                        fn_name: fdecl.name.clone(),
                        kind: ProcMacroKind::Attribute,
                    });
                } else if last == Some("proc_macro_derive")
                    && let AttrArgs::List(metas) = &attr.args
                    && let Some(AttrMeta::Word(trait_name)) = metas.first()
                {
                    pm_crates.insert(cname.clone());
                    entries.push(ProcMacroEntry {
                        pm_crate: cname.clone(),
                        fn_name: fdecl.name.clone(),
                        kind: ProcMacroKind::Derive {
                            trait_name: trait_name.clone(),
                        },
                    });
                }
            }
        }
    }
    (entries, pm_crates)
}

#[allow(clippy::type_complexity)]
fn build_lookup_tables(
    entries: &[ProcMacroEntry],
    files: &[SourceFile],
    file_crates: &[Option<String>],
    extern_crates: &BTreeMap<String, FileId>,
    dep_map: &DepMap,
) -> (
    BTreeMap<(String, String), usize>,
    BTreeMap<String, usize>,
    BTreeMap<(String, String), usize>,
    BTreeMap<String, usize>,
) {
    let mut attr_qual: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut attr_short: BTreeMap<String, usize> = BTreeMap::new();
    let mut derive_qual: BTreeMap<(String, String), usize> = BTreeMap::new();
    let mut derive_short: BTreeMap<String, usize> = BTreeMap::new();

    for (idx, e) in entries.iter().enumerate() {
        match &e.kind {
            ProcMacroKind::Attribute => {
                attr_qual.insert((e.pm_crate.clone(), e.fn_name.clone()), idx);
                attr_short.entry(e.fn_name.clone()).or_insert(idx);
            }
            ProcMacroKind::Derive { trait_name, .. } => {
                if !BUILTIN_DERIVES.contains(&trait_name.as_str()) {
                    derive_qual.insert((e.pm_crate.clone(), trait_name.clone()), idx);
                    derive_short.entry(trait_name.clone()).or_insert(idx);
                }
            }
            ProcMacroKind::FunctionLike => {}
        }
    }

    // Propagate re-exports (`pub use pm_crate::macro_name;` or `pub use pm_crate::*;`).
    for _ in 0..3 {
        let mut changed = false;
        for cname in extern_crates.keys() {
            let mut reexports: Vec<(String, String, Option<String>)> = Vec::new();
            for (fid, fc) in file_crates.iter().enumerate() {
                if fc.as_deref() == Some(cname.as_str())
                    && let Some(sf) = files.get(fid)
                {
                    collect_pub_use_reexports_in_items(&sf.ast.items, &mut reexports);
                }
            }
            for (src_crate, src_item, alias) in reexports {
                if src_crate.is_empty() {
                    continue;
                }
                let resolved_src = resolve_dep_alias(Some(cname.as_str()), &src_crate, dep_map);
                if src_item == "*" {
                    let aqual_add: Vec<_> = attr_qual
                        .iter()
                        .filter(|((c, _), _)| c == resolved_src)
                        .map(|((_, n), &idx)| ((cname.clone(), n.clone()), idx))
                        .collect();
                    for (k, v) in aqual_add {
                        if attr_qual.insert(k, v).is_none() {
                            changed = true;
                        }
                    }
                    let dqual_add: Vec<_> = derive_qual
                        .iter()
                        .filter(|((c, _), _)| c == resolved_src)
                        .map(|((_, n), &idx)| ((cname.clone(), n.clone()), idx))
                        .collect();
                    for (k, v) in dqual_add {
                        if derive_qual.insert(k, v).is_none() {
                            changed = true;
                        }
                    }
                } else {
                    let exported_name = alias.unwrap_or_else(|| src_item.clone());
                    if let Some(&idx) =
                        attr_qual.get(&(String::from(resolved_src), src_item.clone()))
                        && attr_qual
                            .insert((cname.clone(), exported_name.clone()), idx)
                            .is_none()
                    {
                        changed = true;
                    }
                    if let Some(&idx) = derive_qual.get(&(String::from(resolved_src), src_item))
                        && derive_qual
                            .insert((cname.clone(), exported_name), idx)
                            .is_none()
                    {
                        changed = true;
                    }
                }
            }
        }
        if !changed {
            break;
        }
    }

    (attr_qual, attr_short, derive_qual, derive_short)
}

fn collect_proc_macro_hack_reexports_in_items(
    items: &[Item],
    out: &mut Vec<(String, String, Option<String>)>,
) {
    for item in items {
        match &item.kind {
            ItemKind::Use(tree)
                if item
                    .attrs
                    .iter()
                    .any(|a| a.path.last().map(String::as_str) == Some("proc_macro_hack")) =>
            {
                collect_use_reexports(&[], tree, out);
            }
            ItemKind::Mod {
                items: Some(inner), ..
            } => {
                collect_proc_macro_hack_reexports_in_items(inner, out);
            }
            _ => {}
        }
    }
}

fn file_mod_name(path: &str, is_root: bool) -> Option<String> {
    if is_root {
        return None;
    }
    let p = Path::new(path);
    let stem = p.file_stem()?.to_str()?;
    if stem == "mod" {
        p.parent()?.file_name()?.to_str().map(String::from)
    } else if stem == "lib" || stem == "main" {
        None
    } else {
        Some(String::from(stem))
    }
}

fn collect_pub_use_reexports_with_mod(
    items: &[Item],
    cur_mod: Option<&str>,
    out: &mut Vec<(Option<String>, String, String, Option<String>)>,
) {
    for item in items {
        match &item.kind {
            ItemKind::Use(tree) if !matches!(item.vis, Vis::Private) => {
                let mut raw = Vec::new();
                collect_use_reexports(&[], tree, &mut raw);
                for (sc, si, al) in raw {
                    out.push((cur_mod.map(String::from), sc, si, al));
                }
            }
            ItemKind::Mod {
                name,
                items: Some(inner),
                ..
            } => {
                collect_pub_use_reexports_with_mod(inner, Some(name.as_str()), out);
            }
            _ => {}
        }
    }
}

fn collect_pub_use_reexports_in_items(
    items: &[Item],
    out: &mut Vec<(String, String, Option<String>)>,
) {
    for item in items {
        match &item.kind {
            ItemKind::Use(tree) if !matches!(item.vis, Vis::Private) => {
                collect_use_reexports(&[], tree, out);
            }
            ItemKind::Mod {
                items: Some(inner), ..
            } => {
                collect_pub_use_reexports_in_items(inner, out);
            }
            _ => {}
        }
    }
}

fn collect_use_reexports(
    prefix: &[String],
    tree: &UseTree,
    out: &mut Vec<(String, String, Option<String>)>,
) {
    match tree {
        UseTree::Path { prefix: seg, rest } => {
            let mut p = prefix.to_vec();
            if !seg.is_empty() {
                p.push(seg.clone());
            }
            collect_use_reexports(&p, rest, out);
        }
        UseTree::Name { name, alias } => {
            if let Some(first) = prefix.first() {
                out.push((first.clone(), name.clone(), alias.clone()));
            } else if alias.is_some() {
                out.push((String::new(), name.clone(), alias.clone()));
            }
        }
        UseTree::Glob => {
            if let Some(first) = prefix.first() {
                out.push((first.clone(), String::from("*"), None));
            }
        }
        UseTree::Group(subs) => {
            for s in subs {
                collect_use_reexports(prefix, s, out);
            }
        }
    }
}

fn collect_imported_names(items: &[Item]) -> BTreeMap<String, (String, String)> {
    let mut map = BTreeMap::new();
    let mut raw = Vec::new();
    for item in items {
        if let ItemKind::Use(tree) = &item.kind {
            collect_use_reexports(&[], tree, &mut raw);
        }
    }
    for (src_crate, src_item, alias) in raw {
        if !src_crate.is_empty() && src_item != "*" {
            let local = alias.unwrap_or_else(|| src_item.clone());
            map.insert(local, (src_crate, src_item));
        }
    }
    map
}

fn collect_imported_names_in_stmts(stmts: &[Stmt]) -> BTreeMap<String, (String, String)> {
    let mut map = BTreeMap::new();
    let mut raw = Vec::new();
    for st in stmts {
        if let StmtKind::Item(item) = &st.kind
            && let ItemKind::Use(tree) = &item.kind
        {
            collect_use_reexports(&[], tree, &mut raw);
        }
    }
    for (src_crate, src_item, alias) in raw {
        if !src_crate.is_empty() && src_item != "*" {
            let local = alias.unwrap_or_else(|| src_item.clone());
            map.insert(local, (src_crate, src_item));
        }
    }
    map
}

fn item_type_name(item: &Item) -> Option<&str> {
    match &item.kind {
        ItemKind::Struct(s) => Some(s.name.as_str()),
        ItemKind::Enum(e) => Some(e.name.as_str()),
        ItemKind::Union(u) => Some(u.name.as_str()),
        _ => None,
    }
}

fn stable_derive_key(
    items: &[Item],
    ast_path: &[AstStep],
    item_idx: usize,
) -> (Vec<String>, String, u32, u32) {
    enum RefCursor<'a> {
        Items(&'a [Item]),
        Block(&'a Block),
        Expr(&'a Expr),
    }
    let mut scope = Vec::with_capacity(ast_path.len());
    let mut cur = RefCursor::Items(items);
    for step in ast_path {
        cur = match (cur, step) {
            (RefCursor::Items(list), AstStep::Mod(i)) => match list.get(*i) {
                Some(Item {
                    kind:
                        ItemKind::Mod {
                            name,
                            items: Some(inner),
                            ..
                        },
                    ..
                }) => {
                    scope.push(format!("mod:{name}"));
                    RefCursor::Items(inner)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Items(list), AstStep::Const(i)) => match list.get(*i) {
                Some(Item {
                    kind: ItemKind::Const(c),
                    span,
                    ..
                }) => {
                    scope.push(format!("const:{}:{}:{}", c.name, span.start, span.end));
                    RefCursor::Expr(&c.init)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Items(list), AstStep::Fn(i)) => match list.get(*i) {
                Some(Item {
                    kind: ItemKind::Fn(f),
                    ..
                }) => match f.body.as_ref() {
                    Some(b) => {
                        scope.push(format!("fn:{}", f.name));
                        RefCursor::Block(b)
                    }
                    None => return (scope, String::new(), 0, 0),
                },
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Items(list), AstStep::Impl(i)) => match list.get(*i) {
                Some(Item {
                    kind: ItemKind::Impl(imp),
                    span,
                    ..
                }) => {
                    scope.push(format!("impl:{}:{}", span.start, span.end));
                    RefCursor::Items(&imp.items)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Items(list), AstStep::ExternBlock(i)) => match list.get(*i) {
                Some(Item {
                    kind: ItemKind::ExternBlock(eb),
                    span,
                    ..
                }) => {
                    scope.push(format!("extern:{}:{}", span.start, span.end));
                    RefCursor::Items(&eb.items)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Items(list), AstStep::TraitFn(ti, fi)) => match list.get(*ti) {
                Some(Item {
                    kind: ItemKind::Trait(tr),
                    ..
                }) => match tr.items.get(*fi) {
                    Some(TraitItem::Fn(f)) => match f.body.as_ref() {
                        Some(b) => {
                            scope.push(format!("trait_fn:{}::{}", tr.name, f.name));
                            RefCursor::Block(b)
                        }
                        None => return (scope, String::new(), 0, 0),
                    },
                    _ => return (scope, String::new(), 0, 0),
                },
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Block(blk), AstStep::StmtExpr(si)) => match blk.stmts.get(*si) {
                Some(Stmt {
                    kind: StmtKind::Expr { expr, .. },
                    ..
                }) => {
                    scope.push(format!("se:{si}"));
                    RefCursor::Expr(expr)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Block(blk), AstStep::StmtLetInit(si)) => match blk.stmts.get(*si) {
                Some(Stmt {
                    kind: StmtKind::Let { init: Some(e), .. },
                    ..
                }) => {
                    scope.push(format!("sli:{si}"));
                    RefCursor::Expr(e)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Block(blk), AstStep::StmtLetElse(si)) => match blk.stmts.get(*si) {
                Some(Stmt {
                    kind:
                        StmtKind::Let {
                            else_blk: Some(b), ..
                        },
                    ..
                }) => {
                    scope.push(format!("sle:{si}"));
                    RefCursor::Block(b)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Block(blk), AstStep::StmtItem(si)) => match blk.stmts.get(*si) {
                Some(Stmt {
                    kind: StmtKind::Item(item),
                    span,
                    ..
                }) => match &item.kind {
                    ItemKind::Mod {
                        name,
                        items: Some(inner),
                        ..
                    } => {
                        scope.push(format!("smod:{name}"));
                        RefCursor::Items(inner)
                    }
                    ItemKind::Const(c) => {
                        scope.push(format!("sconst:{}:{}:{}", c.name, span.start, span.end));
                        RefCursor::Expr(&c.init)
                    }
                    ItemKind::Fn(f) => match f.body.as_ref() {
                        Some(b) => {
                            scope.push(format!("sfn:{}", f.name));
                            RefCursor::Block(b)
                        }
                        None => return (scope, String::new(), 0, 0),
                    },
                    ItemKind::Impl(imp) => {
                        scope.push(format!("simpl:{}:{}", span.start, span.end));
                        RefCursor::Items(&imp.items)
                    }
                    ItemKind::ExternBlock(eb) => {
                        scope.push(format!("sextern:{}:{}", span.start, span.end));
                        RefCursor::Items(&eb.items)
                    }
                    _ => return (scope, String::new(), 0, 0),
                },
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Block(blk), AstStep::BlockTail) => match blk.tail.as_deref() {
                Some(t) => {
                    scope.push(String::from("tail"));
                    RefCursor::Expr(t)
                }
                None => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Expr(e), AstStep::ExprBlock) => match &e.kind {
                ExprKind::Block { block, .. } | ExprKind::ConstBlock(block) => {
                    scope.push(String::from("eblk"));
                    RefCursor::Block(block)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            _ => return (scope, String::new(), 0, 0),
        };
    }
    let item = match cur {
        RefCursor::Items(list) => match list.get(item_idx) {
            Some(it) => it,
            None => return (scope, String::new(), 0, 0),
        },
        RefCursor::Block(blk) => match blk.stmts.get(item_idx) {
            Some(Stmt {
                kind: StmtKind::Item(it),
                ..
            }) => it,
            _ => return (scope, String::new(), 0, 0),
        },
        RefCursor::Expr(_) => return (scope, String::new(), 0, 0),
    };
    let nm = item_type_name(item).map(String::from).unwrap_or_default();
    (scope, nm, item.span.start, item.span.end)
}

fn extract_preceding_doc_comments(src: &str, item_start: usize) -> String {
    let prefix = match src.get(..item_start) {
        Some(p) => p,
        None => return String::new(),
    };
    let mut doc_lines: Vec<&str> = Vec::new();
    let mut bracket_depth: i32 = 0;
    for raw_line in prefix.lines().rev() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }
        if bracket_depth > 0 {
            for b in trimmed.bytes() {
                if b == b']' || b == b')' {
                    bracket_depth += 1;
                } else if b == b'[' || b == b'(' {
                    bracket_depth -= 1;
                }
            }
            continue;
        }
        if trimmed.starts_with("///") && !trimmed.starts_with("////") {
            doc_lines.push(trimmed);
            continue;
        }
        if trimmed.starts_with("//") {
            continue;
        }
        if trimmed.starts_with("#[") {
            continue;
        }
        if trimmed.ends_with(")]") || trimmed.ends_with(']') {
            let mut opens = 0i32;
            let mut closes = 0i32;
            for b in trimmed.bytes() {
                if b == b'[' || b == b'(' {
                    opens += 1;
                } else if b == b']' || b == b')' {
                    closes += 1;
                }
            }
            if closes > opens {
                bracket_depth += closes - opens;
                continue;
            }
        }
        break;
    }
    doc_lines.reverse();
    let mut out = String::new();
    for line in doc_lines {
        out.push_str(line);
        out.push('\n');
    }
    out
}

fn valid_item_slice<'a>(src: &'a str, item: &Item) -> Option<&'a str> {
    let start = item.span.start as usize;
    let end = item.span.end as usize;
    let slice = src.get(start..end)?.trim();
    if slice.is_empty() {
        return None;
    }
    let first_word: String = slice
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect();
    let ok = matches!(
        first_word.as_str(),
        "pub"
            | "struct"
            | "enum"
            | "union"
            | "fn"
            | "const"
            | "static"
            | "trait"
            | "impl"
            | "type"
            | "mod"
            | "extern"
            | "unsafe"
            | "async"
    );
    if !ok {
        return None;
    }
    let expected_name = match &item.kind {
        ItemKind::Struct(s) => Some(s.name.as_str()),
        ItemKind::Enum(e) => Some(e.name.as_str()),
        ItemKind::Union(u) => Some(u.name.as_str()),
        ItemKind::Fn(f) => Some(f.name.as_str()),
        ItemKind::Static(s) => Some(s.name.as_str()),
        _ => None,
    };
    if let Some(nm) = expected_name
        && !slice.contains(nm)
    {
        return None;
    }
    Some(slice)
}

#[allow(clippy::too_many_arguments)]
fn try_collect_attr_item(
    fid: usize,
    owner: Option<&str>,
    idx: usize,
    item: &Item,
    src: &str,
    imported: &BTreeMap<String, (String, String)>,
    dep_map: &DepMap,
    attr_qual: &BTreeMap<(String, String), usize>,
    attr_short: &BTreeMap<String, usize>,
    ast_path: &[AstStep],
    out: &mut Vec<PendingCall>,
) -> bool {
    let mut matched: Option<(usize, usize)> = None;
    for (ai, attr) in item.attrs.iter().enumerate() {
        let eff_path = if attr.path.first().is_some_and(String::is_empty) {
            &attr.path[1..]
        } else {
            &attr.path[..]
        };
        if eff_path.len() >= 2 {
            let first = resolve_dep_alias(owner, &eff_path[0], dep_map);
            let last = eff_path.last().unwrap();
            if let Some(&eidx) = attr_qual.get(&(String::from(first), last.clone())) {
                matched = Some((ai, eidx));
                break;
            }
            for mid in eff_path[1..eff_path.len() - 1].iter().rev() {
                let eff_mid = resolve_dep_alias(owner, mid, dep_map);
                if let Some(&eidx) = attr_qual.get(&(String::from(eff_mid), last.clone())) {
                    matched = Some((ai, eidx));
                    break;
                }
            }
            if matched.is_some() {
                break;
            }
        } else if eff_path.len() == 1 {
            let name = &eff_path[0];
            if !BUILTIN_ATTRS.contains(&name.as_str()) {
                let eidx = imported
                    .get(name)
                    .and_then(|(src_crate, src_item)| {
                        let resolved = resolve_dep_alias(owner, src_crate, dep_map);
                        attr_qual
                            .get(&(String::from(resolved), src_item.clone()))
                            .copied()
                            .or_else(|| resolve_short_via_deps(owner, src_item, dep_map, attr_qual))
                            .or_else(|| attr_short.get(src_item).copied())
                    })
                    .or_else(|| resolve_short_via_deps(owner, name, dep_map, attr_qual))
                    .or_else(|| attr_short.get(name).copied());
                if let Some(eidx) = eidx {
                    matched = Some((ai, eidx));
                    break;
                }
            }
        }
    }
    if let Some((ai, eidx)) = matched {
        let synth_slice;
        let raw_slice = valid_item_slice(src, item);
        let body_slice_opt = match raw_slice {
            Some(vs) if !vs.contains("#[cfg(") => Some(vs),
            _ => {
                synth_slice = render_adt_for_derive(item);
                synth_slice.as_deref().or(raw_slice)
            }
        };
        if let Some(body_slice) = body_slice_opt {
            let attr_src = format_attr_args_inner(&item.attrs[ai].args);
            let has_doc_attr = item
                .attrs
                .iter()
                .any(|a| a.path.len() == 1 && a.path[0] == "doc");
            let mut item_src = if raw_slice.is_some() && !has_doc_attr {
                extract_preceding_doc_comments(src, item.span.start as usize)
            } else {
                String::new()
            };
            for (j, a) in item.attrs.iter().enumerate() {
                if j == ai {
                    continue;
                }
                if a.path.len() == 1 && (a.path[0] == "cfg" || a.path[0] == "cfg_attr") {
                    continue;
                }
                item_src.push_str(&format_outer_attr(a));
                item_src.push('\n');
            }
            item_src.push_str(body_slice);
            out.push(PendingCall {
                fid,
                ast_path: ast_path.to_vec(),
                item_idx: idx,
                entry_idx: eidx,
                attr_idx: Some(ai),
                attr_src,
                item_src,
                imported: imported.clone(),
            });
            return true;
        }
    }
    false
}

#[allow(clippy::too_many_arguments)]
fn collect_attr_calls_in_item_children(
    fid: usize,
    owner: Option<&str>,
    item: &Item,
    src: &str,
    imported: &BTreeMap<String, (String, String)>,
    dep_map: &DepMap,
    attr_qual: &BTreeMap<(String, String), usize>,
    attr_short: &BTreeMap<String, usize>,
    ast_path: &mut Vec<AstStep>,
    idx: usize,
    in_stmt: bool,
    out: &mut Vec<PendingCall>,
) {
    match &item.kind {
        ItemKind::Mod {
            items: Some(inner), ..
        } => {
            ast_path.push(if in_stmt {
                AstStep::StmtItem(idx)
            } else {
                AstStep::Mod(idx)
            });
            let mut sub_imp = imported.clone();
            sub_imp.extend(collect_imported_names(inner));
            collect_attr_calls(
                fid, owner, inner, src, &sub_imp, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
        }
        ItemKind::Const(c) => {
            ast_path.push(if in_stmt {
                AstStep::StmtItem(idx)
            } else {
                AstStep::Const(idx)
            });
            collect_attr_calls_in_expr(
                fid, owner, &c.init, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
        }
        ItemKind::Fn(f) => {
            if let Some(body) = &f.body {
                ast_path.push(if in_stmt {
                    AstStep::StmtItem(idx)
                } else {
                    AstStep::Fn(idx)
                });
                collect_attr_calls_in_block(
                    fid, owner, body, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
                );
                ast_path.pop();
            }
        }
        ItemKind::Impl(imp) => {
            ast_path.push(if in_stmt {
                AstStep::StmtItem(idx)
            } else {
                AstStep::Impl(idx)
            });
            collect_attr_calls(
                fid, owner, &imp.items, src, imported, dep_map, attr_qual, attr_short, ast_path,
                out,
            );
            ast_path.pop();
        }
        ItemKind::ExternBlock(eb) => {
            ast_path.push(if in_stmt {
                AstStep::StmtItem(idx)
            } else {
                AstStep::ExternBlock(idx)
            });
            collect_attr_calls(
                fid, owner, &eb.items, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
        }
        ItemKind::Trait(tr) if !in_stmt => {
            for (ti, titem) in tr.items.iter().enumerate() {
                if let TraitItem::Fn(f) = titem
                    && let Some(body) = &f.body
                {
                    ast_path.push(AstStep::TraitFn(idx, ti));
                    collect_attr_calls_in_block(
                        fid, owner, body, src, imported, dep_map, attr_qual, attr_short, ast_path,
                        out,
                    );
                    ast_path.pop();
                }
            }
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_attr_calls_in_block(
    fid: usize,
    owner: Option<&str>,
    block: &Block,
    src: &str,
    imported: &BTreeMap<String, (String, String)>,
    dep_map: &DepMap,
    attr_qual: &BTreeMap<(String, String), usize>,
    attr_short: &BTreeMap<String, usize>,
    ast_path: &mut Vec<AstStep>,
    out: &mut Vec<PendingCall>,
) {
    let local_imp = collect_imported_names_in_stmts(&block.stmts);
    let sub_imp_owned;
    let eff_imp = if local_imp.is_empty() {
        imported
    } else {
        let mut m = imported.clone();
        m.extend(local_imp);
        sub_imp_owned = m;
        &sub_imp_owned
    };
    for (si, st) in block.stmts.iter().enumerate() {
        match &st.kind {
            StmtKind::Item(item) => {
                if try_collect_attr_item(
                    fid, owner, si, item, src, eff_imp, dep_map, attr_qual, attr_short, ast_path,
                    out,
                ) {
                    continue;
                }
                collect_attr_calls_in_item_children(
                    fid, owner, item, src, eff_imp, dep_map, attr_qual, attr_short, ast_path, si,
                    true, out,
                );
            }
            StmtKind::Expr { expr, .. } => {
                ast_path.push(AstStep::StmtExpr(si));
                collect_attr_calls_in_expr(
                    fid, owner, expr, src, eff_imp, dep_map, attr_qual, attr_short, ast_path, out,
                );
                ast_path.pop();
            }
            StmtKind::Let { init, else_blk, .. } => {
                if let Some(ie) = init {
                    ast_path.push(AstStep::StmtLetInit(si));
                    collect_attr_calls_in_expr(
                        fid, owner, ie, src, eff_imp, dep_map, attr_qual, attr_short, ast_path, out,
                    );
                    ast_path.pop();
                }
                if let Some(eb) = else_blk {
                    ast_path.push(AstStep::StmtLetElse(si));
                    collect_attr_calls_in_block(
                        fid, owner, eb, src, eff_imp, dep_map, attr_qual, attr_short, ast_path, out,
                    );
                    ast_path.pop();
                }
            }
        }
    }
    if let Some(tail) = &block.tail {
        ast_path.push(AstStep::BlockTail);
        collect_attr_calls_in_expr(
            fid, owner, tail, src, eff_imp, dep_map, attr_qual, attr_short, ast_path, out,
        );
        ast_path.pop();
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_attr_calls_in_expr(
    fid: usize,
    owner: Option<&str>,
    expr: &Expr,
    src: &str,
    imported: &BTreeMap<String, (String, String)>,
    dep_map: &DepMap,
    attr_qual: &BTreeMap<(String, String), usize>,
    attr_short: &BTreeMap<String, usize>,
    ast_path: &mut Vec<AstStep>,
    out: &mut Vec<PendingCall>,
) {
    match &expr.kind {
        ExprKind::Block { block, .. } | ExprKind::ConstBlock(block) => {
            ast_path.push(AstStep::ExprBlock);
            collect_attr_calls_in_block(
                fid, owner, block, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
        }
        ExprKind::If {
            cond,
            then_blk,
            else_expr,
        } => {
            ast_path.push(AstStep::ExprIfCond);
            collect_attr_calls_in_expr(
                fid, owner, cond, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
            ast_path.push(AstStep::ExprIfThen);
            collect_attr_calls_in_block(
                fid, owner, then_blk, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
            if let Some(ee) = else_expr {
                ast_path.push(AstStep::ExprIfElse);
                collect_attr_calls_in_expr(
                    fid, owner, ee, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
                );
                ast_path.pop();
            }
        }
        ExprKind::IfLet {
            scrutinee,
            then_blk,
            else_expr,
            ..
        } => {
            ast_path.push(AstStep::ExprLetScrutinee);
            collect_attr_calls_in_expr(
                fid, owner, scrutinee, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
            ast_path.push(AstStep::ExprIfThen);
            collect_attr_calls_in_block(
                fid, owner, then_blk, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
            if let Some(ee) = else_expr {
                ast_path.push(AstStep::ExprIfElse);
                collect_attr_calls_in_expr(
                    fid, owner, ee, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
                );
                ast_path.pop();
            }
        }
        ExprKind::Match { scrutinee, arms } => {
            ast_path.push(AstStep::ExprMatchScrutinee);
            collect_attr_calls_in_expr(
                fid, owner, scrutinee, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
            for (ai, arm) in arms.iter().enumerate() {
                ast_path.push(AstStep::ExprMatchArm(ai));
                collect_attr_calls_in_expr(
                    fid, owner, &arm.body, src, imported, dep_map, attr_qual, attr_short, ast_path,
                    out,
                );
                ast_path.pop();
            }
        }
        ExprKind::Loop { body, .. }
        | ExprKind::While { body, .. }
        | ExprKind::WhileLet { body, .. }
        | ExprKind::For { body, .. } => {
            ast_path.push(AstStep::ExprLoopBody);
            collect_attr_calls_in_block(
                fid, owner, body, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
        }
        ExprKind::Call { args, .. } => {
            for (ai, a) in args.iter().enumerate() {
                ast_path.push(AstStep::ExprCallArg(ai));
                collect_attr_calls_in_expr(
                    fid, owner, a, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
                );
                ast_path.pop();
            }
        }
        ExprKind::MethodCall { receiver, args, .. } => {
            ast_path.push(AstStep::ExprMethodRecv);
            collect_attr_calls_in_expr(
                fid, owner, receiver, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
            for (ai, a) in args.iter().enumerate() {
                ast_path.push(AstStep::ExprMethodArg(ai));
                collect_attr_calls_in_expr(
                    fid, owner, a, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
                );
                ast_path.pop();
            }
        }
        ExprKind::Closure { body, .. } => {
            ast_path.push(AstStep::ExprClosureBody);
            collect_attr_calls_in_expr(
                fid, owner, body, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
        }
        ExprKind::Async { body, .. } => {
            ast_path.push(AstStep::ExprAsyncBody);
            collect_attr_calls_in_block(
                fid, owner, body, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
        }
        ExprKind::Unary { expr: inner, .. }
        | ExprKind::Try(inner)
        | ExprKind::Cast { expr: inner, .. } => {
            ast_path.push(AstStep::ExprUnary);
            collect_attr_calls_in_expr(
                fid, owner, inner, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
        }
        ExprKind::Field { base, .. } => {
            ast_path.push(AstStep::ExprFieldBase);
            collect_attr_calls_in_expr(
                fid, owner, base, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
        }
        ExprKind::Binary { lhs, rhs, .. } => {
            ast_path.push(AstStep::ExprBinaryLhs);
            collect_attr_calls_in_expr(
                fid, owner, lhs, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
            ast_path.push(AstStep::ExprBinaryRhs);
            collect_attr_calls_in_expr(
                fid, owner, rhs, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
        }
        ExprKind::Tuple(elems) => {
            for (ei, el) in elems.iter().enumerate() {
                ast_path.push(AstStep::ExprTupleElem(ei));
                collect_attr_calls_in_expr(
                    fid, owner, el, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
                );
                ast_path.pop();
            }
        }
        ExprKind::Array(elems) => {
            for (ei, el) in elems.iter().enumerate() {
                ast_path.push(AstStep::ExprArrayElem(ei));
                collect_attr_calls_in_expr(
                    fid, owner, el, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
                );
                ast_path.pop();
            }
        }
        ExprKind::Return { value: Some(v) } => {
            ast_path.push(AstStep::ExprReturnVal);
            collect_attr_calls_in_expr(
                fid, owner, v, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
        }
        ExprKind::Break { value: Some(v), .. } => {
            ast_path.push(AstStep::ExprBreakVal);
            collect_attr_calls_in_expr(
                fid, owner, v, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
        }
        ExprKind::Let { scrutinee, .. } => {
            ast_path.push(AstStep::ExprLetScrutinee);
            collect_attr_calls_in_expr(
                fid, owner, scrutinee, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
        }
        ExprKind::Assign { rhs, .. } | ExprKind::CompoundAssign { rhs, .. } => {
            ast_path.push(AstStep::ExprAssignRhs);
            collect_attr_calls_in_expr(
                fid, owner, rhs, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_attr_calls(
    fid: usize,
    owner: Option<&str>,
    items: &[Item],
    src: &str,
    imported: &BTreeMap<String, (String, String)>,
    dep_map: &DepMap,
    attr_qual: &BTreeMap<(String, String), usize>,
    attr_short: &BTreeMap<String, usize>,
    ast_path: &mut Vec<AstStep>,
    out: &mut Vec<PendingCall>,
) {
    for (idx, item) in items.iter().enumerate() {
        if try_collect_attr_item(
            fid, owner, idx, item, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
        ) {
            continue;
        }
        collect_attr_calls_in_item_children(
            fid, owner, item, src, imported, dep_map, attr_qual, attr_short, ast_path, idx, false,
            out,
        );
    }
}

#[allow(clippy::too_many_arguments)]
fn try_collect_derive_item(
    fid: usize,
    owner: Option<&str>,
    idx: usize,
    item: &Item,
    src: &str,
    pass1_slices: &BTreeMap<(usize, Vec<AstStep>, String), String>,
    imported: &BTreeMap<String, (String, String)>,
    dep_map: &DepMap,
    derive_qual: &BTreeMap<(String, String), usize>,
    derive_short: &BTreeMap<String, usize>,
    ast_path: &[AstStep],
    out: &mut Vec<PendingCall>,
) {
    let override_slice = item_type_name(item)
        .and_then(|nm| pass1_slices.get(&(fid, ast_path.to_vec(), String::from(nm))))
        .map(String::as_str);
    let synth_slice;
    let mut used_src_slice = false;
    let body_slice_opt = if let Some(ov) = override_slice {
        Some(ov)
    } else if let Some(vs) = valid_item_slice(src, item)
        && !vs.contains("#[cfg(")
    {
        used_src_slice = true;
        Some(vs)
    } else {
        synth_slice = render_adt_for_derive(item);
        synth_slice.as_deref().or_else(|| {
            let vs = valid_item_slice(src, item);
            if vs.is_some() {
                used_src_slice = true;
            }
            vs
        })
    };
    if matches!(
        item.kind,
        ItemKind::Struct(_) | ItemKind::Enum(_) | ItemKind::Union(_)
    ) && let Some(body_slice) = body_slice_opt
    {
        let mut matched_entries: Vec<usize> = Vec::new();
        for attr in &item.attrs {
            if attr.path.len() == 1
                && attr.path[0] == "derive"
                && let AttrArgs::List(metas) = &attr.args
            {
                for m in metas {
                    let AttrMeta::Word(w) = m else {
                        continue;
                    };
                    let segs: Vec<&str> = w.trim_start_matches("::").split("::").collect();
                    let last = *segs.last().unwrap_or(&"");
                    if BUILTIN_DERIVES.contains(&last) {
                        continue;
                    }
                    let eidx = if segs.len() >= 2 {
                        let first = resolve_dep_alias(owner, segs[0], dep_map);
                        derive_qual
                            .get(&(String::from(first), String::from(last)))
                            .copied()
                            .or_else(|| derive_short.get(last).copied())
                    } else if let Some((src_crate, src_item)) = imported.get(last) {
                        let resolved = resolve_dep_alias(owner, src_crate, dep_map);
                        derive_qual
                            .get(&(String::from(resolved), src_item.clone()))
                            .copied()
                            .or_else(|| {
                                resolve_short_via_deps(owner, src_item, dep_map, derive_qual)
                            })
                            .or_else(|| derive_short.get(src_item).copied())
                            .or_else(|| resolve_short_via_deps(owner, last, dep_map, derive_qual))
                            .or_else(|| derive_short.get(last).copied())
                    } else {
                        resolve_short_via_deps(owner, last, dep_map, derive_qual)
                            .or_else(|| derive_short.get(last).copied())
                    };
                    if let Some(ei) = eidx
                        && !matched_entries.contains(&ei)
                    {
                        matched_entries.push(ei);
                    }
                }
            }
        }
        if !matched_entries.is_empty() {
            let has_doc_attr = item
                .attrs
                .iter()
                .any(|a| a.path.len() == 1 && a.path[0] == "doc");
            let mut item_src = if used_src_slice && !has_doc_attr {
                extract_preceding_doc_comments(src, item.span.start as usize)
            } else {
                String::new()
            };
            for a in &item.attrs {
                if (a.path.len() == 1 && (a.path[0] == "cfg" || a.path[0] == "cfg_attr"))
                    || a.path.last().map(String::as_str) == Some("derive")
                {
                    continue;
                }
                item_src.push_str(&format_outer_attr(a));
                item_src.push('\n');
            }
            item_src.push_str(body_slice);
            for ei in matched_entries {
                out.push(PendingCall {
                    fid,
                    ast_path: ast_path.to_vec(),
                    item_idx: idx,
                    entry_idx: ei,
                    attr_idx: None,
                    attr_src: String::new(),
                    item_src: item_src.clone(),
                    imported: imported.clone(),
                });
            }
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_derive_calls_in_item_children(
    fid: usize,
    owner: Option<&str>,
    item: &Item,
    src: &str,
    pass1_slices: &BTreeMap<(usize, Vec<AstStep>, String), String>,
    imported: &BTreeMap<String, (String, String)>,
    dep_map: &DepMap,
    derive_qual: &BTreeMap<(String, String), usize>,
    derive_short: &BTreeMap<String, usize>,
    ast_path: &mut Vec<AstStep>,
    idx: usize,
    in_stmt: bool,
    out: &mut Vec<PendingCall>,
) {
    match &item.kind {
        ItemKind::Mod {
            items: Some(inner), ..
        } => {
            ast_path.push(if in_stmt {
                AstStep::StmtItem(idx)
            } else {
                AstStep::Mod(idx)
            });
            let mut sub_imp = imported.clone();
            sub_imp.extend(collect_imported_names(inner));
            collect_derive_calls(
                fid,
                owner,
                inner,
                src,
                pass1_slices,
                &sub_imp,
                dep_map,
                derive_qual,
                derive_short,
                ast_path,
                out,
            );
            ast_path.pop();
        }
        ItemKind::Const(c) => {
            ast_path.push(if in_stmt {
                AstStep::StmtItem(idx)
            } else {
                AstStep::Const(idx)
            });
            collect_derive_calls_in_expr(
                fid,
                owner,
                &c.init,
                src,
                pass1_slices,
                imported,
                dep_map,
                derive_qual,
                derive_short,
                ast_path,
                out,
            );
            ast_path.pop();
        }
        ItemKind::Fn(f) => {
            if let Some(body) = &f.body {
                ast_path.push(if in_stmt {
                    AstStep::StmtItem(idx)
                } else {
                    AstStep::Fn(idx)
                });
                collect_derive_calls_in_block(
                    fid,
                    owner,
                    body,
                    src,
                    pass1_slices,
                    imported,
                    dep_map,
                    derive_qual,
                    derive_short,
                    ast_path,
                    out,
                );
                ast_path.pop();
            }
        }
        ItemKind::Impl(imp) => {
            ast_path.push(if in_stmt {
                AstStep::StmtItem(idx)
            } else {
                AstStep::Impl(idx)
            });
            collect_derive_calls(
                fid,
                owner,
                &imp.items,
                src,
                pass1_slices,
                imported,
                dep_map,
                derive_qual,
                derive_short,
                ast_path,
                out,
            );
            ast_path.pop();
        }
        ItemKind::Trait(tr) if !in_stmt => {
            for (ti, titem) in tr.items.iter().enumerate() {
                if let TraitItem::Fn(f) = titem
                    && let Some(body) = &f.body
                {
                    ast_path.push(AstStep::TraitFn(idx, ti));
                    collect_derive_calls_in_block(
                        fid,
                        owner,
                        body,
                        src,
                        pass1_slices,
                        imported,
                        dep_map,
                        derive_qual,
                        derive_short,
                        ast_path,
                        out,
                    );
                    ast_path.pop();
                }
            }
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_derive_calls_in_block(
    fid: usize,
    owner: Option<&str>,
    block: &Block,
    src: &str,
    pass1_slices: &BTreeMap<(usize, Vec<AstStep>, String), String>,
    imported: &BTreeMap<String, (String, String)>,
    dep_map: &DepMap,
    derive_qual: &BTreeMap<(String, String), usize>,
    derive_short: &BTreeMap<String, usize>,
    ast_path: &mut Vec<AstStep>,
    out: &mut Vec<PendingCall>,
) {
    let local_imp = collect_imported_names_in_stmts(&block.stmts);
    let sub_imp_owned;
    let eff_imp = if local_imp.is_empty() {
        imported
    } else {
        let mut m = imported.clone();
        m.extend(local_imp);
        sub_imp_owned = m;
        &sub_imp_owned
    };
    for (si, st) in block.stmts.iter().enumerate() {
        match &st.kind {
            StmtKind::Item(item) => {
                try_collect_derive_item(
                    fid,
                    owner,
                    si,
                    item,
                    src,
                    pass1_slices,
                    eff_imp,
                    dep_map,
                    derive_qual,
                    derive_short,
                    ast_path,
                    out,
                );
                collect_derive_calls_in_item_children(
                    fid,
                    owner,
                    item,
                    src,
                    pass1_slices,
                    eff_imp,
                    dep_map,
                    derive_qual,
                    derive_short,
                    ast_path,
                    si,
                    true,
                    out,
                );
            }
            StmtKind::Expr { expr, .. } => {
                ast_path.push(AstStep::StmtExpr(si));
                collect_derive_calls_in_expr(
                    fid,
                    owner,
                    expr,
                    src,
                    pass1_slices,
                    eff_imp,
                    dep_map,
                    derive_qual,
                    derive_short,
                    ast_path,
                    out,
                );
                ast_path.pop();
            }
            StmtKind::Let { init, else_blk, .. } => {
                if let Some(ie) = init {
                    ast_path.push(AstStep::StmtLetInit(si));
                    collect_derive_calls_in_expr(
                        fid,
                        owner,
                        ie,
                        src,
                        pass1_slices,
                        eff_imp,
                        dep_map,
                        derive_qual,
                        derive_short,
                        ast_path,
                        out,
                    );
                    ast_path.pop();
                }
                if let Some(eb) = else_blk {
                    ast_path.push(AstStep::StmtLetElse(si));
                    collect_derive_calls_in_block(
                        fid,
                        owner,
                        eb,
                        src,
                        pass1_slices,
                        eff_imp,
                        dep_map,
                        derive_qual,
                        derive_short,
                        ast_path,
                        out,
                    );
                    ast_path.pop();
                }
            }
        }
    }
    if let Some(tail) = &block.tail {
        ast_path.push(AstStep::BlockTail);
        collect_derive_calls_in_expr(
            fid,
            owner,
            tail,
            src,
            pass1_slices,
            eff_imp,
            dep_map,
            derive_qual,
            derive_short,
            ast_path,
            out,
        );
        ast_path.pop();
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_derive_calls_in_expr(
    fid: usize,
    owner: Option<&str>,
    expr: &Expr,
    src: &str,
    pass1_slices: &BTreeMap<(usize, Vec<AstStep>, String), String>,
    imported: &BTreeMap<String, (String, String)>,
    dep_map: &DepMap,
    derive_qual: &BTreeMap<(String, String), usize>,
    derive_short: &BTreeMap<String, usize>,
    ast_path: &mut Vec<AstStep>,
    out: &mut Vec<PendingCall>,
) {
    match &expr.kind {
        ExprKind::Block { block, .. } | ExprKind::ConstBlock(block) => {
            ast_path.push(AstStep::ExprBlock);
            collect_derive_calls_in_block(
                fid,
                owner,
                block,
                src,
                pass1_slices,
                imported,
                dep_map,
                derive_qual,
                derive_short,
                ast_path,
                out,
            );
            ast_path.pop();
        }
        ExprKind::If {
            cond,
            then_blk,
            else_expr,
        } => {
            ast_path.push(AstStep::ExprIfCond);
            collect_derive_calls_in_expr(
                fid,
                owner,
                cond,
                src,
                pass1_slices,
                imported,
                dep_map,
                derive_qual,
                derive_short,
                ast_path,
                out,
            );
            ast_path.pop();
            ast_path.push(AstStep::ExprIfThen);
            collect_derive_calls_in_block(
                fid,
                owner,
                then_blk,
                src,
                pass1_slices,
                imported,
                dep_map,
                derive_qual,
                derive_short,
                ast_path,
                out,
            );
            ast_path.pop();
            if let Some(ee) = else_expr {
                ast_path.push(AstStep::ExprIfElse);
                collect_derive_calls_in_expr(
                    fid,
                    owner,
                    ee,
                    src,
                    pass1_slices,
                    imported,
                    dep_map,
                    derive_qual,
                    derive_short,
                    ast_path,
                    out,
                );
                ast_path.pop();
            }
        }
        ExprKind::IfLet {
            scrutinee,
            then_blk,
            else_expr,
            ..
        } => {
            ast_path.push(AstStep::ExprLetScrutinee);
            collect_derive_calls_in_expr(
                fid,
                owner,
                scrutinee,
                src,
                pass1_slices,
                imported,
                dep_map,
                derive_qual,
                derive_short,
                ast_path,
                out,
            );
            ast_path.pop();
            ast_path.push(AstStep::ExprIfThen);
            collect_derive_calls_in_block(
                fid,
                owner,
                then_blk,
                src,
                pass1_slices,
                imported,
                dep_map,
                derive_qual,
                derive_short,
                ast_path,
                out,
            );
            ast_path.pop();
            if let Some(ee) = else_expr {
                ast_path.push(AstStep::ExprIfElse);
                collect_derive_calls_in_expr(
                    fid,
                    owner,
                    ee,
                    src,
                    pass1_slices,
                    imported,
                    dep_map,
                    derive_qual,
                    derive_short,
                    ast_path,
                    out,
                );
                ast_path.pop();
            }
        }
        ExprKind::Match { scrutinee, arms } => {
            ast_path.push(AstStep::ExprMatchScrutinee);
            collect_derive_calls_in_expr(
                fid,
                owner,
                scrutinee,
                src,
                pass1_slices,
                imported,
                dep_map,
                derive_qual,
                derive_short,
                ast_path,
                out,
            );
            ast_path.pop();
            for (ai, arm) in arms.iter().enumerate() {
                ast_path.push(AstStep::ExprMatchArm(ai));
                collect_derive_calls_in_expr(
                    fid,
                    owner,
                    &arm.body,
                    src,
                    pass1_slices,
                    imported,
                    dep_map,
                    derive_qual,
                    derive_short,
                    ast_path,
                    out,
                );
                ast_path.pop();
            }
        }
        ExprKind::Loop { body, .. }
        | ExprKind::While { body, .. }
        | ExprKind::WhileLet { body, .. }
        | ExprKind::For { body, .. } => {
            ast_path.push(AstStep::ExprLoopBody);
            collect_derive_calls_in_block(
                fid,
                owner,
                body,
                src,
                pass1_slices,
                imported,
                dep_map,
                derive_qual,
                derive_short,
                ast_path,
                out,
            );
            ast_path.pop();
        }
        ExprKind::Call { args, .. } => {
            for (ai, a) in args.iter().enumerate() {
                ast_path.push(AstStep::ExprCallArg(ai));
                collect_derive_calls_in_expr(
                    fid,
                    owner,
                    a,
                    src,
                    pass1_slices,
                    imported,
                    dep_map,
                    derive_qual,
                    derive_short,
                    ast_path,
                    out,
                );
                ast_path.pop();
            }
        }
        ExprKind::MethodCall { receiver, args, .. } => {
            ast_path.push(AstStep::ExprMethodRecv);
            collect_derive_calls_in_expr(
                fid,
                owner,
                receiver,
                src,
                pass1_slices,
                imported,
                dep_map,
                derive_qual,
                derive_short,
                ast_path,
                out,
            );
            ast_path.pop();
            for (ai, a) in args.iter().enumerate() {
                ast_path.push(AstStep::ExprMethodArg(ai));
                collect_derive_calls_in_expr(
                    fid,
                    owner,
                    a,
                    src,
                    pass1_slices,
                    imported,
                    dep_map,
                    derive_qual,
                    derive_short,
                    ast_path,
                    out,
                );
                ast_path.pop();
            }
        }
        ExprKind::Closure { body, .. } => {
            ast_path.push(AstStep::ExprClosureBody);
            collect_derive_calls_in_expr(
                fid,
                owner,
                body,
                src,
                pass1_slices,
                imported,
                dep_map,
                derive_qual,
                derive_short,
                ast_path,
                out,
            );
            ast_path.pop();
        }
        ExprKind::Async { body, .. } => {
            ast_path.push(AstStep::ExprAsyncBody);
            collect_derive_calls_in_block(
                fid,
                owner,
                body,
                src,
                pass1_slices,
                imported,
                dep_map,
                derive_qual,
                derive_short,
                ast_path,
                out,
            );
            ast_path.pop();
        }
        ExprKind::Unary { expr: inner, .. }
        | ExprKind::Try(inner)
        | ExprKind::Cast { expr: inner, .. } => {
            ast_path.push(AstStep::ExprUnary);
            collect_derive_calls_in_expr(
                fid,
                owner,
                inner,
                src,
                pass1_slices,
                imported,
                dep_map,
                derive_qual,
                derive_short,
                ast_path,
                out,
            );
            ast_path.pop();
        }
        ExprKind::Field { base, .. } => {
            ast_path.push(AstStep::ExprFieldBase);
            collect_derive_calls_in_expr(
                fid,
                owner,
                base,
                src,
                pass1_slices,
                imported,
                dep_map,
                derive_qual,
                derive_short,
                ast_path,
                out,
            );
            ast_path.pop();
        }
        ExprKind::Binary { lhs, rhs, .. } => {
            ast_path.push(AstStep::ExprBinaryLhs);
            collect_derive_calls_in_expr(
                fid,
                owner,
                lhs,
                src,
                pass1_slices,
                imported,
                dep_map,
                derive_qual,
                derive_short,
                ast_path,
                out,
            );
            ast_path.pop();
            ast_path.push(AstStep::ExprBinaryRhs);
            collect_derive_calls_in_expr(
                fid,
                owner,
                rhs,
                src,
                pass1_slices,
                imported,
                dep_map,
                derive_qual,
                derive_short,
                ast_path,
                out,
            );
            ast_path.pop();
        }
        ExprKind::Tuple(elems) => {
            for (ei, el) in elems.iter().enumerate() {
                ast_path.push(AstStep::ExprTupleElem(ei));
                collect_derive_calls_in_expr(
                    fid,
                    owner,
                    el,
                    src,
                    pass1_slices,
                    imported,
                    dep_map,
                    derive_qual,
                    derive_short,
                    ast_path,
                    out,
                );
                ast_path.pop();
            }
        }
        ExprKind::Array(elems) => {
            for (ei, el) in elems.iter().enumerate() {
                ast_path.push(AstStep::ExprArrayElem(ei));
                collect_derive_calls_in_expr(
                    fid,
                    owner,
                    el,
                    src,
                    pass1_slices,
                    imported,
                    dep_map,
                    derive_qual,
                    derive_short,
                    ast_path,
                    out,
                );
                ast_path.pop();
            }
        }
        ExprKind::Return { value: Some(v) } => {
            ast_path.push(AstStep::ExprReturnVal);
            collect_derive_calls_in_expr(
                fid,
                owner,
                v,
                src,
                pass1_slices,
                imported,
                dep_map,
                derive_qual,
                derive_short,
                ast_path,
                out,
            );
            ast_path.pop();
        }
        ExprKind::Break { value: Some(v), .. } => {
            ast_path.push(AstStep::ExprBreakVal);
            collect_derive_calls_in_expr(
                fid,
                owner,
                v,
                src,
                pass1_slices,
                imported,
                dep_map,
                derive_qual,
                derive_short,
                ast_path,
                out,
            );
            ast_path.pop();
        }
        ExprKind::Let { scrutinee, .. } => {
            ast_path.push(AstStep::ExprLetScrutinee);
            collect_derive_calls_in_expr(
                fid,
                owner,
                scrutinee,
                src,
                pass1_slices,
                imported,
                dep_map,
                derive_qual,
                derive_short,
                ast_path,
                out,
            );
            ast_path.pop();
        }
        ExprKind::Assign { rhs, .. } | ExprKind::CompoundAssign { rhs, .. } => {
            ast_path.push(AstStep::ExprAssignRhs);
            collect_derive_calls_in_expr(
                fid,
                owner,
                rhs,
                src,
                pass1_slices,
                imported,
                dep_map,
                derive_qual,
                derive_short,
                ast_path,
                out,
            );
            ast_path.pop();
        }
        _ => {}
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_derive_calls(
    fid: usize,
    owner: Option<&str>,
    items: &[Item],
    src: &str,
    pass1_slices: &BTreeMap<(usize, Vec<AstStep>, String), String>,
    imported: &BTreeMap<String, (String, String)>,
    dep_map: &DepMap,
    derive_qual: &BTreeMap<(String, String), usize>,
    derive_short: &BTreeMap<String, usize>,
    ast_path: &mut Vec<AstStep>,
    out: &mut Vec<PendingCall>,
) {
    for (idx, item) in items.iter().enumerate() {
        try_collect_derive_item(
            fid,
            owner,
            idx,
            item,
            src,
            pass1_slices,
            imported,
            dep_map,
            derive_qual,
            derive_short,
            ast_path,
            out,
        );
        collect_derive_calls_in_item_children(
            fid,
            owner,
            item,
            src,
            pass1_slices,
            imported,
            dep_map,
            derive_qual,
            derive_short,
            ast_path,
            idx,
            false,
            out,
        );
    }
}

fn render_adt_for_derive(item: &Item) -> Option<String> {
    use badc::rust::ast::{BinOpKind, GenericParam, UnaryOp};
    fn fmt_ident(s: &str) -> String {
        let is_kw = matches!(
            s,
            "as" | "async"
                | "await"
                | "break"
                | "const"
                | "continue"
                | "dyn"
                | "else"
                | "enum"
                | "extern"
                | "false"
                | "fn"
                | "for"
                | "if"
                | "impl"
                | "in"
                | "let"
                | "loop"
                | "match"
                | "mod"
                | "move"
                | "mut"
                | "pub"
                | "ref"
                | "return"
                | "static"
                | "struct"
                | "trait"
                | "true"
                | "type"
                | "unsafe"
                | "use"
                | "where"
                | "while"
                | "abstract"
                | "become"
                | "box"
                | "do"
                | "final"
                | "macro"
                | "override"
                | "priv"
                | "try"
                | "typeof"
                | "unsized"
                | "virtual"
                | "yield"
                | "gen"
        );
        if is_kw {
            format!("r#{s}")
        } else {
            String::from(s)
        }
    }
    fn fmt_vis(v: Vis) -> &'static str {
        match v {
            Vis::Private => "",
            Vis::Pub => "pub ",
            Vis::PubCrate => "pub(crate) ",
            Vis::PubSuper => "pub(super) ",
        }
    }
    fn fmt_expr(e: &Expr) -> String {
        match &e.kind {
            ExprKind::IntLit { value, .. } => format!("{value}"),
            ExprKind::FloatLit { value, .. } => format!("{value:?}"),
            ExprKind::BoolLit(b) => String::from(if *b { "true" } else { "false" }),
            ExprKind::CharLit(c) => format!("{c:?}"),
            ExprKind::ByteLit(b) => format!("{b}u8"),
            ExprKind::StrLit(s) => escape_rust_str(s),
            ExprKind::ByteStrLit(bs) => {
                let mut out = String::from("b\"");
                for &b in bs {
                    out.push_str(&format!("\\x{b:02x}"));
                }
                out.push('"');
                out
            }
            ExprKind::Path {
                segs,
                parent_ty_args,
                ty_args,
            } => {
                let mut s = if !parent_ty_args.is_empty() && segs.len() >= 2 {
                    let mut p = segs[..segs.len() - 1].join("::");
                    p.push_str("::<");
                    for (i, a) in parent_ty_args.iter().enumerate() {
                        if i > 0 {
                            p.push_str(", ");
                        }
                        p.push_str(&fmt_garg(a));
                    }
                    p.push_str(">::");
                    p.push_str(segs.last().unwrap());
                    p
                } else {
                    segs.join("::")
                };
                if !ty_args.is_empty() {
                    s.push_str("::<");
                    for (i, a) in ty_args.iter().enumerate() {
                        if i > 0 {
                            s.push_str(", ");
                        }
                        s.push_str(&fmt_garg(a));
                    }
                    s.push('>');
                }
                s
            }
            ExprKind::QualifiedPath {
                self_ty,
                trait_path,
                trait_args,
                item,
                ty_args,
            } => {
                let mut s = format!("<{}", fmt_ty(self_ty));
                if let Some(tp) = trait_path {
                    s.push_str(" as ");
                    s.push_str(&tp.join("::"));
                    if !trait_args.is_empty() {
                        s.push('<');
                        for (i, a) in trait_args.iter().enumerate() {
                            if i > 0 {
                                s.push_str(", ");
                            }
                            s.push_str(&fmt_garg(a));
                        }
                        s.push('>');
                    }
                }
                s.push_str(">::");
                s.push_str(item);
                if !ty_args.is_empty() {
                    s.push_str("::<");
                    for (i, a) in ty_args.iter().enumerate() {
                        if i > 0 {
                            s.push_str(", ");
                        }
                        s.push_str(&fmt_garg(a));
                    }
                    s.push('>');
                }
                s
            }
            ExprKind::Call { callee, args } => {
                let mut s = format!("{}(", fmt_expr(callee));
                for (i, a) in args.iter().enumerate() {
                    if i > 0 {
                        s.push_str(", ");
                    }
                    s.push_str(&fmt_expr(a));
                }
                s.push(')');
                s
            }
            ExprKind::MethodCall {
                receiver,
                method,
                ty_args,
                args,
            } => {
                let mut s = format!("{}.{method}", fmt_expr(receiver));
                if !ty_args.is_empty() {
                    s.push_str("::<");
                    for (i, a) in ty_args.iter().enumerate() {
                        if i > 0 {
                            s.push_str(", ");
                        }
                        s.push_str(&fmt_garg(a));
                    }
                    s.push('>');
                }
                s.push('(');
                for (i, a) in args.iter().enumerate() {
                    if i > 0 {
                        s.push_str(", ");
                    }
                    s.push_str(&fmt_expr(a));
                }
                s.push(')');
                s
            }
            ExprKind::Unary { op, expr } => match op {
                UnaryOp::Neg => format!("-{}", fmt_expr(expr)),
                UnaryOp::Not => format!("!{}", fmt_expr(expr)),
                UnaryOp::Deref => format!("*{}", fmt_expr(expr)),
                UnaryOp::AddrOf => format!("&{}", fmt_expr(expr)),
                UnaryOp::AddrOfMut => format!("&mut {}", fmt_expr(expr)),
                UnaryOp::RawAddrOfConst => format!("&raw const {}", fmt_expr(expr)),
                UnaryOp::RawAddrOfMut => format!("&raw mut {}", fmt_expr(expr)),
            },
            ExprKind::Binary { op, lhs, rhs } => {
                let sym = match op {
                    BinOpKind::Add => "+",
                    BinOpKind::Sub => "-",
                    BinOpKind::Mul => "*",
                    BinOpKind::Div => "/",
                    BinOpKind::Rem => "%",
                    BinOpKind::Shl => "<<",
                    BinOpKind::Shr => ">>",
                    BinOpKind::BitOr => "|",
                    BinOpKind::BitAnd => "&",
                    BinOpKind::BitXor => "^",
                    _ => "+",
                };
                format!("({} {sym} {})", fmt_expr(lhs), fmt_expr(rhs))
            }
            ExprKind::Cast { expr, ty } => format!("({} as {})", fmt_expr(expr), fmt_ty(ty)),
            ExprKind::Field { base, field } => match field {
                FieldName::Named(n) => format!("{}.{n}", fmt_expr(base)),
                FieldName::Index(i) => format!("{}.{i}", fmt_expr(base)),
            },
            ExprKind::Tuple(es) => {
                let mut s = String::from("(");
                for (i, x) in es.iter().enumerate() {
                    if i > 0 {
                        s.push_str(", ");
                    }
                    s.push_str(&fmt_expr(x));
                }
                if es.len() == 1 {
                    s.push(',');
                }
                s.push(')');
                s
            }
            ExprKind::Array(es) => {
                let mut s = String::from("[");
                for (i, x) in es.iter().enumerate() {
                    if i > 0 {
                        s.push_str(", ");
                    }
                    s.push_str(&fmt_expr(x));
                }
                s.push(']');
                s
            }
            ExprKind::ArrayRepeat { value, count } => {
                format!("[{}; {}]", fmt_expr(value), fmt_expr(count))
            }
            ExprKind::Range {
                start,
                end,
                inclusive,
            } => {
                let mut s = String::new();
                if let Some(st) = start {
                    s.push_str(&fmt_expr(st));
                }
                s.push_str(if *inclusive { "..=" } else { ".." });
                if let Some(en) = end {
                    s.push_str(&fmt_expr(en));
                }
                s
            }
            ExprKind::StructLit {
                path,
                ty_args,
                fields,
                base,
            } => {
                let mut s = path.join("::");
                if !ty_args.is_empty() {
                    s.push_str("::<");
                    for (i, a) in ty_args.iter().enumerate() {
                        if i > 0 {
                            s.push_str(", ");
                        }
                        s.push_str(&fmt_garg(a));
                    }
                    s.push('>');
                }
                s.push_str(" { ");
                for (i, (fnm, fe)) in fields.iter().enumerate() {
                    if i > 0 {
                        s.push_str(", ");
                    }
                    s.push_str(&format!("{fnm}: {}", fmt_expr(fe)));
                }
                if let Some(b) = base {
                    if !fields.is_empty() {
                        s.push_str(", ");
                    }
                    s.push_str(&format!("..{}", fmt_expr(b)));
                }
                s.push_str(" }");
                s
            }
            ExprKind::Block { block, .. } | ExprKind::ConstBlock(block)
                if block.stmts.is_empty() && block.tail.is_some() =>
            {
                format!("{{ {} }}", fmt_expr(block.tail.as_deref().unwrap()))
            }
            _ => String::from("0"),
        }
    }
    fn fmt_garg(ga: &GenericArg) -> String {
        match ga {
            GenericArg::Type(t) => fmt_ty(t),
            GenericArg::Const(e) => fmt_expr(e),
        }
    }
    fn fmt_ty(ty: &TypeExpr) -> String {
        match &ty.kind {
            TypeExprKind::Path { segs, args } => {
                let mut s = segs.join("::");
                if !args.is_empty() {
                    s.push('<');
                    for (i, a) in args.iter().enumerate() {
                        if i > 0 {
                            s.push_str(", ");
                        }
                        s.push_str(&fmt_garg(a));
                    }
                    s.push('>');
                }
                s
            }
            TypeExprKind::Qualified {
                self_ty,
                trait_path,
                trait_args,
                assoc,
                args,
            } => {
                let mut s = format!("<{}", fmt_ty(self_ty));
                if let Some(tp) = trait_path {
                    s.push_str(" as ");
                    s.push_str(&tp.join("::"));
                    if !trait_args.is_empty() {
                        s.push('<');
                        for (i, a) in trait_args.iter().enumerate() {
                            if i > 0 {
                                s.push_str(", ");
                            }
                            s.push_str(&fmt_garg(a));
                        }
                        s.push('>');
                    }
                }
                s.push_str(">::");
                s.push_str(assoc);
                if !args.is_empty() {
                    s.push('<');
                    for (i, a) in args.iter().enumerate() {
                        if i > 0 {
                            s.push_str(", ");
                        }
                        s.push_str(&fmt_garg(a));
                    }
                    s.push('>');
                }
                s
            }
            TypeExprKind::Tuple(es) => {
                let mut s = String::from("(");
                for (i, e) in es.iter().enumerate() {
                    if i > 0 {
                        s.push_str(", ");
                    }
                    s.push_str(&fmt_ty(e));
                }
                if es.len() == 1 {
                    s.push(',');
                }
                s.push(')');
                s
            }
            TypeExprKind::Array(elem, len) => format!("[{}; {}]", fmt_ty(elem), fmt_expr(len)),
            TypeExprKind::Slice(elem) => format!("[{}]", fmt_ty(elem)),
            TypeExprKind::Ptr { mutable, inner } => {
                if *mutable {
                    format!("*mut {}", fmt_ty(inner))
                } else {
                    format!("*const {}", fmt_ty(inner))
                }
            }
            TypeExprKind::Ref { mutable, inner } => {
                let inner_s = fmt_ty(inner);
                let wrap = matches!(inner.kind, TypeExprKind::DynTrait { .. });
                match (*mutable, wrap) {
                    (true, true) => format!("&mut ({inner_s})"),
                    (true, false) => format!("&mut {inner_s}"),
                    (false, true) => format!("&({inner_s})"),
                    (false, false) => format!("&{inner_s}"),
                }
            }
            TypeExprKind::DynTrait {
                path,
                args,
                assoc_bindings,
                ..
            } => {
                let mut s = format!("dyn {}", path.join("::"));
                if !args.is_empty() || !assoc_bindings.is_empty() {
                    let mut parts: Vec<String> = args.iter().map(fmt_garg).collect();
                    for (aname, ate) in assoc_bindings {
                        parts.push(format!("{aname} = {}", fmt_ty(ate)));
                    }
                    s.push('<');
                    s.push_str(&parts.join(", "));
                    s.push('>');
                }
                s
            }
            TypeExprKind::FnPtr {
                params, ret, abi, ..
            } => {
                let mut s = String::new();
                if let Some(a) = abi {
                    s.push_str(&format!("extern {} ", escape_rust_str(a)));
                }
                s.push_str("fn(");
                for (i, p) in params.iter().enumerate() {
                    if i > 0 {
                        s.push_str(", ");
                    }
                    s.push_str(&fmt_ty(p));
                }
                s.push(')');
                if let Some(r) = ret {
                    s.push_str(" -> ");
                    s.push_str(&fmt_ty(r));
                }
                s
            }
            TypeExprKind::Never => String::from("!"),
            TypeExprKind::Infer => String::from("_"),
            _ => String::from("()"),
        }
    }
    fn fmt_generics(gs: &[GenericParam]) -> String {
        if gs.is_empty() {
            return String::new();
        }
        let mut s = String::from("<");
        for (i, g) in gs.iter().enumerate() {
            if i > 0 {
                s.push_str(", ");
            }
            match g {
                GenericParam::Type {
                    name,
                    trait_bounds,
                    trait_bound_args,
                    assoc_bounds,
                    default,
                    ..
                } => {
                    s.push_str(name);
                    if !trait_bounds.is_empty() {
                        s.push_str(": ");
                        for (j, tb) in trait_bounds.iter().enumerate() {
                            if j > 0 {
                                s.push_str(" + ");
                            }
                            s.push_str(&tb.join("::"));
                            let extra_args: Vec<String> = trait_bound_args
                                .iter()
                                .find(|(p, _)| p == tb)
                                .map(|(_, args)| args.iter().map(fmt_garg).collect())
                                .unwrap_or_default();
                            let extra_assocs: Vec<String> = assoc_bounds
                                .iter()
                                .filter(|(p, _, _)| p == tb)
                                .map(|(_, aname, ate)| format!("{aname} = {}", fmt_ty(ate)))
                                .collect();
                            if !extra_args.is_empty() || !extra_assocs.is_empty() {
                                let mut all = extra_args;
                                all.extend(extra_assocs);
                                s.push('<');
                                s.push_str(&all.join(", "));
                                s.push('>');
                            }
                        }
                    }
                    if let Some(d) = default {
                        s.push_str(" = ");
                        s.push_str(&fmt_ty(d));
                    }
                }
                GenericParam::Const {
                    name, ty, default, ..
                } => {
                    s.push_str(&format!("const {name}: {}", fmt_ty(ty)));
                    if let Some(d) = default {
                        s.push_str(" = ");
                        s.push_str(&fmt_expr(d));
                    }
                }
            }
        }
        s.push('>');
        s
    }
    fn fmt_kind(k: &StructKind, is_variant: bool) -> String {
        match k {
            StructKind::Unit => {
                if is_variant {
                    String::new()
                } else {
                    String::from(";")
                }
            }
            StructKind::Tuple(fs) => {
                let mut s = String::from("(");
                for (i, f) in fs.iter().enumerate() {
                    if i > 0 {
                        s.push_str(", ");
                    }
                    for a in &f.attrs {
                        if a.path.len() == 1 && (a.path[0] == "cfg" || a.path[0] == "cfg_attr") {
                            continue;
                        }
                        s.push_str(&format_outer_attr(a));
                        s.push(' ');
                    }
                    if !is_variant {
                        s.push_str(fmt_vis(f.vis));
                    }
                    s.push_str(&fmt_ty(&f.ty));
                }
                s.push(')');
                if !is_variant {
                    s.push(';');
                }
                s
            }
            StructKind::Named(fs) => {
                let mut s = String::from(" {\n");
                for f in fs {
                    for a in &f.attrs {
                        if a.path.len() == 1 && (a.path[0] == "cfg" || a.path[0] == "cfg_attr") {
                            continue;
                        }
                        s.push_str("    ");
                        s.push_str(&format_outer_attr(a));
                        s.push('\n');
                    }
                    s.push_str("    ");
                    if !is_variant {
                        s.push_str(fmt_vis(f.vis));
                    }
                    s.push_str(&format!("{}: {},\n", fmt_ident(&f.name), fmt_ty(&f.ty)));
                }
                s.push('}');
                s
            }
        }
    }
    match &item.kind {
        ItemKind::Struct(sd) => Some(format!(
            "{}struct {}{}{}",
            fmt_vis(item.vis),
            fmt_ident(&sd.name),
            fmt_generics(&sd.generics),
            fmt_kind(&sd.kind, false)
        )),
        ItemKind::Enum(ed) => {
            let mut s = format!(
                "{}enum {}{} {{\n",
                fmt_vis(item.vis),
                fmt_ident(&ed.name),
                fmt_generics(&ed.generics)
            );
            for v in &ed.variants {
                for a in &v.attrs {
                    if a.path.len() == 1 && (a.path[0] == "cfg" || a.path[0] == "cfg_attr") {
                        continue;
                    }
                    s.push_str("    ");
                    s.push_str(&format_outer_attr(a));
                    s.push('\n');
                }
                s.push_str("    ");
                s.push_str(&fmt_ident(&v.name));
                s.push_str(&fmt_kind(&v.kind, true));
                if let Some(d) = &v.discriminant {
                    s.push_str(" = ");
                    s.push_str(&fmt_expr(d));
                }
                s.push_str(",\n");
            }
            s.push('}');
            Some(s)
        }
        ItemKind::Union(ud) => {
            let mut s = format!(
                "{}union {}{} {{\n",
                fmt_vis(item.vis),
                ud.name,
                fmt_generics(&ud.generics)
            );
            for f in &ud.fields {
                for a in &f.attrs {
                    if a.path.len() == 1 && (a.path[0] == "cfg" || a.path[0] == "cfg_attr") {
                        continue;
                    }
                    s.push_str("    ");
                    s.push_str(&format_outer_attr(a));
                    s.push('\n');
                }
                s.push_str(&format!(
                    "    {}{}: {},\n",
                    fmt_vis(f.vis),
                    f.name,
                    fmt_ty(&f.ty)
                ));
            }
            s.push('}');
            Some(s)
        }
        ItemKind::Static(sd) => {
            let mut s = format!(
                "{}static {}{}: {}",
                fmt_vis(item.vis),
                if sd.is_mut { "mut " } else { "" },
                sd.name,
                fmt_ty(&sd.ty)
            );
            if let Some(init) = &sd.init {
                s.push_str(" = ");
                s.push_str(&fmt_expr(init));
            }
            s.push(';');
            Some(s)
        }
        ItemKind::Fn(fd) if fd.body.is_none() => {
            let mut s = format!(
                "{}{}fn {}{}(",
                fmt_vis(item.vis),
                if fd.is_unsafe { "unsafe " } else { "" },
                fmt_ident(&fd.name),
                fmt_generics(&fd.generics)
            );
            for (pi, p) in fd.params.iter().enumerate() {
                if pi > 0 {
                    s.push_str(", ");
                }
                match p {
                    FnParam::Typed { pat, ty, .. } => {
                        match &pat.kind {
                            badc::rust::ast::PatKind::Ident { name, .. } => {
                                s.push_str(&fmt_ident(name))
                            }
                            _ => s.push('_'),
                        }
                        s.push_str(": ");
                        s.push_str(&fmt_ty(ty));
                    }
                    FnParam::SelfParam { is_ref, is_mut, .. } => {
                        if *is_ref {
                            s.push('&');
                        }
                        if *is_mut {
                            s.push_str("mut ");
                        }
                        s.push_str("self");
                    }
                }
            }
            if fd.is_variadic {
                if !fd.params.is_empty() {
                    s.push_str(", ");
                }
                s.push_str("...");
            }
            s.push(')');
            if let Some(ret) = &fd.ret {
                s.push_str(" -> ");
                s.push_str(&fmt_ty(ret));
            }
            s.push(';');
            Some(s)
        }
        _ => None,
    }
}

fn escape_rust_str(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 2);
    out.push('"');
    for ch in s.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '"' => out.push_str("\\\""),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\0' => out.push_str("\\0"),
            _ => out.push(ch),
        }
    }
    out.push('"');
    out
}

fn format_attr_meta(m: &AttrMeta) -> String {
    match m {
        AttrMeta::Word(w) => w.clone(),
        AttrMeta::Int(n) => n.to_string(),
        AttrMeta::NameValue { key, val } => format!("{key} = {}", escape_rust_str(val)),
        AttrMeta::List { name, items } => {
            let inner: Vec<String> = items.iter().map(format_attr_meta).collect();
            format!("{name}({})", inner.join(", "))
        }
        AttrMeta::RawList { name, raw } => format!("{name}({raw})"),
    }
}

fn format_attr_args_inner(args: &AttrArgs) -> String {
    match args {
        AttrArgs::Empty => String::new(),
        AttrArgs::EqStr(s) => escape_rust_str(s),
        AttrArgs::EqInt(n) => n.to_string(),
        AttrArgs::List(items) => {
            let parts: Vec<String> = items.iter().map(format_attr_meta).collect();
            parts.join(", ")
        }
        AttrArgs::Raw(s) => s.clone(),
    }
}

fn format_outer_attr(a: &Attr) -> String {
    let p = a.path.join("::");
    match &a.args {
        AttrArgs::Empty => format!("#[{p}]"),
        AttrArgs::EqStr(s) => format!("#[{p} = {}]", escape_rust_str(s)),
        AttrArgs::EqInt(n) => format!("#[{p} = {n}]"),
        AttrArgs::List(items) => {
            let parts: Vec<String> = items.iter().map(format_attr_meta).collect();
            format!("#[{p}({})]", parts.join(", "))
        }
        AttrArgs::Raw(s) => format!("#[{p}({s})]"),
    }
}

fn compute_transitive_externs(
    seed_crates: &BTreeSet<String>,
    cli: &Cli,
    files: &[SourceFile],
    file_crates: &[Option<String>],
) -> BTreeSet<String> {
    let all_names: BTreeSet<String> = cli
        .front
        .rust_externs
        .iter()
        .map(|(n, _)| n.clone())
        .collect();
    let mut extern_order: BTreeMap<String, usize> = BTreeMap::new();
    for (idx, (n, _)) in cli.front.rust_externs.iter().enumerate() {
        extern_order.entry(n.clone()).or_insert(idx);
    }
    // Top-level local items/modules declared in each crate's root file so
    // non-leading-`::` references to a crate's own modules (e.g. `syn`'s
    // `mod path;`) never collide with unrelated workspace extern crates.
    let mut crate_root_locals: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for (fid, fc) in file_crates.iter().enumerate() {
        let Some(cname) = fc.as_ref() else {
            continue;
        };
        crate_root_locals.entry(cname.clone()).or_insert_with(|| {
            let mut locals = BTreeSet::new();
            collect_local_item_names(&files[fid].ast.items, &mut locals);
            locals
        });
    }
    let mut needed = seed_crates.clone();
    loop {
        let mut added = Vec::new();
        for (owner, _alias, target) in &cli.front.rust_extern_deps {
            if !owner.is_empty() && needed.contains(owner) && !needed.contains(target) {
                added.push(target.clone());
            }
        }
        for (fid, fc) in file_crates.iter().enumerate() {
            let Some(cname) = fc.as_ref() else {
                continue;
            };
            if !needed.contains(cname) {
                continue;
            }
            let mut locals = crate_root_locals.get(cname).cloned().unwrap_or_default();
            collect_local_item_names(&files[fid].ast.items, &mut locals);
            let mut refs = BTreeSet::new();
            collect_ast_crate_refs(&files[fid].ast.items, &all_names, &locals, &mut refs);
            if let Ok(src) = std::fs::read_to_string(&files[fid].path) {
                let mut macro_refs = BTreeSet::new();
                collect_source_macro_crate_refs(&src, &all_names, &locals, &mut macro_refs);
                let owner_ord = extern_order.get(cname).copied();
                for cand in macro_refs {
                    // Raw source scanning sees tokens inside `quote! { ::downstream::... }`;
                    // only pull crates declared strictly earlier in `--extern` topo order.
                    let earlier = match (owner_ord, extern_order.get(&cand).copied()) {
                        (Some(o), Some(c)) => c < o,
                        _ => true,
                    };
                    if earlier {
                        refs.insert(cand);
                    }
                }
            }
            for cand in refs {
                if !needed.contains(&cand) {
                    added.push(cand);
                }
            }
        }
        if added.is_empty() {
            break;
        }
        for c in added {
            needed.insert(c);
        }
    }
    needed
}

/// Scan raw source for macro invocations like `cfg_if::cfg_if! { ... }` whose
/// crate-root prefix was expanded away before AST construction.
fn collect_source_macro_crate_refs(
    src: &str,
    all_names: &BTreeSet<String>,
    locals: &BTreeSet<String>,
    out: &mut BTreeSet<String>,
) {
    let bytes = src.as_bytes();
    let is_id_start = |b: u8| b.is_ascii_alphabetic() || b == b'_';
    let is_id_cont = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    let mut i = 0usize;
    while i < bytes.len() {
        if let Some(next) = skip_rust_non_code(bytes, i) {
            i = next;
            continue;
        }
        if is_id_start(bytes[i]) {
            let start = i;
            i += 1;
            while i < bytes.len() && is_id_cont(bytes[i]) {
                i += 1;
            }
            let ident = &src[start..i];
            if all_names.contains(ident) && !locals.contains(ident) {
                let mut k = i;
                while k < bytes.len() && bytes[k].is_ascii_whitespace() {
                    k += 1;
                }
                if k + 1 < bytes.len() && bytes[k] == b':' && bytes[k + 1] == b':' {
                    let mut p = k;
                    while p + 1 < bytes.len() && bytes[p] == b':' && bytes[p + 1] == b':' {
                        p += 2;
                        while p < bytes.len() && bytes[p].is_ascii_whitespace() {
                            p += 1;
                        }
                        if p < bytes.len() && is_id_start(bytes[p]) {
                            p += 1;
                            while p < bytes.len() && is_id_cont(bytes[p]) {
                                p += 1;
                            }
                            while p < bytes.len() && bytes[p].is_ascii_whitespace() {
                                p += 1;
                            }
                        } else {
                            break;
                        }
                    }
                    if p < bytes.len() && bytes[p] == b'!' {
                        out.insert(String::from(ident));
                    }
                }
            }
        } else {
            i += 1;
        }
    }
}

fn collect_local_item_names(items: &[Item], out: &mut BTreeSet<String>) {
    // Only type/module-namespace items can shadow a path root like `mod::Item`
    // or `use crate_name::*;`. Value-namespace items (`fn`, `const`, `static`)
    // and macros live in separate namespaces (e.g. `use perf::*; pub fn perf`).
    for item in items {
        match &item.kind {
            ItemKind::Mod { name, .. } | ItemKind::TypeAlias { name, .. } => {
                out.insert(name.clone());
            }
            ItemKind::Struct(s) => {
                out.insert(s.name.clone());
            }
            ItemKind::Enum(e) => {
                out.insert(e.name.clone());
            }
            ItemKind::Union(u) => {
                out.insert(u.name.clone());
            }
            ItemKind::Trait(t) => {
                out.insert(t.name.clone());
            }
            ItemKind::Use(tree) => {
                collect_use_local_bindings(tree, 0, None, out);
            }
            _ => {}
        }
    }
}

fn collect_use_local_bindings(
    tree: &UseTree,
    depth: usize,
    parent: Option<&str>,
    out: &mut BTreeSet<String>,
) {
    match tree {
        UseTree::Path { prefix, rest } => {
            if prefix.is_empty() {
                collect_use_local_bindings(rest, depth, parent, out);
            } else {
                collect_use_local_bindings(rest, depth + 1, Some(prefix.as_str()), out);
            }
        }
        UseTree::Name { name, alias } => {
            if let Some(a) = alias {
                if a != "_" {
                    out.insert(a.clone());
                }
            } else if name == "self" {
                if depth >= 2
                    && let Some(p) = parent
                {
                    out.insert(String::from(p));
                }
            } else if depth >= 1 {
                out.insert(name.clone());
            }
        }
        UseTree::Group(subs) => {
            for s in subs {
                collect_use_local_bindings(s, depth, parent, out);
            }
        }
        UseTree::Glob => {}
    }
}

fn record_path_root(
    segs: &[String],
    all_names: &BTreeSet<String>,
    locals: &BTreeSet<String>,
    out: &mut BTreeSet<String>,
) {
    let leading_abs = segs.first().is_some_and(String::is_empty);
    let first = if leading_abs {
        segs.get(1)
    } else if segs.len() >= 2 {
        segs.first()
    } else {
        None
    };
    if let Some(first) = first
        && all_names.contains(first)
        && (leading_abs || !locals.contains(first))
    {
        out.insert(first.clone());
    }
}

fn record_attr_str_crate_ref(
    s: &str,
    all_names: &BTreeSet<String>,
    locals: &BTreeSet<String>,
    out: &mut BTreeSet<String>,
) {
    let (leading_abs, rest) = match s.strip_prefix("::") {
        Some(r) => (true, r),
        None => (false, s),
    };
    if let Some((first, _)) = rest.split_once("::")
        && all_names.contains(first)
        && (leading_abs || !locals.contains(first))
    {
        out.insert(String::from(first));
    }
}

fn collect_attr_meta_crate_refs(
    metas: &[AttrMeta],
    all_names: &BTreeSet<String>,
    locals: &BTreeSet<String>,
    out: &mut BTreeSet<String>,
) {
    for m in metas {
        match m {
            AttrMeta::Word(s) => record_attr_str_crate_ref(s, all_names, locals, out),
            AttrMeta::NameValue { key, .. } => {
                record_attr_str_crate_ref(key, all_names, locals, out);
            }
            AttrMeta::List { name, items } => {
                record_attr_str_crate_ref(name, all_names, locals, out);
                collect_attr_meta_crate_refs(items, all_names, locals, out);
            }
            AttrMeta::RawList { name, .. } => {
                record_attr_str_crate_ref(name, all_names, locals, out);
            }
            AttrMeta::Int(_) => {}
        }
    }
}

fn collect_ast_crate_refs(
    items: &[Item],
    all_names: &BTreeSet<String>,
    locals: &BTreeSet<String>,
    out: &mut BTreeSet<String>,
) {
    for item in items {
        for attr in &item.attrs {
            record_path_root(&attr.path, all_names, locals, out);
            if let AttrArgs::List(metas) = &attr.args {
                collect_attr_meta_crate_refs(metas, all_names, locals, out);
            }
        }
        match &item.kind {
            ItemKind::Use(tree) => collect_use_roots(tree, false, all_names, locals, out),
            ItemKind::ExternCrate { name, .. } => {
                if all_names.contains(name) {
                    out.insert(name.clone());
                }
            }
            ItemKind::Mod {
                items: Some(inner), ..
            } => {
                let mut inner_locals = locals.clone();
                collect_local_item_names(inner, &mut inner_locals);
                collect_ast_crate_refs(inner, all_names, &inner_locals, out);
            }
            ItemKind::Fn(f) => {
                for p in &f.params {
                    if let FnParam::Typed { ty, .. } = p {
                        collect_ty_crate_refs(ty, all_names, locals, out);
                    }
                }
                if let Some(r) = &f.ret {
                    collect_ty_crate_refs(r, all_names, locals, out);
                }
                if let Some(b) = &f.body {
                    collect_block_crate_refs(b, all_names, locals, out);
                }
            }
            ItemKind::Impl(imp) => {
                if let Some((tp, args)) = &imp.trait_path {
                    record_path_root(tp, all_names, locals, out);
                    for a in args {
                        if let GenericArg::Type(t) = a {
                            collect_ty_crate_refs(t, all_names, locals, out);
                        }
                    }
                }
                collect_ty_crate_refs(&imp.target, all_names, locals, out);
                collect_ast_crate_refs(&imp.items, all_names, locals, out);
            }
            ItemKind::Struct(s) => match &s.kind {
                StructKind::Named(fs) => {
                    for f in fs {
                        collect_ty_crate_refs(&f.ty, all_names, locals, out);
                    }
                }
                StructKind::Tuple(fs) => {
                    for f in fs {
                        collect_ty_crate_refs(&f.ty, all_names, locals, out);
                    }
                }
                StructKind::Unit => {}
            },
            ItemKind::Enum(e) => {
                for v in &e.variants {
                    match &v.kind {
                        StructKind::Named(fs) => {
                            for f in fs {
                                collect_ty_crate_refs(&f.ty, all_names, locals, out);
                            }
                        }
                        StructKind::Tuple(fs) => {
                            for f in fs {
                                collect_ty_crate_refs(&f.ty, all_names, locals, out);
                            }
                        }
                        StructKind::Unit => {}
                    }
                }
            }
            ItemKind::TypeAlias { ty, .. } => collect_ty_crate_refs(ty, all_names, locals, out),
            ItemKind::Const(c) => {
                collect_ty_crate_refs(&c.ty, all_names, locals, out);
                collect_expr_crate_refs(&c.init, all_names, locals, out);
            }
            ItemKind::Static(s) => {
                collect_ty_crate_refs(&s.ty, all_names, locals, out);
                if let Some(init) = &s.init {
                    collect_expr_crate_refs(init, all_names, locals, out);
                }
            }
            ItemKind::Trait(t) => {
                for ti in &t.items {
                    if let TraitItem::Fn(f) = ti {
                        for p in &f.params {
                            if let FnParam::Typed { ty, .. } = p {
                                collect_ty_crate_refs(ty, all_names, locals, out);
                            }
                        }
                        if let Some(r) = &f.ret {
                            collect_ty_crate_refs(r, all_names, locals, out);
                        }
                        if let Some(b) = &f.body {
                            collect_block_crate_refs(b, all_names, locals, out);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

fn collect_use_roots(
    tree: &UseTree,
    leading_abs: bool,
    all_names: &BTreeSet<String>,
    locals: &BTreeSet<String>,
    out: &mut BTreeSet<String>,
) {
    match tree {
        UseTree::Path { prefix, rest } => {
            if prefix.is_empty() {
                collect_use_roots(rest, true, all_names, locals, out);
            } else if all_names.contains(prefix) && (leading_abs || !locals.contains(prefix)) {
                out.insert(prefix.clone());
            }
        }
        UseTree::Name { name, .. } => {
            if all_names.contains(name) && (leading_abs || !locals.contains(name)) {
                out.insert(name.clone());
            }
        }
        UseTree::Group(subs) => {
            for s in subs {
                collect_use_roots(s, leading_abs, all_names, locals, out);
            }
        }
        UseTree::Glob => {}
    }
}

fn collect_ty_crate_refs(
    ty: &TypeExpr,
    all_names: &BTreeSet<String>,
    locals: &BTreeSet<String>,
    out: &mut BTreeSet<String>,
) {
    match &ty.kind {
        TypeExprKind::Path { segs, args } => {
            record_path_root(segs, all_names, locals, out);
            for a in args {
                if let GenericArg::Type(t) = a {
                    collect_ty_crate_refs(t, all_names, locals, out);
                }
            }
        }
        TypeExprKind::Ref { inner, .. }
        | TypeExprKind::Ptr { inner, .. }
        | TypeExprKind::Slice(inner)
        | TypeExprKind::Array(inner, _) => {
            collect_ty_crate_refs(inner, all_names, locals, out);
        }
        TypeExprKind::Tuple(es) => {
            for e in es {
                collect_ty_crate_refs(e, all_names, locals, out);
            }
        }
        TypeExprKind::FnPtr { params, ret, .. } => {
            for p in params {
                collect_ty_crate_refs(p, all_names, locals, out);
            }
            if let Some(r) = ret {
                collect_ty_crate_refs(r, all_names, locals, out);
            }
        }
        TypeExprKind::Qualified {
            self_ty,
            trait_path,
            ..
        } => {
            collect_ty_crate_refs(self_ty, all_names, locals, out);
            if let Some(tp) = trait_path {
                record_path_root(tp, all_names, locals, out);
            }
        }
        _ => {}
    }
}

fn collect_block_crate_refs(
    b: &Block,
    all_names: &BTreeSet<String>,
    locals: &BTreeSet<String>,
    out: &mut BTreeSet<String>,
) {
    for stmt in &b.stmts {
        match &stmt.kind {
            StmtKind::Let {
                ty, init, else_blk, ..
            } => {
                if let Some(t) = ty {
                    collect_ty_crate_refs(t, all_names, locals, out);
                }
                if let Some(e) = init {
                    collect_expr_crate_refs(e, all_names, locals, out);
                }
                if let Some(eb) = else_blk {
                    collect_block_crate_refs(eb, all_names, locals, out);
                }
            }
            StmtKind::Expr { expr, .. } => collect_expr_crate_refs(expr, all_names, locals, out),
            StmtKind::Item(it) => {
                collect_ast_crate_refs(core::slice::from_ref(it), all_names, locals, out)
            }
        }
    }
    if let Some(t) = &b.tail {
        collect_expr_crate_refs(t, all_names, locals, out);
    }
}

fn collect_expr_crate_refs(
    e: &Expr,
    all_names: &BTreeSet<String>,
    locals: &BTreeSet<String>,
    out: &mut BTreeSet<String>,
) {
    match &e.kind {
        ExprKind::Path {
            segs,
            parent_ty_args,
            ty_args,
        } => {
            record_path_root(segs, all_names, locals, out);
            for a in parent_ty_args.iter().chain(ty_args.iter()) {
                if let GenericArg::Type(t) = a {
                    collect_ty_crate_refs(t, all_names, locals, out);
                }
            }
        }
        ExprKind::Call { callee, args } => {
            collect_expr_crate_refs(callee, all_names, locals, out);
            for a in args {
                collect_expr_crate_refs(a, all_names, locals, out);
            }
        }
        ExprKind::MethodCall {
            receiver,
            ty_args,
            args,
            ..
        } => {
            collect_expr_crate_refs(receiver, all_names, locals, out);
            for a in ty_args {
                if let GenericArg::Type(t) = a {
                    collect_ty_crate_refs(t, all_names, locals, out);
                }
            }
            for a in args {
                collect_expr_crate_refs(a, all_names, locals, out);
            }
        }
        ExprKind::Binary { lhs, rhs, .. }
        | ExprKind::Assign { lhs, rhs }
        | ExprKind::CompoundAssign { lhs, rhs, .. } => {
            collect_expr_crate_refs(lhs, all_names, locals, out);
            collect_expr_crate_refs(rhs, all_names, locals, out);
        }
        ExprKind::Unary { expr, .. } | ExprKind::Try(expr) | ExprKind::Field { base: expr, .. } => {
            collect_expr_crate_refs(expr, all_names, locals, out)
        }
        ExprKind::Cast { expr, ty } => {
            collect_expr_crate_refs(expr, all_names, locals, out);
            collect_ty_crate_refs(ty, all_names, locals, out);
        }
        ExprKind::Index { base, index } => {
            collect_expr_crate_refs(base, all_names, locals, out);
            collect_expr_crate_refs(index, all_names, locals, out);
        }
        ExprKind::Tuple(es) | ExprKind::Array(es) => {
            for x in es {
                collect_expr_crate_refs(x, all_names, locals, out);
            }
        }
        ExprKind::ArrayRepeat { value, count } => {
            collect_expr_crate_refs(value, all_names, locals, out);
            collect_expr_crate_refs(count, all_names, locals, out);
        }
        ExprKind::StructLit {
            path, fields, base, ..
        } => {
            record_path_root(path, all_names, locals, out);
            for (_, fe) in fields {
                collect_expr_crate_refs(fe, all_names, locals, out);
            }
            if let Some(r) = base {
                collect_expr_crate_refs(r, all_names, locals, out);
            }
        }
        ExprKind::Block { block, .. } | ExprKind::ConstBlock(block) => {
            collect_block_crate_refs(block, all_names, locals, out);
        }
        ExprKind::If {
            cond,
            then_blk,
            else_expr,
        } => {
            collect_expr_crate_refs(cond, all_names, locals, out);
            collect_block_crate_refs(then_blk, all_names, locals, out);
            if let Some(ee) = else_expr {
                collect_expr_crate_refs(ee, all_names, locals, out);
            }
        }
        ExprKind::IfLet {
            scrutinee,
            then_blk,
            else_expr,
            ..
        } => {
            collect_expr_crate_refs(scrutinee, all_names, locals, out);
            collect_block_crate_refs(then_blk, all_names, locals, out);
            if let Some(ee) = else_expr {
                collect_expr_crate_refs(ee, all_names, locals, out);
            }
        }
        ExprKind::Match { scrutinee, arms } => {
            collect_expr_crate_refs(scrutinee, all_names, locals, out);
            for arm in arms {
                if let Some(g) = &arm.guard {
                    collect_expr_crate_refs(g, all_names, locals, out);
                }
                collect_expr_crate_refs(&arm.body, all_names, locals, out);
            }
        }
        ExprKind::While { cond, body, .. } => {
            collect_expr_crate_refs(cond, all_names, locals, out);
            collect_block_crate_refs(body, all_names, locals, out);
        }
        ExprKind::WhileLet {
            scrutinee, body, ..
        } => {
            collect_expr_crate_refs(scrutinee, all_names, locals, out);
            collect_block_crate_refs(body, all_names, locals, out);
        }
        ExprKind::Loop { body, .. } => collect_block_crate_refs(body, all_names, locals, out),
        ExprKind::For { iter, body, .. } => {
            collect_expr_crate_refs(iter, all_names, locals, out);
            collect_block_crate_refs(body, all_names, locals, out);
        }
        ExprKind::Closure { body, ret, .. } => {
            if let Some(r) = ret {
                collect_ty_crate_refs(r, all_names, locals, out);
            }
            collect_expr_crate_refs(body, all_names, locals, out);
        }
        ExprKind::Async { body, ret, .. } => {
            if let Some(r) = ret {
                collect_ty_crate_refs(r, all_names, locals, out);
            }
            collect_block_crate_refs(body, all_names, locals, out);
        }
        ExprKind::InlineAsm { operands, .. } => {
            for op in operands {
                match &op.kind {
                    AsmOperandKind::In { expr, .. } | AsmOperandKind::Const(expr) => {
                        collect_expr_crate_refs(expr, all_names, locals, out);
                    }
                    AsmOperandKind::Out { expr: Some(e), .. } => {
                        collect_expr_crate_refs(e, all_names, locals, out);
                    }
                    AsmOperandKind::Out { expr: None, .. } => {}
                    AsmOperandKind::InOut {
                        in_expr, out_expr, ..
                    } => {
                        collect_expr_crate_refs(in_expr, all_names, locals, out);
                        if let Some(oe) = out_expr {
                            collect_expr_crate_refs(oe, all_names, locals, out);
                        }
                    }
                    AsmOperandKind::Sym { path, ty_args } => {
                        record_path_root(path, all_names, locals, out);
                        for a in ty_args {
                            if let GenericArg::Type(t) = a {
                                collect_ty_crate_refs(t, all_names, locals, out);
                            }
                        }
                    }
                    AsmOperandKind::Label(blk) => {
                        collect_block_crate_refs(blk, all_names, locals, out)
                    }
                }
            }
        }
        ExprKind::Return { value } | ExprKind::Break { value, .. } => {
            if let Some(v) = value {
                collect_expr_crate_refs(v, all_names, locals, out);
            }
        }
        ExprKind::Range { start, end, .. } => {
            if let Some(s) = start {
                collect_expr_crate_refs(s, all_names, locals, out);
            }
            if let Some(en) = end {
                collect_expr_crate_refs(en, all_names, locals, out);
            }
        }
        ExprKind::Let { scrutinee, .. } => {
            collect_expr_crate_refs(scrutinee, all_names, locals, out)
        }
        ExprKind::QualifiedPath {
            self_ty,
            trait_path,
            ..
        } => {
            collect_ty_crate_refs(self_ty, all_names, locals, out);
            if let Some(tp) = trait_path {
                record_path_root(tp, all_names, locals, out);
            }
        }
        _ => {}
    }
}

fn fnv1a_update(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    h
}

fn prepare_dispatcher_plan(
    cli: &Cli,
    files: &[SourceFile],
    file_crates: &[Option<String>],
    entries: &[ProcMacroEntry],
    used_entries: &BTreeSet<usize>,
) -> (BTreeSet<String>, String) {
    let mut seed_crates = BTreeSet::new();
    for &ei in used_entries {
        seed_crates.insert(entries[ei].pm_crate.clone());
    }
    let dep_crates = compute_transitive_externs(&seed_crates, cli, files, file_crates);

    let mut match_arms = String::new();
    for &ei in used_entries {
        let e = &entries[ei];
        let key = format!("{}::{}", e.pm_crate, e.fn_name);
        match &e.kind {
            ProcMacroKind::Attribute => {
                match_arms.push_str(&format!(
                    "            \"{key}\" => {}::{}(attr_ts, item_ts),\n",
                    e.pm_crate, e.fn_name
                ));
            }
            ProcMacroKind::Derive { .. } | ProcMacroKind::FunctionLike => {
                match_arms.push_str(&format!(
                    "            \"{key}\" => {}::{}(item_ts),\n",
                    e.pm_crate, e.fn_name
                ));
            }
        }
    }

    let driver_src = format!(
        r#"fn read_line(bytes: &[u8], pos: &mut usize) -> Option<String> {{
    if *pos >= bytes.len() {{
        return None;
    }}
    let start = *pos;
    while *pos < bytes.len() && bytes[*pos] != b'\n' {{
        *pos += 1;
    }}
    let end = *pos;
    if *pos < bytes.len() {{
        *pos += 1;
    }}
    let s = std::str::from_utf8(&bytes[start..end]).unwrap_or("");
    Some(String::from(s))
}}

fn main() {{
    proc_macro::__set_available(true);
    let mut input: Vec<u8> = Vec::new();
    let _ = std::io::Read::read_to_end(&mut std::io::stdin(), &mut input);
    let mut pos: usize = 0;
    let mut stdout = std::io::stdout();
    while let Some(name) = read_line(&input, &mut pos) {{
        if name.is_empty() {{
            continue;
        }}
        let alen: usize = read_line(&input, &mut pos).unwrap_or_default().parse().unwrap_or(0);
        let attr_str = std::str::from_utf8(&input[pos..pos + alen]).unwrap_or("");
        pos += alen;
        let ilen: usize = read_line(&input, &mut pos).unwrap_or_default().parse().unwrap_or(0);
        let item_str = std::str::from_utf8(&input[pos..pos + ilen]).unwrap_or("");
        pos += ilen;
        let attr_ts = proc_macro::TokenStream::from_str_unchecked(attr_str);
        let item_ts = proc_macro::TokenStream::from_str_unchecked(item_str);
        let out_ts = match name.as_str() {{
{match_arms}            _ => proc_macro::TokenStream::new(),
        }};
        let out_s = out_ts.to_string();
        let hdr = format!("{{}}\n", out_s.len());
        let _ = std::io::Write::write_all(&mut stdout, hdr.as_bytes());
        let _ = std::io::Write::write_all(&mut stdout, out_s.as_bytes());
    }}
}}
"#
    );
    (dep_crates, driver_src)
}

fn build_or_get_dispatcher(
    cli: &Cli,
    files: &[SourceFile],
    file_crates: &[Option<String>],
    entries: &[ProcMacroEntry],
    used_entries: &BTreeSet<usize>,
) -> Option<PathBuf> {
    let (dep_crates, driver_src) =
        prepare_dispatcher_plan(cli, files, file_crates, entries, used_entries);
    compile_or_get_dispatcher(cli, &dep_crates, &driver_src, 0)
}

fn compile_or_get_dispatcher(
    cli: &Cli,
    dep_crates: &BTreeSet<String>,
    driver_src: &str,
    job_idx: usize,
) -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    h = fnv1a_update(h, driver_src.as_bytes());
    if let Ok(meta) = std::fs::metadata(&exe) {
        h = fnv1a_update(h, &meta.len().to_le_bytes());
        if let Ok(mt) = meta.modified()
            && let Ok(dur) = mt.duration_since(UNIX_EPOCH)
        {
            h = fnv1a_update(h, &dur.as_secs().to_le_bytes());
            h = fnv1a_update(h, &dur.subsec_nanos().to_le_bytes());
        }
    }
    for (cname, cpath) in &cli.front.rust_externs {
        if !dep_crates.contains(cname) {
            continue;
        }
        h = fnv1a_update(h, cname.as_bytes());
        h = fnv1a_update(h, cpath.as_bytes());
        if let Ok(meta) = std::fs::metadata(cpath)
            && let Ok(mt) = meta.modified()
            && let Ok(dur) = mt.duration_since(UNIX_EPOCH)
        {
            h = fnv1a_update(h, &dur.as_secs().to_le_bytes());
        }
    }
    for (cname, k, v) in &cli.front.rust_extern_cfgs {
        if !dep_crates.contains(cname) {
            continue;
        }
        h = fnv1a_update(h, cname.as_bytes());
        h = fnv1a_update(h, k.as_bytes());
        if let Some(val) = v {
            h = fnv1a_update(h, val.as_bytes());
        }
    }
    for (owner, alias, target) in &cli.front.rust_extern_deps {
        if !owner.is_empty() && dep_crates.contains(owner) && dep_crates.contains(target) {
            h = fnv1a_update(h, owner.as_bytes());
            h = fnv1a_update(h, alias.as_bytes());
            h = fnv1a_update(h, target.as_bytes());
        }
    }
    let mut pm_lib_dirs: Vec<String> = Vec::new();
    let mut pm_archives: Vec<PathBuf> = Vec::new();
    for (cname, k, v) in &cli.front.rust_extern_envs {
        if dep_crates.contains(cname) && k == "OUT_DIR" && !v.is_empty() {
            pm_lib_dirs.push(v.clone());
            if let Ok(entries) = std::fs::read_dir(v) {
                let mut found: Vec<PathBuf> = entries
                    .filter_map(|e| e.ok().map(|e| e.path()))
                    .filter(|p| {
                        p.is_file()
                            && p.extension().and_then(|e| e.to_str()).is_some_and(|ext| {
                                if cfg!(windows) {
                                    ext.eq_ignore_ascii_case("lib")
                                } else {
                                    ext == "a"
                                }
                            })
                    })
                    .collect();
                found.sort();
                pm_archives.extend(found);
            }
        }
    }
    pm_lib_dirs.sort();
    pm_lib_dirs.dedup();
    pm_archives.sort();
    pm_archives.dedup();
    for dir in &pm_lib_dirs {
        h = fnv1a_update(h, dir.as_bytes());
    }
    for arc in &pm_archives {
        h = fnv1a_update(h, arc.to_string_lossy().as_bytes());
        if let Ok(meta) = std::fs::metadata(arc) {
            h = fnv1a_update(h, &meta.len().to_le_bytes());
        }
    }
    if let Some(sr) = &cli.sysroot {
        h = fnv1a_update(h, sr.to_string_lossy().as_bytes());
    }
    for dir in &cli.link.library_paths {
        h = fnv1a_update(h, dir.as_bytes());
    }
    let pm_debug_assertions = super::rust::rust_debug_assertions_enabled(cli);
    h = fnv1a_update(h, &[u8::from(pm_debug_assertions)]);
    for dir in &cli.link.framework_paths {
        h = fnv1a_update(h, dir.as_bytes());
    }

    let cache_dir = std::env::var_os("BADC_PROC_MACRO_CACHE")
        .filter(|v| !v.is_empty())
        .map(PathBuf::from)
        .unwrap_or_else(|| std::env::temp_dir().join("badc_pm_cache"));
    let _ = std::fs::create_dir_all(&cache_dir);
    let exe_ext = if cfg!(windows) { ".exe" } else { "" };
    let bin_path = cache_dir.join(format!("pm_{h:016x}{exe_ext}"));
    if bin_path.is_file() {
        return Some(bin_path);
    }

    // Serialize compilation of the same proc-macro hash across threads and
    // nested child `badc` processes so identical helpers are never built twice.
    struct BuildLockGuard(Option<PathBuf>);
    impl Drop for BuildLockGuard {
        fn drop(&mut self) {
            if let Some(p) = self.0.take() {
                let _ = std::fs::remove_file(p);
            }
        }
    }
    let lock_path = cache_dir.join(format!("pm_{h:016x}.lock"));
    let mut lock_guard = BuildLockGuard(None);
    for attempt in 0..3600 {
        if bin_path.is_file() {
            return Some(bin_path);
        }
        match std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&lock_path)
        {
            Ok(_) => {
                lock_guard.0 = Some(lock_path.clone());
                if bin_path.is_file() {
                    return Some(bin_path);
                }
                break;
            }
            Err(_) => {
                if attempt > 0
                    && attempt % 1200 == 0
                    && let Ok(meta) = std::fs::metadata(&lock_path)
                    && let Ok(age) = meta
                        .modified()
                        .and_then(|m| m.elapsed().map_err(std::io::Error::other))
                    && age.as_secs() > 180
                {
                    let _ = std::fs::remove_file(&lock_path);
                }
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
        }
    }
    if bin_path.is_file() {
        return Some(bin_path);
    }

    let pid = std::process::id();
    let src_path = cache_dir.join(format!("pm_{h:016x}_{pid}_{job_idx}.rs"));
    let tmp_bin = cache_dir.join(format!("pm_{h:016x}_{pid}_{job_idx}.tmp{exe_ext}"));
    let rsp_path = cache_dir.join(format!("pm_{h:016x}_{pid}_{job_idx}.rsp"));
    std::fs::write(&src_path, driver_src).ok()?;

    let mut rsp_args: Vec<String> = Vec::new();
    for (cname, cpath) in &cli.front.rust_externs {
        if dep_crates.contains(cname) {
            rsp_args.push(String::from("--extern"));
            rsp_args.push(format!("{cname}={cpath}"));
        }
    }
    for (cname, k, v) in &cli.front.rust_extern_cfgs {
        if dep_crates.contains(cname) {
            rsp_args.push(String::from("--extern-cfg"));
            match v {
                Some(val) => rsp_args.push(format!("{cname}:{k}=\"{val}\"")),
                None => rsp_args.push(format!("{cname}:{k}")),
            }
        }
    }
    for (cname, k, v) in &cli.front.rust_extern_envs {
        if dep_crates.contains(cname) {
            rsp_args.push(String::from("--extern-env"));
            rsp_args.push(format!("{cname}:{k}={v}"));
        }
    }
    for (owner, alias, target) in &cli.front.rust_extern_deps {
        if !owner.is_empty() && dep_crates.contains(owner) && dep_crates.contains(target) {
            rsp_args.push(String::from("--extern-dep"));
            rsp_args.push(format!("{owner}:{alias}={target}"));
        }
    }
    if let Some(sr) = &cli.sysroot {
        rsp_args.push(String::from("--sysroot"));
        rsp_args.push(sr.to_string_lossy().into_owned());
    }
    for dir in &pm_lib_dirs {
        rsp_args.push(String::from("-L"));
        rsp_args.push(dir.clone());
    }
    for dir in &cli.link.library_paths {
        if !pm_lib_dirs.contains(dir) {
            rsp_args.push(String::from("-L"));
            rsp_args.push(dir.clone());
        }
    }
    for dir in &cli.link.framework_paths {
        rsp_args.push(String::from("-F"));
        rsp_args.push(dir.clone());
    }
    for arc in &pm_archives {
        rsp_args.push(arc.to_string_lossy().into_owned());
    }
    rsp_args.push(src_path.to_string_lossy().into_owned());
    rsp_args.push(String::from("-o"));
    rsp_args.push(tmp_bin.to_string_lossy().into_owned());

    let mut cmd = Command::new(&exe);
    let next_depth = std::env::var("BADC_PM_DEPTH")
        .ok()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0)
        + 1;
    cmd.env("BADC_PM_DEPTH", next_depth.to_string());
    cmd.env("BADC_THREADS", "1");
    if !pm_debug_assertions {
        cmd.env("BADC_PM_NO_DEBUG_ASSERTIONS", "1");
    } else {
        cmd.env_remove("BADC_PM_NO_DEBUG_ASSERTIONS");
    }
    let use_rsp = cfg!(windows) || rsp_args.iter().map(String::len).sum::<usize>() > 16_384;
    if use_rsp {
        std::fs::write(&rsp_path, rsp_args.join("\n")).ok()?;
        cmd.arg(format!("@{}", rsp_path.display()));
    } else {
        cmd.args(&rsp_args);
    }

    let out = cmd.output().ok()?;
    let _ = std::fs::remove_file(&src_path);
    if use_rsp {
        let _ = std::fs::remove_file(&rsp_path);
    }
    if !out.status.success() {
        let _ = std::fs::remove_file(&tmp_bin);
        if std::env::var_os("BADC_PM_DEBUG").is_some() {
            eprint_diagnostic(format!(
                "badc: note: proc-macro host build failed:\n{}",
                String::from_utf8_lossy(&out.stderr)
            ));
        }
        return None;
    }
    if std::fs::rename(&tmp_bin, &bin_path).is_err() {
        let _ = std::fs::remove_file(&tmp_bin);
        if bin_path.is_file() {
            return Some(bin_path);
        }
        return None;
    }
    Some(bin_path)
}

fn caller_crate_envs(cli: &Cli, owner: Option<&str>) -> Vec<(String, String)> {
    let Some(cname) = owner else {
        return Vec::new();
    };
    cli.front
        .rust_extern_envs
        .iter()
        .filter(|(c, _, _)| c == cname)
        .map(|(_, k, v)| (k.clone(), v.clone()))
        .collect()
}

fn resolve_short_via_deps(
    owner: Option<&str>,
    name: &str,
    dep_map: &DepMap,
    qual: &BTreeMap<(String, String), usize>,
) -> Option<usize> {
    let owner_key = owner.map(String::from);
    let direct = dep_map.get(&owner_key)?;
    for target in direct.values() {
        if let Some(&idx) = qual.get(&(target.clone(), String::from(name))) {
            return Some(idx);
        }
    }
    for target in direct.values() {
        if let Some(sub) = dep_map.get(&Some(target.clone())) {
            for sub_target in sub.values() {
                if let Some(&idx) = qual.get(&(sub_target.clone(), String::from(name))) {
                    return Some(idx);
                }
            }
        }
    }
    None
}

fn invoke_dispatcher(
    bin: &Path,
    requests: &[(String, String, String)],
    extra_envs: &[(String, String)],
) -> Option<Vec<String>> {
    let mut cmd = Command::new(bin);
    for (k, v) in extra_envs {
        cmd.env(k, v);
    }
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .ok()?;
    {
        let mut stdin = child.stdin.take()?;
        for (key, attr_src, item_src) in requests {
            writeln!(stdin, "{key}").ok()?;
            writeln!(stdin, "{}", attr_src.len()).ok()?;
            stdin.write_all(attr_src.as_bytes()).ok()?;
            writeln!(stdin, "{}", item_src.len()).ok()?;
            stdin.write_all(item_src.as_bytes()).ok()?;
        }
    }
    let output = child.wait_with_output().ok()?;
    if !output.status.success() {
        if std::env::var_os("BADC_PM_DEBUG").is_some() {
            eprint_diagnostic(format!(
                "badc: note: proc-macro runner failed (status={}):\nstderr:\n{}\nstdout:\n{}",
                output.status,
                String::from_utf8_lossy(&output.stderr),
                String::from_utf8_lossy(&output.stdout),
            ));
        }
        return None;
    }
    let buf = &output.stdout;
    let mut pos = 0usize;
    let mut results = Vec::with_capacity(requests.len());
    for _ in 0..requests.len() {
        let nl = buf[pos..].iter().position(|&b| b == b'\n')?;
        let len_str = std::str::from_utf8(&buf[pos..pos + nl]).ok()?;
        let n: usize = len_str.trim().parse().ok()?;
        pos += nl + 1;
        if pos + n > buf.len() {
            return None;
        }
        let s = std::str::from_utf8(&buf[pos..pos + n]).ok()?.to_string();
        pos += n;
        results.push(s);
    }
    Some(results)
}

fn crate_cfg_for(cli: &Cli, base_cfg: &CfgContext, owner: Option<&str>) -> CfgContext {
    let Some(cname) = owner else {
        return base_cfg.clone();
    };
    let mut ec = CfgContext::for_target(cli.target);
    ec.debug_assertions = super::rust::rust_debug_assertions_enabled(cli);
    ec.test_mode = false;
    for (target_crate, k, v) in &cli.front.rust_extern_cfgs {
        if target_crate == cname {
            match v {
                Some(val) => {
                    ec.key_values
                        .entry(k.clone())
                        .or_default()
                        .push(val.clone());
                }
                None => {
                    ec.flags.insert(k.clone());
                }
            }
        }
    }
    ec
}

fn skip_rust_non_code(bytes: &[u8], i: usize) -> Option<usize> {
    if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'/' {
        let mut j = i + 2;
        while j < bytes.len() && bytes[j] != b'\n' {
            j += 1;
        }
        return Some(j);
    }
    if i + 1 < bytes.len() && bytes[i] == b'/' && bytes[i + 1] == b'*' {
        let mut j = i + 2;
        let mut depth = 1usize;
        while j + 1 < bytes.len() && depth > 0 {
            if bytes[j] == b'/' && bytes[j + 1] == b'*' {
                depth += 1;
                j += 2;
            } else if bytes[j] == b'*' && bytes[j + 1] == b'/' {
                depth -= 1;
                j += 2;
            } else {
                j += 1;
            }
        }
        return Some(j);
    }
    if bytes[i] == b'"' {
        let mut j = i + 1;
        while j < bytes.len() {
            if bytes[j] == b'\\' {
                j = (j + 2).min(bytes.len());
            } else if bytes[j] == b'"' {
                return Some(j + 1);
            } else {
                j += 1;
            }
        }
        return Some(bytes.len());
    }
    let is_id = |b: u8| b.is_ascii_alphanumeric() || b == b'_';
    if bytes[i] == b'r'
        && (i == 0
            || !is_id(bytes[i - 1])
            || (matches!(bytes[i - 1], b'b' | b'c') && (i == 1 || !is_id(bytes[i - 2]))))
    {
        let mut j = i + 1;
        let mut hashes = 0usize;
        while j < bytes.len() && bytes[j] == b'#' {
            hashes += 1;
            j += 1;
        }
        if j < bytes.len() && bytes[j] == b'"' {
            j += 1;
            while j < bytes.len() {
                if bytes[j] == b'"' {
                    let mut k = j + 1;
                    let mut got = 0usize;
                    while got < hashes && k < bytes.len() && bytes[k] == b'#' {
                        got += 1;
                        k += 1;
                    }
                    if got == hashes {
                        return Some(k);
                    }
                }
                j += 1;
            }
            return Some(bytes.len());
        }
    }
    if bytes[i] == b'\'' {
        if i + 1 < bytes.len() && bytes[i + 1] == b'\\' {
            let mut j = i + 2;
            while j < bytes.len() {
                if bytes[j] == b'\'' {
                    return Some(j + 1);
                }
                j += 1;
            }
            return Some(bytes.len());
        }
        if i + 2 < bytes.len() && bytes[i + 2] == b'\'' {
            return Some(i + 3);
        }
    }
    None
}

/// Evaluate `#[cfg_attr(...)]` attributes in a raw item source slice while
/// preserving all lifetimes, generics, and formatting verbatim.
fn expand_cfg_attrs_in_slice(vs: &str, cfg: &CfgContext) -> String {
    let bytes = vs.as_bytes();
    let mut out = String::with_capacity(vs.len());
    let mut i = 0usize;
    while i < bytes.len() {
        if let Some(next) = skip_rust_non_code(bytes, i) {
            out.push_str(&vs[i..next]);
            i = next;
            continue;
        }
        if bytes[i] == b'#' && i + 1 < bytes.len() && bytes[i + 1] == b'[' {
            let mut k = i + 2;
            while k < bytes.len() && bytes[k].is_ascii_whitespace() {
                k += 1;
            }
            if bytes[k..].starts_with(b"cfg_attr") {
                let mut after_kw = k + "cfg_attr".len();
                while after_kw < bytes.len() && bytes[after_kw].is_ascii_whitespace() {
                    after_kw += 1;
                }
                if after_kw < bytes.len() && bytes[after_kw] == b'(' {
                    let mut j = i + 2;
                    let mut depth = 1usize;
                    while j < bytes.len() && depth > 0 {
                        if let Some(next) = skip_rust_non_code(bytes, j) {
                            j = next;
                            continue;
                        }
                        if bytes[j] == b'[' {
                            depth += 1;
                        } else if bytes[j] == b']' {
                            depth -= 1;
                        }
                        j += 1;
                    }
                    if depth == 0 {
                        let attr_text = &vs[i..j];
                        let snippet = format!("{attr_text}\nstruct __BadcCfgAttr;");
                        if let Ok(krate) =
                            badc::rust::parser::parse_with_cfg(&snippet, "<cfg_attr>", cfg)
                            && let Some(it) = krate.items.first()
                        {
                            for a in &it.attrs {
                                out.push_str(&format_outer_attr(a));
                                out.push('\n');
                            }
                            i = j;
                            continue;
                        }
                    }
                }
            }
        }
        let ch = vs[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn run_and_splice(
    cli: &Cli,
    cfg: &CfgContext,
    files: &mut [SourceFile],
    file_crates: &[Option<String>],
    file_scope_macros: &[BTreeMap<String, MacroDef>],
    extern_macros: &BTreeMap<String, BTreeMap<String, MacroDef>>,
    dep_map: &DepMap,
    func_pm: &FuncProcMacroRegistry,
    entries: &[ProcMacroEntry],
    calls: &[PendingCall],
    replace_item: bool,
    pass1_slices: &mut BTreeMap<(usize, Vec<AstStep>, String), String>,
    extra_file_meta: &mut Vec<(String, String, LineMap)>,
) -> Option<BTreeMap<String, BTreeMap<String, MacroDef>>> {
    // Partition calls by proc-macro crate so each proc-macro crate compiles
    // and caches its own minimal host binary independently.
    let mut by_crate: BTreeMap<String, Vec<usize>> = BTreeMap::new();
    for (ci, c) in calls.iter().enumerate() {
        by_crate
            .entry(entries[c.entry_idx].pm_crate.clone())
            .or_default()
            .push(ci);
    }

    let mut outputs: Vec<Option<String>> = vec![None; calls.len()];
    let jobs: Vec<_> = by_crate
        .into_values()
        .map(|indices| {
            let used_entries: BTreeSet<usize> =
                indices.iter().map(|&ci| calls[ci].entry_idx).collect();
            let (dep_crates, driver_src) =
                prepare_dispatcher_plan(cli, files, file_crates, entries, &used_entries);
            let mut by_owner: BTreeMap<Option<String>, (Vec<usize>, Vec<PmRequest>)> =
                BTreeMap::new();
            for &ci in &indices {
                let c = &calls[ci];
                let e = &entries[c.entry_idx];
                let owner_k = file_crates[c.fid].clone();
                let entry = by_owner.entry(owner_k).or_default();
                entry.0.push(ci);
                let item_src = if c.item_src.contains("#[cfg_attr(") {
                    let crate_cfg = crate_cfg_for(cli, cfg, file_crates[c.fid].as_deref());
                    expand_cfg_attrs_in_slice(&c.item_src, &crate_cfg)
                } else {
                    c.item_src.clone()
                };
                entry.1.push((
                    format!("{}::{}", e.pm_crate, e.fn_name),
                    c.attr_src.clone(),
                    item_src,
                ));
            }
            let owner_batches: Vec<OwnerBatch> = by_owner
                .into_iter()
                .map(|(owner_k, (idxs, reqs))| {
                    let envs = caller_crate_envs(cli, owner_k.as_deref());
                    (idxs, reqs, envs)
                })
                .collect();
            (dep_crates, driver_src, owner_batches)
        })
        .collect();
    let run_owner_batches =
        |bin: &Path, owner_batches: &[OwnerBatch]| -> Vec<(Vec<usize>, Option<Vec<String>>)> {
            owner_batches
                .iter()
                .map(|(idxs, reqs, envs)| (idxs.clone(), invoke_dispatcher(bin, reqs, envs)))
                .collect()
        };
    let cur_pm_depth = std::env::var("BADC_PM_DEPTH")
        .ok()
        .and_then(|s| s.parse::<u32>().ok())
        .unwrap_or(0);
    let max_workers = if cur_pm_depth > 0 {
        1
    } else {
        std::env::var("BADC_PM_JOBS")
            .ok()
            .and_then(|s| s.parse::<usize>().ok())
            .unwrap_or(2)
            .clamp(1, 8)
    };
    let batch_results: Vec<(Vec<usize>, Option<Vec<String>>)> = if jobs.len() <= 1
        || max_workers <= 1
    {
        jobs.into_iter()
            .enumerate()
            .flat_map(|(job_idx, (dep_crates, driver_src, owner_batches))| {
                if let Some(bin) = compile_or_get_dispatcher(cli, &dep_crates, &driver_src, job_idx)
                {
                    run_owner_batches(&bin, &owner_batches)
                } else {
                    Vec::new()
                }
            })
            .collect()
    } else {
        let next_idx = std::sync::atomic::AtomicUsize::new(0);
        let worker_count = max_workers.min(jobs.len());
        let jobs_ref = &jobs;
        let run_ref = &run_owner_batches;
        let next_ref = &next_idx;
        type BatchExpansionResult = (Vec<usize>, Option<Vec<String>>);
        let mut per_job: Vec<Vec<BatchExpansionResult>> =
            (0..jobs.len()).map(|_| Vec::new()).collect();
        let per_job_mu: Vec<std::sync::Mutex<Vec<BatchExpansionResult>>> =
            per_job.drain(..).map(std::sync::Mutex::new).collect();
        let per_job_ref = &per_job_mu;
        std::thread::scope(|scope| {
            let handles: Vec<_> = (0..worker_count)
                .map(|_| {
                    scope.spawn(move || {
                        loop {
                            let job_idx =
                                next_ref.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
                            if job_idx >= jobs_ref.len() {
                                break;
                            }
                            let (dep_crates, driver_src, owner_batches) = &jobs_ref[job_idx];
                            let res = if let Some(bin) =
                                compile_or_get_dispatcher(cli, dep_crates, driver_src, job_idx)
                            {
                                run_ref(&bin, owner_batches)
                            } else {
                                Vec::new()
                            };
                            *per_job_ref[job_idx].lock().unwrap() = res;
                        }
                    })
                })
                .collect();
            for h in handles {
                h.join().expect("proc-macro dispatcher thread panicked");
            }
        });
        per_job_mu
            .into_iter()
            .flat_map(|m| m.into_inner().unwrap())
            .collect()
    };
    for (indices, crate_outs) in batch_results {
        if let Some(crate_outs) = crate_outs {
            for (ci, out_s) in indices.into_iter().zip(crate_outs) {
                outputs[ci] = Some(out_s);
            }
        }
    }

    // Group parsed expansions by `(fid, ast_path, item_idx)` so we splice in
    // reverse index order within each container without shifting earlier indices.
    // Re-try calls that failed to parse whenever earlier proc-macro outputs
    // define new macros (e.g. `linkme::distributed_slice` declaration -> element).
    let mut by_slot: BTreeMap<(usize, Vec<AstStep>, usize), Vec<Item>> = BTreeMap::new();
    let mut extra_local_macros: BTreeMap<Option<String>, BTreeMap<String, MacroDef>> =
        BTreeMap::new();
    type ExternMacroTable = BTreeMap<String, BTreeMap<String, MacroDef>>;
    let mut merged_extern_macros: Option<ExternMacroTable> = None;
    let mut cfg_cache: BTreeMap<Option<String>, CfgContext> = BTreeMap::new();
    let mut scoped_cache: BTreeMap<Option<String>, Option<ExternMacroTable>> = BTreeMap::new();
    let mut pending: Vec<usize> = (0..calls.len()).collect();
    for pass in 0..4 {
        let mut next_pending: Vec<(usize, Vec<badc::rust::RustError>)> = Vec::new();
        let mut added_macros = false;
        for &ci in &pending {
            let call = &calls[ci];
            let Some(out_src) = outputs[ci].as_deref() else {
                continue;
            };
            if out_src.trim().is_empty() {
                continue;
            }
            let crate_name = file_crates[call.fid].as_deref();
            let file_cfg = cfg_cache
                .entry(file_crates[call.fid].clone())
                .or_insert_with(|| {
                    if let Some(cname) = crate_name {
                        let mut ec = CfgContext::for_target(cli.target);
                        ec.debug_assertions = super::rust::rust_debug_assertions_enabled(cli);
                        ec.test_mode = false;
                        for (target_crate, k, v) in &cli.front.rust_extern_cfgs {
                            if target_crate == cname {
                                match v {
                                    Some(val) => {
                                        ec.key_values
                                            .entry(k.clone())
                                            .or_default()
                                            .push(val.clone());
                                    }
                                    None => {
                                        ec.flags.insert(k.clone());
                                    }
                                }
                            }
                        }
                        ec
                    } else {
                        cfg.clone()
                    }
                })
                .clone();
            let env_lookup = |key: &str| {
                if let Some(cname) = crate_name
                    && let Some((_, _, val)) = cli
                        .front
                        .rust_extern_envs
                        .iter()
                        .rev()
                        .find(|(c, k, _)| c == cname && k == key)
                {
                    return Some(val.clone());
                }
                std::env::var(key).ok()
            };
            let base_ext = merged_extern_macros.as_ref().unwrap_or(extern_macros);
            let cached_scoped = scoped_cache
                .entry(file_crates[call.fid].clone())
                .or_insert_with(|| scoped_extern_macros_for(crate_name, base_ext, dep_map));
            let base_scoped_ext = cached_scoped.as_ref().unwrap_or(base_ext);
            let mut local_macros_owned =
                extra_local_macros.get(&file_crates[call.fid]).map(|extra| {
                    let mut m = file_scope_macros[call.fid].clone();
                    for (k, v) in extra {
                        m.insert(k.clone(), v.clone());
                    }
                    m
                });
            // Expose macros imported into the surrounding item/block scope (such as
            // `use mesh_worker::private;` -> `private::WORKERS!` or
            // `use vm_resource::private::STATIC_RESOLVERS;` -> `STATIC_RESOLVERS!`),
            // only when the expanded output actually invokes a macro referencing them.
            let mut alias_ext_owned: Option<BTreeMap<String, BTreeMap<String, MacroDef>>> = None;
            if !call.imported.is_empty() && out_src.contains('!') {
                let mut import_locals: Vec<(String, MacroDef)> = Vec::new();
                let mut import_ext_aliases: Vec<(String, BTreeMap<String, MacroDef>)> = Vec::new();
                for (local_name, (src_crate, src_item)) in &call.imported {
                    if !out_src.contains(local_name.as_str()) {
                        continue;
                    }
                    let resolved_src = resolve_dep_alias(crate_name, src_crate, dep_map);
                    if let Some(src_macros) = base_scoped_ext.get(resolved_src) {
                        if let Some(def) = src_macros
                            .get(src_item)
                            .or_else(|| src_macros.get(local_name))
                        {
                            import_locals.push((local_name.clone(), def.clone()));
                        } else if !base_scoped_ext.contains_key(local_name)
                            && !src_macros.is_empty()
                        {
                            import_ext_aliases.push((local_name.clone(), src_macros.clone()));
                        }
                    }
                }
                if !import_locals.is_empty() {
                    let m = local_macros_owned
                        .get_or_insert_with(|| file_scope_macros[call.fid].clone());
                    for (k, v) in import_locals {
                        m.entry(k).or_insert(v);
                    }
                }
                if !import_ext_aliases.is_empty() {
                    let mut em = base_scoped_ext.clone();
                    for (alias, macros) in import_ext_aliases {
                        em.entry(alias).or_insert(macros);
                    }
                    alias_ext_owned = Some(em);
                }
            }
            let eff_ext_macros = alias_ext_owned.as_ref().unwrap_or(base_scoped_ext);
            let eff_local_macros = local_macros_owned
                .as_ref()
                .unwrap_or(&file_scope_macros[call.fid]);
            let pm_expander = |segs: &[String], arg_src: &str| {
                func_pm.expand(crate_name, segs, arg_src, cli, files, file_crates)
            };
            let penv = ParseEnv {
                crate_name,
                mod_prefix: &[],
                extern_macros: Some(eff_ext_macros),
                initial_macros: Some(eff_local_macros),
                mod_loader: None,
                file_loader: None,
                bytes_loader: None,
                env_loader: Some(&env_lookup),
                proc_macro_expander: if func_pm.is_empty() {
                    None
                } else {
                    Some(&pm_expander)
                },
                disable_builtin_bitfield: cli
                    .front
                    .rust_externs
                    .iter()
                    .any(|(n, _)| n == "bitfield_struct" || n.starts_with("bitfield_struct__")),
            };
            let e = &entries[call.entry_idx];
            let vpath = format!("<proc-macro {}::{} #{ci}>", e.pm_crate, e.fn_name);
            let in_extern_blk = is_path_in_extern_block(&files[call.fid].ast.items, &call.ast_path);
            let wrapped_extern;
            let parse_src = if in_extern_blk {
                wrapped_extern = format!("extern \"C\" {{\n{out_src}\n}}");
                wrapped_extern.as_str()
            } else {
                out_src
            };
            match parse_with_env(parse_src, &vpath, &file_cfg, &penv) {
                Ok(mut parsed) => {
                    if in_extern_blk {
                        let mut unwrapped = Vec::new();
                        for it in parsed.ast.items {
                            if let ItemKind::ExternBlock(eb) = it.kind {
                                unwrapped.extend(eb.items);
                            } else {
                                unwrapped.push(it);
                            }
                        }
                        parsed.ast.items = unwrapped;
                    }
                    let crate_key = file_crates[call.fid].clone();
                    for (k, v) in &parsed.scope_macros {
                        let entry = extra_local_macros.entry(crate_key.clone()).or_default();
                        if !entry.contains_key(k) {
                            entry.insert(k.clone(), v.clone());
                            added_macros = true;
                        }
                    }
                    for (k, v) in &parsed.exported_macros {
                        let entry = extra_local_macros.entry(crate_key.clone()).or_default();
                        if !entry.contains_key(k) {
                            entry.insert(k.clone(), v.clone());
                            added_macros = true;
                        }
                        if let Some(cname) = crate_name {
                            let ext_map = merged_extern_macros
                                .get_or_insert_with(|| extern_macros.clone())
                                .entry(String::from(cname))
                                .or_default();
                            if !ext_map.contains_key(k) {
                                ext_map.insert(k.clone(), v.clone());
                                added_macros = true;
                                scoped_cache.clear();
                            }
                        }
                    }
                    if !parsed.ast.items.is_empty() {
                        for it in &parsed.ast.items {
                            if let Some(nm) = item_type_name(it)
                                && let Some(sl) = valid_item_slice(out_src, it)
                            {
                                let key = (call.fid, call.ast_path.clone(), String::from(nm));
                                if replace_item {
                                    pass1_slices.insert(key, String::from(sl));
                                } else {
                                    pass1_slices.entry(key).or_insert_with(|| String::from(sl));
                                }
                            }
                        }
                        let owned_src = String::from(out_src);
                        let map = LineMap::new(&owned_src);
                        extra_file_meta.push((vpath, owned_src, map));
                        by_slot
                            .entry((call.fid, call.ast_path.clone(), call.item_idx))
                            .or_default()
                            .extend(parsed.ast.items);
                    }
                }
                Err(errs) => {
                    next_pending.push((ci, errs));
                }
            }
        }
        if next_pending.is_empty() || !added_macros || pass == 3 {
            if std::env::var_os("BADC_PM_DEBUG").is_some() {
                for (ci, errs) in next_pending {
                    let call = &calls[ci];
                    let e = &entries[call.entry_idx];
                    let vpath = format!("<proc-macro {}::{} #{ci}>", e.pm_crate, e.fn_name);
                    if let Some(out_src) = outputs[ci].as_deref() {
                        let map = LineMap::new(out_src);
                        for err in &errs {
                            eprint_diagnostic(err.render_rich(&vpath, out_src, &map));
                        }
                    }
                }
            }
            break;
        }
        pending = next_pending.into_iter().map(|(ci, _)| ci).collect();
    }

    // Apply edits in reverse `(fid, ast_path, item_idx)` order so indices stay valid.
    for ((fid, ast_path, item_idx), new_items) in by_slot.into_iter().rev() {
        let Some(target) = resolve_target_mut(&mut files[fid].ast.items, &ast_path) else {
            continue;
        };
        match target {
            TargetList::Items(target_vec) => {
                if item_idx >= target_vec.len() {
                    continue;
                }
                if replace_item {
                    target_vec.splice(item_idx..=item_idx, new_items);
                } else {
                    let insert_at = item_idx + 1;
                    target_vec.splice(insert_at..insert_at, new_items);
                }
            }
            TargetList::Stmts(stmts) => {
                if item_idx >= stmts.len() {
                    continue;
                }
                let new_stmts: Vec<Stmt> = new_items
                    .into_iter()
                    .map(|it| {
                        let sp = it.span;
                        Stmt {
                            kind: StmtKind::Item(it),
                            span: sp,
                        }
                    })
                    .collect();
                if replace_item {
                    stmts.splice(item_idx..=item_idx, new_stmts);
                } else {
                    let insert_at = item_idx + 1;
                    stmts.splice(insert_at..insert_at, new_stmts);
                }
            }
        }
    }
    let _ = calls.first().and_then(|c| c.attr_idx);
    merged_extern_macros
}

enum TargetList<'a> {
    Items(&'a mut Vec<Item>),
    Stmts(&'a mut Vec<Stmt>),
}

fn is_path_in_extern_block(root_items: &[Item], ast_path: &[AstStep]) -> bool {
    let Some(last) = ast_path.last() else {
        return false;
    };
    if matches!(last, AstStep::ExternBlock(_)) {
        return true;
    }
    let AstStep::StmtItem(last_si) = *last else {
        return false;
    };
    enum RefCur<'a> {
        Items(&'a [Item]),
        Block(&'a Block),
        Expr(&'a Expr),
    }
    let mut cur = RefCur::Items(root_items);
    for step in &ast_path[..ast_path.len() - 1] {
        cur = match (cur, step) {
            (RefCur::Items(list), AstStep::Mod(i)) => match &list.get(*i) {
                Some(Item {
                    kind:
                        ItemKind::Mod {
                            items: Some(inner), ..
                        },
                    ..
                }) => RefCur::Items(inner),
                _ => return false,
            },
            (RefCur::Items(list), AstStep::Const(i)) => match &list.get(*i) {
                Some(Item {
                    kind: ItemKind::Const(c),
                    ..
                }) => RefCur::Expr(&c.init),
                _ => return false,
            },
            (RefCur::Items(list), AstStep::Fn(i)) => match &list.get(*i) {
                Some(Item {
                    kind: ItemKind::Fn(f),
                    ..
                }) => match f.body.as_deref() {
                    Some(b) => RefCur::Block(b),
                    None => return false,
                },
                _ => return false,
            },
            (RefCur::Items(list), AstStep::Impl(i)) => match &list.get(*i) {
                Some(Item {
                    kind: ItemKind::Impl(imp),
                    ..
                }) => RefCur::Items(&imp.items),
                _ => return false,
            },
            (RefCur::Items(list), AstStep::ExternBlock(i)) => match &list.get(*i) {
                Some(Item {
                    kind: ItemKind::ExternBlock(eb),
                    ..
                }) => RefCur::Items(&eb.items),
                _ => return false,
            },
            (RefCur::Items(list), AstStep::TraitFn(ti, fi)) => match &list.get(*ti) {
                Some(Item {
                    kind: ItemKind::Trait(tr),
                    ..
                }) => match tr.items.get(*fi) {
                    Some(TraitItem::Fn(f)) => match f.body.as_deref() {
                        Some(b) => RefCur::Block(b),
                        None => return false,
                    },
                    _ => return false,
                },
                _ => return false,
            },
            (RefCur::Block(blk), AstStep::StmtItem(si)) => match blk.stmts.get(*si) {
                Some(Stmt {
                    kind: StmtKind::Item(it),
                    ..
                }) => match &it.kind {
                    ItemKind::Mod {
                        items: Some(inner), ..
                    } => RefCur::Items(inner),
                    ItemKind::Const(c) => RefCur::Expr(&c.init),
                    ItemKind::Fn(f) => match f.body.as_deref() {
                        Some(b) => RefCur::Block(b),
                        None => return false,
                    },
                    ItemKind::Impl(imp) => RefCur::Items(&imp.items),
                    ItemKind::ExternBlock(eb) => RefCur::Items(&eb.items),
                    _ => return false,
                },
                _ => return false,
            },
            (RefCur::Block(blk), AstStep::StmtExpr(si)) => match blk.stmts.get(*si) {
                Some(Stmt {
                    kind: StmtKind::Expr { expr, .. },
                    ..
                }) => RefCur::Expr(expr),
                _ => return false,
            },
            (RefCur::Block(blk), AstStep::StmtLetInit(si)) => match blk.stmts.get(*si) {
                Some(Stmt {
                    kind: StmtKind::Let { init: Some(e), .. },
                    ..
                }) => RefCur::Expr(e),
                _ => return false,
            },
            (RefCur::Block(blk), AstStep::StmtLetElse(si)) => match blk.stmts.get(*si) {
                Some(Stmt {
                    kind:
                        StmtKind::Let {
                            else_blk: Some(b), ..
                        },
                    ..
                }) => RefCur::Block(b),
                _ => return false,
            },
            (RefCur::Block(blk), AstStep::BlockTail) => match blk.tail.as_deref() {
                Some(t) => RefCur::Expr(t),
                None => return false,
            },
            (RefCur::Expr(e), AstStep::ExprBlock) => match &e.kind {
                ExprKind::Block { block, .. } | ExprKind::ConstBlock(block) => RefCur::Block(block),
                _ => return false,
            },
            _ => return false,
        };
    }
    matches!(
        cur,
        RefCur::Block(blk)
            if matches!(
                blk.stmts.get(last_si),
                Some(Stmt {
                    kind: StmtKind::Item(Item {
                        kind: ItemKind::ExternBlock(_),
                        ..
                    }),
                    ..
                })
            )
    )
}

fn resolve_target_mut<'a>(
    root_items: &'a mut Vec<Item>,
    ast_path: &[AstStep],
) -> Option<TargetList<'a>> {
    enum Cursor<'a> {
        Items(&'a mut Vec<Item>),
        Block(&'a mut Block),
        Expr(&'a mut Expr),
    }
    let mut cur = Cursor::Items(root_items);
    for step in ast_path {
        cur = match (cur, step) {
            (Cursor::Items(items), AstStep::Mod(idx)) => match &mut items.get_mut(*idx)?.kind {
                ItemKind::Mod {
                    items: Some(inner), ..
                } => Cursor::Items(inner),
                _ => return None,
            },
            (Cursor::Items(items), AstStep::Const(idx)) => match &mut items.get_mut(*idx)?.kind {
                ItemKind::Const(c) => Cursor::Expr(&mut c.init),
                _ => return None,
            },
            (Cursor::Items(items), AstStep::Fn(idx)) => match &mut items.get_mut(*idx)?.kind {
                ItemKind::Fn(f) => Cursor::Block(std::rc::Rc::make_mut(f.body.as_mut()?)),
                _ => return None,
            },
            (Cursor::Items(items), AstStep::Impl(idx)) => match &mut items.get_mut(*idx)?.kind {
                ItemKind::Impl(imp) => Cursor::Items(&mut imp.items),
                _ => return None,
            },
            (Cursor::Items(items), AstStep::ExternBlock(idx)) => {
                match &mut items.get_mut(*idx)?.kind {
                    ItemKind::ExternBlock(eb) => Cursor::Items(&mut eb.items),
                    _ => return None,
                }
            }
            (Cursor::Items(items), AstStep::TraitFn(idx, ti)) => {
                match &mut items.get_mut(*idx)?.kind {
                    ItemKind::Trait(tr) => match tr.items.get_mut(*ti)? {
                        TraitItem::Fn(f) => Cursor::Block(std::rc::Rc::make_mut(f.body.as_mut()?)),
                        _ => return None,
                    },
                    _ => return None,
                }
            }
            (Cursor::Block(block), AstStep::StmtItem(si)) => {
                match &mut block.stmts.get_mut(*si)?.kind {
                    StmtKind::Item(item) => match &mut item.kind {
                        ItemKind::Mod {
                            items: Some(inner), ..
                        } => Cursor::Items(inner),
                        ItemKind::Const(c) => Cursor::Expr(&mut c.init),
                        ItemKind::Fn(f) => Cursor::Block(std::rc::Rc::make_mut(f.body.as_mut()?)),
                        ItemKind::Impl(imp) => Cursor::Items(&mut imp.items),
                        ItemKind::ExternBlock(eb) => Cursor::Items(&mut eb.items),
                        _ => return None,
                    },
                    _ => return None,
                }
            }
            (Cursor::Block(block), AstStep::StmtExpr(si)) => {
                match &mut block.stmts.get_mut(*si)?.kind {
                    StmtKind::Expr { expr, .. } => Cursor::Expr(expr),
                    _ => return None,
                }
            }
            (Cursor::Block(block), AstStep::StmtLetInit(si)) => {
                match &mut block.stmts.get_mut(*si)?.kind {
                    StmtKind::Let {
                        init: Some(expr), ..
                    } => Cursor::Expr(expr),
                    _ => return None,
                }
            }
            (Cursor::Block(block), AstStep::StmtLetElse(si)) => {
                match &mut block.stmts.get_mut(*si)?.kind {
                    StmtKind::Let {
                        else_blk: Some(eb), ..
                    } => Cursor::Block(eb),
                    _ => return None,
                }
            }
            (Cursor::Block(block), AstStep::BlockTail) => Cursor::Expr(block.tail.as_deref_mut()?),
            (Cursor::Expr(expr), AstStep::ExprBlock) => match &mut expr.kind {
                ExprKind::Block { block, .. } | ExprKind::ConstBlock(block) => Cursor::Block(block),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprIfCond) => match &mut expr.kind {
                ExprKind::If { cond, .. } => Cursor::Expr(cond),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprIfThen) => match &mut expr.kind {
                ExprKind::If { then_blk, .. } | ExprKind::IfLet { then_blk, .. } => {
                    Cursor::Block(then_blk)
                }
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprIfElse) => match &mut expr.kind {
                ExprKind::If {
                    else_expr: Some(ee),
                    ..
                }
                | ExprKind::IfLet {
                    else_expr: Some(ee),
                    ..
                } => Cursor::Expr(ee),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprMatchScrutinee) => match &mut expr.kind {
                ExprKind::Match { scrutinee, .. } => Cursor::Expr(scrutinee),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprMatchArm(ai)) => match &mut expr.kind {
                ExprKind::Match { arms, .. } => Cursor::Expr(&mut arms.get_mut(*ai)?.body),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprLoopBody) => match &mut expr.kind {
                ExprKind::Loop { body, .. }
                | ExprKind::While { body, .. }
                | ExprKind::WhileLet { body, .. }
                | ExprKind::For { body, .. } => Cursor::Block(body),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprCallArg(ai)) => match &mut expr.kind {
                ExprKind::Call { args, .. } => Cursor::Expr(args.get_mut(*ai)?),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprMethodRecv) => match &mut expr.kind {
                ExprKind::MethodCall { receiver, .. } => Cursor::Expr(receiver),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprMethodArg(ai)) => match &mut expr.kind {
                ExprKind::MethodCall { args, .. } => Cursor::Expr(args.get_mut(*ai)?),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprClosureBody) => match &mut expr.kind {
                ExprKind::Closure { body, .. } => Cursor::Expr(body),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprAsyncBody) => match &mut expr.kind {
                ExprKind::Async { body, .. } => Cursor::Block(body),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprUnary) => match &mut expr.kind {
                ExprKind::Unary { expr: inner, .. }
                | ExprKind::Try(inner)
                | ExprKind::Cast { expr: inner, .. } => Cursor::Expr(inner),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprFieldBase) => match &mut expr.kind {
                ExprKind::Field { base, .. } => Cursor::Expr(base),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprBinaryLhs) => match &mut expr.kind {
                ExprKind::Binary { lhs, .. } => Cursor::Expr(lhs),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprBinaryRhs) => match &mut expr.kind {
                ExprKind::Binary { rhs, .. } => Cursor::Expr(rhs),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprTupleElem(ei)) => match &mut expr.kind {
                ExprKind::Tuple(elems) => Cursor::Expr(elems.get_mut(*ei)?),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprArrayElem(ei)) => match &mut expr.kind {
                ExprKind::Array(elems) => Cursor::Expr(elems.get_mut(*ei)?),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprReturnVal) => match &mut expr.kind {
                ExprKind::Return { value: Some(v) } => Cursor::Expr(v),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprBreakVal) => match &mut expr.kind {
                ExprKind::Break { value: Some(v), .. } => Cursor::Expr(v),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprLetScrutinee) => match &mut expr.kind {
                ExprKind::IfLet { scrutinee, .. } | ExprKind::Let { scrutinee, .. } => {
                    Cursor::Expr(scrutinee)
                }
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprAssignRhs) => match &mut expr.kind {
                ExprKind::Assign { rhs, .. } | ExprKind::CompoundAssign { rhs, .. } => {
                    Cursor::Expr(rhs)
                }
                _ => return None,
            },
            _ => return None,
        };
    }
    match cur {
        Cursor::Items(items) => Some(TargetList::Items(items)),
        Cursor::Block(block) => Some(TargetList::Stmts(&mut block.stmts)),
        Cursor::Expr(_) => None,
    }
}
