//! Recursive-descent Rust parser with integrated `macro_rules!` and built-in
//! macro expansion.

mod builtin_macros;
mod expr;
mod format_args;
mod item;
mod pat;
mod path;
mod stringify;
mod ty;

use alloc::borrow::Cow;
use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec;
use alloc::vec::Vec;

use crate::c5::codegen::Target;

use super::ast::*;
use super::diag::{Phase, RustError};
use super::lexer;
use super::macros::{self, FragSpec, MAX_MACRO_DEPTH, MacroDef, StdMacros};
use super::span::{LineMap, Span};
use super::token::{Delim, Kw, Token, TokenKind};

pub(crate) type GenericArgList = (Vec<GenericArg>, Vec<(String, TypeExpr)>);

/// Target and feature configuration used to evaluate `#[cfg(...)]` and `cfg!(...)`.
#[derive(Debug, Clone)]
pub struct CfgContext {
    pub target: Target,
    pub debug_assertions: bool,
    pub test_mode: bool,
    pub flags: BTreeSet<String>,
    pub key_values: BTreeMap<String, Vec<String>>,
    pub macros: Rc<StdMacros>,
}

impl Default for CfgContext {
    fn default() -> Self {
        Self::for_target(Target::host())
    }
}

impl CfgContext {
    pub fn for_target(target: Target) -> Self {
        Self {
            target,
            debug_assertions: true,
            test_mode: false,
            flags: BTreeSet::new(),
            key_values: BTreeMap::new(),
            macros: Rc::default(),
        }
    }

    pub fn eval_meta(&self, meta: &AttrMeta) -> bool {
        match meta {
            AttrMeta::Word(w) => match w.as_str() {
                "true" => true,
                "false" => false,
                "unix" => !self.target.is_windows(),
                "windows" => self.target.is_windows(),
                "debug_assertions" => self.debug_assertions,
                "test" => self.test_mode,
                "badc" => true,
                "badc_next" => crate::rust::next(),
                other => self.flags.contains(other),
            },
            AttrMeta::NameValue { key, val } => match key.as_str() {
                "target_os" => {
                    let os = match self.target {
                        Target::MacOSAarch64 => "macos",
                        Target::LinuxX64 | Target::LinuxAarch64 => "linux",
                        Target::WindowsX64 | Target::WindowsAarch64 => "windows",
                    };
                    val == os
                }
                "target_arch" => {
                    let arch = if self.target.is_aarch64() {
                        "aarch64"
                    } else {
                        "x86_64"
                    };
                    val == arch
                }
                "target_family" => {
                    let fam = if self.target.is_windows() {
                        "windows"
                    } else {
                        "unix"
                    };
                    val == fam
                }
                "target_endian" => val == "little",
                "target_pointer_width" => val == "64",
                "target_env" => match self.target {
                    Target::LinuxX64 | Target::LinuxAarch64 => val == "gnu",
                    Target::WindowsX64 | Target::WindowsAarch64 => val == "msvc",
                    Target::MacOSAarch64 => val.is_empty(),
                },
                "target_vendor" => match self.target {
                    Target::MacOSAarch64 => val == "apple",
                    Target::WindowsX64 | Target::WindowsAarch64 => val == "pc",
                    Target::LinuxX64 | Target::LinuxAarch64 => val == "unknown",
                },
                "target_has_atomic" => matches!(val.as_str(), "8" | "16" | "32" | "64" | "ptr"),
                "target_feature" => {
                    let builtin = match self.target {
                        Target::MacOSAarch64 => matches!(
                            val.as_str(),
                            "aes"
                                | "crc"
                                | "dit"
                                | "dotprod"
                                | "dpb"
                                | "dpb2"
                                | "fcma"
                                | "fhm"
                                | "flagm"
                                | "fp16"
                                | "frintts"
                                | "jsconv"
                                | "lor"
                                | "lse"
                                | "neon"
                                | "paca"
                                | "pacg"
                                | "pan"
                                | "pmuv3"
                                | "ras"
                                | "rcpc"
                                | "rcpc2"
                                | "rdm"
                                | "sb"
                                | "sha2"
                                | "sha3"
                                | "ssbs"
                                | "vh"
                        ),
                        _ if self.target.is_aarch64() => val == "neon",
                        _ => matches!(val.as_str(), "sse" | "sse2" | "fxsr"),
                    };
                    builtin
                        || self
                            .key_values
                            .get("target_feature")
                            .is_some_and(|vals| vals.iter().any(|v| v == val))
                }
                "target_abi" => val.is_empty(),
                "panic" => val == "abort",
                other => self
                    .key_values
                    .get(other)
                    .is_some_and(|vals| vals.iter().any(|v| v == val)),
            },
            AttrMeta::List { name, items } => match name.as_str() {
                "all" => items.iter().all(|m| self.eval_meta(m)),
                "any" => items.iter().any(|m| self.eval_meta(m)),
                "not" => items.first().is_none_or(|m| !self.eval_meta(m)),
                _ => false,
            },
            AttrMeta::Int(_) | AttrMeta::RawList { .. } => false,
        }
    }

    pub fn attrs_enabled(&self, attrs: &[Attr]) -> bool {
        for a in attrs {
            if !self.test_mode
                && ((a.path.len() == 1 && a.path[0] == "test")
                    || (a.path.last().is_some_and(|s| s == "test")
                        && a.path.iter().any(|s| s == "prelude")))
            {
                return false;
            }
            if a.path.len() == 1
                && a.path[0] == "cfg"
                && let AttrArgs::List(items) = &a.args
                && !items.iter().all(|m| self.eval_meta(m))
            {
                return false;
            }
        }
        true
    }
}

/// Callback for loading external `#[macro_use] mod <name>;` files.
pub type ModLoaderFn<'a> = &'a dyn Fn(&[String], &str, Option<&str>) -> Option<(String, String)>;
/// Callback for loading `include!` / `include_str!` files.
pub type FileLoaderFn<'a> = &'a dyn Fn(&str) -> Option<(String, String)>;
/// Callback for loading binary `include_bytes!` files.
pub type BytesLoaderFn<'a> = &'a dyn Fn(&str) -> Option<Vec<u8>>;
/// Callback for resolving `env!` / `option_env!` variables.
pub type EnvLoaderFn<'a> = &'a dyn Fn(&str) -> Option<String>;
/// Callback for expanding function-like `#[proc_macro]` invocations.
pub type ProcMacroExpanderFn<'a> = &'a dyn Fn(&[String], &str) -> Option<String>;

/// Optional environment passed to the parser for cross-crate macros, eager
/// `#[macro_use] mod` loading, `include!`, and `env!`.
#[derive(Default)]
pub struct ParseEnv<'a> {
    /// Name of the crate currently being parsed (used as `origin_crate` on `#[macro_export]`).
    pub crate_name: Option<&'a str>,
    /// Module path prefix of the file currently being parsed (e.g. `["shared", "tzif"]`).
    pub mod_prefix: &'a [String],
    /// Exported macros from already-parsed `--extern` crates: `crate_name -> (macro_name -> MacroDef)`.
    pub extern_macros: Option<&'a BTreeMap<String, BTreeMap<String, MacroDef>>>,
    /// Textual macros inherited from a parent module file (for child `mod foo;` files).
    pub initial_macros: Option<&'a BTreeMap<String, MacroDef>>,
    /// Loader for external `#[macro_use] mod <name>;`.
    pub mod_loader: Option<ModLoaderFn<'a>>,
    /// Loader for `include!(path)` and `include_str!(path)`.
    pub file_loader: Option<FileLoaderFn<'a>>,
    /// Loader for binary `include_bytes!(path)`.
    pub bytes_loader: Option<BytesLoaderFn<'a>>,
    /// Lookup for `env!(key)` / `option_env!(key)`.
    pub env_loader: Option<EnvLoaderFn<'a>>,
    /// Expander for function-like `#[proc_macro]` invocations.
    pub proc_macro_expander: Option<ProcMacroExpanderFn<'a>>,
    /// When true, skip the built-in `#[bitfield(...)]` parser desugaring so an
    /// external `bitfield_struct` proc-macro crate can expand it instead.
    /// Inherited crate-level `#![recursion_limit = "..."]` override for child
    /// module files and proc-macro expansions.
    pub macro_recursion_limit: Option<usize>,
}

/// Output of `parse_with_env`: parsed crate AST, `#[macro_export]` macros, and
/// top-level textual macros visible to child `mod` files.
pub struct ParseOutput {
    pub ast: Crate,
    pub exported_macros: BTreeMap<String, MacroDef>,
    pub scope_macros: BTreeMap<String, MacroDef>,
}

/// Parse a Rust source string with default host `CfgContext`.
pub fn parse(source: &str) -> Result<Crate, Vec<RustError>> {
    parse_with_cfg(source, "<rust>", &CfgContext::default())
}

/// Parse a Rust source string with explicit filename and `CfgContext`.
pub fn parse_with_cfg(
    source: &str,
    file_name: &str,
    cfg: &CfgContext,
) -> Result<Crate, Vec<RustError>> {
    let out = parse_with_env(source, file_name, cfg, &ParseEnv::default())?;
    Ok(out.ast)
}

/// Lightweight pre-scan of a Rust source file for `#[macro_export] macro_rules!`
/// definitions so crate-root macro hoisting works even when a macro is invoked
/// before its defining module or earlier in the same file.
pub fn prescan_exported_macros(
    source: &str,
    cfg: &CfgContext,
    crate_name: Option<&str>,
) -> BTreeMap<String, MacroDef> {
    let mut out = BTreeMap::new();
    let has_export = source.contains("macro_export");
    let has_reexport = source.contains("macro_rules") && source.contains("use ");
    let has_decl_macro = source.contains("pub macro ")
        || source.contains("pub(crate) macro ")
        || source.contains("pub(super) macro ");
    if !has_export && !has_reexport && !has_decl_macro {
        return out;
    }
    let Ok(tokens) = lexer::lex(source) else {
        return out;
    };
    let line_map = LineMap::new(source);
    if has_export {
        for (k, v) in prescan_exported_macros_tokens(&tokens, &line_map, cfg, crate_name) {
            out.entry(k).or_insert(v);
        }
    }
    if has_reexport {
        for (k, v) in prescan_reexported_macros_tokens(&tokens, &line_map, cfg, crate_name) {
            out.entry(k).or_insert(v);
        }
    }
    if has_decl_macro {
        for (k, v) in prescan_decl_macros_tokens(&tokens, &line_map, cfg, crate_name) {
            out.entry(k).or_insert(v);
        }
    }
    out
}

