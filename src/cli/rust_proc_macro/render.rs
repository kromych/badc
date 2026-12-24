//! Source rendering helpers for proc-macro derive and attribute inputs.

use super::*;

pub(super) fn render_adt_for_derive(item: &Item) -> Option<String> {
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
            ExprKind::FloatLit(__fl) => {
                let FloatLitExpr { value, .. } = __fl.as_ref();
                format!("{value:?}")
            }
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
            ExprKind::Path { segs, args: __pa } => {
                let parent_ty_args = __pa.parent_ty_args();
                let ty_args = __pa.ty_args();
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
            ExprKind::QualifiedPath(__qe) => {
                let QualifiedPathExpr {
                    self_ty,
                    trait_path,
                    trait_args,
                    item,
                    ty_args,
                } = __qe.as_ref();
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
            ExprKind::MethodCall(__mc) => {
                let MethodCallExpr {
                    receiver,
                    method,
                    ty_args,
                    args,
                    ..
                } = __mc.as_ref();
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
            ExprKind::StructLit(__sl) => {
                let StructLitExpr {
                    path,
                    ty_args,
                    fields,
                    base,
                    has_rest,
                } = __sl.as_ref();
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
                if base.is_some() || *has_rest {
                    if !fields.is_empty() {
                        s.push_str(", ");
                    }
                    s.push_str("..");
                }
                if let Some(b) = base {
                    s.push_str(&fmt_expr(b));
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
            TypeExprKind::Qualified(__qt) => {
                let QualifiedTypeExpr {
                    self_ty,
                    trait_path,
                    trait_args,
                    assoc,
                    args,
                    ..
                } = __qt.as_ref();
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
                let wrap = matches!(inner.kind, TypeExprKind::DynTrait(_));
                match (*mutable, wrap) {
                    (true, true) => format!("&mut ({inner_s})"),
                    (true, false) => format!("&mut {inner_s}"),
                    (false, true) => format!("&({inner_s})"),
                    (false, false) => format!("&{inner_s}"),
                }
            }
            TypeExprKind::DynTrait(__dt) => {
                let DynTraitTypeExpr {
                    path,
                    args,
                    assoc_bindings,
                    ..
                } = __dt.as_ref();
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
            TypeExprKind::FnPtr(__fp) => {
                let FnPtrTypeExpr {
                    params, ret, abi, ..
                } = __fp.as_ref();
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
                GenericParam::Type(__tp) => {
                    let TypeGenericParam {
                        name,
                        trait_bounds,
                        trait_bound_args,
                        assoc_bounds,
                        default,
                        ..
                    } = __tp.as_ref();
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
                GenericParam::Const(__cp) => {
                    let ConstGenericParam {
                        name, ty, default, ..
                    } = __cp.as_ref();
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

pub(super) fn escape_rust_str(s: &str) -> String {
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

pub(super) fn format_attr_meta(m: &AttrMeta) -> String {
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

pub(super) fn format_attr_args_inner(args: &AttrArgs) -> String {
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

pub(super) fn format_outer_attr(a: &Attr) -> String {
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
