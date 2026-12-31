//! The features of processors that a function can enable (Reference,
//! `attributes.codegen.target_feature`).

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::rc::Rc;
use alloc::string::String;
use alloc::vec::Vec;

use super::ast::Attr;
use super::diag::{Phase, RustError};
use crate::badc_codegen::target::Target;

/// Who can enable a feature with `#[target_feature]`.
#[derive(Debug, Clone, Copy)]
enum Access {
    Stable,
    /// A crate that turns on this feature of the language.
    Unstable(&'static str),
    /// Nobody, for this reason.
    Internal(&'static str),
}

#[derive(Debug)]
struct Feature {
    name: &'static str,
    access: Access,
    implies: &'static [&'static str],
}

impl Feature {
    fn is_stable(&self) -> bool {
        matches!(self.access, Access::Stable)
    }
}

const fn stable(name: &'static str, implies: &'static [&'static str]) -> Feature {
    let access = Access::Stable;
    Feature {
        name,
        access,
        implies,
    }
}

const fn unstable(
    name: &'static str,
    gate: &'static str,
    implies: &'static [&'static str],
) -> Feature {
    let access = Access::Unstable(gate);
    Feature {
        name,
        access,
        implies,
    }
}

const fn internal(name: &'static str, why: &'static str) -> Feature {
    let access = Access::Internal(why);
    Feature {
        name,
        access,
        implies: &[],
    }
}

/// The features that all code for the target can use (Reference, `cfg.target_feature`).
pub fn baseline(target: Target) -> &'static [&'static str] {
    match target {
        Target::MacOSAarch64 => &[
            "aes", "crc", "dit", "dotprod", "dpb", "dpb2", "fcma", "fhm", "flagm", "fp16",
            "frintts", "jsconv", "lor", "lse", "neon", "paca", "pacg", "pan", "pmuv3", "ras",
            "rcpc", "rcpc2", "rdm", "sb", "sha2", "sha3", "ssbs", "vh",
        ],
        Target::WindowsX64 => &["cmpxchg16b", "fxsr", "sse", "sse2", "sse3"],
        _ if target.is_aarch64() => &["neon"],
        _ if target.is_wasm() => &[
            "bulk-memory",
            "multivalue",
            "mutable-globals",
            "nontrapping-fptoint",
            "reference-types",
            "sign-ext",
        ],
        _ => &["fxsr", "sse", "sse2"],
    }
}

/// The features by the names that C compilers have for them in their options, where the names
/// differ.
const OTHER_NAMES: &[(&str, &[&str])] = &[
    ("bmi", &["bmi1"]),
    ("cx16", &["cmpxchg16b"]),
    ("fp16fml", &["fhm"]),
    ("jscvt", &["jsconv"]),
    ("memtag", &["mte"]),
    ("pauth", &["paca", "pacg"]),
    ("pclmul", &["pclmulqdq"]),
    ("profile", &["spe"]),
    ("rdma", &["rdm"]),
    ("rdrnd", &["rdrand"]),
    ("rng", &["rand"]),
    ("simd", &["neon"]),
];

/// The features that all code of a program can use: those of the target, and the extensions
/// that options add, by C's names. Code that leaves the floating-point and vector registers
/// alone has none of those that use them.
pub fn available(
    target: Target,
    extensions: &[&'static str],
    no_fp_regs: bool,
) -> BTreeSet<&'static str> {
    let closure = |name: &str| {
        let mut names = Vec::new();
        if let Some(feature) = find(target, name) {
            add(feature, target, &mut names);
        }
        names
    };
    let mut all: BTreeSet<&str> = baseline(target).iter().copied().collect();
    for extension in extensions {
        let other = OTHER_NAMES.iter().find(|(name, _)| name == extension);
        for name in other.map_or(core::slice::from_ref(extension), |(_, names)| names) {
            all.extend(closure(name));
        }
    }
    let is_stable = |name: &str| find(target, name).is_some_and(|f| f.is_stable());
    let uses_fp_regs = |name: &str| closure(name).iter().any(|n| matches!(*n, "neon" | "sse"));
    all.retain(|name| is_stable(name) && !(no_fp_regs && uses_fp_regs(name)));
    all
}

/// The features of the processors that `target` is for, sorted by name.
fn features_of(target: Target) -> &'static [Feature] {
    match target {
        _ if target.is_aarch64() => AARCH64,
        _ if target.is_wasm() => WASM,
        _ => X86,
    }
}

fn find(target: Target, name: &str) -> Option<&'static Feature> {
    let all = features_of(target);
    all.binary_search_by(|f| f.name.cmp(name))
        .ok()
        .map(|i| &all[i])
}