/// Collect `#[cfg]`-enabled local `use [self::|crate::]{src as alias, ...}` macro
/// re-export pairs from `source`, used during directory pre-scanning to resolve
/// cross-file crate-root aliases (e.g. `pub use self::{cfg_has_atomic_64 as cfg_has_atomic_ptr}`).
pub fn prescan_local_macro_aliases(
    source: &str,
    cfg: &CfgContext,
    crate_name: Option<&str>,
) -> Vec<(String, String)> {
    if !source.contains("use ") || !source.contains(" as ") {
        return Vec::new();
    }
    let Ok(tokens) = lexer::lex(source) else {
        return Vec::new();
    };
    let line_map = LineMap::new(source);
    let env = ParseEnv {
        crate_name,
        ..Default::default()
    };
    let mut p = Parser::new_with_env_slice(&tokens, "<prescan-alias>", &line_map, cfg, &env);
    let mut reexports: Vec<(String, String)> = Vec::new();
    while !p.at_eof() {
        if p.at(&TokenKind::Pound) && p.peek(1).kind == TokenKind::LBracket {
            if !matches!(
                &p.peek(2).kind,
                TokenKind::Ident(s) if s == "cfg" || s == "cfg_attr"
            ) {
                p.bump();
                continue;
            }
            let Ok(attrs) = p.parse_outer_attrs() else {
                p.bump();
                continue;
            };
            if !cfg.attrs_enabled(&attrs) {
                if p.at_kw(Kw::Pub) {
                    let _ = p.parse_vis();
                }
                if p.eat_kw(Kw::Mod) {
                    let _ = p.expect_ident();
                    if p.at(&TokenKind::LBrace) {
                        let _ = p.parse_delim_group();
                    } else {
                        let _ = p.eat(&TokenKind::Semi);
                    }
                } else if p.eat_kw(Kw::Use) {
                    while !p.at_eof() && !p.at(&TokenKind::Semi) {
                        p.bump();
                    }
                    let _ = p.eat(&TokenKind::Semi);
                }
                continue;
            }
            continue;
        }
        if matches!(p.cur().kind, TokenKind::Kw(Kw::Pub | Kw::Use)) {
            if p.at_kw(Kw::Pub) {
                let _ = p.parse_vis();
            }
            if p.eat_kw(Kw::Use) {
                let has_leading_colon = p.eat(&TokenKind::ColonColon);
                let mut is_local_root = !has_leading_colon;
                let mut first_seg = true;
                let mut last_ident: Option<String> = None;
                loop {
                    if p.eat(&TokenKind::LBrace) {
                        while !p.at(&TokenKind::RBrace) && !p.at_eof() {
                            if let TokenKind::Ident(id) = &p.cur().kind {
                                let src_name = id.clone();
                                p.bump();
                                if p.eat_kw(Kw::As)
                                    && let Ok((alias, _)) = p.expect_ident()
                                    && is_local_root
                                {
                                    reexports.push((src_name, alias));
                                }
                            } else {
                                p.bump();
                            }
                            let _ = p.eat(&TokenKind::Comma);
                        }
                        let _ = p.eat(&TokenKind::RBrace);
                        last_ident = None;
                        break;
                    }
                    match &p.cur().kind {
                        TokenKind::Ident(id) => {
                            if first_seg {
                                first_seg = false;
                                if p.peek(1).kind == TokenKind::ColonColon
                                    && crate_name.is_none_or(|cn| cn != id.as_str())
                                {
                                    is_local_root = false;
                                }
                            }
                            last_ident = Some(id.clone());
                            p.bump();
                        }
                        TokenKind::Kw(Kw::Crate | Kw::SelfLower | Kw::Super) => {
                            if first_seg {
                                first_seg = false;
                                is_local_root = true;
                            }
                            last_ident = None;
                            p.bump();
                        }
                        _ => break,
                    }
                    if p.eat(&TokenKind::ColonColon) {
                        continue;
                    }
                    break;
                }
                if is_local_root
                    && let Some(src_name) = last_ident
                    && p.eat_kw(Kw::As)
                    && let Ok((alias, _)) = p.expect_ident()
                {
                    reexports.push((src_name, alias));
                }
            }
        } else {
            p.bump();
        }
    }
    reexports
}

fn prescan_decl_macros_tokens(
    tokens: &[Token],
    line_map: &LineMap,
    cfg: &CfgContext,
    crate_name: Option<&str>,
) -> BTreeMap<String, MacroDef> {
    let mut out = BTreeMap::new();
    let env = ParseEnv {
        crate_name,
        ..Default::default()
    };
    let mut p = Parser::new_with_env_slice(tokens, "<prescan>", line_map, cfg, &env);
    let mut pending_non_opaque = false;
    while !p.at_eof() {
        if p.at(&TokenKind::Pound) && p.peek(1).kind == TokenKind::LBracket {
            if let Ok(attrs) = p.parse_outer_attrs() {
                if attrs.iter().any(|a| {
                    a.path.last().map(String::as_str) == Some("rustc_macro_transparency")
                        && matches!(&a.args, AttrArgs::EqStr(s) if s == "semiopaque" || s == "transparent")
                }) {
                    pending_non_opaque = true;
                }
            } else {
                p.bump();
            }
            continue;
        }
        if p.at_kw(Kw::Use) {
            pending_non_opaque = false;
            p.bump();
            if let Ok(tree) = p.parse_use_tree() {
                let _ = p.eat(&TokenKind::Semi);
                p.record_use_imports(&tree);
            }
            continue;
        }
        if p.at_kw(Kw::Pub) {
            let is_non_opaque = core::mem::take(&mut pending_non_opaque);
            let start = p.cur().span;
            let _ = p.parse_vis();
            if matches!(&p.cur().kind, TokenKind::Ident(s) if s == "macro")
                && matches!(p.peek(1).kind, TokenKind::Ident(_))
            {
                p.bump(); // `macro`
                if let Ok((name, _)) = p.expect_ident()
                    && let Ok((first_delim, first_toks, first_span)) = p.parse_delim_group()
                {
                    let def_res = if first_delim != Delim::Brace && p.at(&TokenKind::LBrace) {
                        if let Ok((_, body_toks, body_span)) = p.parse_delim_group() {
                            macros::parse_decl_macro_single_arm(
                                name,
                                &first_toks,
                                &body_toks,
                                start.merge(body_span),
                            )
                        } else {
                            continue;
                        }
                    } else {
                        macros::parse_macro_rules_body(name, &first_toks, start.merge(first_span))
                    };
                    if let Ok(mut def) = def_res {
                        def.origin_crate = crate_name.map(String::from);
                        if !is_non_opaque {
                            def.def_imports = alloc::rc::Rc::clone(&p.cur_use_imports);
                        }
                        out.entry(def.name.clone()).or_insert(def);
                    }
                }
                continue;
            }
            continue;
        }
        pending_non_opaque = false;
        p.bump();
    }
    out
}

fn prescan_exported_macros_tokens(
    tokens: &[Token],
    line_map: &LineMap,
    cfg: &CfgContext,
    crate_name: Option<&str>,
) -> BTreeMap<String, MacroDef> {
    let mut out = BTreeMap::new();
    let env = ParseEnv {
        crate_name,
        ..Default::default()
    };
    let mut p = Parser::new_with_env_slice(tokens, "<prescan>", line_map, cfg, &env);
    while !p.at_eof() {
        if p.at(&TokenKind::Pound) && p.peek(1).kind == TokenKind::LBracket {
            if !matches!(
                &p.peek(2).kind,
                TokenKind::Ident(s) if s == "cfg" || s == "cfg_attr" || s == "macro_export"
            ) {
                p.bump();
                continue;
            }
            let Ok(attrs) = p.parse_outer_attrs() else {
                p.bump();
                continue;
            };
            let enabled = cfg.attrs_enabled(&attrs);
            if !enabled {
                if p.at_kw(Kw::Pub) {
                    let _ = p.parse_vis();
                }
                if p.eat_kw(Kw::Mod) {
                    let _ = p.expect_ident();
                    if p.at(&TokenKind::LBrace) {
                        let _ = p.parse_delim_group();
                    }
                } else if matches!(&p.cur().kind, TokenKind::Ident(s) if s == "macro_rules")
                    && p.peek(1).kind == TokenKind::Bang
                {
                    p.bump();
                    p.bump();
                    let _ = p.expect_ident();
                    let _ = p.parse_delim_group();
                }
                continue;
            }
            let is_exported = attrs
                .iter()
                .any(|a| a.path.last().map(String::as_str) == Some("macro_export"));
            if is_exported
                && matches!(&p.cur().kind, TokenKind::Ident(s) if s == "macro_rules")
                && p.peek(1).kind == TokenKind::Bang
            {
                let start = p.cur().span;
                p.bump();
                p.bump();
                if let Ok((name, _)) = p.expect_ident()
                    && let Ok((_, body_toks, body_span)) = p.parse_delim_group()
                    && let Ok(mut def) =
                        macros::parse_macro_rules_body(name, &body_toks, start.merge(body_span))
                {
                    def.origin_crate = crate_name.map(String::from);
                    def.local_inner_macros = attrs.iter().any(|a| {
                        a.path.last().map(String::as_str) == Some("macro_export")
                            && matches!(
                                &a.args,
                                AttrArgs::List(items)
                                    if items.iter().any(|m| matches!(m, AttrMeta::Word(w) if w == "local_inner_macros"))
                            )
                    });
                    out.entry(def.name.clone()).or_insert(def);
                }
            }
            continue;
        }
        if matches!(&p.cur().kind, TokenKind::Ident(s) if s == "macro_rules")
            && p.peek(1).kind == TokenKind::Bang
        {
            p.bump();
            p.bump();
            let _ = p.expect_ident();
            let _ = p.parse_delim_group();
            continue;
        }
        p.bump();
    }
    out
}

