//! Built-in minimal `core` library and prelude injected into every Rust crate
//! analyzed by `badc`. Split by Rust core/alloc module seams and assembled
//! into a single zero-allocation `&'static str` via `concat!(include_str!(...))`.

/// Name and text of each file, in the order the crate assembles them.
pub(crate) const FILES: &[(&str, &str)] = &[
    ("core/option_result.rs", include_str!("option_result.rs")),
    ("core/slice.rs", include_str!("slice.rs")),
    ("core/str.rs", include_str!("str.rs")),
    ("core/fmt.rs", include_str!("fmt.rs")),
    ("core/mem_cmp.rs", include_str!("mem_cmp.rs")),
    ("core/sync.rs", include_str!("sync.rs")),
    ("core/traits.rs", include_str!("traits.rs")),
    ("core/iter.rs", include_str!("iter.rs")),
    ("core/ops_num.rs", include_str!("ops_num.rs")),
    ("core/ffi_os.rs", include_str!("ffi_os.rs")),
    ("core/alloc_vec.rs", include_str!("alloc_vec.rs")),
    ("core/string_rc.rs", include_str!("string_rc.rs")),
    ("core/arch_x86.rs", include_str!("arch_x86.rs")),
    ("core/misc.rs", include_str!("misc.rs")),
    ("core/arch_aarch64.rs", include_str!("arch_aarch64.rs")),
    ("core/str_prelude.rs", include_str!("str_prelude.rs")),
];
