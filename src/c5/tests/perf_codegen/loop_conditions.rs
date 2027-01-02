//! Loops of vectors whose elements have conditions.

use crate::Target;
use crate::badc_codegen::ssa::reg_alloc::with_pool_size_override;

const STORES: &str = include_str!("../../../../tests/fixtures/c/vectorize_conditional_stores.c");
const ELEMENTWISE: &str = include_str!("../../../../tests/fixtures/c/vectorize_elementwise.c");
const FLAGS: &str =
    include_str!("../../../../tests/fixtures/c/conditional_operations_raise_no_exception.c");
const STRIDED: &str = include_str!("../../../../tests/fixtures/c/vectorize_every_other_element.c");
const EXTREMES: &str = include_str!("../../../../tests/fixtures/c/vectorize_extremes_and_counts.c");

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

/// The larger and the smaller of two elements are one instruction where it
/// chooses the same one. `maxpd` and `minpd` do for `<` and `>`, which give the
/// second operand for two zeros and for a NaN. `>=` gives the first of two
/// zeros, and the instructions of NEON have a NaN for a NaN.
#[test]
fn the_larger_of_two_elements_is_one_instruction_where_it_is_the_same_one() {
    let expected = [
        ("larger_f64", "maxpd256", "bsl"),
        ("smaller_f64", "minpd256", "bsl"),
        ("other_f64", "minpd256", "bsl"),
        ("not_above_f64", "minpd256", "bsl"),
        ("at_least_f64", "blendvpd256", "bsl"),
        ("not_below_f64", "blendvpd256", "bsl"),
        ("equal_f64", "blendvpd256", "bsl"),
        ("larger_f32", "maxps256", "bsl"),
        ("larger_i32", "pmaxsd256", "smax"),
        ("larger_u32", "pmaxud256", "umax"),
        ("smaller_i16", "pminsw256", "smin"),
        ("smaller_u8", "pminub256", "umin"),
        ("larger_i64", "pblendvb256", "bsl"),
    ];
    let choices = ["max", "min", "blendv", "bsl"];
    for &target in super::super::ELF_TARGETS {
        for (name, x64, arm64) in expected {
            let dump = dump(ELEMENTWISE, name, target);
            let op = if target.is_x86_64() { x64 } else { arm64 };
            let mut chosen = (dump.lines())
                .filter(|l| l.contains("SimdVal {") && choices.iter().any(|c| l.contains(c)))
                .peekable();
            assert!(chosen.peek().is_some(), "{target:?} {name}: {dump}");
            assert!(chosen.all(|l| l.contains(op)), "{target:?} {name}: {dump}");
        }
    }
}

/// The largest and the smallest integer are a reduction, with the signedness
/// of the comparison, also where the start is not one of the elements' type.
/// A loop that reads the value of an iteration otherwise stays scalar.
#[test]
fn the_largest_integer_of_an_array_is_a_reduction() {
    let types = [
        ("i8", "pmaxsb256", "smax_16b"),
        ("u8", "pmaxub256", "umax_16b"),
        ("i16", "pmaxsw256", "smax_8h"),
        ("u16", "pmaxuw256", "umax_8h"),
        ("i32", "pmaxsd256", "smax_4s"),
        ("u32", "pmaxud256", "umax_4s"),
        ("i64", "pcmpgtq256", "cmgt_2d"),
        ("i32_of_i16", "pmaxsw256", "smax_8h"),
        ("i64_of_i32", "pmaxsd256", "smax_4s"),
    ];
    for &target in super::super::ELF_TARGETS {
        for (name, x64, arm64) in types {
            let max = if target.is_x86_64() { x64 } else { arm64 };
            let min = max.replace("max", "min");
            let mut expected = vec![(format!("largest_{name}"), max)];
            if !name.contains("_of_") {
                expected.push((format!("last_largest_{name}"), max));
                expected.push((format!("smallest_{name}"), &min));
                expected.push((format!("chosen_smallest_{name}"), &min));
            }
            for (name, op) in expected {
                let dump = dump(EXTREMES, &name, target);
                assert!(dump.contains(op), "{target:?} {name} {op}: {dump}");
            }
        }
        for name in [
            "last_unequal_i32",
            "half_largest_i32",
            "highs_i32",
            "where_i32",
        ] {
            let dump = dump(EXTREMES, name, target);
            assert!(!dump.contains("SimdVal {"), "{target:?} {name}: {dump}");
        }
    }
}

/// The conversions that round once, the roots, and the absolute values have
/// vectors where the target has the instruction. `None` is a scalar loop: the
/// baseline of x86-64 converts neither unsigned nor 64-bit integers, and one
/// instruction truncates to an `int` and to an `unsigned`.
#[test]
fn conversions_roots_and_absolute_values_have_vectors() {
    let expected = [
        ("f32_of_i32", Some("cvtdq2ps256"), Some("scvtf_4s")),
        ("f32_of_u32", None, Some("ucvtf_4s")),
        ("f64_of_i64", None, Some("scvtf_2d")),
        ("f64_of_u64", None, Some("ucvtf_2d")),
        ("i64_of_f64", None, Some("fcvtzs_2d")),
        ("scaled_i32", Some("cvtdq2ps256"), Some("scvtf_4s")),
        ("i32_of_f32", None, None),
        ("u32_of_f32", None, None),
        ("root_f64", Some("sqrtpd256"), Some("fsqrt_2d")),
        ("root_f32", Some("sqrtps256"), Some("fsqrt_4s")),
        (
            "size_f64",
            Some("op=And, lane=I64, bytes=32"),
            Some("fabs_2d"),
        ),
        (
            "size_f32",
            Some("op=And, lane=I32, bytes=32"),
            Some("fabs_4s"),
        ),
        ("negated_f64", Some("cmppd256"), Some("fcmgt_2d")),
        ("size_i32", Some("pabsd256"), Some("neon_abs_4s")),
        ("size_i16", Some("pabsw256"), Some("neon_abs_8h")),
        ("size_i8", Some("pabsb256"), Some("neon_abs_16b")),
        ("size_i64", Some("pcmpgtq256"), Some("neon_abs_2d")),
    ];
    for &target in super::super::ELF_TARGETS {
        for (name, x64, arm64) in expected {
            let dump = dump(ELEMENTWISE, name, target);
            match if target.is_x86_64() { x64 } else { arm64 } {
                Some(op) => assert!(dump.contains(op), "{target:?} {name} {op}: {dump}"),
                None => assert!(!dump.contains("kind=V"), "{target:?} {name}: {dump}"),
            }
        }
    }
}

