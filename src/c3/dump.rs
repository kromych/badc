//! Compact S-expression AST dumper for the C3 frontend.

use alloc::format;
use alloc::string::String;
use core::fmt::Write;

use super::ast::{
    FnBody, ModuleFile, ModuleSection, Stmt, StmtKind, TopDecl, TypeExpr, TypeExprKind,
};

pub fn dump_file(file: &ModuleFile) -> String {
    let mut out = String::new();
    for sec in &file.sections {
        dump_section(sec, &mut out);
    }
    out
}

fn dump_section(sec: &ModuleSection, out: &mut String) {
    let mname = if sec.name.is_empty() {
        String::from("<anon>")
    } else {
        sec.name.join("::")
    };
    let _ = writeln!(out, "(module {mname}");
    for imp in &sec.imports {
        let _ = writeln!(out, "  (import {})", imp.path.join("::"));
    }
    for decl in &sec.decls {
        dump_top_decl(decl, out, 2);
    }
    let _ = writeln!(out, ")");
}

fn dump_top_decl(decl: &TopDecl, out: &mut String, indent: usize) {
    let pad = " ".repeat(indent);
    match decl {
        TopDecl::Fn(f) => {
            let ext = if f.is_extern { "extern " } else { "" };
            let recv = f
                .receiver_type
                .as_ref()
                .map(|r| format!("{}.", fmt_type(r)))
                .unwrap_or_default();
            let _ = writeln!(out, "{pad}({ext}fn {} {recv}{}", fmt_type(&f.ret), f.name);
            if let Some(FnBody::Block(stmts, _)) = &f.body {
                for s in stmts {
                    dump_stmt(s, out, indent + 2);
                }
            }
            let _ = writeln!(out, "{pad})");
        }
        TopDecl::Macro(m) => {
            let _ = writeln!(out, "{pad}(macro {})", m.name);
        }
        TopDecl::Struct(s) => {
            let kw = if s.is_union { "union" } else { "struct" };
            let _ = writeln!(out, "{pad}({kw} {})", s.name);
        }
        TopDecl::Enum(e) => {
            let _ = writeln!(
                out,
                "{pad}(enum {} ({} variants))",
                e.name,
                e.variants.len()
            );
        }
        TopDecl::Bitstruct(b) => {
            let _ = writeln!(
                out,
                "{pad}(bitstruct {} : {})",
                b.name,
                fmt_type(&b.backing)
            );
        }
        TopDecl::FaultDef(f) => {
            let names: alloc::vec::Vec<&str> = f.names.iter().map(|(n, _)| n.as_str()).collect();
            let _ = writeln!(out, "{pad}(faultdef {})", names.join(", "));
        }
        TopDecl::Alias(a) => {
            let _ = writeln!(out, "{pad}(alias {})", a.name);
        }
        TopDecl::Typedef(t) => {
            let _ = writeln!(out, "{pad}(typedef {} = {})", t.name, fmt_type(&t.target));
        }
        TopDecl::Interface(i) => {
            let _ = writeln!(out, "{pad}(interface {})", i.name);
        }
        TopDecl::Const(c) => {
            let _ = writeln!(out, "{pad}(const {})", c.name);
        }
        TopDecl::GlobalVar(v) => {
            let _ = writeln!(out, "{pad}(global {})", v.name);
        }
        TopDecl::CtIf(_) => {
            let _ = writeln!(out, "{pad}($if ...)");
        }
        TopDecl::CtSwitch { .. } => {
            let _ = writeln!(out, "{pad}($switch ...)");
        }
        TopDecl::CtAssert { .. } => {
            let _ = writeln!(out, "{pad}($assert ...)");
        }
        TopDecl::CtError { .. } => {
            let _ = writeln!(out, "{pad}($error ...)");
        }
        TopDecl::CtEcho { .. } => {
            let _ = writeln!(out, "{pad}($echo ...)");
        }
        TopDecl::CtExpand { .. } => {
            let _ = writeln!(out, "{pad}($expand ...)");
        }
        TopDecl::AttrDef(ad) => {
            let _ = writeln!(out, "{pad}(attrdef {})", ad.name);
        }
        TopDecl::FeatDef(fd) => {
            let _ = writeln!(out, "{pad}($featdef {})", fd.name);
        }
    }
}

