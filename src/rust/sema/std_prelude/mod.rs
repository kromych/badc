//! Built-in `std` / `alloc` collections, I/O, path, filesystem, env, process,
//! thread, panic, any, net, and proc_macro modules injected alongside `core_prelude`.

/// Name and text of each file, in the order the crate assembles them.
pub(crate) const FILES: &[(&str, &str)] = &[
    (
        "std/collections_hash.rs",
        include_str!("collections_hash.rs"),
    ),
    (
        "std/collections_btree_seq.rs",
        include_str!("collections_btree_seq.rs"),
    ),
    ("std/hash_new.rs", include_str!("hash_new.rs")),
    ("std/btree_new.rs", include_str!("btree_new.rs")),
    ("std/heap_list.rs", include_str!("heap_list.rs")),
    ("std/auto_traits.rs", include_str!("auto_traits.rs")),
    ("std/io_error.rs", include_str!("io_error.rs")),
    ("std/io.rs", include_str!("io.rs")),
    ("std/io_new.rs", include_str!("io_new.rs")),
    ("std/testing.rs", include_str!("testing.rs")),
    ("std/std_streams.rs", include_str!("std_streams.rs")),
    ("std/fs_path.rs", include_str!("fs_path.rs")),
    ("std/process_env.rs", include_str!("process_env.rs")),
    ("std/env_new.rs", include_str!("env_new.rs")),
    ("std/process_new.rs", include_str!("process_new.rs")),
    ("std/process_windows.rs", include_str!("process_windows.rs")),
    ("std/thread_net.rs", include_str!("thread_net.rs")),
    ("std/net_addr.rs", include_str!("net_addr.rs")),
    ("std/net_sockets.rs", include_str!("net_sockets.rs")),
    ("std/net_unix.rs", include_str!("net_unix.rs")),
    ("std/futex.rs", include_str!("futex.rs")),
    ("std/locks.rs", include_str!("locks.rs")),
    ("std/sync.rs", include_str!("sync.rs")),
    ("std/channel.rs", include_str!("channel.rs")),
    ("std/thread.rs", include_str!("thread.rs")),
    ("std/panicking.rs", include_str!("panicking.rs")),
    ("std/random.rs", include_str!("random.rs")),
    (
        "std/primitives_proc_macro.rs",
        include_str!("primitives_proc_macro.rs"),
    ),
    ("std/proc_macro.rs", include_str!("proc_macro.rs")),
];
