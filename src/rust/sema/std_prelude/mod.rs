//! Built-in `std` / `alloc` collections, I/O, path, filesystem, env, process,
//! thread, panic, any, net, and proc_macro modules injected alongside `core_prelude`.

pub(crate) const STD_LIB_SRC: &str = concat!(
    "\n",
    include_str!("collections.rs"),
    include_str!("io_fs.rs"),
    include_str!("os_sys.rs"),
    include_str!("primitives_proc_macro.rs"),
);
