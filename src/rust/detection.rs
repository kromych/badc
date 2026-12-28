//! The features that `is_x86_feature_detected!` and `is_aarch64_feature_detected!` know, and
//! where `$cpu_features` in the library finds them.

use alloc::collections::BTreeSet;
use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use super::target_features;
use crate::badc_codegen::target::Target;

/// What says whether the processor has a feature.
#[derive(Debug, PartialEq, Eq)]
pub enum Answer {
    /// All code of the program can use it, or no system tells programs of it.
    Known(bool),
    /// The bits of each mask are set in the word with the number.
    Bits(Vec<(usize, u64)>),
}

/// The answer for `is_x86_feature_detected!(feature)`, where `configured` are the features that
/// all code can use, and `has_gate` tells which unstable parts of the library the crate uses.
pub fn x86(
    feature: &str,
    target: Target,
    configured: &BTreeSet<&'static str>,
    has_gate: impl Fn(&str) -> bool,
) -> Result<Answer, String> {
    // The names that some had before.
    let name = match feature {
        "avx512gfni" => "gfni",
        "avx512vaes" => "vaes",
        "avx512vpclmulqdq" => "vpclmulqdq",
        name => name,
    };
    let Ok(found) = X86.binary_search_by(|&(known, ..)| known.cmp(name)) else {
        return Err(format!("unknown x86 target feature: {feature}"));
    };
    let gate = match name {
        // Only `#[target_feature]` has these as unstable ones, and the macro alone the others.
        "ermsb" | "rtm" => None,
        "movdir64b" => Some("movdir64b_target_feature"),
        "movdiri" => Some("movdiri_target_feature"),
        _ => target_features::x86_gate(name),
    };
    let (_, word, bit) = X86[found];
    let bits = Answer::Bits([(word.into(), 1 << bit)].into());
    let cfg = "any(target_arch = \"x86\", target_arch = \"x86_64\")";
    let is_configured = configured.contains(name);
    checked(target.is_x86_64(), cfg, gate, has_gate)?;
    Ok(if is_configured {
        Answer::Known(true)
    } else {
        bits
    })
}

/// The answer for `is_aarch64_feature_detected!(feature)`; see [`x86`].
pub fn aarch64(
    feature: &str,
    target: Target,
    configured: &BTreeSet<&'static str>,
    has_gate: impl Fn(&str) -> bool,
) -> Result<Answer, String> {
    let name = if feature == "asimd" { "neon" } else { feature };
    if name == "ras" || UNTOLD_VERSIONS.contains(&name) {
        return Err(format!("\"{name}\" feature cannot be detected at run-time"));
    }
    let Some(&(_, is_stable, ..)) = find(name) else {
        return Err(format!("unknown aarch64 target feature: {feature}"));
    };
    let gate = (!is_stable).then_some("stdarch_aarch64_feature_detection");
    let cfg = "any(target_arch = \"aarch64\", target_arch = \"arm64ec\")";
    checked(target.is_aarch64(), cfg, gate, has_gate)?;
    let configured_as = match name {
        "fp" => "neon",
        "pmull" => "aes",
        name => name,
    };
    if configured.contains(configured_as) {
        return Ok(Answer::Known(true));
    }
    let mut words = [0u64; 2];
    let mut pending = Vec::from([name]);
    while let Some(&(_, _, bits, needs)) = pending.pop().and_then(find) {
        bits.iter()
            .for_each(|&bit| words[usize::from(bit / 64)] |= 1 << (bit % 64));
        pending.extend(needs);
    }
    let masks: Vec<_> = words
        .into_iter()
        .enumerate()
        .filter(|&(_, mask)| mask != 0)
        .collect();
    Ok(if masks.is_empty() {
        Answer::Known(false)
    } else {
        Answer::Bits(masks)
    })
}

/// The errors for a feature that exists.
fn checked(
    is_target: bool,
    cfg: &str,
    gate: Option<&str>,
    has_gate: impl Fn(&str) -> bool,
) -> Result<(), String> {
    if !is_target {
        return Err(format!(
            "This macro cannot be used on the current target. You can prevent\n\
             it from being used in other architectures by guarding it behind\n\
             a `cfg({cfg})`."
        ));
    }
    match gate.filter(|gate| !has_gate(gate)) {
        Some(gate) => Err(format!("use of unstable library feature `{gate}`")),
        None => Ok(()),
    }
}

