//! The configuration that `cfg` predicates ask about.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_codegen::target::Target;
use crate::rust::ast::*;
use crate::rust::diag::{Phase, RustError};
use crate::rust::lexer::lex_text;
use crate::rust::span::Edition;
use crate::rust::token::TokenKind;

/// Target and feature configuration used to evaluate `#[cfg(...)]` and `cfg!(...)`.
#[derive(Debug, Clone)]
pub struct CfgContext {
    pub target: Target,
    pub debug_assertions: bool,
    /// Whether a panic runs destructors, for `cfg(panic = "unwind")`.
    pub unwinds: bool,
    pub test_mode: bool,
    pub flags: BTreeSet<String>,
    pub key_values: BTreeMap<String, Vec<String>>,
}

/// The name of the option that `text`, which is no part of a source, gives. A predicate cannot ask
/// about the keywords of paths.
pub fn cfg_name(text: &str) -> Option<String> {
    let tokens = lex_text(text, Edition::default()).ok()?;
    let [name, end] = &tokens[..] else {
        return None;
    };
    let is_whole = matches!(end.kind, TokenKind::Eof);
    match &name.kind {
        TokenKind::Ident(name) if is_whole => Some(name.clone()),
        TokenKind::Kw(kw) if is_whole && !kw.is_path_root() => Some(String::from(kw.as_str())),
        _ => None,
    }
}

impl Default for CfgContext {
    fn default() -> Self {
        Self::for_target(Target::host())
    }
}

/// What the predicates of a target compare with.
struct TargetNames {
    os: &'static str,
    arch: &'static str,
    family: &'static str,
    env: &'static str,
    vendor: &'static str,
}

fn target_names(target: Target) -> TargetNames {
    let arch = match target {
        _ if target.is_aarch64() => "aarch64",
        _ if target.is_wasm64() => "wasm64",
        _ if target.is_wasm() => "wasm32",
        _ => "x86_64",
    };
    let (os, family, env, vendor) = match target {
        Target::MacOSAarch64 => ("macos", "unix", "", "apple"),
        Target::LinuxX64 | Target::LinuxAarch64 => ("linux", "unix", "gnu", "unknown"),
        Target::WindowsX64 | Target::WindowsAarch64 => ("windows", "windows", "msvc", "pc"),
        Target::Wasm32 | Target::Wasm64 => ("unknown", "wasm", "", "unknown"),
        Target::Wasm32Wasi | Target::Wasm64Wasi => ("wasi", "wasm", "p1", "unknown"),
    };
    TargetNames {
        os,
        arch,
        family,
        env,
        vendor,
    }
}

impl CfgContext {
    pub fn for_target(target: Target) -> Self {
        Self {
            target,
            debug_assertions: true,
            unwinds: true,
            test_mode: false,
            flags: BTreeSet::new(),
            key_values: BTreeMap::new(),
        }
    }

    /// Whether the predicate holds (Reference, `cfg.predicate`). The error says why it is none.
    pub fn holds(&self, predicate: &MetaItem) -> Result<bool, String> {
        let meta = match predicate {
            MetaItem::Literal(MetaValue::Bool(b), _) => return Ok(*b),
            MetaItem::Literal(..) => return Err("a literal that is no boolean".into()),
            MetaItem::Path(meta) => meta,
        };
        let [name] = &meta.path[..] else {
            return Err("a path that is no identifier".into());
        };
        Ok(match &meta.args {
            AttrArgs::Empty => self.is_set(name),
            AttrArgs::Value(MetaValue::Str(value)) => self.has(name, value),
            AttrArgs::Value(_) => return Err("a value that is no string".into()),
            args => {
                let items = args.items().map_err(|_| "no list of predicates")?;
                let holds = items.iter().map(|item| self.holds(item));
                let holds = holds.collect::<Result<Vec<bool>, String>>()?;
                match (name.as_str(), &holds[..]) {
                    ("all", all) => all.iter().all(|b| *b),
                    ("any", any) => any.contains(&true),
                    ("not", [one]) => !one,
                    ("not", _) => return Err("`not` has one predicate".into()),
                    _ => return Err(format!("`{name}` has no list")),
                }
            }
        })
    }

    /// Whether the option without a value is set.
    fn is_set(&self, name: &str) -> bool {
        match name {
            "unix" => !self.target.is_windows(),
            "windows" => self.target.is_windows(),
            "debug_assertions" => self.debug_assertions,
            "test" => self.test_mode,
            "badc" => true,
            other => self.flags.contains(other),
        }
    }

    /// Whether the option `key` has the value `val`, perhaps beside others.
    fn has(&self, key: &str, val: &str) -> bool {
        match key {
            "target_os" => val == target_names(self.target).os,
            "target_arch" => val == target_names(self.target).arch,
            "target_family" => val == target_names(self.target).family,
            "target_env" => val == target_names(self.target).env,
            "target_vendor" => val == target_names(self.target).vendor,
            "target_endian" => val == "little",
            "panic" => val == if self.unwinds { "unwind" } else { "abort" },
            "target_pointer_width" => val.parse() == Ok(8 * self.target.ptr_width_bytes() as u32),
            "target_has_atomic" => matches!(val, "8" | "16" | "32" | "64" | "ptr"),
            "target_feature" => {
                let builtin = match self.target {
                    Target::MacOSAarch64 => matches!(
                        val,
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
                    _ => matches!(val, "sse" | "sse2" | "fxsr"),
                };
                builtin
                    || self
                        .key_values
                        .get("target_feature")
                        .is_some_and(|vals| vals.iter().any(|v| v == val))
            }
            "target_abi" => val.is_empty(),
            other => self
                .key_values
                .get(other)
                .is_some_and(|vals| vals.iter().any(|v| v == val)),
        }
    }

    pub fn attrs_enabled(&self, attrs: &[Attr]) -> Result<bool, RustError> {
        for a in attrs {
            let [.., last] = &a.path[..] else { continue };
            let is_test =
                last == "test" && (a.path.len() == 1 || a.path.iter().any(|s| s == "prelude"));
            if is_test && !self.test_mode {
                return Ok(false);
            }
            if a.path != ["cfg"] {
                continue;
            }
            let malformed = |why: &str| {
                let message = format!("malformed `cfg` attribute input: {why}");
                Err(RustError::new(Phase::Parse, a.span, message))
            };
            match a.args.items().as_deref() {
                Ok([predicate]) => match self.holds(predicate) {
                    Ok(true) => {}
                    Ok(false) => return Ok(false),
                    Err(why) => return malformed(&why),
                },
                Ok(_) => return malformed("it has one predicate"),
                Err(_) => return malformed("no list of predicates"),
            }
        }
        Ok(true)
    }
}
