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
pub(super) fn collect_attr_calls_in_item_children(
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
        ItemKind::Mod(__md)
            if let ModDecl {
                items: Some(inner), ..
            } = __md.as_ref() =>
        {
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
pub(super) fn collect_attr_calls_in_block(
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
            StmtKind::Let(__ls) => {
                let LetStmt { init, else_blk, .. } = __ls.as_ref();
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
pub(super) fn collect_attr_calls_in_expr(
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
        ExprKind::IfLet(__il) => {
            let IfLetExpr {
                scrutinee,
                then_blk,
                else_expr,
                ..
            } = __il.as_ref();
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
        ExprKind::Loop { body, .. } => {
            ast_path.push(AstStep::ExprLoopBody);
            collect_attr_calls_in_block(
                fid, owner, body, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
        }
        ExprKind::While(__wh) => {
            let WhileExpr { body, .. } = __wh.as_ref();
            ast_path.push(AstStep::ExprLoopBody);
            collect_attr_calls_in_block(
                fid, owner, body, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
        }
        ExprKind::WhileLet(__wl) => {
            let WhileLetExpr { body, .. } = __wl.as_ref();
            ast_path.push(AstStep::ExprLoopBody);
            collect_attr_calls_in_block(
                fid, owner, body, src, imported, dep_map, attr_qual, attr_short, ast_path, out,
            );
            ast_path.pop();
        }
        ExprKind::For(__fe) => {
            let ForExpr { body, .. } = __fe.as_ref();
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
        ExprKind::MethodCall(__mc) => {
            let MethodCallExpr { receiver, args, .. } = __mc.as_ref();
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
        ExprKind::Async(__ae) => {
            let AsyncExpr { body, .. } = __ae.as_ref();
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
pub(super) fn collect_attr_calls(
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
pub(super) fn try_collect_derive_item(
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
pub(super) fn collect_derive_calls_in_item_children(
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
        ItemKind::Mod(__md)
            if let ModDecl {
                items: Some(inner), ..
            } = __md.as_ref() =>
        {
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
pub(super) fn collect_derive_calls_in_block(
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
            StmtKind::Let(__ls) => {
                let LetStmt { init, else_blk, .. } = __ls.as_ref();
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
pub(super) fn collect_derive_calls_in_expr(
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
        ExprKind::IfLet(__il) => {
            let IfLetExpr {
                scrutinee,
                then_blk,
                else_expr,
                ..
            } = __il.as_ref();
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
        ExprKind::Loop { body, .. } => {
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
        ExprKind::While(__wh) => {
            let WhileExpr { body, .. } = __wh.as_ref();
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
        ExprKind::WhileLet(__wl) => {
            let WhileLetExpr { body, .. } = __wl.as_ref();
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
        ExprKind::For(__fe) => {
            let ForExpr { body, .. } = __fe.as_ref();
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
        ExprKind::MethodCall(__mc) => {
            let MethodCallExpr { receiver, args, .. } = __mc.as_ref();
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
        ExprKind::Async(__ae) => {
            let AsyncExpr { body, .. } = __ae.as_ref();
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
pub(super) fn collect_derive_calls(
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
