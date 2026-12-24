//! The configuration that `cfg` predicates ask about.

use alloc::collections::{BTreeMap, BTreeSet};
use alloc::string::String;
use alloc::vec::Vec;

use crate::c5::codegen::Target;
use crate::rust::ast::*;

/// Target and feature configuration used to evaluate `#[cfg(...)]` and `cfg!(...)`.
#[derive(Debug, Clone)]
pub struct CfgContext {
    pub target: Target,
    pub debug_assertions: bool,
    pub test_mode: bool,
    pub flags: BTreeSet<String>,
    pub key_values: BTreeMap<String, Vec<String>>,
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
