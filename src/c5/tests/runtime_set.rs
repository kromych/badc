//! A runtime set holds the runtime's own build for one target and level,
//! and reads back only into a build of the same sources, target, level and
//! pool.

use crate::{RuntimeSet, Target, generate_runtime_set, runtime_variants};
use std::sync::OnceLock;

/// The sets of every target at both levels, generated once per test run.
fn sets() -> &'static [(Target, bool, Vec<u8>)] {
    static SETS: OnceLock<Vec<(Target, bool, Vec<u8>)>> = OnceLock::new();
    SETS.get_or_init(|| {
        let jobs: Vec<(Target, bool)> = (Target::NATIVE.iter())
            .flat_map(|&t| [(t, false), (t, true)])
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
