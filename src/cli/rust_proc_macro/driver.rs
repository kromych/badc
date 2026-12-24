//! Proc-macro dispatcher compilation, execution, and AST splicing.

use super::*;

pub(super) fn compute_transitive_externs(
    seed_crates: &BTreeSet<String>,
    cli: &Cli,
    files: &[SourceFile],
    file_crates: &[Option<String>],
    extra_pm_deps: &BTreeMap<String, BTreeSet<String>>,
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
        for (owner, pms) in extra_pm_deps {
            if needed.contains(owner) {
                for pm in pms {
                    if !needed.contains(pm) {
                        added.push(pm.clone());
                    }
                }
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
pub(super) fn collect_source_macro_crate_refs(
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
            let mut last_seg = ident;
            let mut k = i;
            while k < bytes.len() && bytes[k].is_ascii_whitespace() {
                k += 1;
            }
            let mut has_colon_colon = false;
            let mut p = k;
            if k + 1 < bytes.len() && bytes[k] == b':' && bytes[k + 1] == b':' {
                has_colon_colon = true;
                while p + 1 < bytes.len() && bytes[p] == b':' && bytes[p + 1] == b':' {
                    p += 2;
                    while p < bytes.len() && bytes[p].is_ascii_whitespace() {
                        p += 1;
                    }
                    if p < bytes.len() && is_id_start(bytes[p]) {
                        let s0 = p;
                        p += 1;
                        while p < bytes.len() && is_id_cont(bytes[p]) {
                            p += 1;
                        }
                        last_seg = &src[s0..p];
                        while p < bytes.len() && bytes[p].is_ascii_whitespace() {
                            p += 1;
                        }
                    } else {
                        break;
                    }
                }
            }
            if p < bytes.len() && bytes[p] == b'!' {
                if has_colon_colon && all_names.contains(ident) && !locals.contains(ident) {
                    out.insert(String::from(ident));
                }
                if matches!(
                    last_seg,
                    "quote" | "quote_spanned" | "parse_quote" | "parse_quote_spanned"
                ) {
                    let mut q = p + 1;
                    while q < bytes.len() && bytes[q].is_ascii_whitespace() {
                        q += 1;
                    }
                    if q < bytes.len() && matches!(bytes[q], b'{' | b'(' | b'[') {
                        let mut depth = 0usize;
                        while q < bytes.len() {
                            if let Some(next) = skip_rust_non_code(bytes, q) {
                                q = next;
                                continue;
                            }
                            match bytes[q] {
                                b'{' | b'(' | b'[' => {
                                    depth += 1;
                                    q += 1;
                                }
                                b'}' | b')' | b']' => {
                                    depth = depth.saturating_sub(1);
                                    q += 1;
                                    if depth == 0 {
                                        break;
                                    }
                                }
                                _ => q += 1,
                            }
                        }
                        i = q;
                        continue;
                    }
                }
            }
        } else {
            i += 1;
        }
    }
}

pub(super) fn collect_local_item_names(items: &[Item], out: &mut BTreeSet<String>) {
    // Only type/module-namespace items can shadow a path root like `mod::Item`
    // or `use crate_name::*;`. Value-namespace items (`fn`, `const`, `static`)
    // and macros live in separate namespaces (e.g. `use perf::*; pub fn perf`).
    for item in items {
        match &item.kind {
            ItemKind::TypeAlias(__ta) => {
                let TypeAliasDecl { name, .. } = __ta.as_ref();
                out.insert(name.clone());
            }
            ItemKind::Mod(__md) => {
                let ModDecl { name, .. } = __md.as_ref();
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

pub(super) fn collect_use_local_bindings(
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

pub(super) fn record_path_root(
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

pub(super) fn record_attr_str_crate_ref(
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

pub(super) fn collect_attr_meta_crate_refs(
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

pub(super) fn collect_ast_crate_refs(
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
            ItemKind::ExternCrate(__ec) => {
                let ExternCrateDecl { name, .. } = __ec.as_ref();
                if all_names.contains(name) {
                    out.insert(name.clone());
                }
            }
            ItemKind::Mod(__md)
                if let ModDecl {
                    items: Some(inner), ..
                } = __md.as_ref() =>
            {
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
            ItemKind::TypeAlias(__ta) => {
                let TypeAliasDecl { ty, .. } = __ta.as_ref();
                collect_ty_crate_refs(ty, all_names, locals, out)
            }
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

pub(super) fn collect_use_roots(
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

pub(super) fn collect_ty_crate_refs(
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
        TypeExprKind::FnPtr(__fp) => {
            let FnPtrTypeExpr { params, ret, .. } = __fp.as_ref();
            for p in params {
                collect_ty_crate_refs(p, all_names, locals, out);
            }
            if let Some(r) = ret {
                collect_ty_crate_refs(r, all_names, locals, out);
            }
        }
        TypeExprKind::Qualified(__qt) => {
            let QualifiedTypeExpr {
                self_ty,
                trait_path,
                ..
            } = __qt.as_ref();
            collect_ty_crate_refs(self_ty, all_names, locals, out);
            if let Some(tp) = trait_path {
                record_path_root(tp, all_names, locals, out);
            }
        }
        _ => {}
    }
}

pub(super) fn collect_block_crate_refs(
    b: &Block,
    all_names: &BTreeSet<String>,
    locals: &BTreeSet<String>,
    out: &mut BTreeSet<String>,
) {
    for stmt in &b.stmts {
        match &stmt.kind {
            StmtKind::Let(__ls) => {
                let LetStmt {
                    ty, init, else_blk, ..
                } = __ls.as_ref();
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

pub(super) fn collect_expr_crate_refs(
    e: &Expr,
    all_names: &BTreeSet<String>,
    locals: &BTreeSet<String>,
    out: &mut BTreeSet<String>,
) {
    match &e.kind {
        ExprKind::Path { segs, args: __pa } => {
            let parent_ty_args = __pa.parent_ty_args();
            let ty_args = __pa.ty_args();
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
        ExprKind::MethodCall(__mc) => {
            let MethodCallExpr {
                receiver,
                ty_args,
                args,
                ..
            } = __mc.as_ref();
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
        ExprKind::StructLit(__sl) => {
            let StructLitExpr {
                path, fields, base, ..
            } = __sl.as_ref();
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
        ExprKind::IfLet(__il) => {
            let IfLetExpr {
                scrutinee,
                then_blk,
                else_expr,
                ..
            } = __il.as_ref();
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
        ExprKind::While(__wh) => {
            let WhileExpr { cond, body, .. } = __wh.as_ref();
            collect_expr_crate_refs(cond, all_names, locals, out);
            collect_block_crate_refs(body, all_names, locals, out);
        }
        ExprKind::WhileLet(__wl) => {
            let WhileLetExpr {
                scrutinee, body, ..
            } = __wl.as_ref();
            collect_expr_crate_refs(scrutinee, all_names, locals, out);
            collect_block_crate_refs(body, all_names, locals, out);
        }
        ExprKind::Loop { body, .. } => collect_block_crate_refs(body, all_names, locals, out),
        ExprKind::For(__fe) => {
            let ForExpr { iter, body, .. } = __fe.as_ref();
            collect_expr_crate_refs(iter, all_names, locals, out);
            collect_block_crate_refs(body, all_names, locals, out);
        }
        ExprKind::Closure { body, ret, .. } => {
            if let Some(r) = ret {
                collect_ty_crate_refs(r, all_names, locals, out);
            }
            collect_expr_crate_refs(body, all_names, locals, out);
        }
        ExprKind::Async(__ae) => {
            let AsyncExpr { body, ret, .. } = __ae.as_ref();
            if let Some(r) = ret {
                collect_ty_crate_refs(r, all_names, locals, out);
            }
            collect_block_crate_refs(body, all_names, locals, out);
        }
        ExprKind::InlineAsm(__ia) => {
            let InlineAsmExpr { operands, .. } = __ia.as_ref();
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
        ExprKind::QualifiedPath(__qe) => {
            let QualifiedPathExpr {
                self_ty,
                trait_path,
                ..
            } = __qe.as_ref();
            collect_ty_crate_refs(self_ty, all_names, locals, out);
            if let Some(tp) = trait_path {
                record_path_root(tp, all_names, locals, out);
            }
        }
        _ => {}
    }
}

pub(super) fn fnv1a_update(mut h: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x1000_0000_01b3);
    }
    h
}

pub(super) fn prepare_dispatcher_plan(
    cli: &Cli,
    files: &[SourceFile],
    file_crates: &[Option<String>],
    entries: &[ProcMacroEntry],
    used_entries: &BTreeSet<usize>,
    extra_pm_deps: &BTreeMap<String, BTreeSet<String>>,
) -> (BTreeSet<String>, String) {
    let mut seed_crates = BTreeSet::new();
    for &ei in used_entries {
        seed_crates.insert(entries[ei].pm_crate.clone());
    }
    let dep_crates =
        compute_transitive_externs(&seed_crates, cli, files, file_crates, extra_pm_deps);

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

pub(super) fn main() {{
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

pub(super) fn build_or_get_dispatcher(
    cli: &Cli,
    files: &[SourceFile],
    file_crates: &[Option<String>],
    entries: &[ProcMacroEntry],
    used_entries: &BTreeSet<usize>,
) -> Option<PathBuf> {
    let (dep_crates, driver_src) = prepare_dispatcher_plan(
        cli,
        files,
        file_crates,
        entries,
        used_entries,
        &BTreeMap::new(),
    );
    compile_or_get_dispatcher(cli, &dep_crates, &driver_src, 0)
}

pub(super) fn compile_or_get_dispatcher(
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
    let pm_debug_assertions = super::super::rust::rust_debug_assertions_enabled(cli);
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

pub(super) fn caller_crate_envs(cli: &Cli, owner: Option<&str>) -> Vec<(String, String)> {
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

pub(super) fn resolve_short_via_deps(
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

pub(super) fn invoke_dispatcher(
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

pub(super) fn crate_cfg_for(cli: &Cli, base_cfg: &CfgContext, owner: Option<&str>) -> CfgContext {
    let Some(cname) = owner else {
        return base_cfg.clone();
    };
    let mut ec = CfgContext::for_target(cli.target);
    ec.debug_assertions = super::super::rust::rust_debug_assertions_enabled(cli);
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

pub(super) fn skip_rust_non_code(bytes: &[u8], i: usize) -> Option<usize> {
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
pub(super) fn expand_cfg_attrs_in_slice(vs: &str, cfg: &CfgContext) -> String {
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
pub(super) fn run_and_splice(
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
    extra_pm_deps: &BTreeMap<String, BTreeSet<String>>,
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
            let (dep_crates, driver_src) = prepare_dispatcher_plan(
                cli,
                files,
                file_crates,
                entries,
                &used_entries,
                extra_pm_deps,
            );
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
    let mut extra_file_macros: BTreeMap<usize, BTreeMap<String, MacroDef>> = BTreeMap::new();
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
                        ec.debug_assertions =
                            super::super::rust::rust_debug_assertions_enabled(cli);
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
            let mut local_macros_owned = {
                let crate_extra = extra_local_macros.get(&file_crates[call.fid]);
                let file_extra = extra_file_macros.get(&call.fid);
                if crate_extra.is_some() || file_extra.is_some() {
                    let mut m = file_scope_macros[call.fid].clone();
                    if let Some(extra) = crate_extra {
                        for (k, v) in extra {
                            m.entry(k.clone()).or_insert_with(|| v.clone());
                        }
                    }
                    if let Some(extra) = file_extra {
                        for (k, v) in extra {
                            m.insert(k.clone(), v.clone());
                        }
                    }
                    Some(m)
                } else {
                    None
                }
            };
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
                macro_recursion_limit: super::super::rust::crate_recursion_limit(
                    files,
                    file_crates,
                    crate_name,
                ),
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
                        // Only record macros genuinely introduced by this proc-macro
                        // expansion, scoped to the owning file so file-local `use`
                        // macro imports (e.g. `use pretty_assertions::assert_eq;`)
                        // never leak into unrelated files of the same crate.
                        if eff_local_macros.contains_key(k) {
                            continue;
                        }
                        let entry = extra_file_macros.entry(call.fid).or_default();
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
                        fn tag_origin_file_items(items: &mut [Item], vpath: &str) {
                            for it in items.iter_mut() {
                                if matches!(it.kind, ItemKind::Fn(_))
                                    && !it.attrs.iter().any(|a| {
                                        a.path.len() == 1 && a.path[0] == "__badc_origin_file"
                                    })
                                {
                                    it.attrs.push(Attr {
                                        path: vec![String::from("__badc_origin_file")],
                                        args: AttrArgs::EqStr(String::from(vpath)),
                                        span: it.span,
                                    });
                                }
                                match &mut it.kind {
                                    ItemKind::Mod(md) => {
                                        if let Some(sub) = &mut md.items {
                                            tag_origin_file_items(sub, vpath);
                                        }
                                    }
                                    ItemKind::Impl(imp) => {
                                        tag_origin_file_items(&mut imp.items, vpath);
                                    }
                                    ItemKind::Fn(f) => {
                                        if let Some(body) = &mut f.body
                                            && let Some(blk) = std::rc::Rc::get_mut(body)
                                        {
                                            for st in &mut blk.stmts {
                                                if let StmtKind::Item(sub_it) = &mut st.kind {
                                                    tag_origin_file_items(
                                                        std::slice::from_mut(sub_it),
                                                        vpath,
                                                    );
                                                }
                                            }
                                        }
                                    }
                                    _ => {}
                                }
                            }
                        }
                        tag_origin_file_items(&mut parsed.ast.items, &vpath);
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
                            kind: StmtKind::Item(Box::new(it)),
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

pub(super) enum TargetList<'a> {
    Items(&'a mut Vec<Item>),
    Stmts(&'a mut Vec<Stmt>),
}

pub(super) fn is_path_in_extern_block(root_items: &[Item], ast_path: &[AstStep]) -> bool {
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
                    kind: ItemKind::Mod(__md),
                    ..
                }) if let ModDecl {
                    items: Some(inner), ..
                } = __md.as_ref() =>
                {
                    RefCur::Items(inner)
                }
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
                    ItemKind::Mod(__md)
                        if let ModDecl {
                            items: Some(inner), ..
                        } = __md.as_ref() =>
                    {
                        RefCur::Items(inner)
                    }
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
                    kind: StmtKind::Let(__ls),
                    ..
                }) if let LetStmt { init: Some(e), .. } = __ls.as_ref() => RefCur::Expr(e),
                _ => return false,
            },
            (RefCur::Block(blk), AstStep::StmtLetElse(si)) => match blk.stmts.get(*si) {
                Some(Stmt {
                    kind: StmtKind::Let(__ls),
                    ..
                }) if let LetStmt {
                    else_blk: Some(b), ..
                } = __ls.as_ref() =>
                {
                    RefCur::Block(b)
                }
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
                    kind: StmtKind::Item(it),
                    ..
                }) if matches!(it.kind, ItemKind::ExternBlock(_))
            )
    )
}

pub(super) fn resolve_target_mut<'a>(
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
                ItemKind::Mod(md) => Cursor::Items(md.items.as_mut()?),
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
                        ItemKind::Mod(md) => Cursor::Items(md.items.as_mut()?),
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
                    StmtKind::Let(ls) => Cursor::Expr(ls.init.as_mut()?),
                    _ => return None,
                }
            }
            (Cursor::Block(block), AstStep::StmtLetElse(si)) => {
                match &mut block.stmts.get_mut(*si)?.kind {
                    StmtKind::Let(ls) => Cursor::Block(ls.else_blk.as_mut()?),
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
                ExprKind::If { then_blk, .. } => Cursor::Block(then_blk),
                ExprKind::IfLet(il) => Cursor::Block(&mut il.then_blk),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprIfElse) => match &mut expr.kind {
                ExprKind::If {
                    else_expr: Some(ee),
                    ..
                } => Cursor::Expr(ee),
                ExprKind::IfLet(il) => Cursor::Expr(il.else_expr.as_deref_mut()?),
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
                ExprKind::Loop { body, .. } => Cursor::Block(body),
                ExprKind::For(fe) => Cursor::Block(&mut fe.body),
                ExprKind::While(wh) => Cursor::Block(&mut wh.body),
                ExprKind::WhileLet(wl) => Cursor::Block(&mut wl.body),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprCallArg(ai)) => match &mut expr.kind {
                ExprKind::Call { args, .. } => Cursor::Expr(args.get_mut(*ai)?),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprMethodRecv) => match &mut expr.kind {
                ExprKind::MethodCall(mc) => Cursor::Expr(&mut mc.receiver),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprMethodArg(ai)) => match &mut expr.kind {
                ExprKind::MethodCall(mc) => Cursor::Expr(mc.args.get_mut(*ai)?),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprClosureBody) => match &mut expr.kind {
                ExprKind::Closure { body, .. } => Cursor::Expr(body),
                _ => return None,
            },
            (Cursor::Expr(expr), AstStep::ExprAsyncBody) => match &mut expr.kind {
                ExprKind::Async(ae) => Cursor::Block(&mut ae.body),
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
                ExprKind::Let { scrutinee, .. } => Cursor::Expr(scrutinee),
                ExprKind::IfLet(il) => Cursor::Expr(&mut il.scrutinee),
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
