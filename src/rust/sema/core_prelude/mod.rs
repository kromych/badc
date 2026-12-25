//! Built-in minimal `core` library and prelude injected into every Rust crate
//! analyzed by `badc`. Split by Rust core/alloc module seams and assembled
//! into a single zero-allocation `&'static str` via `concat!(include_str!(...))`.

/// The macros that are defined by rules.
pub(crate) const MACROS: &str = include_str!("macros.rs");

/// Name and text of each file, in the order the crate assembles them.
pub(crate) const FILES: &[(&str, &str)] = &[
    ("core/macros.rs", MACROS),
    ("core/option_result.rs", include_str!("option_result.rs")),
    ("core/option_new.rs", include_str!("option_new.rs")),
    ("core/slice.rs", include_str!("slice.rs")),
    ("core/slice_new.rs", include_str!("slice_new.rs")),
    ("core/index.rs", include_str!("index.rs")),
    ("core/str.rs", include_str!("str.rs")),
    ("core/str_new.rs", include_str!("str_new.rs")),
    ("core/char.rs", include_str!("char.rs")),
    ("core/unicode_tables.rs", include_str!("unicode_tables.rs")),
    ("core/fmt.rs", include_str!("fmt.rs")),
    ("core/fmt_new.rs", include_str!("fmt_new.rs")),
    ("core/panicking.rs", include_str!("panicking.rs")),
    ("core/mem_cmp.rs", include_str!("mem_cmp.rs")),
    ("core/ptr_new.rs", include_str!("ptr_new.rs")),
    ("core/sync.rs", include_str!("sync.rs")),
    ("core/traits.rs", include_str!("traits.rs")),
    ("core/iter.rs", include_str!("iter.rs")),
    ("core/iter_new.rs", include_str!("iter_new.rs")),
    ("core/array.rs", include_str!("array.rs")),
    ("core/ops_num.rs", include_str!("ops_num.rs")),
    ("core/nonzero_new.rs", include_str!("nonzero_new.rs")),
    ("core/range_new.rs", include_str!("range_new.rs")),
    ("core/primitive.rs", include_str!("primitive.rs")),
    ("core/num_parse.rs", include_str!("num_parse.rs")),
    ("core/num_wrap.rs", include_str!("num_wrap.rs")),
    ("core/ffi_os.rs", include_str!("ffi_os.rs")),
    ("core/alloc_vec.rs", include_str!("alloc_vec.rs")),
    ("core/vec_new.rs", include_str!("vec_new.rs")),
    ("core/string_rc.rs", include_str!("string_rc.rs")),
    ("core/arch_x86.rs", include_str!("arch_x86.rs")),
    ("core/hashing.rs", include_str!("hashing.rs")),
    ("core/misc.rs", include_str!("misc.rs")),
    ("core/task_new.rs", include_str!("task_new.rs")),
    ("core/time_new.rs", include_str!("time_new.rs")),
    ("core/arch_aarch64.rs", include_str!("arch_aarch64.rs")),
    ("core/arch_neon.rs", include_str!("arch_neon.rs")),
    ("core/str_prelude.rs", include_str!("str_prelude.rs")),
    ("core/impls_new.rs", include_str!("impls_new.rs")),
];
