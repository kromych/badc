//! The CPU `builtin.cpu` describes: Zig's model of the CPU `-march=` /
//! `-mcpu=` names, or the target's baseline, with the extensions badc tracks
//! set as the options leave them.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::cpu_features::{self, Features, Model};
use crate::c5::{Aarch64Features, Target, X86Features};

/// The CPU the options select. Empty for the target's baseline.
#[derive(Debug, Clone, Default)]
pub struct CpuChoice {
    /// The CPU the options name, as they spell it.
    pub model: Option<String>,
    /// Each extension badc tracks, by its option name, and whether it is on.
    pub features: Vec<(&'static str, bool)>,
}

/// AArch64 extensions whose option name is not Zig's (LLVM's) feature name.
const AARCH64_RENAMES: &[(&str, &str)] = &[
    ("fcma", "complxnum"),
    ("flagm2", "altnzcv"),
    ("fp", "fp_armv8"),
    ("fp16", "fullfp16"),
    ("frintts", "fptoint"),
    ("jscvt", "jsconv"),
    ("memtag", "mte"),
    ("profile", "spe"),
    ("rcpc2", "rcpc_immo"),
    ("rdma", "rdm"),
    ("rng", "rand"),
    ("simd", "neon"),
];

fn features_of(aarch64: bool) -> &'static Features {
    if aarch64 {
        &cpu_features::AARCH64
    } else {
        &cpu_features::X86
    }
}

/// The index in Zig's `Feature` enum of the extension of option name
/// `name`: `armv8.2-a` is `v8_2a`, `sse4.1` is `sse4_1`.
pub(crate) fn zig_feature(aarch64: bool, name: &str) -> Option<u16> {
    let zig = match (aarch64, name.strip_prefix("arm")) {
        (true, Some(level)) => level.replace('.', "_").replace('-', ""),
        (true, None) => AARCH64_RENAMES
            .iter()
            .find(|r| r.0 == name)
            .map_or_else(|| name.replace('-', "_"), |r| String::from(r.1)),
        (false, _) => name.replace('.', "_"),
    };
    let i = features_of(aarch64).names.iter().position(|n| *n == zig)?;
    u16::try_from(i).ok()
}

/// Zig's model of the CPU the options spell `name`, by its LLVM name.
fn model_of(aarch64: bool, name: &str) -> Option<&'static Model> {
    features_of(aarch64)
        .models
        .iter()
        .find(|m| m.llvm_name == name)
}

/// The model `std.Target.Cpu.Model.baseline` gives the target.
fn baseline_of(target: Target) -> &'static Model {
    let name = match target {
        Target::MacOSAarch64 => "apple_m1",
        _ if target.is_aarch64() => "generic",
        _ => "x86_64",
    };
    let models = features_of(target.is_aarch64()).models;
    models
        .iter()
        .find(|m| m.name == name)
        .expect("a baseline model the tables name")
}

impl CpuChoice {
    /// The CPU `-march=` / `-mcpu=` name and the extensions the ISA options
    /// chose: AArch64's when any option set them, x86's when `x86` is
    /// `Some`.
    pub fn of_options(
        target: Target,
        model: Option<String>,
        aarch64: Option<Aarch64Features>,
        x86: Option<X86Features>,
    ) -> Self {
        let features = match target.is_aarch64() {
            true => aarch64.map(|f| f.names().collect()),
            false => x86.map(|f| f.names().collect()),
        };
        Self {
            model,
            features: features.unwrap_or_default(),
        }
    }

    /// Zig's model of the named CPU, and the Zig features the options turn
    /// on and off over it: what they change from the CPU's own extensions,
    /// or with no model, every tracked extension over the baseline.
    fn resolve(&self, aarch64: bool) -> (Option<&'static Model>, Vec<u16>, Vec<u16>) {
        let model = self.model.as_deref().and_then(|m| model_of(aarch64, m));
        let own: Vec<(&str, bool)> = match (model, self.model.as_deref()) {
            (Some(_), Some(name)) if aarch64 => {
                Aarch64Features::for_cpu(name).map_or_else(Vec::new, |f| f.names().collect())
            }
            (Some(_), Some(name)) => {
                X86Features::for_cpu(name).map_or_else(Vec::new, |f| f.names().collect())
            }
            _ => Vec::new(),
        };
        let (mut on, mut off) = (Vec::new(), Vec::new());
        for &(name, enabled) in &self.features {
            if own.contains(&(name, enabled)) {
                continue;
            }
            if let Some(i) = zig_feature(aarch64, name) {
                if enabled { &mut on } else { &mut off }.push(i);
            }
        }
        (model, on, off)
    }
}