/// The gate of the feature of x86, if it is unstable in `#[target_feature]`.
pub fn x86_gate(name: &str) -> Option<&'static str> {
    let found = X86.binary_search_by(|f| f.name.cmp(name)).ok()?;
    match X86[found].access {
        Access::Unstable(gate) => Some(gate),
        _ => None,
    }
}

/// The features that a function enables, with those that they imply. Code that does not enable
/// all of them needs `unsafe` to use the function.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TargetFeatures(Option<Rc<[&'static str]>>);

impl TargetFeatures {
    /// The features that the attributes of a function enable. `has` tells which features of the
    /// language are on.
    pub fn of(
        attrs: &[Attr],
        target: Target,
        has: impl Fn(&str) -> bool,
    ) -> Result<Self, RustError> {
        let mut names: Vec<&'static str> = Vec::new();
        for attr in attrs.iter().filter(|a| a.path == ["target_feature"]) {
            for meta in attr.args.metas() {
                let list = meta.args.text().unwrap_or_default();
                for name in list.split(',') {
                    let feature = Self::usable(name, target, &has)
                        .map_err(|message| RustError::new(Phase::Parse, meta.span, message))?;
                    add(feature, target, &mut names);
                }
            }
        }
        // A module with instructions that the engine lacks does not load, so nothing is unsafe
        // about them (Reference, `attributes.codegen.target_feature.wasm`).
        if names.is_empty() || target.is_wasm() {
            return Ok(Self::default());
        }
        names.sort_unstable();
        Ok(Self(Some(names.into())))
    }

    fn usable(
        name: &str,
        target: Target,
        has: impl Fn(&str) -> bool,
    ) -> Result<&'static Feature, String> {
        let Some(feature) = find(target, name) else {
            return Err(format!(
                "the feature named `{name}` is not valid for this target"
            ));
        };
        match feature.access {
            Access::Unstable(gate) if !has(gate) => {
                Err(format!("the target feature `{name}` is currently unstable"))
            }
            Access::Internal(why) => Err(format!(
                "target feature `{name}` cannot be enabled with `#[target_feature]`: {why}"
            )),
            _ => Ok(feature),
        }
    }

    pub fn is_empty(&self) -> bool {
        self.0.is_none()
    }

    pub(super) fn names(&self) -> &[&'static str] {
        self.0.as_deref().unwrap_or_default()
    }

    /// The features with the names that `names` has given.
    pub(super) fn from_names<'a>(names: impl Iterator<Item = &'a str>) -> Self {
        let all = || [AARCH64, X86, WASM].into_iter().flatten();
        let known = names.filter_map(|name| Some(all().find(|f| f.name == name)?.name));
        let known: Vec<_> = known.collect();
        Self((!known.is_empty()).then(|| known.into()))
    }

    pub fn has(&self, name: &str) -> bool {
        self.names().binary_search(&name).is_ok()
    }

    /// Whether all features of `other` are among these.
    pub fn include(&self, other: &Self) -> bool {
        let has = |name: &&'static str| self.names().binary_search(name).is_ok();
        other.names().iter().all(has)
    }
}

/// Adds the feature and those that it implies.
fn add(feature: &'static Feature, target: Target, names: &mut Vec<&'static str>) {
    if names.contains(&feature.name) {
        return;
    }
    names.push(feature.name);
    for name in feature.implies {
        if let Some(implied) = find(target, name) {
            add(implied, target, names);
        }
    }
}

