//! Self-hosted procedural macro expansion for the Rust CLI driver.
//!
//! Discovers `#[proc_macro_attribute]` and `#[proc_macro_derive]` entrypoints
//! in `--extern` crates, compiles a cached host dispatcher executable using
//! `badc` itself, runs it on invoked items, and splices the parsed AST items
//! back into the module graph before semantic analysis.

use std::collections::{BTreeMap, BTreeSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::UNIX_EPOCH;

use badc::rust::ast::{
    Attr, AttrArgs, AttrMeta, Block, Expr, ExprKind, FnParam, GenericArg, Item, ItemKind, StmtKind,
    StructKind, TraitItem, TypeExpr, TypeExprKind, UseTree,
};
use badc::rust::{CfgContext, FileId, LineMap, MacroDef, ParseEnv, SourceFile, parse_with_env};

use super::args::Cli;
use super::diag::eprint_diagnostic;

#[derive(Clone, Debug)]
enum ProcMacroKind {
    Attribute,
    Derive { trait_name: String },
}

#[derive(Clone, Debug)]
struct ProcMacroEntry {
    pm_crate: String,
    fn_name: String,
    kind: ProcMacroKind,
}

#[derive(Clone, Debug)]
struct PendingCall {
    fid: usize,
    mod_path: Vec<usize>,
    item_idx: usize,
    entry_idx: usize,
    attr_idx: Option<usize>,
    attr_src: String,
    item_src: String,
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
    extra_file_meta: &mut Vec<(String, String, LineMap)>,
) {
    if std::env::var_os("BADC_NO_PROC_MACRO").is_some() || extern_crates.is_empty() {
        return;
    }

    let (entries, pm_crates) = discover_proc_macros(files, extern_crates);
    if entries.is_empty() {
        return;
    }

    let (attr_qual, attr_short, derive_qual, derive_short) =
        build_lookup_tables(&entries, files, extern_crates);

    // Pass 1: expand `#[proc_macro_attribute]` invocations (replaces item).
    let mut attr_calls = Vec::new();
    for fid in 0..files.len() {
        if file_crates[fid]
            .as_ref()
            .is_some_and(|c| pm_crates.contains(c))
        {
            continue;
        }
        let mut mod_path = Vec::new();
        collect_attr_calls(
            fid,
            &files[fid].ast.items,
            &file_texts[fid],
            &attr_qual,
            &attr_short,
            &mut mod_path,
            &mut attr_calls,
        );
    }
    let mut pass1_slices: BTreeMap<(usize, Vec<usize>, String), String> = BTreeMap::new();
    if !attr_calls.is_empty() {
        run_and_splice(
            cli,
            cfg,
            files,
            file_crates,
            file_scope_macros,
            extern_macros,
            &entries,
            &attr_calls,
            true,
            &mut pass1_slices,
            extra_file_meta,
        );
    }

    // Pass 2: expand `#[proc_macro_derive]` invocations (appends items).
    let mut derive_calls = Vec::new();
    for fid in 0..files.len() {
        if file_crates[fid]
            .as_ref()
            .is_some_and(|c| pm_crates.contains(c))
        {
            continue;
        }
        let imported = collect_imported_names(&files[fid].ast.items);
        let mut mod_path = Vec::new();
        collect_derive_calls(
            fid,
            &files[fid].ast.items,
            &file_texts[fid],
            &pass1_slices,
            &imported,
            &derive_qual,
            &derive_short,
            &mut mod_path,
            &mut derive_calls,
        );
    }
    if !derive_calls.is_empty() {
        let mut unused_slices = BTreeMap::new();
        run_and_splice(
            cli,
            cfg,
            files,
            file_crates,
            file_scope_macros,
            extern_macros,
            &entries,
            &derive_calls,
            false,
            &mut unused_slices,
            extra_file_meta,
        );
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
    extern_crates: &BTreeMap<String, FileId>,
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
        }
    }

    // Propagate re-exports (`pub use pm_crate::macro_name;` or `pub use pm_crate::*;`).
    for _ in 0..3 {
        let mut changed = false;
        for (cname, &root_fid) in extern_crates {
            let Some(sf) = files.get(root_fid.0 as usize) else {
                continue;
            };
            let mut reexports: Vec<(String, String, Option<String>)> = Vec::new();
            for item in &sf.ast.items {
                if let ItemKind::Use(tree) = &item.kind {
                    collect_use_reexports(&[], tree, &mut reexports);
                }
            }
            for (src_crate, src_item, alias) in reexports {
                if src_item == "*" {
                    let aqual_add: Vec<_> = attr_qual
                        .iter()
                        .filter(|((c, _), _)| c == &src_crate)
                        .map(|((_, n), &idx)| ((cname.clone(), n.clone()), idx))
                        .collect();
                    for (k, v) in aqual_add {
                        if attr_qual.insert(k, v).is_none() {
                            changed = true;
                        }
                    }
                    let dqual_add: Vec<_> = derive_qual
                        .iter()
                        .filter(|((c, _), _)| c == &src_crate)
                        .map(|((_, n), &idx)| ((cname.clone(), n.clone()), idx))
                        .collect();
                    for (k, v) in dqual_add {
                        if derive_qual.insert(k, v).is_none() {
                            changed = true;
                        }
                    }
                } else {
                    let exported_name = alias.unwrap_or_else(|| src_item.clone());
                    if let Some(&idx) = attr_qual.get(&(src_crate.clone(), src_item.clone()))
                        && attr_qual
                            .insert((cname.clone(), exported_name.clone()), idx)
                            .is_none()
                    {
                        changed = true;
                    }
                    if let Some(&idx) = derive_qual.get(&(src_crate, src_item))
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

fn collect_use_reexports(
    prefix: &[String],
    tree: &UseTree,
    out: &mut Vec<(String, String, Option<String>)>,
) {
    match tree {
        UseTree::Path { prefix: seg, rest } => {
            let mut p = prefix.to_vec();
            p.push(seg.clone());
            collect_use_reexports(&p, rest, out);
        }
        UseTree::Name { name, alias } => {
            if let Some(first) = prefix.first() {
                out.push((first.clone(), name.clone(), alias.clone()));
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

fn collect_imported_names(items: &[Item]) -> BTreeMap<String, String> {
    let mut map = BTreeMap::new();
    let mut raw = Vec::new();
    for item in items {
        if let ItemKind::Use(tree) = &item.kind {
            collect_use_reexports(&[], tree, &mut raw);
        }
    }
    for (src_crate, src_item, alias) in raw {
        if src_item != "*" {
            let local = alias.unwrap_or(src_item);
            map.insert(local, src_crate);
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
    ok.then_some(slice)
}

fn collect_attr_calls(
    fid: usize,
    items: &[Item],
    src: &str,
    attr_qual: &BTreeMap<(String, String), usize>,
    attr_short: &BTreeMap<String, usize>,
    mod_path: &mut Vec<usize>,
    out: &mut Vec<PendingCall>,
) {
    for (idx, item) in items.iter().enumerate() {
        let mut matched: Option<(usize, usize)> = None;
        for (ai, attr) in item.attrs.iter().enumerate() {
            if attr.path.len() >= 2 {
                let first = &attr.path[0];
                let last = attr.path.last().unwrap();
                if let Some(&eidx) = attr_qual.get(&(first.clone(), last.clone())) {
                    matched = Some((ai, eidx));
                    break;
                }
            } else if attr.path.len() == 1 {
                let name = &attr.path[0];
                if !BUILTIN_ATTRS.contains(&name.as_str())
                    && let Some(&eidx) = attr_short.get(name)
                {
                    matched = Some((ai, eidx));
                    break;
                }
            }
        }
        if let Some((ai, eidx)) = matched
            && let Some(body_slice) = valid_item_slice(src, item)
        {
            let attr_src = format_attr_args_inner(&item.attrs[ai].args);
            let mut item_src = extract_preceding_doc_comments(src, item.span.start as usize);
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
                mod_path: mod_path.clone(),
                item_idx: idx,
                entry_idx: eidx,
                attr_idx: Some(ai),
                attr_src,
                item_src,
            });
            continue;
        }
        if let ItemKind::Mod {
            items: Some(inner), ..
        } = &item.kind
        {
            mod_path.push(idx);
            collect_attr_calls(fid, inner, src, attr_qual, attr_short, mod_path, out);
            mod_path.pop();
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn collect_derive_calls(
    fid: usize,
    items: &[Item],
    src: &str,
    pass1_slices: &BTreeMap<(usize, Vec<usize>, String), String>,
    imported: &BTreeMap<String, String>,
    derive_qual: &BTreeMap<(String, String), usize>,
    derive_short: &BTreeMap<String, usize>,
    mod_path: &mut Vec<usize>,
    out: &mut Vec<PendingCall>,
) {
    for (idx, item) in items.iter().enumerate() {
        let override_slice = item_type_name(item)
            .and_then(|nm| pass1_slices.get(&(fid, mod_path.clone(), String::from(nm))))
            .map(String::as_str);
        if matches!(
            item.kind,
            ItemKind::Struct(_) | ItemKind::Enum(_) | ItemKind::Union(_)
        ) && let Some(body_slice) = override_slice.or_else(|| valid_item_slice(src, item))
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
                        let segs: Vec<&str> = w.split("::").collect();
                        let last = *segs.last().unwrap_or(&"");
                        if BUILTIN_DERIVES.contains(&last) {
                            continue;
                        }
                        let eidx = if segs.len() >= 2 {
                            derive_qual
                                .get(&(String::from(segs[0]), String::from(last)))
                                .copied()
                        } else if let Some(src_crate) = imported.get(last) {
                            derive_qual
                                .get(&(src_crate.clone(), String::from(last)))
                                .copied()
                                .or_else(|| derive_short.get(last).copied())
                        } else {
                            None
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
                let mut item_src = if override_slice.is_none() {
                    extract_preceding_doc_comments(src, item.span.start as usize)
                } else {
                    String::new()
                };
                for a in &item.attrs {
                    if a.path.len() == 1 && (a.path[0] == "cfg" || a.path[0] == "cfg_attr") {
                        continue;
                    }
                    item_src.push_str(&format_outer_attr(a));
                    item_src.push('\n');
                }
                item_src.push_str(body_slice);
                for ei in matched_entries {
                    out.push(PendingCall {
                        fid,
                        mod_path: mod_path.clone(),
                        item_idx: idx,
                        entry_idx: ei,
                        attr_idx: None,
                        attr_src: String::new(),
                        item_src: item_src.clone(),
                    });
                }
            }
        }
        if let ItemKind::Mod {
            items: Some(inner), ..
        } = &item.kind
        {
            mod_path.push(idx);
            let mut sub_imp = imported.clone();
            sub_imp.extend(collect_imported_names(inner));
            collect_derive_calls(
                fid,
                inner,
                src,
                pass1_slices,
                &sub_imp,
                derive_qual,
                derive_short,
                mod_path,
                out,
            );
            mod_path.pop();
        }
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
    let mut needed = seed_crates.clone();
    loop {
        let mut added = Vec::new();
        for (fid, fc) in file_crates.iter().enumerate() {
            let Some(cname) = fc.as_ref() else {
                continue;
            };
            if !needed.contains(cname) {
                continue;
            }
            let mut refs = BTreeSet::new();
            collect_ast_crate_refs(&files[fid].ast.items, &all_names, &mut refs);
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

fn record_path_root(segs: &[String], all_names: &BTreeSet<String>, out: &mut BTreeSet<String>) {
    if segs.len() >= 2
        && let Some(first) = segs.first()
        && all_names.contains(first)
    {
        out.insert(first.clone());
    }
}

fn collect_ast_crate_refs(
    items: &[Item],
    all_names: &BTreeSet<String>,
    out: &mut BTreeSet<String>,
) {
    for item in items {
        match &item.kind {
            ItemKind::Use(tree) => collect_use_roots(tree, all_names, out),
            ItemKind::ExternCrate { name, .. } => {
                if all_names.contains(name) {
                    out.insert(name.clone());
                }
            }
            ItemKind::Mod {
                items: Some(inner), ..
            } => collect_ast_crate_refs(inner, all_names, out),
            ItemKind::Fn(f) => {
                for p in &f.params {
                    if let FnParam::Typed { ty, .. } = p {
                        collect_ty_crate_refs(ty, all_names, out);
                    }
                }
                if let Some(r) = &f.ret {
                    collect_ty_crate_refs(r, all_names, out);
                }
                if let Some(b) = &f.body {
                    collect_block_crate_refs(b, all_names, out);
                }
            }
            ItemKind::Impl(imp) => {
                if let Some((tp, args)) = &imp.trait_path {
                    record_path_root(tp, all_names, out);
                    for a in args {
                        if let GenericArg::Type(t) = a {
                            collect_ty_crate_refs(t, all_names, out);
                        }
                    }
                }
                collect_ty_crate_refs(&imp.target, all_names, out);
                collect_ast_crate_refs(&imp.items, all_names, out);
            }
            ItemKind::Struct(s) => match &s.kind {
                StructKind::Named(fs) => {
                    for f in fs {
                        collect_ty_crate_refs(&f.ty, all_names, out);
                    }
                }
                StructKind::Tuple(fs) => {
                    for f in fs {
                        collect_ty_crate_refs(&f.ty, all_names, out);
                    }
                }
                StructKind::Unit => {}
            },
            ItemKind::Enum(e) => {
                for v in &e.variants {
                    match &v.kind {
                        StructKind::Named(fs) => {
                            for f in fs {
                                collect_ty_crate_refs(&f.ty, all_names, out);
                            }
                        }
                        StructKind::Tuple(fs) => {
                            for f in fs {
                                collect_ty_crate_refs(&f.ty, all_names, out);
                            }
                        }
                        StructKind::Unit => {}
                    }
                }
            }
            ItemKind::TypeAlias { ty, .. } => collect_ty_crate_refs(ty, all_names, out),
            ItemKind::Const(c) => {
                collect_ty_crate_refs(&c.ty, all_names, out);
                collect_expr_crate_refs(&c.init, all_names, out);
            }
            ItemKind::Static(s) => {
                collect_ty_crate_refs(&s.ty, all_names, out);
                if let Some(init) = &s.init {
                    collect_expr_crate_refs(init, all_names, out);
                }
            }
            ItemKind::Trait(t) => {
                for ti in &t.items {
                    if let TraitItem::Fn(f) = ti {
                        for p in &f.params {
                            if let FnParam::Typed { ty, .. } = p {
                                collect_ty_crate_refs(ty, all_names, out);
                            }
                        }
                        if let Some(r) = &f.ret {
                            collect_ty_crate_refs(r, all_names, out);
                        }
                        if let Some(b) = &f.body {
                            collect_block_crate_refs(b, all_names, out);
                        }
                    }
                }
            }
            _ => {}
        }
    }
}

fn collect_use_roots(tree: &UseTree, all_names: &BTreeSet<String>, out: &mut BTreeSet<String>) {
    match tree {
        UseTree::Path { prefix, .. } => {
            if all_names.contains(prefix) {
                out.insert(prefix.clone());
            }
        }
        UseTree::Name { name, .. } => {
            if all_names.contains(name) {
                out.insert(name.clone());
            }
        }
        UseTree::Group(subs) => {
            for s in subs {
                collect_use_roots(s, all_names, out);
            }
        }
        UseTree::Glob => {}
    }
}

fn collect_ty_crate_refs(ty: &TypeExpr, all_names: &BTreeSet<String>, out: &mut BTreeSet<String>) {
    match &ty.kind {
        TypeExprKind::Path { segs, args } => {
            record_path_root(segs, all_names, out);
            for a in args {
                if let GenericArg::Type(t) = a {
                    collect_ty_crate_refs(t, all_names, out);
                }
            }
        }
        TypeExprKind::Ref { inner, .. }
        | TypeExprKind::Ptr { inner, .. }
        | TypeExprKind::Slice(inner)
        | TypeExprKind::Array(inner, _) => {
            collect_ty_crate_refs(inner, all_names, out);
        }
        TypeExprKind::Tuple(es) => {
            for e in es {
                collect_ty_crate_refs(e, all_names, out);
            }
        }
        TypeExprKind::FnPtr { params, ret, .. } => {
            for p in params {
                collect_ty_crate_refs(p, all_names, out);
            }
            if let Some(r) = ret {
                collect_ty_crate_refs(r, all_names, out);
            }
        }
        TypeExprKind::Qualified {
            self_ty,
            trait_path,
            ..
        } => {
            collect_ty_crate_refs(self_ty, all_names, out);
            if let Some(tp) = trait_path {
                record_path_root(tp, all_names, out);
            }
        }
        _ => {}
    }
}

fn collect_block_crate_refs(b: &Block, all_names: &BTreeSet<String>, out: &mut BTreeSet<String>) {
    for stmt in &b.stmts {
        match &stmt.kind {
            StmtKind::Let {
                ty, init, else_blk, ..
            } => {
                if let Some(t) = ty {
                    collect_ty_crate_refs(t, all_names, out);
                }
                if let Some(e) = init {
                    collect_expr_crate_refs(e, all_names, out);
                }
                if let Some(eb) = else_blk {
                    collect_block_crate_refs(eb, all_names, out);
                }
            }
            StmtKind::Expr { expr, .. } => collect_expr_crate_refs(expr, all_names, out),
            StmtKind::Item(it) => collect_ast_crate_refs(core::slice::from_ref(it), all_names, out),
        }
    }
    if let Some(t) = &b.tail {
        collect_expr_crate_refs(t, all_names, out);
    }
}

fn collect_expr_crate_refs(e: &Expr, all_names: &BTreeSet<String>, out: &mut BTreeSet<String>) {
    match &e.kind {
        ExprKind::Path {
            segs,
            parent_ty_args,
            ty_args,
        } => {
            record_path_root(segs, all_names, out);
            for a in parent_ty_args.iter().chain(ty_args.iter()) {
                if let GenericArg::Type(t) = a {
                    collect_ty_crate_refs(t, all_names, out);
                }
            }
        }
        ExprKind::Call { callee, args } => {
            collect_expr_crate_refs(callee, all_names, out);
            for a in args {
                collect_expr_crate_refs(a, all_names, out);
            }
        }
        ExprKind::MethodCall {
            receiver,
            ty_args,
            args,
            ..
        } => {
            collect_expr_crate_refs(receiver, all_names, out);
            for a in ty_args {
                if let GenericArg::Type(t) = a {
                    collect_ty_crate_refs(t, all_names, out);
                }
            }
            for a in args {
                collect_expr_crate_refs(a, all_names, out);
            }
        }
        ExprKind::Binary { lhs, rhs, .. }
        | ExprKind::Assign { lhs, rhs }
        | ExprKind::CompoundAssign { lhs, rhs, .. } => {
            collect_expr_crate_refs(lhs, all_names, out);
            collect_expr_crate_refs(rhs, all_names, out);
        }
        ExprKind::Unary { expr, .. } | ExprKind::Try(expr) | ExprKind::Field { base: expr, .. } => {
            collect_expr_crate_refs(expr, all_names, out)
        }
        ExprKind::Cast { expr, ty } => {
            collect_expr_crate_refs(expr, all_names, out);
            collect_ty_crate_refs(ty, all_names, out);
        }
        ExprKind::Index { base, index } => {
            collect_expr_crate_refs(base, all_names, out);
            collect_expr_crate_refs(index, all_names, out);
        }
        ExprKind::Tuple(es) | ExprKind::Array(es) => {
            for x in es {
                collect_expr_crate_refs(x, all_names, out);
            }
        }
        ExprKind::ArrayRepeat { value, count } => {
            collect_expr_crate_refs(value, all_names, out);
            collect_expr_crate_refs(count, all_names, out);
        }
        ExprKind::StructLit {
            path, fields, base, ..
        } => {
            record_path_root(path, all_names, out);
            for (_, fe) in fields {
                collect_expr_crate_refs(fe, all_names, out);
            }
            if let Some(r) = base {
                collect_expr_crate_refs(r, all_names, out);
            }
        }
        ExprKind::Block { block, .. } | ExprKind::ConstBlock(block) => {
            collect_block_crate_refs(block, all_names, out);
        }
        ExprKind::If {
            cond,
            then_blk,
            else_expr,
        } => {
            collect_expr_crate_refs(cond, all_names, out);
            collect_block_crate_refs(then_blk, all_names, out);
            if let Some(ee) = else_expr {
                collect_expr_crate_refs(ee, all_names, out);
            }
        }
        ExprKind::IfLet {
            scrutinee,
            then_blk,
            else_expr,
            ..
        } => {
            collect_expr_crate_refs(scrutinee, all_names, out);
            collect_block_crate_refs(then_blk, all_names, out);
            if let Some(ee) = else_expr {
                collect_expr_crate_refs(ee, all_names, out);
            }
        }
        ExprKind::Match { scrutinee, arms } => {
            collect_expr_crate_refs(scrutinee, all_names, out);
            for arm in arms {
                if let Some(g) = &arm.guard {
                    collect_expr_crate_refs(g, all_names, out);
                }
                collect_expr_crate_refs(&arm.body, all_names, out);
            }
        }
        ExprKind::While { cond, body, .. } => {
            collect_expr_crate_refs(cond, all_names, out);
            collect_block_crate_refs(body, all_names, out);
        }
        ExprKind::WhileLet {
            scrutinee, body, ..
        } => {
            collect_expr_crate_refs(scrutinee, all_names, out);
            collect_block_crate_refs(body, all_names, out);
        }
        ExprKind::Loop { body, .. } => collect_block_crate_refs(body, all_names, out),
        ExprKind::For { iter, body, .. } => {
            collect_expr_crate_refs(iter, all_names, out);
            collect_block_crate_refs(body, all_names, out);
        }
        ExprKind::Closure { body, ret, .. } => {
            if let Some(r) = ret {
                collect_ty_crate_refs(r, all_names, out);
            }
            collect_expr_crate_refs(body, all_names, out);
        }
        ExprKind::Return { value } | ExprKind::Break { value, .. } => {
            if let Some(v) = value {
                collect_expr_crate_refs(v, all_names, out);
            }
        }
        ExprKind::Range { start, end, .. } => {
            if let Some(s) = start {
                collect_expr_crate_refs(s, all_names, out);
            }
            if let Some(en) = end {
                collect_expr_crate_refs(en, all_names, out);
            }
        }
        ExprKind::Let { scrutinee, .. } => collect_expr_crate_refs(scrutinee, all_names, out),
        ExprKind::QualifiedPath {
            self_ty,
            trait_path,
            ..
        } => {
            collect_ty_crate_refs(self_ty, all_names, out);
            if let Some(tp) = trait_path {
                record_path_root(tp, all_names, out);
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

fn build_or_get_dispatcher(
    cli: &Cli,
    files: &[SourceFile],
    file_crates: &[Option<String>],
    entries: &[ProcMacroEntry],
    used_entries: &BTreeSet<usize>,
) -> Option<PathBuf> {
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
            ProcMacroKind::Derive { .. } => {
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

    let cache_dir = std::env::temp_dir().join("badc_pm_cache");
    let _ = std::fs::create_dir_all(&cache_dir);
    let bin_path = cache_dir.join(format!("pm_{h:016x}"));
    if bin_path.is_file() {
        return Some(bin_path);
    }

    let pid = std::process::id();
    let src_path = cache_dir.join(format!("pm_{h:016x}_{pid}.rs"));
    let tmp_bin = cache_dir.join(format!("pm_{h:016x}_{pid}.tmp"));
    std::fs::write(&src_path, &driver_src).ok()?;

    let mut cmd = Command::new(&exe);
    cmd.env("BADC_NO_PROC_MACRO", "1");
    for (cname, cpath) in &cli.front.rust_externs {
        if dep_crates.contains(cname) {
            cmd.arg("--extern").arg(format!("{cname}={cpath}"));
        }
    }
    for (cname, k, v) in &cli.front.rust_extern_cfgs {
        if dep_crates.contains(cname) {
            match v {
                Some(val) => {
                    cmd.arg("--extern-cfg")
                        .arg(format!("{cname}:{k}=\"{val}\""));
                }
                None => {
                    cmd.arg("--extern-cfg").arg(format!("{cname}:{k}"));
                }
            }
        }
    }
    for (cname, k, v) in &cli.front.rust_extern_envs {
        if dep_crates.contains(cname) {
            cmd.arg("--extern-env").arg(format!("{cname}:{k}={v}"));
        }
    }
    cmd.arg(&src_path).arg("-o").arg(&tmp_bin);

    let out = cmd.output().ok()?;
    let _ = std::fs::remove_file(&src_path);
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

fn invoke_dispatcher(bin: &Path, requests: &[(String, String, String)]) -> Option<Vec<String>> {
    let mut child = Command::new(bin)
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
                "badc: note: proc-macro runner failed:\n{}",
                String::from_utf8_lossy(&output.stderr)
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

#[allow(clippy::too_many_arguments)]
fn run_and_splice(
    cli: &Cli,
    cfg: &CfgContext,
    files: &mut [SourceFile],
    file_crates: &[Option<String>],
    file_scope_macros: &[BTreeMap<String, MacroDef>],
    extern_macros: &BTreeMap<String, BTreeMap<String, MacroDef>>,
    entries: &[ProcMacroEntry],
    calls: &[PendingCall],
    replace_item: bool,
    pass1_slices: &mut BTreeMap<(usize, Vec<usize>, String), String>,
    extra_file_meta: &mut Vec<(String, String, LineMap)>,
) {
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
    for (_pm_crate, indices) in by_crate {
        let used_entries: BTreeSet<usize> = indices.iter().map(|&ci| calls[ci].entry_idx).collect();
        let Some(bin) = build_or_get_dispatcher(cli, files, file_crates, entries, &used_entries)
        else {
            continue;
        };
        let requests: Vec<(String, String, String)> = indices
            .iter()
            .map(|&ci| {
                let c = &calls[ci];
                let e = &entries[c.entry_idx];
                (
                    format!("{}::{}", e.pm_crate, e.fn_name),
                    c.attr_src.clone(),
                    c.item_src.clone(),
                )
            })
            .collect();
        if let Some(crate_outs) = invoke_dispatcher(&bin, &requests) {
            for (ci, out_s) in indices.into_iter().zip(crate_outs) {
                outputs[ci] = Some(out_s);
            }
        }
    }

    // Group parsed expansions by `(fid, mod_path, item_idx)` so we splice in
    // reverse index order within each module without shifting earlier indices.
    let mut by_slot: BTreeMap<(usize, Vec<usize>, usize), Vec<Item>> = BTreeMap::new();
    for (ci, (call, out_opt)) in calls.iter().zip(outputs).enumerate() {
        let Some(out_src) = out_opt else {
            continue;
        };
        if out_src.trim().is_empty() {
            continue;
        }
        let crate_name = file_crates[call.fid].as_deref();
        let is_extern = crate_name.is_some();
        let file_cfg = if is_extern {
            let mut ec = CfgContext::for_target(cli.target);
            ec.debug_assertions = !cli.front.optimize;
            ec.test_mode = false;
            if let Some(cname) = crate_name {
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
            }
            ec
        } else {
            cfg.clone()
        };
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
        let penv = ParseEnv {
            crate_name,
            extern_macros: Some(extern_macros),
            initial_macros: Some(&file_scope_macros[call.fid]),
            mod_loader: None,
            file_loader: None,
            env_loader: Some(&env_lookup),
        };
        let e = &entries[call.entry_idx];
        let vpath = format!("<proc-macro {}::{} #{ci}>", e.pm_crate, e.fn_name);
        match parse_with_env(&out_src, &vpath, &file_cfg, &penv) {
            Ok(parsed) => {
                if !parsed.ast.items.is_empty() {
                    if replace_item {
                        for it in &parsed.ast.items {
                            if let Some(nm) = item_type_name(it)
                                && let Some(sl) = valid_item_slice(&out_src, it)
                            {
                                pass1_slices.insert(
                                    (call.fid, call.mod_path.clone(), String::from(nm)),
                                    String::from(sl),
                                );
                            }
                        }
                    }
                    let map = LineMap::new(&out_src);
                    extra_file_meta.push((vpath, out_src, map));
                    by_slot
                        .entry((call.fid, call.mod_path.clone(), call.item_idx))
                        .or_default()
                        .extend(parsed.ast.items);
                }
            }
            Err(errs) => {
                if std::env::var_os("BADC_PM_DEBUG").is_some() {
                    let map = LineMap::new(&out_src);
                    for err in &errs {
                        eprint_diagnostic(err.render_rich(&vpath, &out_src, &map));
                    }
                }
            }
        }
    }

    // Apply edits in reverse `(fid, mod_path, item_idx)` order so indices stay valid.
    for ((fid, mod_path, item_idx), new_items) in by_slot.into_iter().rev() {
        let Some(target_vec) = resolve_item_vec_mut(&mut files[fid].ast.items, &mod_path) else {
            continue;
        };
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
    let _ = calls.first().and_then(|c| c.attr_idx);
}

fn resolve_item_vec_mut<'a>(
    mut items: &'a mut Vec<Item>,
    mod_path: &[usize],
) -> Option<&'a mut Vec<Item>> {
    for &idx in mod_path {
        let item = items.get_mut(idx)?;
        match &mut item.kind {
            ItemKind::Mod {
                items: Some(inner), ..
            } => {
                items = inner;
            }
            _ => return None,
        }
    }
    Some(items)
}
