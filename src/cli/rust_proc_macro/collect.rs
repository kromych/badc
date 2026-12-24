//! Proc-macro attribute and derive call-site discovery.

use super::*;

pub(super) fn extract_preceding_doc_comments(src: &str, item_start: usize) -> String {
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

pub(super) fn valid_item_slice<'a>(src: &'a str, item: &Item) -> Option<&'a str> {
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
pub(super) fn try_collect_attr_item(
    fid: usize,
    owner: Option<&str>,
    idx: usize,
    item: &Item,
    src: &str,
    imported: &Imports,
    dep_map: &DepMap,
    attr_qual: &BTreeMap<(String, String), usize>,
    attr_short: &BTreeMap<String, usize>,
    path: &[ItemStep],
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
                path: path.to_vec(),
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

/// Visits the items of `list` and of the lists inside them, except for those of an item for which
/// `visit` returns false. `imported` holds the names that `use` declarations around the list bind.
fn walk_items(
    list: &[Item],
    path: &mut Vec<ItemStep>,
    imported: &Imports,
    visit: &mut dyn FnMut(&Item, usize, &[ItemStep], &Imports) -> bool,
) {
    for (idx, item) in list.iter().enumerate() {
        if !visit(item, idx, path, imported) {
            continue;
        }
        if let Some(inner) = item_list(item) {
            path.push(ItemStep::Items(idx));
            if matches!(item.kind, ItemKind::Mod(_)) {
                walk_items(inner, path, &with_imports(imported, inner), visit);
            } else {
                walk_items(inner, path, imported, visit);
            }
            path.pop();
        }
        for (n, block) in item.blocks.iter().enumerate() {
            path.push(ItemStep::Block(idx, n));
            walk_block(block, path, imported, visit);
            path.pop();
        }
    }
}

fn walk_block(
    block: &BlockItems,
    path: &mut Vec<ItemStep>,
    imported: &Imports,
    visit: &mut dyn FnMut(&Item, usize, &[ItemStep], &Imports) -> bool,
) {
    let imported = with_imports(imported, &block.items);
    walk_items(&block.items, path, &imported, visit);
    for (n, inner) in block.blocks.iter().enumerate() {
        path.push(ItemStep::Inner(n));
        walk_block(inner, path, &imported, visit);
        path.pop();
    }
}

fn with_imports(outer: &Imports, items: &[Item]) -> Imports {
    let mut imported = outer.clone();
    imported.extend(collect_imported_names(items));
    imported
}

#[allow(clippy::too_many_arguments)]
pub(super) fn collect_attr_calls(
    fid: usize,
    owner: Option<&str>,
    items: &[Item],
    src: &str,
    imported: &Imports,
    dep_map: &DepMap,
    attr_qual: &BTreeMap<(String, String), usize>,
    attr_short: &BTreeMap<String, usize>,
    out: &mut Vec<PendingCall>,
) {
    walk_items(
        items,
        &mut Vec::new(),
        imported,
        &mut |item, idx, path, imported| {
            !try_collect_attr_item(
                fid, owner, idx, item, src, imported, dep_map, attr_qual, attr_short, path, out,
            )
        },
    );
}

#[allow(clippy::too_many_arguments)]
pub(super) fn try_collect_derive_item(
    fid: usize,
    owner: Option<&str>,
    idx: usize,
    item: &Item,
    src: &str,
    pass1_slices: &BTreeMap<(usize, Vec<ItemStep>, String), String>,
    imported: &Imports,
    dep_map: &DepMap,
    derive_qual: &BTreeMap<(String, String), usize>,
    derive_short: &BTreeMap<String, usize>,
    path: &[ItemStep],
    out: &mut Vec<PendingCall>,
) {
    let override_slice = item_type_name(item)
        .and_then(|nm| pass1_slices.get(&(fid, path.to_vec(), String::from(nm))))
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
                    path: path.to_vec(),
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
pub(super) fn collect_derive_calls(
    fid: usize,
    owner: Option<&str>,
    items: &[Item],
    src: &str,
    pass1_slices: &BTreeMap<(usize, Vec<ItemStep>, String), String>,
    imported: &Imports,
    dep_map: &DepMap,
    derive_qual: &BTreeMap<(String, String), usize>,
    derive_short: &BTreeMap<String, usize>,
    out: &mut Vec<PendingCall>,
) {
    walk_items(
        items,
        &mut Vec::new(),
        imported,
        &mut |item, idx, path, imported| {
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
                path,
                out,
            );
            true
        },
    );
}
