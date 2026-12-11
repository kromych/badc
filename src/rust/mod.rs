//! Rust language frontend lowering directly onto `badc`'s SSA middle-end and native backends.

pub mod ast;
pub mod diag;
pub mod lexer;
pub mod macros;
pub mod parser;
pub mod sema;
pub mod span;
pub mod token;

use alloc::string::String;
use alloc::vec::Vec;

pub use diag::{Phase, RustError};
pub use macros::MacroDef;
pub use parser::{CfgContext, ParseEnv, ParseOutput, parse, parse_with_cfg, parse_with_env};
pub use span::{LineCol, LineMap, Span};

/// Collect external `mod name;` declarations from a parsed crate.
/// Each entry is `(inline_mod_prefix, external_mod_name, optional_path_attr)`.
pub fn collect_mod_decls(ast: &ast::Crate) -> Vec<(Vec<String>, String, Option<String>)> {
    let mut out = Vec::new();
    let mut prefix = Vec::new();
    collect_mod_decls_in_items(&ast.items, &mut prefix, &mut out);
    out
}

fn collect_mod_decls_in_items(
    items: &[ast::Item],
    prefix: &mut Vec<String>,
    out: &mut Vec<(Vec<String>, String, Option<String>)>,
) {
    for item in items {
        if let ast::ItemKind::Mod { name, items: sub } = &item.kind {
            let path_attr = item.attrs.iter().find_map(|a| {
                if a.path.len() == 1
                    && a.path[0] == "path"
                    && let ast::AttrArgs::EqStr(s) = &a.args
                {
                    Some(s.clone())
                } else {
                    None
                }
            });
            match sub {
                Some(inner) => {
                    prefix.push(path_attr.unwrap_or_else(|| name.clone()));
                    collect_mod_decls_in_items(inner, prefix, out);
                    prefix.pop();
                }
                None => {
                    out.push((prefix.clone(), name.clone(), path_attr));
                }
            }
        }
    }
}