/// Lightweight same-file pre-scan for `macro_rules! name { ... }` macros that are
/// re-exported via `pub(...) use name;` in the same file, allowing Rust 2018+
/// path-based macro lookup before the textual `macro_rules!` item appears.
fn prescan_reexported_macros_tokens(
    tokens: &[Token],
    line_map: &LineMap,
    cfg: &CfgContext,
    crate_name: Option<&str>,
) -> BTreeMap<String, MacroDef> {
    let mut out = BTreeMap::new();
    let env = ParseEnv {
        crate_name,
        ..Default::default()
    };
    let mut p = Parser::new_with_env_slice(tokens, "<prescan-reexport>", line_map, cfg, &env);
    let mut defs: BTreeMap<String, MacroDef> = BTreeMap::new();
    let mut reexports: Vec<(String, String)> = Vec::new();
    while !p.at_eof() {
        if p.at(&TokenKind::Pound) && p.peek(1).kind == TokenKind::LBracket {
            if !matches!(
                &p.peek(2).kind,
                TokenKind::Ident(s) if s == "cfg" || s == "cfg_attr"
            ) {
                p.bump();
                continue;
            }
            let Ok(attrs) = p.parse_outer_attrs() else {
                p.bump();
                continue;
            };
            if !cfg.attrs_enabled(&attrs) {
                if p.at_kw(Kw::Pub) {
                    let _ = p.parse_vis();
                }
                if p.eat_kw(Kw::Mod) {
                    let _ = p.expect_ident();
                    if p.at(&TokenKind::LBrace) {
                        let _ = p.parse_delim_group();
                    } else {
                        let _ = p.eat(&TokenKind::Semi);
                    }
                } else if matches!(&p.cur().kind, TokenKind::Ident(s) if s == "macro_rules")
                    && p.peek(1).kind == TokenKind::Bang
                {
                    p.bump();
                    p.bump();
                    let _ = p.expect_ident();
                    let _ = p.parse_delim_group();
                } else if p.eat_kw(Kw::Use) {
                    while !p.at_eof() && !p.at(&TokenKind::Semi) {
                        p.bump();
                    }
                    let _ = p.eat(&TokenKind::Semi);
                }
                continue;
            }
            continue;
        }
        match &p.cur().kind {
            TokenKind::Ident(s) if s == "macro_rules" && p.peek(1).kind == TokenKind::Bang => {
                let start = p.cur().span;
                p.bump();
                p.bump();
                if let Ok((name, _)) = p.expect_ident()
                    && let Ok((_, body_toks, body_span)) = p.parse_delim_group()
                    && let Ok(mut def) =
                        macros::parse_macro_rules_body(name, &body_toks, start.merge(body_span))
                {
                    def.origin_crate = crate_name.map(String::from);
                    defs.entry(def.name.clone()).or_insert(def);
                }
            }
            TokenKind::Kw(Kw::Pub | Kw::Use) => {
                if p.at_kw(Kw::Pub) {
                    let _ = p.parse_vis();
                }
                if p.eat_kw(Kw::Use) {
                    let has_leading_colon = p.eat(&TokenKind::ColonColon);
                    let mut is_local_root = !has_leading_colon;
                    let mut first_seg = true;
                    let mut last_ident: Option<String> = None;
                    let mut saw_path = false;
                    loop {
                        if p.eat(&TokenKind::LBrace) {
                            while !p.at(&TokenKind::RBrace) && !p.at_eof() {
                                if let TokenKind::Ident(id) = &p.cur().kind {
                                    let src_name = id.clone();
                                    p.bump();
                                    if p.eat_kw(Kw::As) {
                                        if let Ok((alias, _)) = p.expect_ident()
                                            && is_local_root
                                        {
                                            reexports.push((src_name, alias));
                                        }
                                    } else if is_local_root {
                                        reexports.push((src_name.clone(), src_name));
                                    }
                                } else {
                                    p.bump();
                                }
                                let _ = p.eat(&TokenKind::Comma);
                            }
                            let _ = p.eat(&TokenKind::RBrace);
                            last_ident = None;
                            break;
                        }
                        match &p.cur().kind {
                            TokenKind::Ident(id) => {
                                if first_seg {
                                    first_seg = false;
                                    // A leading ident followed by `::` (e.g. `use log::info as __log_info;`)
                                    // is only a same-crate re-export if it matches `crate_name`
                                    // (or if there is no `::`, i.e. bare `use foo [as bar];`).
                                    if p.peek(1).kind == TokenKind::ColonColon
                                        && crate_name.is_none_or(|cn| cn != id.as_str())
                                    {
                                        is_local_root = false;
                                    }
                                }
                                last_ident = Some(id.clone());
                                p.bump();
                            }
                            TokenKind::Kw(Kw::Crate | Kw::SelfLower | Kw::Super) => {
                                if first_seg {
                                    first_seg = false;
                                    is_local_root = true;
                                }
                                last_ident = None;
                                p.bump();
                            }
                            _ => break,
                        }
                        if p.eat(&TokenKind::ColonColon) {
                            saw_path = true;
                            continue;
                        }
                        break;
                    }
                    if is_local_root && let Some(src_name) = last_ident {
                        if p.eat_kw(Kw::As) {
                            if let Ok((alias, _)) = p.expect_ident() {
                                reexports.push((src_name, alias));
                            }
                        } else if p.at(&TokenKind::Semi) && !saw_path {
                            reexports.push((src_name.clone(), src_name));
                        }
                    }
                }
            }
            _ => {
                p.bump();
            }
        }
    }
    for (src_name, export_name) in reexports {
        if let Some(mut def) = defs.get(&src_name).cloned() {
            def.name = export_name.clone();
            out.entry(export_name).or_insert(def);
        } else if matches!(
            src_name.as_str(),
            "eprintln"
                | "println"
                | "print"
                | "eprint"
                | "format"
                | "format_args"
                | "write"
                | "writeln"
                | "panic"
                | "todo"
                | "unimplemented"
                | "unreachable"
                | "assert"
                | "assert_eq"
                | "assert_ne"
                | "debug_assert"
                | "debug_assert_eq"
                | "debug_assert_ne"
                | "assert_matches"
                | "debug_assert_matches"
                | "matches"
                | "ready"
                | "try"
                | "vec"
                | "cfg"
                | "concat"
                | "stringify"
        ) {
            let fwd = format!("(($($__a:tt)*) => {{ {src_name}!($($__a)*) }};)");
            if let Ok(toks) = lexer::lex(&fwd)
                && toks.len() >= 2
                && let Ok(def) = macros::parse_macro_rules_body(
                    export_name.clone(),
                    &toks[1..toks.len() - 1],
                    Span::DUMMY,
                )
            {
                out.entry(export_name).or_insert(def);
            }
        }
    }
    out
}

/// Parse a Rust source string with explicit `CfgContext` and `ParseEnv`,
/// returning the parsed crate, `#[macro_export]` macros, and top-level macros.
pub fn parse_with_env(
    source: &str,
    file_name: &str,
    cfg: &CfgContext,
    env: &ParseEnv<'_>,
) -> Result<ParseOutput, Vec<RustError>> {
    let tokens = lexer::lex(source)?;
    let line_map = LineMap::new(source);
    let prescanned_export = if source.contains("macro_export") {
        prescan_exported_macros_tokens(&tokens, &line_map, cfg, env.crate_name)
    } else {
        BTreeMap::new()
    };
    let hoisted = if source.contains("use ")
        && (source.contains("macro_rules!") || source.contains(" as "))
    {
        prescan_reexported_macros_tokens(&tokens, &line_map, cfg, env.crate_name)
    } else {
        BTreeMap::new()
    };
    let mut p = Parser::new_with_env(tokens, file_name, &line_map, cfg, env);
    if !prescanned_export.is_empty() {
        let exp = alloc::rc::Rc::make_mut(&mut p.exported_macros);
        for (k, v) in prescanned_export {
            exp.entry(k).or_insert(v);
        }
    }
    if !hoisted.is_empty() {
        for (k, v) in hoisted {
            alloc::rc::Rc::make_mut(&mut p.exported_macros)
                .entry(k.clone())
                .or_insert_with(|| v.clone());
            if let Some(scope) = p.macros.first_mut() {
                alloc::rc::Rc::make_mut(scope).entry(k).or_insert(v);
            }
        }
    }
    if env.extern_macros.is_some() && source.contains("extern") {
        p.prescan_extern_crate_items();
    }
    let ast = p.parse_crate()?;
    let mut scope_macros = p
        .macros
        .into_iter()
        .next()
        .map(alloc::rc::Rc::unwrap_or_clone)
        .unwrap_or_default();
    let exported_macros = alloc::rc::Rc::unwrap_or_clone(p.exported_macros);
    for (k, v) in &exported_macros {
        scope_macros.entry(k.clone()).or_insert_with(|| v.clone());
    }
    Ok(ParseOutput {
        ast,
        exported_macros,
        scope_macros,
    })
}

/// Best-effort harvest of exported macros from a file that may reference macros
/// not yet in scope (used to break parent<->child Macro 2.0 cycles).
pub fn harvest_exported_macros_with_env(
    source: &str,
    file_name: &str,
    cfg: &CfgContext,
    env: &ParseEnv<'_>,
) -> BTreeMap<String, MacroDef> {
    let Ok(tokens) = lexer::lex(source) else {
        return BTreeMap::new();
    };
    let line_map = LineMap::new(source);
    let mut p = Parser::new_with_env(tokens, file_name, &line_map, cfg, env);
    if env.extern_macros.is_some() && source.contains("extern") {
        p.prescan_extern_crate_items();
    }
    let _ = p.parse_crate();
    alloc::rc::Rc::unwrap_or_clone(p.exported_macros)
}

pub(crate) struct DeferredItemMacro {
    pub(crate) segs: Vec<String>,
    pub(crate) arg_toks: Vec<Token>,
    pub(crate) full_span: Span,
    pub(crate) active_macro_origin_crate: Option<String>,
}

pub(crate) struct Parser<'a> {
    pub(crate) tokens: Cow<'a, [Token]>,
    pub(crate) eof_tok: Token,
    pub(crate) pos: usize,
    pub(crate) file_name: &'a str,
    pub(crate) line_map: &'a LineMap,
    pub(crate) cfg: &'a CfgContext,
    pub(crate) crate_name: Option<&'a str>,
    pub(crate) extern_macros: Option<&'a BTreeMap<String, BTreeMap<String, MacroDef>>>,
    pub(crate) mod_loader: Option<ModLoaderFn<'a>>,
    pub(crate) file_loader: Option<FileLoaderFn<'a>>,
    pub(crate) bytes_loader: Option<BytesLoaderFn<'a>>,
    pub(crate) env_loader: Option<EnvLoaderFn<'a>>,
    pub(crate) proc_macro_expander: Option<ProcMacroExpanderFn<'a>>,
    pub(crate) file_mod_prefix: Vec<String>,
    pub(crate) mod_prefix: Vec<String>,
    pub(crate) active_macro_origin_crate: Option<String>,
    pub(crate) macros: Vec<alloc::rc::Rc<BTreeMap<String, MacroDef>>>,
    pub(crate) exported_macros: alloc::rc::Rc<BTreeMap<String, MacroDef>>,
    pub(crate) crate_aliases: alloc::rc::Rc<BTreeMap<String, String>>,
    pub(crate) proc_macro_aliases: alloc::rc::Rc<BTreeMap<String, Vec<String>>>,
    pub(crate) cur_use_imports: alloc::rc::Rc<BTreeMap<String, Vec<String>>>,
    pub(crate) pending_use_macros: Vec<(UseTree, bool)>,
    pub(crate) deferred_item_macros: Vec<DeferredItemMacro>,
    pub(crate) allow_defer_item_macros: bool,
    pub(crate) macro_depth: usize,
    pub(crate) proc_macro_depth: usize,
    pub(crate) macro_recursion_limit: usize,
    pub(crate) skip_macros: bool,
    pub(crate) no_bare_plus_type: bool,
    pub(crate) gen_buf_name: Option<String>,
    pub(crate) errors: Vec<RustError>,
    pub(crate) nesting: usize,
    /// The blocks with items that were parsed since the start of the current item.
    pub(crate) blocks: alloc::rc::Rc<core::cell::RefCell<Vec<BlockItems>>>,
    /// The bounds of associated types inside the generics that the next where clause completes.
    pub(crate) implied_bounds: WhereBounds,
}