/// The number of elements with a property is counted in lanes of 32 and 64
/// bits: a lane where the comparison holds is -1, which the count loses. A loop
/// that compares with the count itself stays scalar, and so does one whose
/// count may need more bits than a lane has.
#[test]
fn elements_that_a_comparison_holds_for_are_counted_in_lanes() {
    let types = [
        ("i32", "pcmpgtd256", "cmgt_4s", "cmge_4s", "I32"),
        ("u32", "pcmpgtd256", "cmhi_4s", "cmhs_4s", "I32"),
        ("i64", "pcmpgtq256", "cmgt_2d", "cmge_2d", "I64"),
        ("f32", "cmpps256", "fcmgt_4s", "fcmge_4s", "I32"),
        ("f64", "cmppd256", "fcmgt_2d", "fcmge_2d", "I64"),
    ];
    for &target in super::super::ELF_TARGETS {
        for (name, x64, above, upto, lane) in types {
            let subtract = format!("VecBinop {{ op=Sub, lane={lane}");
            for (counter, arm64) in [("above", above), ("upto", upto)] {
                let compare = if target.is_x86_64() { x64 } else { arm64 };
                for kind in ["", "_long"] {
                    let name = format!("{counter}{kind}_{name}");
                    let dump = dump(EXTREMES, &name, target);
                    for op in [compare, &subtract] {
                        assert!(dump.contains(op), "{target:?} {name} {op}: {dump}");
                    }
                }
                let name = format!("{counter}_int_{name}");
                let dump = dump(EXTREMES, &name, target);
                assert!(dump.contains(&subtract), "{target:?} {name}: {dump}");
            }
        }
        for name in ["zeros_f32", "zeros_f64", "nonzeros_i32", "low_count"] {
            let dump = dump(EXTREMES, name, target);
            assert!(dump.contains("SimdVal {"), "{target:?} {name}: {dump}");
        }
        for name in ["below_start_i32", "wide_count"] {
            let dump = dump(EXTREMES, name, target);
            assert!(!dump.contains("SimdVal {"), "{target:?} {name}: {dump}");
        }
    }
}

/// Every other element comes from two vectors, the second of which ends at the
/// last element that the loop reads. An index that may wrap, a store of every
/// other element, and elements of 1 and 2 bytes on x86-64 stay scalar.
#[test]
fn every_other_element_comes_from_two_vectors() {
    const SCALAR: &str = "void wraps(int *a, const int *b, unsigned n) {\n\
    for (unsigned i = 0; i < n; i++) a[i] = b[2 * i]; }\n\
void spread(int *restrict a, const int *restrict b, int n) {\n\
    for (int i = 0; i < n; i++) a[2 * i] = b[i]; }\n\
void inside(int *b, int n) { for (int i = 0; i < n; i++) b[i] = b[2 * i]; }\n";
    let types = [
        ("f64", Some("shufpd256"), "uzp1_2d"),
        ("f32", Some("shufps256"), "uzp1_4s"),
        ("i64", Some("shufpd256"), "uzp1_2d"),
        ("i32", Some("shufps256"), "uzp1_4s"),
        ("i16", None, "uzp1_8h"),
        ("i8", None, "uzp1_16b"),
    ];
    for &target in super::super::ELF_TARGETS {
        for (ty, x64, arm64) in types {
            let op = if target.is_x86_64() { x64 } else { Some(arm64) };
            // Vectors of two elements do not pay for the check of an overlap.
            let is_short = !target.is_x86_64() && ty.ends_with("64");
            let shapes = if is_short {
                &["odd"][..]
            } else {
                &["even", "odd", "mixed"]
            };
            for shape in shapes {
                let name = format!("{shape}_{ty}");
                let dump = dump(STRIDED, &name, target);
                match op {
                    Some(op) => assert!(dump.contains(op), "{target:?} {name} {op}: {dump}"),
                    None => assert!(!dump.contains("kind=V"), "{target:?} {name}: {dump}"),
                }
            }
        }
        for name in ["wraps", "spread", "inside"] {
            let dump = dump(SCALAR, name, target);
            assert!(!dump.contains("kind=V"), "{target:?} {name}: {dump}");
        }
    }
}

/// An operation on a condition raises no exception for the other elements, so
/// its loop stays scalar under `FENV_ACCESS` (C17 7.6.1).
#[test]
fn a_loop_whose_exceptions_are_observed_stays_scalar() {
    let without = FLAGS.replace("#pragma STDC FENV_ACCESS ON", "");
    for &target in super::super::ELF_TARGETS {
        for name in ["root_f64", "chosen_f64", "share_f32", "local_f32"] {
            let dump = dump(FLAGS, name, target);
            assert!(!dump.contains("kind=V"), "{target:?} {name}: {dump}");
        }
        let dump = dump(&without, "chosen_f64", target);
        assert!(dump.contains("kind=V"), "{target:?}: {dump}");
    }
}
