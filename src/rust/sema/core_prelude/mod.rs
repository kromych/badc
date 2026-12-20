//! Built-in minimal `core` library and prelude injected into every Rust crate
//! analyzed by `badc`. Split by Rust core/alloc module seams and assembled
//! into a single zero-allocation `&'static str` via `concat!(include_str!(...))`.

pub(crate) const CORE_LIB_SRC: &str = concat!(
    "\n",
    include_str!("option_result.rs"),
    include_str!("slice.rs"),
    include_str!("str.rs"),
    include_str!("fmt.rs"),
    include_str!("mem_cmp.rs"),
    include_str!("sync.rs"),
    include_str!("traits.rs"),
    include_str!("iter.rs"),
    include_str!("ops_num.rs"),
    include_str!("ffi_os.rs"),
    include_str!("alloc_vec.rs"),
    include_str!("string_rc.rs"),
    include_str!("arch_x86.rs"),
    include_str!("misc.rs"),
    include_str!("arch_aarch64.rs"),
    include_str!("str_prelude.rs"),
);
