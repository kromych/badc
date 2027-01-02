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
use crate::rust::target_features::available;
use crate::rust::token::TokenKind;

/// Target and feature configuration used to evaluate `#[cfg(...)]` and `cfg!(...)`.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct CfgContext {
    pub target: Target,
    pub debug_assertions: bool,
    /// Whether a panic runs destructors, for `cfg(panic = "unwind")`.
    pub unwinds: bool,
    /// The features of the processor that all code can use.
    pub features: BTreeSet<&'static str>,
    pub test_mode: bool,
    pub flags: BTreeSet<String>,
    pub key_values: BTreeMap<String, BTreeSet<String>>,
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
        TokenKind::Ident(name) if is_whole => Some(name.into()),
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
    family: Option<&'static str>,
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
        Target::MacOSAarch64 => ("macos", Some("unix"), "", "apple"),
        Target::LinuxX64 | Target::LinuxAarch64 => ("linux", Some("unix"), "gnu", "unknown"),
        Target::CorgosX64 | Target::CorgosAarch64 => ("corgos", None, "", "unknown"),
        Target::WindowsX64 | Target::WindowsAarch64 => ("windows", Some("windows"), "msvc", "pc"),
        Target::UefiX64 | Target::UefiAarch64 => ("uefi", None, "", "unknown"),
        Target::Wasm32 | Target::Wasm64 => ("unknown", Some("wasm"), "", "unknown"),
        Target::Wasm32Wasi | Target::Wasm64Wasi => ("wasi", Some("wasm"), "p1", "unknown"),
    };
    TargetNames {
        os,
        arch,
        family,
        env,
        vendor,
    }
}

/// Whether the target has a system that `std` knows.
pub(crate) fn has_std(target: Target) -> bool {
    target.is_wasi() || matches!(target_names(target).family, Some("unix" | "windows"))
}

/// Whether the files of the system are numbers, for which there is `std::os::fd`.
pub(crate) fn has_descriptors(target: Target) -> bool {
    has_std(target) && !target.is_windows()
}

impl CfgContext {
    pub fn for_target(target: Target) -> Self {
        Self {
            target,
            debug_assertions: true,
            unwinds: true,
            features: available(target, &[], false),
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
        if matches!(&**name, "crate" | "self" | "super" | "Self") {
            return Err(format!("`{name}` is a keyword"));
        }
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
            "unix" | "windows" => target_names(self.target).family == Some(name),
            "debug_assertions" | "overflow_checks" | "ub_checks" => self.debug_assertions,
            "test" => self.test_mode,
            "badc" => true,
            other => self.flags.contains(other),
        }
    }

    /// Whether an option of the command gives `key` the value `val`.
    fn is_given(&self, key: &str, val: &str) -> bool {
        let values = self.key_values.get(key);
        values.is_some_and(|values| values.contains(val))
    }

    /// Whether the option `key` has the value `val`, perhaps beside others.
    fn has(&self, key: &str, val: &str) -> bool {
        match key {
            "target_os" => val == target_names(self.target).os,
            "target_arch" => val == target_names(self.target).arch,
            "target_family" => Some(val) == target_names(self.target).family,
            "target_env" => val == target_names(self.target).env,
            "target_vendor" => val == target_names(self.target).vendor,
            "target_endian" => val == "little",
            "panic" => val == if self.unwinds { "unwind" } else { "abort" },
            "target_pointer_width" => val.parse() == Ok(8 * self.target.ptr_width_bytes() as u32),
            "target_has_atomic" => matches!(val, "8" | "16" | "32" | "64" | "ptr"),
            // A module of WASI has the C library in itself (`linkage.crt.crt-static`).
            "target_feature" => {
                (val == "crt-static" && self.target.is_wasi())
                    || self.features.contains(val)
                    || self.is_given(key, val)
            }
            "target_abi" => val.is_empty(),
            _ => self.is_given(key, val),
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