const AARCH64: &[Feature] = &[
    stable("aes", &["neon"]),
    stable("bf16", &[]),
    stable("bti", &[]),
    stable("crc", &[]),
    unstable("cssc", "aarch64_unstable_target_feature", &[]),
    stable("dit", &[]),
    stable("dotprod", &["neon"]),
    stable("dpb", &[]),
    stable("dpb2", &["dpb"]),
    unstable("ecv", "aarch64_unstable_target_feature", &[]),
    stable("f32mm", &["sve"]),
    stable("f64mm", &["sve"]),
    unstable("faminmax", "aarch64_unstable_target_feature", &[]),
    stable("fcma", &["neon"]),
    stable("fhm", &["fp16"]),
    stable("flagm", &[]),
    unstable("flagm2", "aarch64_unstable_target_feature", &[]),
    internal("fp-armv8", "Rust ties `fp-armv8` to `neon`"),
    stable("fp16", &["neon"]),
    unstable(
        "fp8",
        "aarch64_unstable_target_feature",
        &["faminmax", "lut", "bf16"],
    ),
    unstable("fp8dot2", "aarch64_unstable_target_feature", &["fp8dot4"]),
    unstable("fp8dot4", "aarch64_unstable_target_feature", &["fp8fma"]),
    unstable("fp8fma", "aarch64_unstable_target_feature", &["fp8"]),
    stable("frintts", &[]),
    unstable("hbc", "aarch64_unstable_target_feature", &[]),
    stable("i8mm", &[]),
    stable("jsconv", &["neon"]),
    stable("lor", &[]),
    stable("lse", &[]),
    unstable("lse128", "aarch64_unstable_target_feature", &["lse"]),
    unstable("lse2", "aarch64_unstable_target_feature", &[]),
    unstable("lut", "aarch64_unstable_target_feature", &[]),
    unstable("mops", "aarch64_unstable_target_feature", &[]),
    stable("mte", &[]),
    stable("neon", &[]),
    unstable("outline-atomics", "aarch64_unstable_target_feature", &[]),
    stable("paca", &[]),
    stable("pacg", &[]),
    stable("pan", &[]),
    unstable("pauth-lr", "aarch64_unstable_target_feature", &[]),
    stable("pmuv3", &[]),
    stable("rand", &[]),
    stable("ras", &[]),
    stable("rcpc", &[]),
    stable("rcpc2", &["rcpc"]),
    unstable("rcpc3", "aarch64_unstable_target_feature", &["rcpc2"]),
    stable("rdm", &["neon"]),
    internal("reserve-x18", "use `-Zfixed-x18` compiler flag instead"),
    stable("sb", &[]),
    stable("sha2", &["neon"]),
    stable("sha3", &["sha2"]),
    stable("sm4", &["neon"]),
    unstable("sme", "aarch64_unstable_target_feature", &["bf16"]),
    unstable(
        "sme-b16b16",
        "aarch64_unstable_target_feature",
        &["bf16", "sme2", "sve-b16b16"],
    ),
    unstable("sme-f16f16", "aarch64_unstable_target_feature", &["sme2"]),
    unstable("sme-f64f64", "aarch64_unstable_target_feature", &["sme"]),
    unstable(
        "sme-f8f16",
        "aarch64_unstable_target_feature",
        &["sme-f8f32"],
    ),
    unstable(
        "sme-f8f32",
        "aarch64_unstable_target_feature",
        &["sme2", "fp8"],
    ),
    unstable(
        "sme-fa64",
        "aarch64_unstable_target_feature",
        &["sme", "sve2"],
    ),
    unstable("sme-i16i64", "aarch64_unstable_target_feature", &["sme"]),
    unstable("sme-lutv2", "aarch64_unstable_target_feature", &[]),
    unstable("sme2", "aarch64_unstable_target_feature", &["sme"]),
    unstable("sme2p1", "aarch64_unstable_target_feature", &["sme2"]),
    stable("spe", &[]),
    stable("ssbs", &[]),
    unstable(
        "ssve-fp8dot2",
        "aarch64_unstable_target_feature",
        &["ssve-fp8dot4"],
    ),
    unstable(
        "ssve-fp8dot4",
        "aarch64_unstable_target_feature",
        &["ssve-fp8fma"],
    ),
    unstable(
        "ssve-fp8fma",
        "aarch64_unstable_target_feature",
        &["sme2", "fp8"],
    ),
    stable("sve", &["neon", "fp16"]),
    unstable("sve-b16b16", "aarch64_unstable_target_feature", &["bf16"]),
    stable("sve2", &["sve"]),
    stable("sve2-aes", &["sve2", "aes"]),
    stable("sve2-bitperm", &["sve2"]),
    stable("sve2-sha3", &["sve2", "sha3"]),
    stable("sve2-sm4", &["sve2", "sm4"]),
    unstable("sve2p1", "aarch64_unstable_target_feature", &["sve2"]),
    stable("tme", &[]),
    unstable(
        "v8.1a",
        "aarch64_ver_target_feature",
        &["crc", "lse", "rdm", "pan", "lor", "vh"],
    ),
    unstable(
        "v8.2a",
        "aarch64_ver_target_feature",
        &["v8.1a", "ras", "dpb"],
    ),
    unstable(
        "v8.3a",
        "aarch64_ver_target_feature",
        &["v8.2a", "rcpc", "paca", "pacg", "jsconv"],
    ),
    unstable(
        "v8.4a",
        "aarch64_ver_target_feature",
        &["v8.3a", "dotprod", "dit", "flagm"],
    ),
    unstable(
        "v8.5a",
        "aarch64_ver_target_feature",
        &["v8.4a", "ssbs", "sb", "dpb2", "bti"],
    ),
    unstable(
        "v8.6a",
        "aarch64_ver_target_feature",
        &["v8.5a", "bf16", "i8mm"],
    ),
    unstable("v8.7a", "aarch64_ver_target_feature", &["v8.6a", "wfxt"]),
    unstable(
        "v8.8a",
        "aarch64_ver_target_feature",
        &["v8.7a", "hbc", "mops"],
    ),
    unstable("v8.9a", "aarch64_ver_target_feature", &["v8.8a", "cssc"]),
    unstable("v9.1a", "aarch64_ver_target_feature", &["v9a", "v8.6a"]),
    unstable("v9.2a", "aarch64_ver_target_feature", &["v9.1a", "v8.7a"]),
    unstable("v9.3a", "aarch64_ver_target_feature", &["v9.2a", "v8.8a"]),
    unstable("v9.4a", "aarch64_ver_target_feature", &["v9.3a", "v8.9a"]),
    unstable("v9.5a", "aarch64_ver_target_feature", &["v9.4a"]),
    unstable("v9a", "aarch64_ver_target_feature", &["v8.5a"]),
    stable("vh", &[]),
    unstable("wfxt", "aarch64_unstable_target_feature", &[]),
];

