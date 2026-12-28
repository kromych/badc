//! The runtime's own build, compiled ahead of the link: for one target and
//! optimization level, every on-demand source and every startup variant as
//! [`runtime_emit_options`] emits them, in an ar(5) archive. Its first
//! member, the stamp, names the sources of the compiler that built it, the
//! target, the level and the units it holds.

use super::{
    EntryShape, RuntimeVariant, embedded_compiler_rt, embedded_libc, embedded_runtime,
    embedded_source_label, embedded_unit_options, runtime_emit_options,
};
use crate::{ArchiveMember, C5Error, Compiler, SymVisibility, Target};
use std::collections::BTreeMap;

/// A hash of the files this library is built from: `src/`, `libc/`,
/// `build.rs` and `Cargo.toml`, line endings normalized.
pub const SOURCE_FINGERPRINT: &str = env!("BADC_SOURCE_FINGERPRINT");

const STAMP: &str = "badc.stamp";
const STAMP_HEAD: &str = "badc runtime set";

/// Every startup variant a link on `target` selects.
pub fn runtime_variants(target: Target) -> Vec<RuntimeVariant> {
    // WASI startup depends on the entry override. Only the on-demand
    // compiler runtime and C library are shared between links.
    if target.is_wasi() {
        return Vec::new();
    }
    let pe = target.is_windows();
    let shapes: &[EntryShape] = if pe {
        &[
            EntryShape::Main,
            EntryShape::WideMain,
            EntryShape::WinMain,
            EntryShape::WideWinMain,
        ]
    } else {
        &[EntryShape::Main]
    };
    let flags: &[bool] = if pe { &[false, true] } else { &[false] };
    let mut out = Vec::new();
    for &ucrt in flags {
        let bare = RuntimeVariant {
            ucrt,
            ..RuntimeVariant::default()
        };
        out.push(bare);
        out.push(RuntimeVariant {
            shared: true,
            ..bare
        });
        for &shape in shapes {
            for &vcrt in flags {
                out.push(RuntimeVariant {
                    start: Some(shape),
                    vcrt,
                    ..bare
                });
            }
        }
    }
    out
}

impl RuntimeVariant {
    /// The member of runtime source `source` in this variant.
    pub fn member_name(&self, source: &str) -> String {
        let body = match (self.start, self.shared) {
            (Some(EntryShape::Main), _) => "main",
            (Some(EntryShape::WideMain), _) => "wmain",
            (Some(EntryShape::WinMain), _) => "winmain",
            (Some(EntryShape::WideWinMain), _) => "wwinmain",
            (None, true) => "shared",
            (None, false) => "none",
        };
        let ucrt = if self.ucrt { "-ucrt" } else { "" };
        let vcrt = if self.vcrt { "-vcrt" } else { "" };
        let stem = source.strip_suffix(".c").unwrap_or(source);
        alloc::format!("{stem}.{body}{ucrt}{vcrt}.o")
    }
}

/// The on-demand sources of `target`'s pool: label, member name and body.
fn pool_units(target: Target) -> Vec<(String, String, &'static str)> {
    if target.is_wasi() {
        let sources = super::OnDemandSources::new(target, Default::default());
        return sources
            .sources()
            .iter()
            .map(|(label, body)| {
                (
                    label.clone(),
                    alloc::format!("{}.o", label.replace('/', ".")),
                    *body,
                )
            })
            .collect();
    }
    let is_hosted = !target.is_freestanding();
    let rt = embedded_compiler_rt().iter();
    let rt = rt.filter(move |(name, _)| is_hosted || super::FREESTANDING_RT.contains(name));
    let rt = rt.map(|u| ("compiler-rt", u));
    let libc = embedded_libc().iter().filter(move |_| is_hosted);
    let libc = libc.map(|u| ("libc", u));
    (rt.chain(libc))
        .map(|(dir, (name, body))| {
            let label = embedded_source_label(dir, name, target);
            (label, alloc::format!("{dir}.{name}.o"), *body)
        })
        .collect()
}

