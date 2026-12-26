//! The configuration that `cfg` predicates ask about.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

use crate::badc_codegen::target::Target;
use crate::rust::ast::*;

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
                other => self.flags.contains(other),
            },
            AttrMeta::NameValue { key, val } => match key.as_str() {
                "target_os" => val == target_names(self.target).os,
                "target_arch" => val == target_names(self.target).arch,
                "target_family" => val == target_names(self.target).family,
                "target_env" => val == target_names(self.target).env,
                "target_vendor" => val == target_names(self.target).vendor,
                "target_endian" => val == "little",
                "panic" => val == if self.unwinds { "unwind" } else { "abort" },
                "target_pointer_width" => {
                    val.parse() == Ok(8 * self.target.ptr_width_bytes() as u32)
                }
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
