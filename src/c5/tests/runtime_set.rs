//! A runtime set holds the runtime's own build for one target and level,
//! and reads back only into a build of the same sources, target, level and
//! pool.

use crate::{RuntimeSet, Target, generate_runtime_set, runtime_variants};
use std::sync::OnceLock;

/// The runtime sets a release embeds, generated once per test run.
fn sets() -> &'static [(Target, bool, Vec<u8>)] {
    static SETS: OnceLock<Vec<(Target, bool, Vec<u8>)>> = OnceLock::new();
    SETS.get_or_init(|| {
        let jobs: Vec<(Target, bool)> = super::native_targets()
            // The Windows stack probes in compiler_rt.c use file-scope assembly.
            .filter(|t| !t.is_windows() || cfg!(feature = "assembler"))
            .flat_map(|t| {
                super::optimization_levels()
                    .iter()
                    .map(move |&optimize| (t, optimize))
            })
            .chain(
                [Target::Wasm32Wasi, Target::Wasm64Wasi]
                    .into_iter()
                    .filter(|_| cfg!(all(feature = "target-wasm", feature = "optimizer")))
                    .map(|t| (t, true)),
            )
            .collect();
        let sets = crate::badc_backend::map_concurrently(&jobs, |&(t, optimize)| {
            generate_runtime_set(t, optimize).expect("generate the set")
        });
        (jobs.into_iter().zip(sets))
            .map(|((t, optimize), set)| (t, optimize, set))
            .collect()
    })
}

#[test]
fn every_target_and_level_reads_back_with_each_startup_variant() {
    for (target, optimize, bytes) in sets() {
        let set = RuntimeSet::read(bytes, *target, *optimize)
            .unwrap_or_else(|e| panic!("{target:?} -O{}: {e}", u8::from(*optimize)));
        assert!(!set.pool.is_empty(), "{target:?}: an empty pool");
        for v in runtime_variants(*target) {
            let name = v.member_name("runtime.c");
            assert!(
                set.variant("runtime.c", &v).is_some(),
                "{target:?}: no {name}"
            );
        }
    }
}

#[test]
fn a_set_reads_back_for_its_own_target_and_level_only() {
    let (target, optimize, bytes) = &sets()[0];
    let other = Target::NATIVE.into_iter().find(|t| t != target).unwrap();
    assert!(RuntimeSet::read(bytes, other, *optimize).is_err());
    assert!(RuntimeSet::read(bytes, *target, !*optimize).is_err());
}

#[test]
fn a_set_is_generated_to_the_same_bytes() {
    for (target, optimize, bytes) in sets().iter().take(2) {
        let again = generate_runtime_set(*target, *optimize).expect("generate the set");
        assert!(&again == bytes, "{target:?}: two generations differ");
    }
}

#[cfg(all(feature = "target-wasm", feature = "optimizer"))]
#[test]
fn wasi_sets_reject_a_missing_index_and_a_damaged_object() {
    let target = Target::Wasm32Wasi;
    let (_, _, bytes) = sets().iter().find(|(t, _, _)| *t == target).unwrap();
    let archive = crate::badc_backend::read_indexed_archive_at(bytes, None).unwrap();
    let unindexed = crate::badc_backend::write_archive(&archive.members, &[]);
    assert!(RuntimeSet::read(&unindexed, target, true).is_err());
    let mut damaged = bytes.clone();
    let i = damaged.windows(4).position(|w| w == b"\0asm").unwrap();
    damaged[i] = 1;
    assert!(RuntimeSet::read(&damaged, target, true).is_err());
}
