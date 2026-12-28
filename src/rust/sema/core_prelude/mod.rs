//! Built-in minimal `core` library and prelude injected into every Rust crate
//! analyzed by `badc`. Split by Rust core/alloc module seams and assembled
//! into a single zero-allocation `&'static str` via `concat!(include_str!(...))`.

/// The macros that are defined by rules.
pub(crate) const MACROS: &str = include_str!("macros.rs");

/// Name and text of each file, in the order the crate assembles them.
pub(crate) const FILES: &[(&str, &str)] = &[
    ("core/macros.rs", MACROS),
    ("core/demands.rs", include_str!("demands.rs")),
    ("core/option.rs", include_str!("option.rs")),
    ("core/slice.rs", include_str!("slice.rs")),
    ("core/index.rs", include_str!("index.rs")),
    ("core/ascii.rs", include_str!("ascii.rs")),
    ("core/str.rs", include_str!("str.rs")),
    ("core/char.rs", include_str!("char.rs")),
    ("core/unicode_tables.rs", include_str!("unicode_tables.rs")),
    ("core/big.rs", include_str!("big.rs")),
    ("core/fmt.rs", include_str!("fmt.rs")),
    ("core/panicking.rs", include_str!("panicking.rs")),
    ("core/mem_cmp.rs", include_str!("mem_cmp.rs")),
    ("core/ptr.rs", include_str!("ptr.rs")),
    ("core/sync.rs", include_str!("sync.rs")),
    ("core/traits.rs", include_str!("traits.rs")),
    ("core/iter.rs", include_str!("iter.rs")),
    ("core/array.rs", include_str!("array.rs")),
    ("core/ops_num.rs", include_str!("ops_num.rs")),
    ("core/nonzero.rs", include_str!("nonzero.rs")),
    ("core/range.rs", include_str!("range.rs")),
    ("core/primitive.rs", include_str!("primitive.rs")),
    ("core/num_parse.rs", include_str!("num_parse.rs")),
    ("core/float_parse.rs", include_str!("float_parse.rs")),
    ("core/num_wrap.rs", include_str!("num_wrap.rs")),
    ("core/ffi_os.rs", include_str!("ffi_os.rs")),
    ("core/alloc_box.rs", include_str!("alloc_box.rs")),
    ("core/vec.rs", include_str!("vec.rs")),
    ("core/string_rc.rs", include_str!("string_rc.rs")),
    ("core/arch_x86.rs", include_str!("arch_x86.rs")),
    ("core/hashing.rs", include_str!("hashing.rs")),
    ("core/error.rs", include_str!("error.rs")),
    ("core/misc.rs", include_str!("misc.rs")),
    ("core/task.rs", include_str!("task.rs")),
    ("core/time.rs", include_str!("time.rs")),
    ("core/arch_neon.rs", include_str!("arch_neon.rs")),
    ("core/str_prelude.rs", include_str!("str_prelude.rs")),
    ("core/impls.rs", include_str!("impls.rs")),
];