const MAX_NESTING: usize = 256;

impl<'a> Parser<'a> {
    pub(crate) fn new_with_env(
        tokens: Vec<Token>,
        file_name: &'a str,
        line_map: &'a LineMap,
        cfg: &'a CfgContext,
        env: &ParseEnv<'a>,
    ) -> Self {
        Self::new_with_cow(Cow::Owned(tokens), file_name, line_map, cfg, env)
    }

    pub(crate) fn new_with_env_slice(
        tokens: &'a [Token],
        file_name: &'a str,
        line_map: &'a LineMap,
        cfg: &'a CfgContext,
        env: &ParseEnv<'a>,
    ) -> Self {
        Self::new_with_cow(Cow::Borrowed(tokens), file_name, line_map, cfg, env)
    }

    fn new_with_cow(
        tokens: Cow<'a, [Token]>,
        file_name: &'a str,
        line_map: &'a LineMap,
        cfg: &'a CfgContext,
        env: &ParseEnv<'a>,
    ) -> Self {
        let eof_sp = tokens.last().map_or(Span::DUMMY, |t| t.span);
        Self {
            tokens,
            eof_tok: Token::new(TokenKind::Eof, eof_sp),
            pos: 0,
            file_name,
            line_map,
            cfg,
            crate_name: env.crate_name,
            extern_macros: env.extern_macros,
            mod_loader: env.mod_loader,
            file_loader: env.file_loader,
            bytes_loader: env.bytes_loader,
            env_loader: env.env_loader,
            proc_macro_expander: env.proc_macro_expander,
            file_mod_prefix: env.mod_prefix.to_vec(),
            mod_prefix: Vec::new(),
            active_macro_origin_crate: None,
            macros: vec![alloc::rc::Rc::new(
                env.initial_macros.cloned().unwrap_or_default(),
            )],
            exported_macros: alloc::rc::Rc::new(BTreeMap::new()),
            crate_aliases: alloc::rc::Rc::new(BTreeMap::new()),
            proc_macro_aliases: alloc::rc::Rc::new(BTreeMap::new()),
            cur_use_imports: alloc::rc::Rc::new(BTreeMap::new()),
            pending_use_macros: Vec::new(),
            deferred_item_macros: Vec::new(),
            allow_defer_item_macros: false,
            macro_depth: 0,
            proc_macro_depth: 0,
            macro_recursion_limit: env
                .macro_recursion_limit
                .map_or(MAX_MACRO_DEPTH, |n| n.clamp(MAX_MACRO_DEPTH, 4096)),
            skip_macros: false,
            no_bare_plus_type: false,
            gen_buf_name: None,
            errors: Vec::new(),
            nesting: 0,
            blocks: Default::default(),
            implied_bounds: WhereBounds::default(),
        }
    }

    pub(crate) fn import_extern_crate_macros(&mut self, attrs: &[Attr], name: &str) {
        let Some(ext) = self.extern_macros else {
            return;
        };
        let Some(crate_macros) = ext.get(name) else {
            return;
        };
        for attr in attrs {
            if attr.path.last().map(String::as_str) != Some("macro_use") {
                continue;
            }
            match &attr.args {
                AttrArgs::List(items) if !items.is_empty() => {
                    for meta in items {
                        if let AttrMeta::Word(mac_name) = meta
                            && let Some(def) = crate_macros.get(mac_name)
                        {
                            self.define_macro(def.clone());
                        }
                    }
                }
                _ => {
                    for def in crate_macros.values() {
                        self.define_macro(def.clone());
                    }
                }
            }
        }
    }

    fn prescan_extern_crate_items(&mut self) {
        let save_pos = self.pos;
        self.pos = 0;
        while !self.at_eof() {
            if self.at(&TokenKind::Pound) && self.peek(1).kind == TokenKind::Bang {
                self.bump();
                self.bump();
                if self.at(&TokenKind::LBracket) {
                    let _ = self.parse_delim_group();
                }
                continue;
            }
            let attrs = if self.at(&TokenKind::Pound) && self.peek(1).kind == TokenKind::LBracket {
                match self.parse_outer_attrs() {
                    Ok(a) => a,
                    Err(_) => {
                        self.bump();
                        continue;
                    }
                }
            } else {
                Vec::new()
            };
            let enabled = self.cfg.attrs_enabled(&attrs);
            if self.at_kw(Kw::Pub) {
                let _ = self.parse_vis();
            }
            if self.at_kw(Kw::Extern) && self.peek(1).kind == TokenKind::Kw(Kw::Crate) {
                self.bump();
                self.bump();
                if let Ok((name, _)) = self.expect_ident() {
                    let mut alias = None;
                    if self.eat_kw(Kw::As)
                        && let Ok((al, _)) = self.expect_ident()
                    {
                        alias = Some(al);
                    }
                    let _ = self.eat(&TokenKind::Semi);
                    if enabled {
                        if let Some(al) = alias
                            && al != "_"
                        {
                            alloc::rc::Rc::make_mut(&mut self.crate_aliases)
                                .insert(al, name.clone());
                        }
                        self.import_extern_crate_macros(&attrs, &name);
                    }
                }
                continue;
            }
            if matches!(
                self.cur().kind,
                TokenKind::LBrace | TokenKind::LParen | TokenKind::LBracket
            ) {
                let _ = self.parse_delim_group();
            } else if attrs.is_empty() {
                self.bump();
            }
        }
        self.pos = save_pos;
    }

