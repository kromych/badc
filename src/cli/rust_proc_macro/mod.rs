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

use badc::rust::ast::*;
use badc::rust::{CfgContext, FileId, LineMap, MacroDef, ParseEnv, SourceFile, parse_with_env};

use super::args::Cli;
use super::diag::eprint_diagnostic;

mod collect;
mod driver;
mod render;

use collect::*;
use driver::*;
use render::*;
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
            let raw_first = eff_segs.first()?;
            let first = if let Some(own) = owner
                && (own == raw_first.as_str()
                    || own.split("__v").next() == Some(raw_first.as_str()))
            {
                own
            } else {
                resolve_dep_alias(owner, raw_first, &self.dep_map)
            };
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
                })
                .or_else(|| {
                    self.qual
                        .iter()
                        .filter(|((c, n), _)| n == last && c.split("__v").next() == Some(first))
                        .map(|(_, &idx)| idx)
                        .min()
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
    "__badc_origin_file",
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
    let crate_macro_use_attrs =
        collect_crate_macro_use_imports(files, file_crates, dep_map, &attr_qual);
    let crate_macro_use_derives =
        collect_crate_macro_use_imports(files, file_crates, dep_map, &derive_qual);

    // Pass 1: expand `#[proc_macro_attribute]` invocations (replaces item).
    // Run multiple rounds so stacked attribute macros on the same item (e.g.
    // multiple `#[optfield::optfield(...)]` on one struct) all expand in order.
    let mut pass1_slices: BTreeMap<(usize, Vec<AstStep>, String), String> = BTreeMap::new();
    let mut pass1_extern_macros: Option<BTreeMap<String, BTreeMap<String, MacroDef>>> = None;
    let mut expanded_attrs: BTreeSet<(usize, Vec<AstStep>, usize, String, String)> =
        BTreeSet::new();
    let mut extra_pm_deps: BTreeMap<String, BTreeSet<String>> = BTreeMap::new();
    for _round in 0..4 {
        let mut attr_calls = Vec::new();
        for fid in 0..files.len() {
            let owner = file_crates[fid].as_deref();
            let imported = collect_file_imported_names(
                owner,
                &files[fid].ast.items,
                dep_map,
                &attr_qual,
                crate_macro_use_attrs.get(&file_crates[fid]),
            );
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
        attr_calls.retain(|c| {
            file_crates[c.fid].as_deref() != Some(entries[c.entry_idx].pm_crate.as_str())
                && !expanded_attrs.contains(&(
                    c.fid,
                    c.ast_path.clone(),
                    c.entry_idx,
                    c.attr_src.clone(),
                    c.item_src.clone(),
                ))
        });
        for c in &attr_calls {
            expanded_attrs.insert((
                c.fid,
                c.ast_path.clone(),
                c.entry_idx,
                c.attr_src.clone(),
                c.item_src.clone(),
            ));
        }
        if attr_calls.is_empty() {
            break;
        }
        for c in &attr_calls {
            if let Some(owner) = &file_crates[c.fid] {
                extra_pm_deps
                    .entry(owner.clone())
                    .or_default()
                    .insert(entries[c.entry_idx].pm_crate.clone());
            }
        }
        let ext_in = pass1_extern_macros.as_ref().unwrap_or(extern_macros);
        if let Some(updated_ext) = run_and_splice(
            cli,
            cfg,
            files,
            file_crates,
            file_scope_macros,
            ext_in,
            dep_map,
            func_pm,
            &entries,
            &attr_calls,
            true,
            &mut pass1_slices,
            &extra_pm_deps,
            extra_file_meta,
        ) {
            pass1_extern_macros = Some(updated_ext);
        }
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
            let imported = collect_file_imported_names(
                owner,
                &files[fid].ast.items,
                dep_map,
                &derive_qual,
                crate_macro_use_derives.get(&file_crates[fid]),
            );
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
        for c in &derive_calls {
            if let Some(owner) = &file_crates[c.fid] {
                extra_pm_deps
                    .entry(owner.clone())
                    .or_default()
                    .insert(entries[c.entry_idx].pm_crate.clone());
            }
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
            &extra_pm_deps,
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
                let imported = collect_file_imported_names(
                    owner,
                    &files[fid].ast.items,
                    dep_map,
                    &dist_qual,
                    crate_macro_use_attrs.get(&file_crates[fid]),
                );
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
                    &extra_pm_deps,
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
            ItemKind::Mod(md) => {
                if let Some(inner) = &mut md.items {
                    rewrite_macro_pinned_drop_items(inner, pp_crate);
                }
            }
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
            ItemKind::Mod(__md)
                if let ModDecl {
                    items: Some(inner), ..
                } = __md.as_ref() =>
            {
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
            ItemKind::Mod(__md)
                if let ModDecl {
                    name,
                    items: Some(inner),
                    ..
                } = __md.as_ref() =>
            {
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
            ItemKind::Mod(__md)
                if let ModDecl {
                    items: Some(inner), ..
                } = __md.as_ref() =>
            {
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

fn collect_crate_macro_use_imports(
    files: &[SourceFile],
    file_crates: &[Option<String>],
    dep_map: &DepMap,
    qual: &BTreeMap<(String, String), usize>,
) -> BTreeMap<Option<String>, BTreeMap<String, (String, String)>> {
    let mut out: BTreeMap<Option<String>, BTreeMap<String, (String, String)>> = BTreeMap::new();
    for (fid, sf) in files.iter().enumerate() {
        let owner_key = file_crates.get(fid).cloned().unwrap_or(None);
        let owner = owner_key.as_deref();
        for item in &sf.ast.items {
            let ItemKind::ExternCrate(ec) = &item.kind else {
                continue;
            };
            let Some(mu_attr) = item
                .attrs
                .iter()
                .find(|a| a.path.last().map(String::as_str) == Some("macro_use"))
            else {
                continue;
            };
            let filter: BTreeSet<&str> = match &mu_attr.args {
                AttrArgs::List(metas) => metas
                    .iter()
                    .filter_map(|m| match m {
                        AttrMeta::Word(w) => Some(w.as_str()),
                        _ => None,
                    })
                    .collect(),
                _ => BTreeSet::new(),
            };
            let resolved = resolve_dep_alias(owner, &ec.name, dep_map);
            let entry = out.entry(owner_key.clone()).or_default();
            for (c, name) in qual.keys() {
                if c == resolved && (filter.is_empty() || filter.contains(name.as_str())) {
                    entry.insert(name.clone(), (ec.name.clone(), name.clone()));
                }
            }
        }
    }
    out
}

fn collect_file_imported_names(
    owner: Option<&str>,
    items: &[Item],
    dep_map: &DepMap,
    qual: &BTreeMap<(String, String), usize>,
    base: Option<&BTreeMap<String, (String, String)>>,
) -> BTreeMap<String, (String, String)> {
    let mut map = base.cloned().unwrap_or_default();
    let mut raw = Vec::new();
    for item in items {
        if let ItemKind::Use(tree) = &item.kind {
            collect_use_reexports(&[], tree, &mut raw);
        }
    }
    for (src_crate, src_item, _) in &raw {
        if !src_crate.is_empty() && src_item == "*" {
            let resolved = resolve_dep_alias(owner, src_crate, dep_map);
            for (c, name) in qual.keys() {
                if c == resolved {
                    map.insert(name.clone(), (src_crate.clone(), name.clone()));
                }
            }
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
                    kind: ItemKind::Mod(__md),
                    ..
                }) if let ModDecl {
                    name,
                    items: Some(inner),
                    ..
                } = __md.as_ref() =>
                {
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
                    kind: StmtKind::Let(__ls),
                    ..
                }) if let LetStmt { init: Some(e), .. } = __ls.as_ref() => {
                    scope.push(format!("sli:{si}"));
                    RefCursor::Expr(e)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Block(blk), AstStep::StmtLetElse(si)) => match blk.stmts.get(*si) {
                Some(Stmt {
                    kind: StmtKind::Let(__ls),
                    ..
                }) if let LetStmt {
                    else_blk: Some(b), ..
                } = __ls.as_ref() =>
                {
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
                    ItemKind::Mod(__md)
                        if let ModDecl {
                            name,
                            items: Some(inner),
                            ..
                        } = __md.as_ref() =>
                    {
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
            (RefCursor::Expr(e), AstStep::ExprIfCond) => match &e.kind {
                ExprKind::If { cond, .. } => {
                    scope.push(String::from("ifc"));
                    RefCursor::Expr(cond)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Expr(e), AstStep::ExprIfThen) => match &e.kind {
                ExprKind::If { then_blk, .. } => {
                    scope.push(String::from("ift"));
                    RefCursor::Block(then_blk)
                }
                ExprKind::IfLet(__il) => {
                    let IfLetExpr { then_blk, .. } = __il.as_ref();
                    scope.push(String::from("ift"));
                    RefCursor::Block(then_blk)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Expr(e), AstStep::ExprIfElse) => match &e.kind {
                ExprKind::If {
                    else_expr: Some(ee),
                    ..
                } => {
                    scope.push(String::from("ife"));
                    RefCursor::Expr(ee)
                }
                ExprKind::IfLet(__il)
                    if let IfLetExpr {
                        else_expr: Some(ee),
                        ..
                    } = __il.as_ref() =>
                {
                    scope.push(String::from("ife"));
                    RefCursor::Expr(ee)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Expr(e), AstStep::ExprMatchScrutinee) => match &e.kind {
                ExprKind::Match { scrutinee, .. } => {
                    scope.push(String::from("ms"));
                    RefCursor::Expr(scrutinee)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Expr(e), AstStep::ExprMatchArm(ai)) => match &e.kind {
                ExprKind::Match { arms, .. } => match arms.get(*ai) {
                    Some(arm) => {
                        scope.push(format!("ma:{ai}"));
                        RefCursor::Expr(&arm.body)
                    }
                    None => return (scope, String::new(), 0, 0),
                },
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Expr(e), AstStep::ExprLoopBody) => match &e.kind {
                ExprKind::Loop { body, .. } => {
                    scope.push(String::from("lp"));
                    RefCursor::Block(body)
                }
                ExprKind::For(__fe) => {
                    let ForExpr { body, .. } = __fe.as_ref();
                    scope.push(String::from("lp"));
                    RefCursor::Block(body)
                }
                ExprKind::While(__wh) => {
                    let WhileExpr { body, .. } = __wh.as_ref();
                    scope.push(String::from("lp"));
                    RefCursor::Block(body)
                }
                ExprKind::WhileLet(__wl) => {
                    let WhileLetExpr { body, .. } = __wl.as_ref();
                    scope.push(String::from("lp"));
                    RefCursor::Block(body)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Expr(e), AstStep::ExprCallArg(ai)) => match &e.kind {
                ExprKind::Call { args, .. } => match args.get(*ai) {
                    Some(a) => {
                        scope.push(format!("ca:{ai}"));
                        RefCursor::Expr(a)
                    }
                    None => return (scope, String::new(), 0, 0),
                },
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Expr(e), AstStep::ExprMethodRecv) => match &e.kind {
                ExprKind::MethodCall(__mc) => {
                    let MethodCallExpr { receiver, .. } = __mc.as_ref();
                    scope.push(String::from("mr"));
                    RefCursor::Expr(receiver)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Expr(e), AstStep::ExprMethodArg(ai)) => match &e.kind {
                ExprKind::MethodCall(__mc) => {
                    let MethodCallExpr { args, .. } = __mc.as_ref();
                    match args.get(*ai) {
                        Some(a) => {
                            scope.push(format!("mta:{ai}"));
                            RefCursor::Expr(a)
                        }
                        None => return (scope, String::new(), 0, 0),
                    }
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Expr(e), AstStep::ExprClosureBody) => match &e.kind {
                ExprKind::Closure { body, .. } => {
                    scope.push(String::from("cl"));
                    RefCursor::Expr(body)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Expr(e), AstStep::ExprAsyncBody) => match &e.kind {
                ExprKind::Async(__ae) => {
                    let AsyncExpr { body, .. } = __ae.as_ref();
                    scope.push(String::from("async"));
                    RefCursor::Block(body)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Expr(e), AstStep::ExprUnary) => match &e.kind {
                ExprKind::Unary { expr: inner, .. }
                | ExprKind::Try(inner)
                | ExprKind::Cast { expr: inner, .. } => {
                    scope.push(String::from("un"));
                    RefCursor::Expr(inner)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Expr(e), AstStep::ExprFieldBase) => match &e.kind {
                ExprKind::Field { base, .. } => {
                    scope.push(String::from("fb"));
                    RefCursor::Expr(base)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Expr(e), AstStep::ExprBinaryLhs) => match &e.kind {
                ExprKind::Binary { lhs, .. } => {
                    scope.push(String::from("bl"));
                    RefCursor::Expr(lhs)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Expr(e), AstStep::ExprBinaryRhs) => match &e.kind {
                ExprKind::Binary { rhs, .. } => {
                    scope.push(String::from("br"));
                    RefCursor::Expr(rhs)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Expr(e), AstStep::ExprTupleElem(ei)) => match &e.kind {
                ExprKind::Tuple(elems) => match elems.get(*ei) {
                    Some(el) => {
                        scope.push(format!("te:{ei}"));
                        RefCursor::Expr(el)
                    }
                    None => return (scope, String::new(), 0, 0),
                },
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Expr(e), AstStep::ExprArrayElem(ei)) => match &e.kind {
                ExprKind::Array(elems) => match elems.get(*ei) {
                    Some(el) => {
                        scope.push(format!("ae:{ei}"));
                        RefCursor::Expr(el)
                    }
                    None => return (scope, String::new(), 0, 0),
                },
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Expr(e), AstStep::ExprReturnVal) => match &e.kind {
                ExprKind::Return { value: Some(v) } => {
                    scope.push(String::from("ret"));
                    RefCursor::Expr(v)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Expr(e), AstStep::ExprBreakVal) => match &e.kind {
                ExprKind::Break { value: Some(v), .. } => {
                    scope.push(String::from("brk"));
                    RefCursor::Expr(v)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Expr(e), AstStep::ExprLetScrutinee) => match &e.kind {
                ExprKind::Let { scrutinee, .. } => {
                    scope.push(String::from("ls"));
                    RefCursor::Expr(scrutinee)
                }
                ExprKind::IfLet(__il) => {
                    let IfLetExpr { scrutinee, .. } = __il.as_ref();
                    scope.push(String::from("ls"));
                    RefCursor::Expr(scrutinee)
                }
                _ => return (scope, String::new(), 0, 0),
            },
            (RefCursor::Expr(e), AstStep::ExprAssignRhs) => match &e.kind {
                ExprKind::Assign { rhs, .. } | ExprKind::CompoundAssign { rhs, .. } => {
                    scope.push(String::from("ar"));
                    RefCursor::Expr(rhs)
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