/// Compile the runtime set of `target` at `optimize`, debug information
/// included at `-O0`. A pool unit's index lists the names
/// [`crate::source_definitions`] finds, as the link indexes the source.
pub fn generate_runtime_set(target: Target, optimize: bool) -> Result<Vec<u8>, C5Error> {
    struct Job {
        member: String,
        body: &'static str,
        front: crate::c5::CompileOptions,
        names: Option<Vec<String>>,
    }
    let front = |label: &str, defines: Vec<(String, String)>| {
        (embedded_unit_options(label, optimize).with_defines(defines)).with_no_entry_point(true)
    };
    // Hidden, as libgcc.a's and libc_nonshared.a's definitions are: a
    // shared library exports none of them.
    let hidden = Some(SymVisibility::Hidden);
    let pool =
        crate::badc_backend::map_concurrently(&pool_units(target), |(label, member, body)| {
            let front = if target.is_wasi() {
                // Match the source pool's default front-end options. For
                // Wasm it is the object emitter that selects optimization.
                crate::CompileOptions::default()
                    .with_source_label(label.clone())
                    .with_no_entry_point(true)
                    .with_own_source(true)
            } else {
                front(label, Vec::new())
                    .with_default_visibility(hidden)
                    .with_freestanding(target.is_freestanding())
            };
            let names = crate::source_definitions(body, target, &front)?;
            Ok::<_, C5Error>((label.clone(), member.clone(), *body, front, names))
        });
    let mut stamp = alloc::format!(
        "{STAMP_HEAD}\nfingerprint {SOURCE_FINGERPRINT}\ntarget {}\noptimize {}\n",
        target.id_str(),
        u8::from(optimize)
    );
    let mut jobs = Vec::new();
    for unit in pool {
        let (label, member, body, front, names) = unit?;
        let member = if names.is_empty() {
            "-".to_string()
        } else {
            member
        };
        stamp.push_str(&alloc::format!("unit {label} {member}\n"));
        if !names.is_empty() {
            let names = Some(names.into_iter().collect());
            jobs.push(Job {
                member,
                body,
                front,
                names,
            });
        }
    }
    let startup = embedded_runtime().iter();
    for (name, body) in startup.filter(|_| !target.is_freestanding()) {
        let label = embedded_source_label("runtime", name, target);
        for v in runtime_variants(target) {
            stamp.push_str(&alloc::format!("variant {}\n", v.member_name(name)));
            jobs.push(Job {
                member: v.member_name(name),
                front: front(&label, v.defines()),
                body,
                names: None,
            });
        }
    }
    let emit = if target.is_wasi() {
        crate::NativeOptions {
            output_kind: crate::OutputKind::Relocatable,
            optimize,
            ..Default::default()
        }
    } else {
        runtime_emit_options(optimize, true)
    };
    let compiled = crate::badc_backend::map_concurrently(&jobs, |j| {
        let program =
            Compiler::with_options(j.body.to_string(), target, j.front.clone()).compile()?;
        crate::emit_native_reporting(program, target, emit.clone(), None).map(|e| e.image)
    });
    let mut members = alloc::vec![ArchiveMember {
        name: STAMP.to_string(),
        bytes: stamp.into_bytes(),
    }];
    let mut index = Vec::new();
    for (job, bytes) in jobs.into_iter().zip(compiled) {
        if let Some(names) = job.names {
            index.push((members.len(), names));
        }
        members.push(ArchiveMember {
            name: job.member,
            bytes: bytes?,
        });
    }
    Ok(crate::badc_backend::write_archive(&members, &index))
}

/// The sets the binary embeds: target, `-O`, and the set compressed.
const EMBEDDED: &[(&str, bool, &[u8])] = include!(concat!(env!("OUT_DIR"), "/runtime_sets.rs"));

