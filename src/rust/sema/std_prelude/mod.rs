//! Built-in `std` / `alloc` collections, I/O, path, filesystem, env, process,
//! thread, panic, any, net, and proc_macro modules injected alongside `core_prelude`.

pub(crate) const STD_LIB_SRC: &str = concat!(
    "\n",
    include_str!("collections_hash.rs"),
    include_str!("collections_btree_seq.rs"),
    include_str!("io.rs"),
    include_str!("fs_path.rs"),
    include_str!("process_env.rs"),
    include_str!("thread_net.rs"),
    include_str!("primitives_proc_macro.rs"),
);