fn dump_stmt(stmt: &Stmt, out: &mut String, indent: usize) {
    let pad = " ".repeat(indent);
    match &stmt.kind {
        StmtKind::Empty => {}
        StmtKind::Block(ss) => {
            let _ = writeln!(out, "{pad}(block");
            for s in ss {
                dump_stmt(s, out, indent + 2);
            }
            let _ = writeln!(out, "{pad})");
        }
        StmtKind::VarDecl(v) => {
            let _ = writeln!(out, "{pad}(var {})", v.name);
        }
        StmtKind::MultiVarDecl(vs) => {
            for v in vs {
                let _ = writeln!(out, "{pad}(var {})", v.name);
            }
        }
        StmtKind::Expr(_) => {
            let _ = writeln!(out, "{pad}(expr)");
        }
        StmtKind::Return(_) => {
            let _ = writeln!(out, "{pad}(return)");
        }
        StmtKind::If { .. } => {
            let _ = writeln!(out, "{pad}(if)");
        }
        StmtKind::While { .. } => {
            let _ = writeln!(out, "{pad}(while)");
        }
        StmtKind::DoWhile { .. } => {
            let _ = writeln!(out, "{pad}(do-while)");
        }
        StmtKind::For { .. } => {
            let _ = writeln!(out, "{pad}(for)");
        }
        StmtKind::Foreach { elem_name, .. } => {
            let _ = writeln!(out, "{pad}(foreach {elem_name})");
        }
        StmtKind::Switch { cases, .. } => {
            let _ = writeln!(out, "{pad}(switch {} cases)", cases.len());
        }
        StmtKind::Break(_) => {
            let _ = writeln!(out, "{pad}(break)");
        }
        StmtKind::Continue(_) => {
            let _ = writeln!(out, "{pad}(continue)");
        }
        StmtKind::Nextcase { .. } => {
            let _ = writeln!(out, "{pad}(nextcase)");
        }
        StmtKind::Defer { .. } => {
            let _ = writeln!(out, "{pad}(defer)");
        }
        StmtKind::Assert { .. } => {
            let _ = writeln!(out, "{pad}(assert)");
        }
        StmtKind::CtIf { .. } => {
            let _ = writeln!(out, "{pad}($if)");
        }
        StmtKind::CtFor { .. } => {
            let _ = writeln!(out, "{pad}($for)");
        }
        StmtKind::CtForeach { .. } => {
            let _ = writeln!(out, "{pad}($foreach)");
        }
        StmtKind::CtSwitch { .. } => {
            let _ = writeln!(out, "{pad}($switch)");
        }
        StmtKind::CtAssert { .. } => {
            let _ = writeln!(out, "{pad}($assert)");
        }
        StmtKind::CtError(_) => {
            let _ = writeln!(out, "{pad}($error)");
        }
        StmtKind::CtEcho(_) => {
            let _ = writeln!(out, "{pad}($echo)");
        }
        StmtKind::InlineAsm { .. } | StmtKind::AsmBlock(_) => {
            let _ = writeln!(out, "{pad}(asm)");
        }
    }
}

fn fmt_type(ty: &TypeExpr) -> String {
    match &ty.kind {
        TypeExprKind::Prim(p) => format!("{p:?}").to_lowercase(),
        TypeExprKind::Named { path, .. } => path.join("::"),
        TypeExprKind::Ptr(inner) => format!("{}*", fmt_type(inner)),
        TypeExprKind::Array(inner, _) => format!("{}[N]", fmt_type(inner)),
        TypeExprKind::InferredArray(inner) => format!("{}[*]", fmt_type(inner)),
        TypeExprKind::Slice(inner) => format!("{}[]", fmt_type(inner)),
        TypeExprKind::Vector(inner, _) => format!("{}[<N>]", fmt_type(inner)),
        TypeExprKind::InferredVector(inner) => format!("{}[<*>]", fmt_type(inner)),
        TypeExprKind::Optional(inner) => format!("{}?", fmt_type(inner)),
        TypeExprKind::FnPtr { ret, .. } => format!("fn {}(...)", fmt_type(ret)),
        TypeExprKind::Typeof(_) => String::from("$typeof(...)"),
        TypeExprKind::EvalType(_) => String::from("$evaltype(...)"),
        TypeExprKind::CtTypefrom(_) => String::from("$typefrom(...)"),
        TypeExprKind::TypeAssoc { ty, prop } => format!("{}::{prop}", fmt_type(ty)),
        TypeExprKind::Simd(inner) => format!("{} @simd", fmt_type(inner)),
    }
}