const X86: &[Feature] = &[
    stable("adx", &[]),
    stable("aes", &["sse2"]),
    unstable("amx-avx512", "x86_amx_intrinsics", &["amx-tile"]),
    unstable("amx-bf16", "x86_amx_intrinsics", &["amx-tile"]),
    unstable("amx-complex", "x86_amx_intrinsics", &["amx-tile"]),
    unstable("amx-fp16", "x86_amx_intrinsics", &["amx-tile"]),
    unstable("amx-fp8", "x86_amx_intrinsics", &["amx-tile"]),
    unstable("amx-int8", "x86_amx_intrinsics", &["amx-tile"]),
    unstable("amx-movrs", "x86_amx_intrinsics", &["amx-tile"]),
    unstable("amx-tile", "x86_amx_intrinsics", &[]),
    unstable("apxf", "apx_target_feature", &[]),
    stable("avx", &["sse4.2"]),
    unstable(
        "avx10.1",
        "avx10_target_feature",
        &[
            "avx512bf16",
            "avx512bitalg",
            "avx512bw",
            "avx512cd",
            "avx512dq",
            "avx512f",
            "avx512fp16",
            "avx512ifma",
            "avx512vbmi",
            "avx512vbmi2",
            "avx512vl",
            "avx512vnni",
            "avx512vpopcntdq",
        ],
    ),
    unstable(
        "avx10.2",
        "avx10_target_feature",
        &["avx10.1", "avxvnni", "avxvnniint8", "avxvnniint16"],
    ),
    stable("avx2", &["avx"]),
    stable("avx512bf16", &["avx512bw"]),
    stable("avx512bitalg", &["avx512bw"]),
    stable("avx512bw", &["avx512f"]),
    stable("avx512cd", &["avx512f"]),
    stable("avx512dq", &["avx512f"]),
    stable("avx512f", &["avx2", "fma", "f16c"]),
    stable("avx512fp16", &["avx512bw"]),
    stable("avx512ifma", &["avx512f"]),
    stable("avx512vbmi", &["avx512bw"]),
    stable("avx512vbmi2", &["avx512bw"]),
    stable("avx512vl", &["avx512f"]),
    stable("avx512vnni", &["avx512f"]),
    stable("avx512vp2intersect", &["avx512f"]),
    stable("avx512vpopcntdq", &["avx512f"]),
    stable("avxifma", &["avx2"]),
    stable("avxneconvert", &["avx2"]),
    stable("avxvnni", &["avx2"]),
    stable("avxvnniint16", &["avx2"]),
    stable("avxvnniint8", &["avx2"]),
    stable("bmi1", &[]),
    stable("bmi2", &[]),
    unstable("clflushopt", "clflushopt_target_feature", &[]),
    stable("cmpxchg16b", &[]),
    unstable("ermsb", "ermsb_target_feature", &[]),
    stable("f16c", &["avx"]),
    stable("fma", &["avx"]),
    unstable("fma4", "fma4_target_feature", &["avx", "sse4a"]),
    stable("fxsr", &[]),
    stable("gfni", &["sse2"]),
    stable("kl", &["sse2"]),
    unstable("lahfsahf", "lahfsahf_target_feature", &[]),
    stable("lzcnt", &[]),
    stable("movbe", &[]),
    unstable("movrs", "movrs_target_feature", &[]),
    stable("pclmulqdq", &["sse2"]),
    stable("popcnt", &[]),
    unstable("prfchw", "prfchw_target_feature", &[]),
    stable("rdrand", &[]),
    stable("rdseed", &[]),
    internal(
        "retpoline-external-thunk",
        "use `-Zretpoline-external-thunk` compiler flag instead",
    ),
    internal(
        "retpoline-indirect-branches",
        "use `-Zretpoline` compiler flag instead",
    ),
    internal(
        "retpoline-indirect-calls",
        "use `-Zretpoline` compiler flag instead",
    ),
    unstable("rtm", "rtm_target_feature", &[]),
    stable("sha", &["sse2"]),
    stable("sha512", &["avx2"]),
    stable("sm3", &["avx"]),
    stable("sm4", &["avx2"]),
    internal("soft-float", "use a soft-float target instead"),
    stable("sse", &[]),
    stable("sse2", &["sse"]),
    stable("sse3", &["sse2"]),
    stable("sse4.1", &["ssse3"]),
    stable("sse4.2", &["sse4.1"]),
    stable("sse4a", &["sse3"]),
    stable("ssse3", &["sse3"]),
    stable("tbm", &[]),
    stable("vaes", &["avx2", "aes"]),
    stable("vpclmulqdq", &["avx", "pclmulqdq"]),
    stable("widekl", &["kl"]),
    unstable("x87", "x87_target_feature", &[]),
    unstable("xop", "xop_target_feature", &["fma4", "avx", "sse4a"]),
    stable("xsave", &[]),
    stable("xsavec", &["xsave"]),
    stable("xsaveopt", &["xsave"]),
    stable("xsaves", &["xsave"]),
];