    pub(crate) fn sub_parser(&self, mut tokens: Vec<Token>, depth: usize) -> Parser<'a> {
        let eof_sp = tokens.last().map_or(Span::DUMMY, |t| t.span);
        if !matches!(tokens.last().map(|t| &t.kind), Some(TokenKind::Eof)) {
            tokens.push(Token::new(TokenKind::Eof, eof_sp));
        }
        Parser {
            tokens: Cow::Owned(tokens),
            eof_tok: Token::new(TokenKind::Eof, eof_sp),
            pos: 0,
            file_name: self.file_name,
            line_map: self.line_map,
            cfg: self.cfg,
            crate_name: self.crate_name,
            extern_macros: self.extern_macros,
            mod_loader: self.mod_loader,
            file_loader: self.file_loader,
            bytes_loader: self.bytes_loader,
            env_loader: self.env_loader,
            proc_macro_expander: self.proc_macro_expander,
            file_mod_prefix: self.file_mod_prefix.clone(),
            mod_prefix: self.mod_prefix.clone(),
            active_macro_origin_crate: self.active_macro_origin_crate.clone(),
            macros: self.macros.clone(),
            exported_macros: alloc::rc::Rc::clone(&self.exported_macros),
            crate_aliases: alloc::rc::Rc::clone(&self.crate_aliases),
            proc_macro_aliases: alloc::rc::Rc::clone(&self.proc_macro_aliases),
            cur_use_imports: alloc::rc::Rc::clone(&self.cur_use_imports),
            pending_use_macros: Vec::new(),
            deferred_item_macros: Vec::new(),
            allow_defer_item_macros: self.allow_defer_item_macros,
            macro_depth: depth,
            proc_macro_depth: self.proc_macro_depth,
            macro_recursion_limit: self.macro_recursion_limit,
            skip_macros: self.skip_macros,
            no_bare_plus_type: false,
            gen_buf_name: self.gen_buf_name.clone(),
            errors: Vec::new(),
            nesting: self.nesting,
            blocks: self.blocks.clone(),
            implied_bounds: WhereBounds::default(),
        }
    }

    pub(crate) fn sub_parser_slice<'b>(&'b self, tokens: &'b [Token], depth: usize) -> Parser<'b> {
        let eof_sp = tokens.last().map_or(Span::DUMMY, |t| t.span);
        Parser {
            tokens: Cow::Borrowed(tokens),
            eof_tok: Token::new(TokenKind::Eof, eof_sp),
            pos: 0,
            file_name: self.file_name,
            line_map: self.line_map,
            cfg: self.cfg,
            crate_name: self.crate_name,
            extern_macros: self.extern_macros,
            mod_loader: self.mod_loader,
            file_loader: self.file_loader,
            bytes_loader: self.bytes_loader,
            env_loader: self.env_loader,
            proc_macro_expander: self.proc_macro_expander,
            file_mod_prefix: self.file_mod_prefix.clone(),
            mod_prefix: self.mod_prefix.clone(),
            active_macro_origin_crate: self.active_macro_origin_crate.clone(),
            macros: self.macros.clone(),
            exported_macros: alloc::rc::Rc::clone(&self.exported_macros),
            crate_aliases: alloc::rc::Rc::clone(&self.crate_aliases),
            proc_macro_aliases: alloc::rc::Rc::clone(&self.proc_macro_aliases),
            cur_use_imports: alloc::rc::Rc::clone(&self.cur_use_imports),
            pending_use_macros: Vec::new(),
            deferred_item_macros: Vec::new(),
            allow_defer_item_macros: self.allow_defer_item_macros,
            macro_depth: depth,
            proc_macro_depth: self.proc_macro_depth,
            macro_recursion_limit: self.macro_recursion_limit,
            skip_macros: self.skip_macros,
            no_bare_plus_type: false,
            gen_buf_name: self.gen_buf_name.clone(),
            errors: Vec::new(),
            nesting: self.nesting,
            blocks: Default::default(),
            implied_bounds: WhereBounds::default(),
        }
    }

    pub(crate) fn merge_sub_macros(&mut self, sub: Parser<'_>) {
        if let (Some(dst), Some(src)) = (self.macros.last(), sub.macros.last())
            && !alloc::rc::Rc::ptr_eq(dst, src)
        {
            for v in src.values() {
                self.define_macro(v.clone());
            }
        }
        if !alloc::rc::Rc::ptr_eq(&self.exported_macros, &sub.exported_macros) {
            let dst = alloc::rc::Rc::make_mut(&mut self.exported_macros);
            for (k, v) in sub.exported_macros.iter() {
                dst.insert(k.clone(), v.clone());
            }
        }
        if !sub.deferred_item_macros.is_empty() {
            self.deferred_item_macros.extend(sub.deferred_item_macros);
        }
    }

    pub(crate) fn sub_parser_for_macro(&self, tokens: Vec<Token>, def: &MacroDef) -> Parser<'a> {
        let mut sub = self.sub_parser(tokens, self.macro_depth + 1);
        if def.local_inner_macros
            && let Some(ref oc) = def.origin_crate
        {
            sub.active_macro_origin_crate = Some(oc.clone());
        }
        sub
    }

    pub(crate) fn sub_parser_for_proc_macro(&self, tokens: Vec<Token>) -> Parser<'a> {
        let mut sub = self.sub_parser(tokens, self.macro_depth + 1);
        sub.proc_macro_depth = self.proc_macro_depth + 1;
        sub
    }

    pub(crate) fn try_expand_func_proc_macro(
        &self,
        segs: &[String],
        arg_toks: &[Token],
        span: Span,
    ) -> Result<Option<Vec<Token>>, RustError> {
        let Some(expander) = self.proc_macro_expander else {
            return Ok(None);
        };
        if self.proc_macro_depth >= 128 {
            return Err(RustError::new(
                Phase::Macro,
                span,
                format!(
                    "proc-macro recursion limit exceeded for `{}!`",
                    segs.join("::")
                ),
            ));
        }
        let trimmed: &[String] = if segs.first().is_some_and(String::is_empty) {
            &segs[1..]
        } else {
            segs
        };
        if trimmed.is_empty() {
            return Ok(None);
        }
        let resolved: Vec<String> = if trimmed.len() == 1
            && let Some(target) = self.proc_macro_aliases.get(&trimmed[0])
        {
            target.clone()
        } else if trimmed.len() >= 2
            && (matches!(trimmed[0].as_str(), "crate" | "self" | "super")
                || self.crate_name.is_some_and(|cn| cn == trimmed[0]))
            && let Some(target) = {
                let qkey = trimmed[1..].join("::");
                self.proc_macro_aliases.get(&qkey).or_else(|| {
                    (trimmed.len() == 2)
                        .then(|| self.proc_macro_aliases.get(&trimmed[1]))
                        .flatten()
                })
            }
        {
            target.clone()
        } else if trimmed.len() >= 2
            && let Some(aliased_crate) = self.crate_aliases.get(&trimmed[0])
        {
            let mut v = Vec::with_capacity(trimmed.len());
            v.push(aliased_crate.clone());
            v.extend(trimmed[1..].iter().cloned());
            v
        } else {
            trimmed.to_vec()
        };
        let is_punct_str = |s: &str| -> bool {
            !s.is_empty()
                && s.bytes().all(|b| {
                    matches!(
                        b,
                        b'!' | b'#'
                            | b'$'
                            | b'%'
                            | b'&'
                            | b'*'
                            | b'+'
                            | b','
                            | b'-'
                            | b'.'
                            | b'/'
                            | b':'
                            | b';'
                            | b'<'
                            | b'='
                            | b'>'
                            | b'?'
                            | b'@'
                            | b'^'
                            | b'|'
                            | b'~'
                    )
                })
        };
        let mut arg_src = String::new();
        let mut prev_end: Option<u32> = None;
        let mut prev_punct = false;
        let mut prev_slash = false;
        for tok in arg_toks {
            match tok.kind {
                TokenKind::Eof => continue,
                TokenKind::FragOpen(_) => {
                    arg_src.push('\x02');
                    prev_end = None;
                    prev_punct = false;
                    prev_slash = false;
                    continue;
                }
                TokenKind::FragClose(_) => {
                    arg_src.push('\x03');
                    prev_end = None;
                    prev_punct = false;
                    prev_slash = false;
                    continue;
                }
                _ => {}
            }
            let s = match &tok.kind {
                TokenKind::StrLit(lit) if tok.spelling.is_none() => {
                    let mut out = String::with_capacity(lit.len() + 2);
                    out.push('"');
                    for ch in lit.chars() {
                        match ch {
                            '\\' => out.push_str("\\\\"),
                            '"' => out.push_str("\\\""),
                            '\r' => out.push_str("\\r"),
                            '\0' => out.push_str("\\0"),
                            '\n' | '\t' => out.push(ch),
                            c if c.is_control() => {
                                use core::fmt::Write;
                                let _ = write!(out, "\\u{{{:x}}}", c as u32);
                            }
                            c => out.push(c),
                        }
                    }
                    out.push('"');
                    out
                }
                _ => tok.to_source_string(),
            };
            if s.is_empty() {
                continue;
            }
            let cur_punct = is_punct_str(&s);
            let join_punct = prev_punct
                && cur_punct
                && prev_end == Some(tok.span.start)
                && tok.span.start > 0
                && !(prev_slash && (s.starts_with('/') || s.starts_with('*')));
            if !arg_src.is_empty() && !join_punct {
                arg_src.push(' ');
            }
            arg_src.push_str(&s);
            prev_end = (tok.span.end > 0).then_some(tok.span.end);
            prev_punct = cur_punct;
            prev_slash = s.ends_with('/');
        }
        let Some(expanded_src) = expander(&resolved, &arg_src) else {
            return Ok(None);
        };
        let mut toks = lexer::lex(&expanded_src).map_err(|errs| {
            let msg = errs
                .first()
                .map(|e| e.message.as_str())
                .unwrap_or("lex error");
            RustError::new(
                Phase::Macro,
                span,
                format!(
                    "proc-macro `{}` produced invalid tokens: {msg}",
                    segs.join("::")
                ),
            )
        })?;
        if matches!(toks.last().map(|t| &t.kind), Some(TokenKind::Eof)) {
            toks.pop();
        }
        Ok(Some(toks))
    }

    pub(crate) fn push_macro_scope(&mut self) {
        self.macros.push(alloc::rc::Rc::new(BTreeMap::new()));
    }

    pub(crate) fn pop_macro_scope(&mut self) {
        if self.macros.len() > 1 {
            self.macros.pop();
        }
    }

    pub(crate) fn define_macro(&mut self, def: MacroDef) {
        if let Some(scope) = self.macros.last_mut() {
            alloc::rc::Rc::make_mut(scope).insert(def.name.clone(), def);
        }
    }

    pub(crate) fn lookup_macro(&self, name: &str) -> Option<MacroDef> {
        for scope in self.macros.iter().rev() {
            if let Some(def) = scope.get(name) {
                return Some(def.clone());
            }
        }
        if let Some(def) = self.exported_macros.get(name) {
            return Some(def.clone());
        }
        None
    }

    /// Look up a macro by simple or qualified path (e.g. `foo`, `crate::foo`,
    /// `::bitflags::__impl_public_bitflags`, `serde_core::forward_to_deserialize_any`).
    pub(crate) fn full_mod_prefix(&self) -> Vec<String> {
        let mut out = self.file_mod_prefix.clone();
        out.extend(self.mod_prefix.iter().cloned());
        out
    }

    pub(crate) fn insert_exported_macro(&mut self, name: String, def: MacroDef) {
        let full_mp = self.full_mod_prefix();
        let exp = alloc::rc::Rc::make_mut(&mut self.exported_macros);
        if !full_mp.is_empty() {
            let qkey = alloc::format!("{}::{}", full_mp.join("::"), name);
            exp.insert(qkey, def.clone());
        }
        exp.insert(name, def);
    }

    pub(crate) fn lookup_macro_path(&self, segs: &[String]) -> Option<MacroDef> {
        self.lookup_macro_path_ex(segs, true)
    }

    pub(crate) fn lookup_macro_path_ex(
        &self,
        segs: &[String],
        allow_unqual_submod_fallback: bool,
    ) -> Option<MacroDef> {
        let trimmed: &[String] = if segs.first().is_some_and(String::is_empty) {
            &segs[1..]
        } else {
            segs
        };
        if trimmed.is_empty() {
            return None;
        }
        if trimmed.len() == 1 {
            if let Some(ref oc) = self.active_macro_origin_crate
                && let Some(ext) = self.extern_macros
                && let Some(crate_macros) = ext.get(oc)
                && let Some(def) = crate_macros.get(&trimmed[0])
            {
                return Some(def.clone());
            }
            if let Some(def) = self.lookup_macro(&trimmed[0]) {
                return Some(def);
            }
            if let Some(cname) = self.crate_name
                && let Some(ext) = self.extern_macros
                && let Some(crate_macros) = ext.get(cname)
                && let Some(def) = crate_macros.get(&trimmed[0])
            {
                return Some(def.clone());
            }
            return None;
        }
        let first = &trimmed[0];
        let last = trimmed.last()?;
        // Standard-library qualified paths (`std::write!`, `core::write!`, `alloc::vec!`,
        // `::core::task::ready!`, etc.) must not be shadowed by an unqualified local
        // `macro_rules!` of the same name.
        if matches!(first.as_str(), "std" | "core" | "alloc")
            && !self
                .extern_macros
                .is_some_and(|ext| ext.contains_key(first))
        {
            return None;
        }
        let is_reexported_std_builtin = || {
            if trimmed.len() < 3 {
                return false;
            }
            let mids = &trimmed[1..trimmed.len() - 1];
            if mids
                .iter()
                .any(|s| matches!(s.as_str(), "core" | "std" | "alloc"))
                && !self
                    .extern_macros
                    .is_some_and(|ext| mids.iter().any(|s| ext.contains_key(s)))
            {
                return true;
            }
            trimmed[trimmed.len() - 2] == "mem"
                && last == "offset_of"
                && !self
                    .extern_macros
                    .is_some_and(|ext| ext.contains_key("mem"))
        };
        let lookup_qualified =
            |crate_macros: &BTreeMap<String, MacroDef>, tail: &[String]| -> Option<MacroDef> {
                for start in 0..tail.len().saturating_sub(1) {
                    let q = tail[start..].join("::");
                    if let Some(def) = crate_macros.get(&q) {
                        return Some(def.clone());
                    }
                }
                None
            };
        if first == "crate"
            || first == "self"
            || first == "super"
            || Some(first.as_str()) == self.crate_name
        {
            let full_mp = self.full_mod_prefix();
            let resolved: Vec<String> =
                if first == "crate" || Some(first.as_str()) == self.crate_name {
                    trimmed[1..].to_vec()
                } else if first == "self" {
                    let mut r = full_mp;
                    r.extend_from_slice(&trimmed[1..]);
                    r
                } else {
                    let mut super_cnt = 0usize;
                    while super_cnt < trimmed.len() && trimmed[super_cnt] == "super" {
                        super_cnt += 1;
                    }
                    let keep = full_mp.len().saturating_sub(super_cnt);
                    let mut r = full_mp[..keep].to_vec();
                    r.extend_from_slice(&trimmed[super_cnt..]);
                    r
                };
            if resolved.len() >= 2 {
                let qkey = resolved.join("::");
                if let Some(def) = self.exported_macros.get(&qkey) {
                    return Some(def.clone());
                }
                if let Some(cname) = self.crate_name
                    && let Some(ext) = self.extern_macros
                    && let Some(crate_macros) = ext.get(cname)
                {
                    if let Some(def) = crate_macros.get(&qkey) {
                        return Some(def.clone());
                    }
                    if let Some(def) = lookup_qualified(crate_macros, &resolved) {
                        return Some(def);
                    }
                }
            }
            if trimmed.len() >= 3
                && let Some(cname) = self.crate_name
                && let Some(ext) = self.extern_macros
                && let Some(crate_macros) = ext.get(cname)
                && let Some(def) = lookup_qualified(crate_macros, &trimmed[1..])
            {
                return Some(def);
            }
            if is_reexported_std_builtin() {
                return None;
            }
            if let Some(ext) = self.extern_macros {
                for mid in trimmed[1..trimmed.len() - 1].iter().rev() {
                    let eff_mid = self.crate_aliases.get(mid).unwrap_or(mid);
                    if let Some(crate_macros) = ext.get(eff_mid)
                        && let Some(def) = crate_macros.get(last)
                    {
                        return Some(def.clone());
                    }
                }
            }
            if resolved.len() >= 2 && !allow_unqual_submod_fallback {
                return None;
            }
            if let Some(def) = self.lookup_macro(last) {
                return Some(def);
            }
            if let Some(cname) = self.crate_name
                && let Some(ext) = self.extern_macros
                && let Some(crate_macros) = ext.get(cname)
                && let Some(def) = crate_macros.get(last)
            {
                return Some(def.clone());
            }
            return None;
        }
        {
            let mut rel = self.full_mod_prefix();
            rel.extend_from_slice(trimmed);
            if rel.len() >= 2 {
                let qkey = rel.join("::");
                if let Some(def) = self.exported_macros.get(&qkey) {
                    return Some(def.clone());
                }
                if let Some(cname) = self.crate_name
                    && let Some(ext) = self.extern_macros
                    && let Some(crate_macros) = ext.get(cname)
                    && let Some(def) = crate_macros.get(&qkey)
                {
                    return Some(def.clone());
                }
            }
        }
        if let Some(ext) = self.extern_macros {
            let eff_first = self.crate_aliases.get(first).unwrap_or(first);
            if let Some(crate_macros) = ext.get(eff_first) {
                if trimmed.len() >= 3
                    && let Some(def) = lookup_qualified(crate_macros, &trimmed[1..])
                {
                    return Some(def);
                }
                if is_reexported_std_builtin() {
                    return None;
                }
                if trimmed.len() >= 3 && !allow_unqual_submod_fallback {
                    return None;
                }
                if let Some(def) = crate_macros.get(last) {
                    return Some(def.clone());
                }
                // Re-exported crate macro paths such as `::syn::__private::quote::quote!`.
                for mid in trimmed[1..trimmed.len() - 1].iter().rev() {
                    let eff_mid = self.crate_aliases.get(mid).unwrap_or(mid);
                    if let Some(cm) = ext.get(eff_mid)
                        && let Some(def) = cm.get(last)
                    {
                        return Some(def.clone());
                    }
                }
                return None;
            }
            // Imported module/alias prefix via `use other_crate::sub::{self, ...}` or
            // `use other_crate::sub as alias;` (e.g. `ty::print::with_no_trimmed_paths!`
            // or `ast_visit::walk_list!`).
            if let Some(imported) = self.cur_use_imports.get(first) {
                let imp_trim: &[String] = if imported.first().is_some_and(String::is_empty) {
                    &imported[1..]
                } else {
                    imported.as_slice()
                };
                if let Some(imp_first) = imp_trim.first() {
                    let eff_imp = self.crate_aliases.get(imp_first).unwrap_or(imp_first);
                    if let Some(crate_macros) = ext.get(eff_imp) {
                        let mut full_tail =
                            Vec::with_capacity(imp_trim.len() - 1 + trimmed.len() - 1);
                        full_tail.extend(imp_trim[1..].iter().cloned());
                        full_tail.extend(trimmed[1..].iter().cloned());
                        if full_tail.len() >= 2
                            && let Some(def) = lookup_qualified(crate_macros, &full_tail)
                        {
                            return Some(def);
                        }
                        if let Some(def) = crate_macros.get(last) {
                            return Some(def.clone());
                        }
                    }
                }
            }
            // Cross-crate qualified submodule macro path (e.g. `ty::print::with_no_trimmed_paths!`).
            if trimmed.len() >= 2 {
                for crate_macros in ext.values() {
                    if let Some(def) = lookup_qualified(crate_macros, trimmed) {
                        return Some(def);
                    }
                }
            }
            // Re-exported crate macro paths such as `::syn::__private::quote::quote!`.
            for mid in trimmed[1..trimmed.len() - 1].iter().rev() {
                let eff_mid = self.crate_aliases.get(mid).unwrap_or(mid);
                if let Some(crate_macros) = ext.get(eff_mid)
                    && let Some(def) = crate_macros.get(last)
                {
                    return Some(def.clone());
                }
            }
        }
        if let Some(cname) = self.crate_name
            && let Some(ext) = self.extern_macros
            && let Some(crate_macros) = ext.get(cname)
            && let Some(def) = lookup_qualified(crate_macros, trimmed)
        {
            return Some(def);
        }
        if !allow_unqual_submod_fallback {
            return None;
        }
        // Submodule-reexported macro in the current crate (e.g. `log::warn!` via
        // `use crate::log; pub mod log { pub use std::eprintln as warn; }`).
        if let Some(def) = self.lookup_macro(last) {
            return Some(def);
        }
        if let Some(cname) = self.crate_name
            && let Some(ext) = self.extern_macros
            && let Some(crate_macros) = ext.get(cname)
            && let Some(def) = crate_macros.get(last)
        {
            return Some(def.clone());
        }
        None
    }

    /// The macro of the standard library that `segs` names, if it is defined by rules.
    pub(crate) fn std_macro(&self, segs: &[String]) -> Result<Option<MacroDef>, RustError> {
        match segs.last() {
            Some(name) if crate::rust::next() && Self::is_builtin_macro_path(segs) => {
                self.cfg.macros.get(name)
            }
            _ => Ok(None),
        }
    }

    /// Returns true if a path-qualified macro invocation refers to a `core` / `std`
    /// built-in macro (e.g. `::core::compile_error!`, `::bitflags::__private::core::write!`).
    pub(crate) fn is_builtin_macro_path(segs: &[String]) -> bool {
        let trimmed: &[String] = if segs.first().is_some_and(String::is_empty) {
            &segs[1..]
        } else {
            segs
        };
        if trimmed.len() <= 1 {
            return true;
        }
        trimmed[..trimmed.len() - 1].iter().any(|s| {
            matches!(
                s.as_str(),
                "core"
                    | "std"
                    | "alloc"
                    | "arch"
                    | "__private"
                    | "__priv"
                    | "__macro_helpers"
                    | "__rt"
                    | "reexport"
            )
        })
    }

    pub(crate) fn cur(&self) -> &Token {
        self.tokens.get(self.pos).unwrap_or(&self.eof_tok)
    }

    pub(crate) fn peek(&self, offset: usize) -> &Token {
        self.tokens.get(self.pos + offset).unwrap_or(&self.eof_tok)
    }

    pub(crate) fn at(&self, kind: &TokenKind) -> bool {
        &self.cur().kind == kind
    }

    pub(crate) fn at_kw(&self, kw: Kw) -> bool {
        self.cur().kind == TokenKind::Kw(kw)
    }

    pub(crate) fn at_eof(&self) -> bool {
        self.cur().kind == TokenKind::Eof
    }

    pub(crate) fn bump(&mut self) -> Token {
        let tok = self.cur().clone();
        if self.pos < self.tokens.len() && self.tokens[self.pos].kind != TokenKind::Eof {
            self.pos += 1;
        }
        tok
    }

    pub(crate) fn eat(&mut self, kind: &TokenKind) -> bool {
        if self.at(kind) {
            self.bump();
            true
        } else {
            false
        }
    }

    pub(crate) fn eat_kw(&mut self, kw: Kw) -> bool {
        if self.at_kw(kw) {
            self.bump();
            true
        } else {
            false
        }
    }

    pub(crate) fn expect(&mut self, kind: &TokenKind) -> Result<Span, RustError> {
        if self.at(kind) {
            Ok(self.bump().span)
        } else {
            Err(RustError::new(
                Phase::Parse,
                self.cur().span,
                format!(
                    "expected `{}`, found `{}`",
                    kind.to_source_string(),
                    self.cur().kind.to_source_string()
                ),
            ))
        }
    }

    pub(crate) fn expect_kw(&mut self, kw: Kw) -> Result<Span, RustError> {
        if self.at_kw(kw) {
            Ok(self.bump().span)
        } else {
            Err(RustError::new(
                Phase::Parse,
                self.cur().span,
                format!(
                    "expected `{}`, found `{}`",
                    kw.as_str(),
                    self.cur().kind.to_source_string()
                ),
            ))
        }
    }

    pub(crate) fn expect_ident(&mut self) -> Result<(String, Span), RustError> {
        match &self.cur().kind {
            TokenKind::Ident(s) => {
                let name = s.clone();
                let sp = self.bump().span;
                Ok((name, sp))
            }
            _ => Err(RustError::new(
                Phase::Parse,
                self.cur().span,
                format!(
                    "expected identifier, found `{}`",
                    self.cur().kind.to_source_string()
                ),
            )),
        }
    }

    pub(crate) fn expect_path_seg(&mut self) -> Result<(String, Span), RustError> {
        match &self.cur().kind {
            TokenKind::Ident(s) => {
                let name = s.clone();
                let sp = self.bump().span;
                Ok((name, sp))
            }
            TokenKind::Kw(k @ (Kw::SelfLower | Kw::SelfUpper | Kw::Super | Kw::Crate)) => {
                let name = String::from(k.as_str());
                let sp = self.bump().span;
                Ok((name, sp))
            }
            _ => Err(RustError::new(
                Phase::Parse,
                self.cur().span,
                format!(
                    "expected path segment, found `{}`",
                    self.cur().kind.to_source_string()
                ),
            )),
        }
    }

    pub(crate) fn is_path_start(&self) -> bool {
        matches!(
            self.cur().kind,
            TokenKind::ColonColon
                | TokenKind::Ident(_)
                | TokenKind::Kw(Kw::SelfLower | Kw::SelfUpper | Kw::Super | Kw::Crate)
        )
    }

    pub(crate) fn parse_simple_path(&mut self) -> Result<(Vec<String>, Span), RustError> {
        let start = self.cur().span;
        let mut segs = Vec::new();
        if self.eat(&TokenKind::ColonColon) {
            segs.push(String::new());
        }
        let (first, mut end) = self.expect_path_seg()?;
        segs.push(first);
        while self.at(&TokenKind::ColonColon)
            && matches!(
                self.peek(1).kind,
                TokenKind::Ident(_)
                    | TokenKind::Kw(Kw::SelfLower | Kw::SelfUpper | Kw::Super | Kw::Crate)
            )
        {
            self.bump();
            let (seg, sp) = self.expect_path_seg()?;
            segs.push(seg);
            end = sp;
        }
        Ok((segs, start.merge(end)))
    }

    pub(crate) fn enter_nesting(&mut self, span: Span) -> Result<(), RustError> {
        self.nesting += 1;
        if self.nesting > MAX_NESTING {
            return Err(RustError::new(
                Phase::Parse,
                span,
                "maximum syntax nesting depth exceeded",
            ));
        }
        Ok(())
    }

    pub(crate) fn leave_nesting(&mut self) {
        self.nesting = self.nesting.saturating_sub(1);
    }

    /// Consume a balanced delimited token group `(...)`, `[...]`, or `{...}`,
    /// returning `(delim, inner_tokens, full_span)`.
    pub(crate) fn parse_delim_group(&mut self) -> Result<(Delim, Vec<Token>, Span), RustError> {
        let open = self.cur().clone();
        let Some(delim) = open.kind.is_open_delim() else {
            return Err(RustError::new(
                Phase::Parse,
                open.span,
                format!(
                    "expected `(`, `[`, or `{{`, found `{}`",
                    open.kind.to_source_string()
                ),
            ));
        };
        self.bump();
        let mut depth = 1usize;
        let mut inner = Vec::new();
        while !self.at_eof() {
            let tok = self.bump();
            if tok.kind.is_open_delim() == Some(delim) {
                depth += 1;
                inner.push(tok);
            } else if tok.kind.is_close_delim() == Some(delim) {
                depth -= 1;
                if depth == 0 {
                    return Ok((delim, inner, open.span.merge(tok.span)));
                }
                inner.push(tok);
            } else {
                inner.push(tok);
            }
        }
        Err(RustError::new(
            Phase::Parse,
            open.span,
            "unclosed delimiter",
        ))
    }

    /// Expand a user-defined `macro_rules!` macro into raw tokens using our own
    /// parser as the fragment prober.
    pub(crate) fn expand_user_macro(
        &self,
        def: &MacroDef,
        arg_tokens: &[Token],
        call_span: Span,
    ) -> Result<Vec<Token>, RustError> {
        if self.macro_depth >= self.macro_recursion_limit {
            return Err(RustError::new(
                Phase::Macro,
                call_span,
                format!("macro recursion limit reached expanding `{}!`", def.name),
            ));
        }
        let prober = |toks: &[Token], start: usize, frag: FragSpec| -> Option<usize> {
            let mut sub = self.sub_parser_slice(&toks[start..], self.macro_depth + 1);
            sub.skip_macros = true;
            let ok = match frag {
                FragSpec::Path => sub.parse_type_path_fragment().is_ok(),
                FragSpec::Expr => sub.parse_expr().is_ok(),
                FragSpec::Ty => sub.parse_type().is_ok(),
                FragSpec::Pat => sub.parse_pat_elem().is_ok(),
                FragSpec::PatParam => sub.parse_pat_no_or().is_ok(),
                FragSpec::Stmt => sub.parse_stmt_fragment().is_ok(),
                FragSpec::Item => {
                    if sub.parse_items_or_macro().is_ok() {
                        true
                    } else {
                        sub.pos = 0;
                        (|| -> Result<(), RustError> {
                            let _ = sub.parse_outer_attrs()?;
                            let start = sub.cur().span;
                            let _ = sub.parse_vis()?;
                            if matches!(&sub.cur().kind, TokenKind::Ident(s) if s == "safe")
                                || sub.at_kw(Kw::Unsafe)
                            {
                                sub.bump();
                            }
                            if sub.at_kw(Kw::Static) {
                                sub.parse_static_decl(true, start)?;
                            } else {
                                sub.parse_fn_decl(true, start)?;
                            }
                            Ok(())
                        })()
                        .is_ok()
                    }
                }
                FragSpec::Meta => sub.parse_attr_meta().is_ok(),
                _ => false,
            };
            if ok && sub.pos > 0 {
                Some(start + sub.pos)
            } else {
                None
            }
        };
        macros::expand_macro_in_crate(def, arg_tokens, call_span, self.crate_name, &prober)
    }

    /// Parse a Rust `TypePath` fragment for `$p:path` macro matchers, including
    /// generic arguments (`Foo<T>`, `Foo::<T>`) and parenthesized trait bounds (`FnMut(A) -> B`).
    fn parse_type_path_fragment(&mut self) -> Result<(), RustError> {
        let _ = self.eat(&TokenKind::ColonColon);
        let _ = self.expect_path_seg()?;
        loop {
            if self.at(&TokenKind::LParen) {
                self.bump();
                while !self.at(&TokenKind::RParen) && !self.at_eof() {
                    let _ = self.parse_type()?;
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                self.expect(&TokenKind::RParen)?;
                if self.eat(&TokenKind::Arrow) {
                    let _ = self.parse_type()?;
                }
                break;
            }
            if self.at(&TokenKind::Lt) {
                let _ = self.parse_type_generic_args()?;
                if self.at(&TokenKind::ColonColon)
                    && matches!(
                        self.peek(1).kind,
                        TokenKind::Ident(_)
                            | TokenKind::Kw(Kw::SelfLower | Kw::SelfUpper | Kw::Super | Kw::Crate)
                    )
                {
                    self.bump();
                    let _ = self.expect_path_seg()?;
                    continue;
                }
                break;
            }
            if self.at(&TokenKind::ColonColon) {
                if self.peek(1).kind == TokenKind::Lt || self.peek(1).kind == TokenKind::LParen {
                    self.bump();
                    continue;
                }
                if matches!(
                    self.peek(1).kind,
                    TokenKind::Ident(_)
                        | TokenKind::Kw(Kw::SelfLower | Kw::SelfUpper | Kw::Super | Kw::Crate)
                ) {
                    self.bump();
                    let _ = self.expect_path_seg()?;
                    continue;
                }
            }
            break;
        }
        Ok(())
    }

    /// Parse outer attributes `#[...]` (including `#[unsafe(...)]` and `#[cfg_attr(...)]`).
    pub(crate) fn parse_outer_attrs(&mut self) -> Result<Vec<Attr>, RustError> {
        let mut attrs = Vec::new();
        while self.at(&TokenKind::Pound) && self.peek(1).kind == TokenKind::LBracket {
            let a = self.parse_attr(false)?;
            self.expand_cfg_attr(a, &mut attrs);
        }
        Ok(attrs)
    }

    /// Parse inner attributes `#![...]`.
    pub(crate) fn parse_inner_attrs(&mut self) -> Result<Vec<Attr>, RustError> {
        let mut attrs = Vec::new();
        while self.at(&TokenKind::Pound)
            && self.peek(1).kind == TokenKind::Bang
            && self.peek(2).kind == TokenKind::LBracket
        {
            let a = self.parse_attr(true)?;
            self.expand_cfg_attr(a, &mut attrs);
        }
        for a in &attrs {
            if a.path.len() == 1 && a.path[0] == "recursion_limit" {
                let parsed = match &a.args {
                    AttrArgs::EqStr(s) => s.trim().parse::<usize>().ok(),
                    AttrArgs::EqInt(n) if *n > 0 => usize::try_from(*n).ok(),
                    _ => None,
                };
                if let Some(n) = parsed {
                    self.macro_recursion_limit = self.macro_recursion_limit.max(n.min(4096));
                }
            }
        }
        Ok(attrs)
    }

    fn push_attr_meta(&self, sub: &AttrMeta, span: Span, out: &mut Vec<Attr>) {
        match sub {
            AttrMeta::Word(w) => out.push(Attr {
                path: w.split("::").map(String::from).collect(),
                args: AttrArgs::Empty,
                span,
            }),
            AttrMeta::NameValue { key, val } => out.push(Attr {
                path: key.split("::").map(String::from).collect(),
                args: AttrArgs::EqStr(val.clone()),
                span,
            }),
            AttrMeta::List { name, items } if name == "unsafe" => {
                for inner in items {
                    self.push_attr_meta(inner, span, out);
                }
            }
            AttrMeta::List { name, items } => {
                let a = Attr {
                    path: name.split("::").map(String::from).collect(),
                    args: AttrArgs::List(items.clone()),
                    span,
                };
                self.expand_cfg_attr(a, out);
            }
            AttrMeta::RawList { name, raw } => {
                out.push(Attr {
                    path: name.split("::").map(String::from).collect(),
                    args: AttrArgs::Raw(raw.clone()),
                    span,
                });
            }
            AttrMeta::Int(_) => {}
        }
    }

    fn expand_cfg_attr(&self, attr: Attr, out: &mut Vec<Attr>) {
        if attr.path.len() == 1
            && attr.path[0] == "cfg_attr"
            && let AttrArgs::List(items) = &attr.args
            && let Some(pred) = items.first()
        {
            if self.cfg.eval_meta(pred) {
                for sub in &items[1..] {
                    self.push_attr_meta(sub, attr.span, out);
                }
            }
            return;
        }
        out.push(attr);
    }

    fn parse_attr(&mut self, inner: bool) -> Result<Attr, RustError> {
        let start = self.expect(&TokenKind::Pound)?;
        if inner {
            self.expect(&TokenKind::Bang)?;
        }
        self.expect(&TokenKind::LBracket)?;

        // Support Edition 2024 `#[unsafe(no_mangle)]` / `#[unsafe(export_name = "...")]`.
        if self.at_kw(Kw::Unsafe) && self.peek(1).kind == TokenKind::LParen {
            self.bump();
            self.bump();
            let (path, args) = self.parse_attr_body()?;
            self.expect(&TokenKind::RParen)?;
            let end = self.expect(&TokenKind::RBracket)?;
            return Ok(Attr {
                path,
                args,
                span: start.merge(end),
            });
        }

        let (path, args) = self.parse_attr_body()?;
        let end = self.expect(&TokenKind::RBracket)?;
        Ok(Attr {
            path,
            args,
            span: start.merge(end),
        })
    }

    fn parse_attr_body(&mut self) -> Result<(Vec<String>, AttrArgs), RustError> {
        let mut frag_depth = 0usize;
        while matches!(self.cur().kind, TokenKind::FragOpen(_)) {
            self.bump();
            frag_depth += 1;
        }
        let (path, _) = self.parse_simple_path()?;
        while frag_depth > 0 && matches!(self.cur().kind, TokenKind::FragClose(_)) {
            self.bump();
            frag_depth -= 1;
        }
        let args = if self.eat(&TokenKind::Eq) {
            match self.cur().kind.clone() {
                TokenKind::StrLit(s) | TokenKind::RawStrLit(s, _) => {
                    self.bump();
                    AttrArgs::EqStr(s)
                }
                TokenKind::IntLit { value, .. } => {
                    self.bump();
                    AttrArgs::EqInt(value as i64)
                }
                TokenKind::Ident(_) | TokenKind::ColonColon
                    if path.len() == 1 && path[0] == "doc" && self.at_attr_macro_call() =>
                {
                    let _ = self.eat(&TokenKind::ColonColon);
                    if matches!(self.cur().kind, TokenKind::Ident(_) | TokenKind::Kw(_)) {
                        self.bump();
                    }
                    while self.at(&TokenKind::ColonColon) {
                        self.bump();
                        if matches!(self.cur().kind, TokenKind::Ident(_) | TokenKind::Kw(_)) {
                            self.bump();
                        } else {
                            break;
                        }
                    }
                    if self.eat(&TokenKind::Bang) {
                        self.skip_delimited_group();
                    }
                    AttrArgs::Empty
                }
                _ => {
                    // Accept arbitrary expressions like `#[doc = concat!(...)]`.
                    let e = self.parse_expr()?;
                    match e.kind {
                        ExprKind::StrLit(s) => AttrArgs::EqStr(s),
                        ExprKind::IntLit { value, .. } => AttrArgs::EqInt(value.get() as i64),
                        _ => AttrArgs::Empty,
                    }
                }
            }
        } else if self.at(&TokenKind::LParen) {
            let needs_structured = (path.len() == 1
                && matches!(
                    path[0].as_str(),
                    "cfg"
                        | "cfg_attr"
                        | "repr"
                        | "derive"
                        | "derive_const"
                        | "link"
                        | "inline"
                        | "macro_export"
                        | "proc_macro_derive"
                        | "rustc_layout_scalar_valid_range_start"
                        | "rustc_layout_scalar_valid_range_end"
                ))
                || matches!(
                    path.last().map(String::as_str),
                    Some("derive" | "derive_const")
                );
            if needs_structured {
                self.bump();
                let mut items = Vec::new();
                while !self.at(&TokenKind::RParen) && !self.at_eof() {
                    items.push(self.parse_attr_meta()?);
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                self.expect(&TokenKind::RParen)?;
                AttrArgs::List(items)
            } else {
                let (_, inner, _) = self.parse_delim_group()?;
                let raw = inner
                    .iter()
                    .map(Token::to_source_string)
                    .collect::<Vec<_>>()
                    .join(" ");
                AttrArgs::Raw(raw)
            }
        } else if self.at(&TokenKind::LBracket) || self.at(&TokenKind::LBrace) {
            let (_, inner, _) = self.parse_delim_group()?;
            let raw = inner
                .iter()
                .map(Token::to_source_string)
                .collect::<Vec<_>>()
                .join(" ");
            AttrArgs::Raw(raw)
        } else {
            AttrArgs::Empty
        };
        Ok((path, args))
    }

    fn at_attr_macro_call(&self) -> bool {
        let mut off = if self.cur().kind == TokenKind::ColonColon {
            1usize
        } else {
            0usize
        };
        if !matches!(self.peek(off).kind, TokenKind::Ident(_)) {
            return false;
        }
        off += 1;
        while self.peek(off).kind == TokenKind::ColonColon {
            off += 1;
            if matches!(self.peek(off).kind, TokenKind::Ident(_) | TokenKind::Kw(_)) {
                off += 1;
            } else {
                return false;
            }
        }
        self.peek(off).kind == TokenKind::Bang
    }

    fn skip_delimited_group(&mut self) {
        let open = self.cur().kind.clone();
        let close = match open {
            TokenKind::LParen => TokenKind::RParen,
            TokenKind::LBracket => TokenKind::RBracket,
            TokenKind::LBrace => TokenKind::RBrace,
            _ => return,
        };
        self.bump();
        let mut depth = 1usize;
        while !self.at(&TokenKind::Eof) && depth > 0 {
            if self.cur().kind == open {
                depth += 1;
            } else if self.cur().kind == close {
                depth -= 1;
            }
            self.bump();
        }
    }

    pub(crate) fn parse_attr_meta(&mut self) -> Result<AttrMeta, RustError> {
        let mut frag_depth = 0usize;
        while matches!(self.cur().kind, TokenKind::FragOpen(_)) {
            self.bump();
            frag_depth += 1;
        }
        let res = self.parse_attr_meta_inner()?;
        while frag_depth > 0 && matches!(self.cur().kind, TokenKind::FragClose(_)) {
            self.bump();
            frag_depth -= 1;
        }
        Ok(res)
    }

    fn parse_attr_meta_inner(&mut self) -> Result<AttrMeta, RustError> {
        if let TokenKind::IntLit { value, .. } = self.cur().kind {
            self.bump();
            return Ok(AttrMeta::Int(value as i64));
        }
        let _ = self.eat(&TokenKind::ColonColon);
        let name = match &self.cur().kind {
            TokenKind::Ident(s) => {
                let n = s.clone();
                self.bump();
                n
            }
            TokenKind::Kw(k) => {
                let n = String::from(k.as_str());
                self.bump();
                n
            }
            _ => {
                return Err(RustError::new(
                    Phase::Parse,
                    self.cur().span,
                    format!(
                        "expected attribute meta item, found `{}`",
                        self.cur().kind.to_source_string()
                    ),
                ));
            }
        };
        // Skip optional path segments like `clippy::foo`.
        let mut full_name = name;
        while self.eat(&TokenKind::ColonColon) {
            let seg = match &self.cur().kind {
                TokenKind::Ident(s) => {
                    let n = s.clone();
                    self.bump();
                    n
                }
                TokenKind::Kw(k) => {
                    let n = String::from(k.as_str());
                    self.bump();
                    n
                }
                _ => break,
            };
            full_name.push_str("::");
            full_name.push_str(&seg);
        }
        if self.eat(&TokenKind::Eq) {
            let val = match self.cur().kind.clone() {
                TokenKind::StrLit(s) | TokenKind::RawStrLit(s, _) => {
                    self.bump();
                    s
                }
                TokenKind::IntLit { value, .. } => {
                    self.bump();
                    format!("{value}")
                }
                TokenKind::Ident(s) if !self.at_attr_macro_call() => {
                    self.bump();
                    let mut out = s;
                    while self.at(&TokenKind::ColonColon) {
                        self.bump();
                        out.push_str("::");
                        match &self.cur().kind {
                            TokenKind::Ident(seg) => {
                                out.push_str(seg);
                                self.bump();
                            }
                            TokenKind::Kw(k) => {
                                out.push_str(k.as_str());
                                self.bump();
                            }
                            _ => break,
                        }
                    }
                    out
                }
                TokenKind::Ident(_) | TokenKind::ColonColon
                    if full_name == "doc" && self.at_attr_macro_call() =>
                {
                    let _ = self.eat(&TokenKind::ColonColon);
                    if matches!(self.cur().kind, TokenKind::Ident(_) | TokenKind::Kw(_)) {
                        self.bump();
                    }
                    while self.at(&TokenKind::ColonColon) {
                        self.bump();
                        if matches!(self.cur().kind, TokenKind::Ident(_) | TokenKind::Kw(_)) {
                            self.bump();
                        } else {
                            break;
                        }
                    }
                    if self.eat(&TokenKind::Bang) {
                        self.skip_delimited_group();
                    }
                    String::new()
                }
                TokenKind::Kw(k) => {
                    self.bump();
                    String::from(k.as_str())
                }
                _ => {
                    let e = self.parse_expr()?;
                    match e.kind {
                        ExprKind::StrLit(s) => s,
                        ExprKind::BoolLit(b) => String::from(if b { "true" } else { "false" }),
                        ExprKind::IntLit { value, .. } => format!("{value}"),
                        _ => String::new(),
                    }
                }
            };
            return Ok(AttrMeta::NameValue {
                key: full_name,
                val,
            });
        }
        if self.at(&TokenKind::LParen) {
            let meta_leaf = full_name.rsplit("::").next().unwrap_or(full_name.as_str());
            if matches!(
                meta_leaf,
                "all"
                    | "any"
                    | "not"
                    | "cfg"
                    | "cfg_attr"
                    | "repr"
                    | "derive"
                    | "derive_const"
                    | "proc_macro_derive"
                    | "link"
                    | "inline"
                    | "packed"
                    | "align"
                    | "unsafe"
            ) {
                self.bump();
                let mut items = Vec::new();
                while !self.at(&TokenKind::RParen) && !self.at_eof() {
                    items.push(self.parse_attr_meta()?);
                    if !self.eat(&TokenKind::Comma) {
                        break;
                    }
                }
                self.expect(&TokenKind::RParen)?;
                return Ok(AttrMeta::List {
                    name: full_name,
                    items,
                });
            }
            let (_, inner, _) = self.parse_delim_group()?;
            let raw = inner
                .iter()
                .map(Token::to_source_string)
                .collect::<Vec<_>>()
                .join(" ");
            return Ok(AttrMeta::RawList {
                name: full_name,
                raw,
            });
        }
        Ok(AttrMeta::Word(full_name))
    }

    pub(crate) fn parse_vis(&mut self) -> Result<Vis, RustError> {
        if !self.eat_kw(Kw::Pub) {
            return Ok(Vis::Private);
        }
        // Only treat `pub(...)` as restricted visibility when `(` is followed by
        // `crate`, `super`, `self`, or `in`; otherwise `(` begins a tuple type
        // such as `pub ()` or `pub (A, B)` in a tuple struct field.
        if self.at(&TokenKind::LParen)
            && matches!(
                self.peek(1).kind,
                TokenKind::Kw(Kw::Crate | Kw::Super | Kw::SelfLower | Kw::In)
            )
        {
            self.bump();
            let vis = if self.eat_kw(Kw::Crate) {
                Vis::PubCrate
            } else if self.eat_kw(Kw::Super) {
                Vis::PubSuper
            } else {
                // Skip `in path` or `self`.
                let _ = self.eat_kw(Kw::In);
                let _ = self.parse_simple_path();
                Vis::PubCrate
            };
            self.expect(&TokenKind::RParen)?;
            Ok(vis)
        } else {
            Ok(Vis::Pub)
        }
    }
}
