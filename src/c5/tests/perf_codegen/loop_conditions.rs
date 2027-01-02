//! Loops of vectors whose elements have conditions.

use crate::Target;
use crate::badc_codegen::ssa::reg_alloc::with_pool_size_override;

const STORES: &str = include_str!("../../../../tests/fixtures/c/vectorize_conditional_stores.c");

fn dump(src: &str, name: &str, target: Target) -> String {
    with_pool_size_override(usize::MAX, usize::MAX, || {
        super::ssa_dump_for(src, name, target, true)
    })
}

fn is_vector_store(line: &str) -> bool {
    line.contains(" Store {") && line.contains("kind=V")
}

/// An element without the condition may be one that another thread writes
/// (C17 5.1.2.4). Only x86-64 has a store that leaves it alone, and only for
/// elements of 4 and 8 bytes.
#[test]
fn stores_on_a_condition_leave_the_other_elements_alone() {
    let masked = [
        "raise_f64",
        "raise_f32",
        "raise_i32",
        "raise_u32",
        "raise_i64",
        "raise_u64",
        "unordered_f64",
        "unordered_f32",
        "unequal_f64",
        "clamp_i32",
        "both_f64",
        "either_f32",
        "best_shown",
    ];
    let scalar = ["raise_i16", "guarded_i32"];
    for &target in super::super::ELF_TARGETS {
        for name in masked.iter().chain(&scalar) {
            let dump = dump(STORES, name, target);
            assert_eq!(
                dump.contains("MaskedStore {"),
                target.is_x86_64() && masked.contains(name),
                "{target:?} {name}: {dump}"
            );
            assert!(
                !dump.lines().any(is_vector_store),
                "{target:?} {name}: {dump}"
            );
        }
    }
}

/// The vector loop may store each element where the iteration does so anyway,
/// or where no other thread has the address of the array.
#[test]
fn stores_on_a_condition_blend_where_each_element_is_stored() {
    for &target in super::super::ELF_TARGETS {
        let blend = if target.is_x86_64() {
            "blendv"
        } else {
            "neon_bsl"
        };
        for name in [
            "arms_i32",
            "arms_u8",
            "reset_f32",
            "reset_i16",
            "best_u32",
            "best_u8",
        ] {
            let dump = dump(STORES, name, target);
            assert!(!dump.contains("MaskedStore {"), "{target:?} {name}: {dump}");
            assert!(
                dump.lines().any(is_vector_store) && dump.contains(blend),
                "{target:?} {name}: {dump}"
            );
        }
    }
}

/// `vtestps` or `vtestpd` passes over a store without a lane, and the
/// instructions are those of the lane's width.
#[cfg(badc_x86_64)]
#[test]
fn x64_stores_on_a_condition_test_the_mask_first() {
    for (name, test, store) in [("raise_f64", 0x380f, 0x382f), ("raise_i32", 0x380e, 0x382e)] {
        let insns = super::x64(STORES, name);
        let at = (insns.iter().position(|i| i.op == store && i.vex && i.l256))
            .unwrap_or_else(|| panic!("{name}: {insns:x?}"));
        assert!(
            insns[at - 2].op == test && insns[at - 1].op == 0x74,
            "{name}: {insns:x?}"
        );
    }
}