/// Each feature with the word and the bit for it. Sorted by name.
#[rustfmt::skip]
const X86: &[(&str, u8, u8)] = &[
    ("abm", 7, 5),
    ("adx", 2, 19),
    ("aes", 0, 25),
    ("amx-avx512", 10, 7),
    ("amx-bf16", 4, 22),
    ("amx-complex", 6, 8),
    ("amx-fp16", 5, 21),
    ("amx-fp8", 10, 4),
    ("amx-int8", 4, 25),
    ("amx-movrs", 10, 8),
    ("amx-tile", 4, 24),
    ("apxf", 6, 21),
    ("avx", 0, 28),
    ("avx10.1", 6, 19),
    ("avx10.2", 10, 31),
    ("avx2", 2, 5),
    ("avx512bf16", 5, 5),
    ("avx512bitalg", 3, 12),
    ("avx512bw", 2, 30),
    ("avx512cd", 2, 28),
    ("avx512dq", 2, 17),
    ("avx512er", 2, 27),
    ("avx512f", 2, 16),
    ("avx512fp16", 4, 23),
    ("avx512ifma", 2, 21),
    ("avx512pf", 2, 26),
    ("avx512vbmi", 3, 1),
    ("avx512vbmi2", 3, 6),
    ("avx512vl", 2, 31),
    ("avx512vnni", 3, 11),
    ("avx512vp2intersect", 4, 8),
    ("avx512vpopcntdq", 3, 14),
    ("avxifma", 5, 23),
    ("avxneconvert", 6, 5),
    ("avxvnni", 5, 4),
    ("avxvnniint16", 6, 10),
    ("avxvnniint8", 6, 4),
    ("bmi1", 2, 3),
    ("bmi2", 2, 8),
    ("clflushopt", 2, 23),
    ("cmpxchg16b", 0, 13),
    ("ermsb", 2, 9),
    ("f16c", 0, 29),
    ("fma", 0, 12),
    ("fxsr", 1, 24),
    ("gfni", 3, 8),
    ("kl", 9, 0),
    ("lzcnt", 7, 5),
    ("mmx", 1, 23),
    ("movbe", 0, 22),
    ("movdir64b", 3, 28),
    ("movdiri", 3, 27),
    ("movrs", 5, 31),
    ("pclmulqdq", 0, 1),
    ("popcnt", 0, 23),
    ("rdrand", 0, 30),
    ("rdseed", 2, 18),
    ("rtm", 2, 11),
    ("sha", 2, 29),
    ("sha512", 5, 0),
    ("sm3", 5, 1),
    ("sm4", 5, 2),
    ("sse", 1, 25),
    ("sse2", 1, 26),
    ("sse3", 0, 0),
    ("sse4.1", 0, 19),
    ("sse4.2", 0, 20),
    ("sse4a", 7, 6),
    ("ssse3", 0, 9),
    ("tbm", 7, 21),
    ("tsc", 1, 4),
    ("vaes", 3, 9),
    ("vpclmulqdq", 3, 10),
    ("widekl", 9, 2),
    ("xop", 7, 11),
    ("xsave", 0, 26),
    ("xsavec", 8, 1),
    ("xsaveopt", 8, 0),
    ("xsaves", 8, 3),
];

type Aarch64 = (&'static str, bool, &'static [u8], &'static [&'static str]);

fn find(name: &str) -> Option<&'static Aarch64> {
    let found = AARCH64.binary_search_by(|&(known, ..)| known.cmp(name));
    found.ok().map(|i| &AARCH64[i])
}

/// The bits of AT_HWCAP2 come after those of AT_HWCAP.
const SECOND: u8 = 64;