/// `builtin.cpu` over Zig's own `std`: Zig's model of the CPU the options
/// name, or the baseline, with the features they turn on added, their
/// dependencies, and the ones they turn off removed.
pub(crate) fn upstream_cpu_decl(arch: &str, choice: &CpuChoice) -> String {
    if arch == "wasm32" || arch == "wasm64" {
        return format!("pub const cpu: std.Target.Cpu = .baseline(.{arch}, os);\n");
    }
    let (ns, aarch64) = if arch == "aarch64" {
        ("aarch64", true)
    } else {
        ("x86", false)
    };
    let (model, on, off) = choice.resolve(aarch64);
    let base = match model {
        Some(m) => format!("std.Target.{ns}.cpu.@\"{}\".toCpu(.{arch})", m.name),
        None => format!(".baseline(.{arch}, os)"),
    };
    if on.is_empty() && off.is_empty() {
        return format!("pub const cpu: std.Target.Cpu = {base};\n");
    }
    let names = features_of(aarch64).names;
    let list = |ids: &[u16]| {
        ids.iter()
            .map(|&i| format!(".@\"{}\"", names[i as usize]))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let (on, off) = (list(&on), list(&off));
    format!(
        "pub const cpu: std.Target.Cpu = blk: {{
    var c: std.Target.Cpu = {base};
    for ([_]std.Target.{ns}.Feature{{ {on} }}) |f| c.features.addFeature(@backingInt(f));
    c.features.populateDependencies(&std.Target.{ns}.all_features);
    for ([_]std.Target.{ns}.Feature{{ {off} }}) |f| c.features.removeFeature(@backingInt(f));
    break :blk c;
}};
"
    )
}

/// Which of Zig's features the CPU has, by index: the model's, or the
/// baseline's, with the chosen ones and their dependencies added and the
/// ones turned off removed. A Wasm target tracks none.
fn feature_set(target: Target, choice: &CpuChoice) -> Vec<bool> {
    if target.is_wasm() {
        return alloc::vec![false; features_of(false).deps.len()];
    }
    let aarch64 = target.is_aarch64();
    let (model, on, off) = choice.resolve(aarch64);
    let model = model.unwrap_or_else(|| baseline_of(target));
    let deps = features_of(aarch64).deps;
    let mut set = alloc::vec![false; deps.len()];
    let mut todo: Vec<u16> = model.features.iter().chain(&on).copied().collect();
    while let Some(i) = todo.pop() {
        if !core::mem::replace(&mut set[i as usize], true) {
            todo.extend_from_slice(deps[i as usize]);
        }
    }
    for i in off {
        set[i as usize] = false;
    }
    set
}

/// Zig's names of the features the CPU has.
pub(crate) fn feature_names(target: Target, choice: &CpuChoice) -> Vec<&'static str> {
    let names = features_of(target.is_aarch64()).names;
    let set = feature_set(target, choice);
    (set.iter().enumerate())
        .filter(|f| *f.1)
        .map(|(i, _)| names[i])
        .collect()
}

/// The words of `builtin.cpu.features` in the bundled `std`, as
/// [`upstream_cpu_decl`] makes them over Zig's own.
pub(crate) fn bundled_cpu_words(target: Target, choice: &CpuChoice) -> Vec<u64> {
    let set = feature_set(target, choice);
    let mut words = alloc::vec![0u64; cpu_features::SET_BITS.div_ceil(64)];
    for (i, _) in set.iter().enumerate().filter(|f| *f.1) {
        words[i / 64] |= 1 << (i % 64);
    }
    words
}

/// The bundled `builtin`'s `X86Feature` and `Aarch64Feature`, Zig's
/// `std.Target.x86.Feature` and `std.Target.aarch64.Feature`.
pub(crate) fn bundled_feature_enums() -> String {
    let mut out = String::new();
    for (name, f) in [
        ("X86Feature", &cpu_features::X86),
        ("Aarch64Feature", &cpu_features::AARCH64),
    ] {
        out += &format!("pub const {name} = enum {{\n");
        for n in f.names {
            out += &format!("    @\"{n}\",\n");
        }
        out += "};\n";
    }
    out
}