const WASM: &[Feature] = &[
    unstable("atomics", "wasm_target_feature", &[]),
    stable("bulk-memory", &[]),
    unstable("exception-handling", "wasm_target_feature", &[]),
    stable("extended-const", &[]),
    unstable("gc", "wasm_target_feature", &["reference-types"]),
    stable("multivalue", &[]),
    stable("mutable-globals", &[]),
    stable("nontrapping-fptoint", &[]),
    stable("reference-types", &[]),
    stable("relaxed-simd", &["simd128"]),
    stable("sign-ext", &[]),
    stable("simd128", &[]),
    stable("tail-call", &[]),
    unstable("wide-arithmetic", "wasm_target_feature", &[]),
];

#[cfg(test)]
mod tests {
    use super::{AARCH64, Target, Vec, WASM, X86, available, baseline, find};

    #[test]
    fn the_tables_are_sorted_and_closed() {
        for table in [AARCH64, X86, WASM] {
            for pair in table.windows(2) {
                assert!(pair[0].name < pair[1].name, "{}", pair[1].name);
            }
            for name in table.iter().flat_map(|f| f.implies) {
                assert!(table.iter().any(|f| f.name == *name), "{name}");
            }
        }
        for target in Target::ALL {
            for name in baseline(target) {
                let feature = find(target, name).expect(name);
                let implied = feature.implies.iter();
                assert!(
                    implied.clone().all(|i| baseline(target).contains(i)),
                    "{name}"
                );
            }
        }
    }

    #[test]
    fn features_that_general_registers_suffice_for() {
        let general = |target| available(target, &[], true);
        assert!(general(Target::LinuxX64).iter().eq(&["fxsr"]));
        assert!(general(Target::LinuxAarch64).is_empty());
        let mac = general(Target::MacOSAarch64);
        assert!(mac.contains("lse") && !mac.contains("sha2"), "{mac:?}");
    }

    /// `rustc -C target-cpu=x86-64-v3 --print cfg` has these, and `movbe`, which the options
    /// of badc do not know.
    #[test]
    fn features_that_options_add() {
        use crate::badc_codegen::X86Features;
        let level = X86Features::for_cpu("x86-64-v3").expect("a level");
        let names: Vec<&str> = level.names().filter(|n| n.1).map(|n| n.0).collect();
        let all = available(Target::LinuxX64, &names, false);
        let expected = [
            "avx",
            "avx2",
            "bmi1",
            "bmi2",
            "cmpxchg16b",
            "f16c",
            "fma",
            "fxsr",
            "lzcnt",
            "popcnt",
            "sse",
            "sse2",
            "sse3",
            "sse4.1",
            "sse4.2",
            "ssse3",
            "xsave",
        ];
        assert!(all.iter().eq(&expected), "{all:?}");
        let crypto = available(
            Target::LinuxAarch64,
            &["simd", "rdma", "sha2", "pauth"],
            false,
        );
        assert!(
            crypto.iter().eq(&["neon", "paca", "pacg", "rdm", "sha2"]),
            "{crypto:?}"
        );
    }
}