/// Each feature, whether it is a stable one, its bits in the auxiliary vector of Linux, and the
/// features that it needs. Sorted by name.
#[rustfmt::skip]
const AARCH64: &[Aarch64] = &[
    ("aes", true, &[3], &["neon"]),
    ("bf16", true, &[SECOND + 14], &[]),
    ("bti", true, &[SECOND + 17], &[]),
    ("crc", true, &[7], &[]),
    ("cssc", false, &[SECOND + 34], &[]),
    ("dit", true, &[24], &[]),
    ("dotprod", true, &[20], &[]),
    ("dpb", true, &[16], &[]),
    ("dpb2", true, &[SECOND], &[]),
    ("ecv", false, &[SECOND + 19], &[]),
    ("f32mm", true, &[SECOND + 10], &["sve"]),
    ("f64mm", true, &[SECOND + 11], &["sve"]),
    ("faminmax", false, &[SECOND + 50], &[]),
    ("fcma", true, &[14], &["neon"]),
    ("fhm", true, &[9, 23], &[]),
    ("flagm", true, &[27], &[]),
    ("flagm2", false, &[SECOND + 7], &[]),
    ("fp", true, &[0], &[]),
    ("fp16", true, &[9], &["fp"]),
    ("fp8", false, &[SECOND + 51], &["bf16", "faminmax", "lut"]),
    ("fp8dot2", false, &[SECOND + 54], &["fp8dot4"]),
    ("fp8dot4", false, &[SECOND + 53], &["fp8fma"]),
    ("fp8fma", false, &[SECOND + 52], &["fp8"]),
    ("fpmr", false, &[SECOND + 48], &[]),
    ("frintts", true, &[SECOND + 8], &[]),
    ("hbc", false, &[SECOND + 44], &[]),
    ("i8mm", true, &[SECOND + 13], &[]),
    ("jsconv", true, &[13], &["fp"]),
    ("lse", true, &[8], &[]),
    ("lse128", false, &[SECOND + 47], &["lse"]),
    ("lse2", true, &[25], &[]),
    ("lut", false, &[SECOND + 49], &[]),
    ("mops", false, &[SECOND + 43], &[]),
    ("mte", true, &[SECOND + 18], &[]),
    ("neon", true, &[1], &["fp"]),
    ("paca", true, &[30], &[]),
    ("pacg", true, &[31], &[]),
    ("pauth-lr", false, &[], &[]),
    ("pmull", true, &[4], &[]),
    ("rand", true, &[SECOND + 16], &[]),
    ("rcpc", true, &[15], &[]),
    ("rcpc2", true, &[26], &["rcpc"]),
    ("rcpc3", false, &[SECOND + 46], &["rcpc2"]),
    ("rdm", true, &[12], &[]),
    ("sb", true, &[29], &[]),
    ("sha2", true, &[5, 6], &["neon"]),
    ("sha3", true, &[17, 21], &["sha2"]),
    ("sm4", true, &[18, 19], &["neon"]),
    ("sme", false, &[SECOND + 23], &["bf16"]),
    ("sme-b16b16", false, &[SECOND + 41], &["sme2", "sve-b16b16"]),
    ("sme-f16f16", false, &[SECOND + 42], &["sme2"]),
    ("sme-f64f64", false, &[SECOND + 25], &["sme"]),
    ("sme-f8f16", false, &[SECOND + 58], &["sme-f8f32"]),
    ("sme-f8f32", false, &[SECOND + 59], &["fp8", "sme2"]),
    ("sme-fa64", false, &[SECOND + 30], &["sme", "sve2"]),
    ("sme-i16i64", false, &[SECOND + 24], &["sme"]),
    ("sme-lutv2", false, &[SECOND + 57], &[]),
    ("sme2", false, &[SECOND + 37], &["sme"]),
    ("sme2p1", false, &[SECOND + 38], &["sme2"]),
    ("ssbs", true, &[28], &[]),
    ("ssve-fp8dot2", false, &[SECOND + 62], &["ssve-fp8dot4"]),
    ("ssve-fp8dot4", false, &[SECOND + 61], &["ssve-fp8fma"]),
    ("ssve-fp8fma", false, &[SECOND + 60], &["fp8", "sme2"]),
    ("sve", true, &[22], &["neon"]),
    ("sve-b16b16", false, &[SECOND + 45], &["bf16"]),
    ("sve2", true, &[SECOND + 1], &["sve"]),
    ("sve2-aes", true, &[3, SECOND + 2, SECOND + 3], &["sve2"]),
    ("sve2-bitperm", true, &[SECOND + 1, SECOND + 4], &[]),
    ("sve2-sha3", true, &[5, 6, 17, 21, SECOND + 5], &["sve2"]),
    ("sve2-sm4", true, &[18, 19, SECOND + 6], &["sve2"]),
    ("sve2p1", false, &[SECOND + 36], &["sve2"]),
    ("tme", true, &[], &[]),
    ("wfxt", false, &[SECOND + 31], &[]),
];

/// The names that the macro of the reference refuses.
const UNTOLD_VERSIONS: &[&str] = &[
    "v8.1a", "v8.2a", "v8.3a", "v8.4a", "v8.5a", "v8.6a", "v8.7a", "v8.8a", "v8.9a", "v9.1a",
    "v9.2a", "v9.3a", "v9.4a", "v9.5a", "v9a",
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_tables_are_sorted_and_name_only_features_that_they_have() {
        assert!(X86.is_sorted_by(|a, b| a.0 < b.0));
        assert!(AARCH64.is_sorted_by(|a, b| a.0 < b.0));
        let mut needs = AARCH64.iter().flat_map(|&(.., needs)| needs);
        assert!(needs.all(|name| find(name).is_some()));
    }

    /// The bits of a feature are its own and those of what it needs.
    #[test]
    fn a_feature_needs_the_bits_of_others() {
        let ask = |name| aarch64(name, Target::LinuxAarch64, &BTreeSet::new(), |_| true);
        let bits = |masks: &[(usize, u64)]| Ok(Answer::Bits(masks.into()));
        assert_eq!(ask("i8mm"), bits(&[(1, 1 << 13)]));
        assert_eq!(ask("sha3"), bits(&[(0, 0x22_0063)]));
        assert_eq!(
            ask("sve2p1"),
            bits(&[(0, 0x40_0003), (1, 1 << 36 | 1 << 1)])
        );
        assert_eq!(ask("tme"), Ok(Answer::Known(false)));
        let configured = BTreeSet::from(["neon"]);
        let fp = aarch64("fp", Target::LinuxAarch64, &configured, |_| true);
        assert_eq!(fp, Ok(Answer::Known(true)));
    }
}