/// The set of `target` at `optimize` the binary embeds, decompressed.
pub fn embedded_runtime_set(target: Target, optimize: bool) -> Option<Vec<u8>> {
    let (_, _, packed) = (EMBEDDED.iter()).find(|e| e.0 == target.id_str() && e.1 == optimize)?;
    crate::badc_backend::lz::decompress(packed)
}

/// A runtime set, read.
#[derive(PartialEq)]
pub struct RuntimeSet {
    /// The pool's members: label, object and the names it defines.
    pub pool: Vec<(String, Vec<u8>, Vec<String>)>,
    /// The startup variants' objects, by member name.
    pub variants: BTreeMap<String, Vec<u8>>,
}

impl RuntimeSet {
    /// Read `bytes` as the set of `target` at `optimize`, refusing one built
    /// from other sources, for another target or level, or lacking a unit
    /// of this build's pool.
    pub fn read(bytes: &[u8], target: Target, optimize: bool) -> Result<RuntimeSet, String> {
        let archive =
            crate::badc_backend::read_indexed_archive_at(bytes, None).map_err(|e| e.to_string())?;
        let mut members = archive.members.into_iter();
        let mut symbols = archive.symbols.unwrap_or_default().into_iter();
        let stamp = match (members.next(), symbols.next()) {
            (Some(m), _) if m.name == STAMP => String::from_utf8(m.bytes).unwrap_or_default(),
            _ => return Err("no stamp".into()),
        };
        let mut lines = stamp.lines();
        let want = [
            STAMP_HEAD.to_string(),
            alloc::format!("fingerprint {SOURCE_FINGERPRINT}"),
            alloc::format!("target {}", target.id_str()),
            alloc::format!("optimize {}", u8::from(optimize)),
        ];
        for want in want {
            let line = lines.next().unwrap_or_default();
            if line != want {
                return Err(alloc::format!(
                    "stamp has `{line}` where this build has `{want}`"
                ));
            }
        }
        let mut by_member: BTreeMap<String, (Vec<u8>, Vec<String>)> = BTreeMap::new();
        for m in members {
            by_member.insert(m.name, (m.bytes, symbols.next().unwrap_or_default()));
        }
        // A set may hold units this build's features leave out of its pool.
        let mut units = BTreeMap::new();
        let mut variants = BTreeMap::new();
        for line in lines {
            if let Some(rest) = line.strip_prefix("unit ") {
                let (label, member) = rest.rsplit_once(' ').unwrap_or((rest, "-"));
                units.insert(label, member);
            } else if let Some(member) = line.strip_prefix("variant ") {
                let (bytes, _) = by_member
                    .remove(member)
                    .ok_or("a variant's member is missing")?;
                variants.insert(member.to_string(), bytes);
            }
        }
        let mut pool = Vec::new();
        for (label, _, _) in pool_units(target) {
            match units.get(label.as_str()) {
                None => return Err(alloc::format!("the set lacks unit `{label}`")),
                Some(&"-") => {}
                Some(member) => {
                    let (bytes, names) = by_member
                        .remove(*member)
                        .ok_or("a unit's member is missing")?;
                    #[cfg(feature = "target-wasm")]
                    if target.is_wasi()
                        && (names.is_empty() || !crate::badc_backend::is_wasm_object(&bytes))
                    {
                        return Err(alloc::format!(
                            "invalid WASI object or missing index for `{member}`"
                        ));
                    }
                    pool.push((label, bytes, names));
                }
            }
        }
        let wanted = (embedded_runtime().iter()).flat_map(|(name, _)| {
            runtime_variants(target)
                .into_iter()
                .map(|v| v.member_name(name))
        });
        if let Some(m) = wanted.into_iter().find(|m| !variants.contains_key(m)) {
            return Err(alloc::format!("the set lacks `{m}`"));
        }
        Ok(RuntimeSet { pool, variants })
    }

    /// The object of runtime source `source` in `variant`.
    pub fn variant(&self, source: &str, variant: &RuntimeVariant) -> Option<&[u8]> {
        self.variants
            .get(&variant.member_name(source))
            .map(Vec::as_slice)
    }
}
