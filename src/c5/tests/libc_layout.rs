//! Record layouts of the bundled headers against the declarations each target
//! uses: the Linux uapi headers, glibc on Linux and the SDK on macOS. Each
//! check is a `_Static_assert` compiled for its target, so a clean compile
//! is the pass.

use crate::{CompileOptions, Compiler, Target};

struct Layout {
    target: Target,
    headers: &'static [&'static str],
    ty: &'static str,
    size: usize,
    align: usize,
    members: &'static [(&'static str, usize)],
}

fn compile(src: &str, target: Target) -> Result<(), String> {
    let opts = CompileOptions::default().with_no_entry_point(true);
    Compiler::with_options(src.to_string(), target, opts)
        .compile()
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// The includes of a check. An entry starting with `#` is a directive placed
/// as written, ahead of the entries after it.
fn prelude(headers: &[&str]) -> String {
    let mut s = String::new();
    for h in headers {
        if h.starts_with('#') {
            s += &format!("{h}\n");
        } else {
            s += &format!("#include <{h}>\n");
        }
    }
    s + "#include <stddef.h>\n"
}

/// Size, alignment and member offsets of the record, and of the second
/// element of an array of it placed after a byte.
fn source(l: &Layout) -> String {
    let (ty, size, align) = (l.ty, l.size, l.align);
    let mut s = prelude(l.headers);
    s += &format!("struct probe {{ char c; {ty} a[2]; }};\n");
    s += &format!("_Static_assert(sizeof({ty}) == {size}, \"size\");\n");
    s += &format!("_Static_assert(_Alignof({ty}) == {align}, \"align\");\n");
    s += &format!("_Static_assert(offsetof(struct probe, a) == {align}, \"array\");\n");
    for (m, off) in l.members {
        s += &format!("_Static_assert(offsetof({ty}, {m}) == {off}, \"{m}\");\n");
        let second = align + size + off;
        s += &format!(
            "_Static_assert(offsetof(struct probe, a[1].{m}) == {second}, \"a[1].{m}\");\n"
        );
    }
    s
}

fn check(layouts: &[Layout]) {
    for l in layouts {
        if let Err(e) = compile(&source(l), l.target) {
            panic!("{} on {}: {e}", l.ty, l.target.id_str());
        }
    }
}

/// Constant expressions the layouts leave open, each against its value.
fn check_values<E: AsRef<str>>(target: Target, headers: &[&str], values: &[(E, usize)]) {
    let mut s = prelude(headers);
    for (e, v) in values {
        let e = e.as_ref();
        s += &format!("_Static_assert(({e}) == {v}, \"{e}\");\n");
    }
    if let Err(err) = compile(&s, target) {
        panic!("{} on {}: {err}", headers.join(", "), target.id_str());
    }
}

/// Member widths that the offsets leave open: a member followed by padding
/// or a last member.
fn check_widths(target: Target, headers: &[&str], ty: &str, widths: &[(&str, usize)]) {
    let values: Vec<(String, usize)> = widths
        .iter()
        .map(|(m, w)| (format!("sizeof((({ty} *)0)->{m})"), *w))
        .collect();
    check_values(target, headers, &values);
}

/// glibc's `struct sigaction` ends in `sa_restorer`, 152 bytes; the macOS
/// SDK's is 16 bytes over a 4-byte `sigset_t`. Both hold the two handler
/// forms in one union at offset 0.
#[test]
fn sigaction_holds_both_handlers_in_one_union() {
    const H: &[&str] = &["signal.h"];
    const T: &str = "struct sigaction";
    const GLIBC: &[(&str, usize)] = &[
        ("sa_handler", 0),
        ("sa_sigaction", 0),
        ("sa_mask", 8),
        ("sa_flags", 136),
        ("sa_restorer", 144),
    ];
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        check(&[Layout {
            target,
            headers: H,
            ty: T,
            size: 152,
            align: 8,
            members: GLIBC,
        }]);
        check_values(target, H, &[("sizeof(sigset_t)", 128)]);
    }
    check(&[Layout {
        target: Target::MacOSAarch64,
        headers: H,
        ty: T,
        size: 16,
        align: 8,
        members: &[
            ("sa_handler", 0),
            ("sa_sigaction", 0),
            ("sa_mask", 8),
            ("sa_flags", 12),
        ],
    }]);
    check_values(
        Target::MacOSAarch64,
        H,
        &[("sizeof(sigset_t)", 4), ("_Alignof(sigset_t)", 4)],
    );
}

#[test]
fn epoll_event_is_packed_on_linux_x86_64() {
    const H: &[&str] = &["sys/epoll.h"];
    const T: &str = "struct epoll_event";
    check(&[
        Layout {
            target: Target::LinuxX64,
            headers: H,
            ty: T,
            size: 12,
            align: 1,
            members: &[("events", 0), ("data", 4), ("data.u64", 4)],
        },
        Layout {
            target: Target::LinuxAarch64,
            headers: H,
            ty: T,
            size: 16,
            align: 8,
            members: &[("events", 0), ("data", 8), ("data.u64", 8)],
        },
    ]);
}

/// <linux/resource.h> declares every counter `__kernel_long_t`; the macOS
/// SDK's <sys/resource.h> gives the same layout.
#[test]
fn rusage_counters_are_long() {
    const M: &[(&str, usize)] = &[
        ("ru_utime", 0),
        ("ru_stime", 16),
        ("ru_maxrss", 32),
        ("ru_ixrss", 40),
        ("ru_idrss", 48),
        ("ru_isrss", 56),
        ("ru_minflt", 64),
        ("ru_majflt", 72),
        ("ru_nswap", 80),
        ("ru_inblock", 88),
        ("ru_oublock", 96),
        ("ru_msgsnd", 104),
        ("ru_msgrcv", 112),
        ("ru_nsignals", 120),
        ("ru_nvcsw", 128),
        ("ru_nivcsw", 136),
    ];
    let targets = [Target::LinuxX64, Target::LinuxAarch64, Target::MacOSAarch64];
    check(&targets.map(|target| Layout {
        target,
        headers: &["sys/resource.h"],
        ty: "struct rusage",
        size: 144,
        align: 8,
        members: M,
    }));
}

/// <linux/posix_types.h> `__kernel_fd_set`: 1024 bits in `unsigned long` words.
#[test]
fn fd_set_is_unsigned_long_words_on_linux() {
    let targets = [Target::LinuxX64, Target::LinuxAarch64];
    check(&targets.map(|target| Layout {
        target,
        headers: &["sys/select.h"],
        ty: "fd_set",
        size: 128,
        align: 8,
        members: &[("fds_bits", 0), ("fds_bits[1]", 8)],
    }));
}

/// <asm-generic/ipcbuf.h> `ipc64_perm` and <asm-generic/shmbuf.h> `shmid64_ds`.
#[test]
fn shm_records_are_the_kernel_ipc64_layout_on_linux() {
    const H: &[&str] = &["sys/shm.h"];
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        check(&[
            Layout {
                target,
                headers: H,
                ty: "struct ipc_perm",
                size: 48,
                align: 8,
                members: &[
                    ("__key", 0),
                    ("uid", 4),
                    ("gid", 8),
                    ("cuid", 12),
                    ("cgid", 16),
                    ("mode", 20),
                    ("__seq", 24),
                ],
            },
            Layout {
                target,
                headers: H,
                ty: "struct shmid_ds",
                size: 112,
                align: 8,
                members: &[
                    ("shm_perm", 0),
                    ("shm_segsz", 48),
                    ("shm_atime", 56),
                    ("shm_dtime", 64),
                    ("shm_ctime", 72),
                    ("shm_cpid", 80),
                    ("shm_lpid", 84),
                    ("shm_nattch", 88),
                ],
            },
        ]);
        check_widths(target, H, "struct ipc_perm", &[("mode", 4), ("__seq", 2)]);
        check_widths(target, H, "struct shmid_ds", &[("shm_nattch", 8)]);
    }
}

/// <linux/socket.h> `__kernel_sockaddr_storage`: 128 bytes aligned to a pointer.
#[test]
fn sockaddr_storage_is_pointer_aligned_on_linux() {
    let targets = [Target::LinuxX64, Target::LinuxAarch64];
    check(&targets.map(|target| Layout {
        target,
        headers: &["sys/socket.h"],
        ty: "struct sockaddr_storage",
        size: 128,
        align: 8,
        members: &[("ss_family", 0), ("__ss_padding", 2), ("__ss_align", 120)],
    }));
}

/// <linux/in6.h> `in6_addr` unions the address bytes with 16- and 32-bit words.
#[test]
fn in6_addr_is_int_aligned_on_linux() {
    const H: &[&str] = &["netinet/in.h"];
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        check(&[
            Layout {
                target,
                headers: H,
                ty: "struct in6_addr",
                size: 16,
                align: 4,
                members: &[("s6_addr", 0), ("s6_addr[15]", 15)],
            },
            Layout {
                target,
                headers: H,
                ty: "struct sockaddr_in6",
                size: 28,
                align: 4,
                members: &[
                    ("sin6_family", 0),
                    ("sin6_port", 2),
                    ("sin6_flowinfo", 4),
                    ("sin6_addr", 8),
                    ("sin6_scope_id", 24),
                ],
            },
        ]);
    }
}

/// <linux/if_ether.h> packs `struct ethhdr`, the same 14-byte header.
#[test]
fn ether_header_is_packed_on_linux() {
    let targets = [Target::LinuxX64, Target::LinuxAarch64];
    check(&targets.map(|target| Layout {
        target,
        headers: &["net/ethernet.h"],
        ty: "struct ether_header",
        size: 14,
        align: 1,
        members: &[("ether_dhost", 0), ("ether_shost", 6), ("ether_type", 12)],
    }));
}

/// <asm-generic/fcntl.h> `struct flock`, which neither architecture extends.
#[test]
fn flock_ends_after_l_pid_on_linux() {
    let targets = [Target::LinuxX64, Target::LinuxAarch64];
    check(&targets.map(|target| Layout {
        target,
        headers: &["fcntl.h"],
        ty: "struct flock",
        size: 32,
        align: 8,
        members: &[
            ("l_type", 0),
            ("l_whence", 2),
            ("l_start", 8),
            ("l_len", 16),
            ("l_pid", 24),
        ],
    }));
}

/// glibc's x86-64 context: 23 general registers in the order of the kernel's
/// sigcontext_64, then the FXSAVE area of its _fpstate_64. aarch64 keeps the
/// layout of the kernel's sigcontext.
#[test]
fn ucontext_follows_glibc_on_linux() {
    const H: &[&str] = &["ucontext.h"];
    check(&[
        Layout {
            target: Target::LinuxX64,
            headers: H,
            ty: "ucontext_t",
            size: 968,
            align: 8,
            members: &[
                ("uc_flags", 0),
                ("uc_link", 8),
                ("uc_stack", 16),
                ("uc_mcontext", 40),
                ("uc_sigmask", 296),
                ("__fpregs_mem", 424),
                ("__ssp", 936),
            ],
        },
        Layout {
            target: Target::LinuxX64,
            headers: H,
            ty: "mcontext_t",
            size: 256,
            align: 8,
            members: &[("gregs", 0), ("fpregs", 184), ("__reserved1", 192)],
        },
        Layout {
            target: Target::LinuxX64,
            headers: H,
            ty: "struct _libc_fpstate",
            size: 512,
            align: 8,
            members: &[
                ("cwd", 0),
                ("swd", 2),
                ("ftw", 4),
                ("fop", 6),
                ("rip", 8),
                ("rdp", 16),
                ("mxcsr", 24),
                ("mxcr_mask", 28),
                ("_st", 32),
                ("_xmm", 160),
                ("__glibc_reserved1", 416),
            ],
        },
        Layout {
            target: Target::LinuxX64,
            headers: H,
            ty: "struct _libc_fpxreg",
            size: 16,
            align: 2,
            members: &[("significand", 0), ("exponent", 8)],
        },
        Layout {
            target: Target::LinuxX64,
            headers: H,
            ty: "struct _libc_xmmreg",
            size: 16,
            align: 4,
            members: &[("element", 0)],
        },
        Layout {
            target: Target::LinuxAarch64,
            headers: H,
            ty: "ucontext_t",
            size: 4560,
            align: 16,
            members: &[
                ("uc_flags", 0),
                ("uc_link", 8),
                ("uc_stack", 16),
                ("uc_sigmask", 40),
                ("uc_mcontext", 176),
            ],
        },
        Layout {
            target: Target::LinuxAarch64,
            headers: H,
            ty: "mcontext_t",
            size: 4384,
            align: 16,
            members: &[
                ("fault_address", 0),
                ("regs", 8),
                ("sp", 256),
                ("pc", 264),
                ("pstate", 272),
                ("__reserved", 288),
            ],
        },
    ]);
}

/// glibc's x86-64 register indices follow the kernel's sigcontext_64, so
/// `REG_RIP` indexes `gregs` at the saved instruction pointer.
#[test]
fn reg_rip_indexes_gregs_at_the_glibc_offset() {
    const REGS: [&str; 23] = [
        "R8", "R9", "R10", "R11", "R12", "R13", "R14", "R15", "RDI", "RSI", "RBP", "RBX", "RDX",
        "RAX", "RCX", "RSP", "RIP", "EFL", "CSGSFS", "ERR", "TRAPNO", "OLDMASK", "CR2",
    ];
    let mut values: Vec<(String, usize)> = REGS
        .iter()
        .enumerate()
        .map(|(i, r)| (format!("REG_{r}"), i))
        .collect();
    values.push(("NGREG".into(), 23));
    values.push(("sizeof(greg_t)".into(), 8));
    values.push((
        "offsetof(ucontext_t, uc_mcontext.gregs[REG_RIP])".into(),
        168,
    ));
    check_values(
        Target::LinuxX64,
        &["#define _GNU_SOURCE", "ucontext.h"],
        &values,
    );
}

/// glibc declares `sched_priority` alone; the macOS SDK follows it with 4
/// opaque bytes.
#[test]
fn sched_param_is_one_int_on_linux() {
    const H: &[&str] = &["sched.h"];
    const T: &str = "struct sched_param";
    const M: &[(&str, usize)] = &[("sched_priority", 0)];
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        check(&[Layout {
            target,
            headers: H,
            ty: T,
            size: 4,
            align: 4,
            members: M,
        }]);
    }
    check(&[Layout {
        target: Target::MacOSAarch64,
        headers: H,
        ty: T,
        size: 8,
        align: 4,
        members: M,
    }]);
}

/// The macOS SDK's `struct flock` ends after l_whence, 24 bytes.
#[test]
fn flock_ends_after_l_whence_on_macos() {
    check(&[Layout {
        target: Target::MacOSAarch64,
        headers: &["fcntl.h"],
        ty: "struct flock",
        size: 24,
        align: 8,
        members: &[
            ("l_start", 0),
            ("l_len", 8),
            ("l_pid", 16),
            ("l_type", 20),
            ("l_whence", 22),
        ],
    }]);
}

/// The macOS SDK packs `struct kevent` to 4 bytes; `kevent64_s` is natural.
#[test]
fn kevent_records_follow_the_sdk_on_macos() {
    const F: &[(&str, usize)] = &[
        ("ident", 0),
        ("filter", 8),
        ("flags", 10),
        ("fflags", 12),
        ("data", 16),
        ("udata", 24),
    ];
    const F64: &[(&str, usize)] = &[F[0], F[1], F[2], F[3], F[4], F[5], ("ext", 32)];
    check(&[
        Layout {
            target: Target::MacOSAarch64,
            headers: &["sys/event.h"],
            ty: "struct kevent",
            size: 32,
            align: 4,
            members: F,
        },
        Layout {
            target: Target::MacOSAarch64,
            headers: &["sys/event.h"],
            ty: "struct kevent64_s",
            size: 48,
            align: 8,
            members: F64,
        },
    ]);
}

/// The macOS SDK's `sockaddr_storage` takes its alignment from a 64-bit
/// member at offset 8.
#[test]
fn sockaddr_storage_is_8_aligned_on_macos() {
    check(&[Layout {
        target: Target::MacOSAarch64,
        headers: &["sys/socket.h"],
        ty: "struct sockaddr_storage",
        size: 128,
        align: 8,
        members: &[
            ("ss_len", 0),
            ("ss_family", 1),
            ("__ss_pad1", 2),
            ("__ss_align", 8),
            ("__ss_pad2", 16),
        ],
    }]);
}

/// The macOS SDK's `in6_addr` unions the address bytes with 16- and 32-bit
/// words, as Linux does.
#[test]
fn in6_addr_is_int_aligned_on_macos() {
    check(&[Layout {
        target: Target::MacOSAarch64,
        headers: &["netinet/in.h"],
        ty: "struct in6_addr",
        size: 16,
        align: 4,
        members: &[("s6_addr", 0), ("s6_addr[15]", 15)],
    }]);
}

/// The macOS SDK's `fd_set` is 1024 bits in 32-bit words.
#[test]
fn fd_set_is_int_words_on_macos() {
    check(&[Layout {
        target: Target::MacOSAarch64,
        headers: &["sys/select.h"],
        ty: "fd_set",
        size: 128,
        align: 4,
        members: &[("fds_bits", 0), ("fds_bits[1]", 4)],
    }]);
}

/// glibc's `sigset_t` is 1024 bits in `unsigned long` words.
#[test]
fn sigset_t_is_unsigned_long_words_on_linux() {
    let targets = [Target::LinuxX64, Target::LinuxAarch64];
    check(&targets.map(|target| Layout {
        target,
        headers: &["signal.h"],
        ty: "sigset_t",
        size: 128,
        align: 8,
        members: &[("__val", 0), ("__val[1]", 8)],
    }));
}

/// <sys/ucontext.h> declares the context types without <ucontext.h>, as
/// glibc's does, and both parse on every target that ships them.
#[test]
fn sys_ucontext_declares_the_machine_context() {
    check_values(
        Target::LinuxX64,
        &["#define _GNU_SOURCE", "sys/ucontext.h"],
        &[
            ("REG_RIP", 16),
            ("offsetof(ucontext_t, uc_mcontext.gregs[REG_RIP])", 168),
            ("sizeof(gregset_t)", 184),
            ("sizeof(mcontext_t)", 256),
        ],
    );
    check_values(
        Target::LinuxAarch64,
        &["sys/ucontext.h"],
        &[
            ("sizeof(greg_t)", 8),
            ("sizeof(gregset_t)", 272),
            ("sizeof(ucontext_t)", 4560),
        ],
    );
    for target in [Target::LinuxX64, Target::LinuxAarch64, Target::MacOSAarch64] {
        check_values(
            target,
            &["signal.h", "ucontext.h", "sys/ucontext.h"],
            &[("sizeof(int)", 4)],
        );
    }
}

/// The macOS SDK's arm64 context: a 56-byte ucontext_t pointing at the
/// exception, thread and NEON state, with the state embedded only under
/// _XOPEN_SOURCE.
#[test]
fn ucontext_follows_the_sdk_on_macos() {
    const H: &[&str] = &["sys/ucontext.h"];
    const T: Target = Target::MacOSAarch64;
    const UC: &[(&str, usize)] = &[
        ("uc_onstack", 0),
        ("uc_sigmask", 4),
        ("uc_stack", 8),
        ("uc_link", 32),
        ("uc_mcsize", 40),
        ("uc_mcontext", 48),
    ];
    check(&[
        Layout {
            target: T,
            headers: H,
            ty: "ucontext_t",
            size: 56,
            align: 8,
            members: UC,
        },
        Layout {
            target: T,
            headers: &["#define _XOPEN_SOURCE 700", "sys/ucontext.h"],
            ty: "ucontext_t",
            size: 880,
            align: 16,
            members: &[("uc_mcontext", 48), ("__mcontext_data", 64)],
        },
        Layout {
            target: T,
            headers: H,
            ty: "struct __darwin_mcontext64",
            size: 816,
            align: 16,
            members: &[("__es", 0), ("__ss", 16), ("__ns", 288)],
        },
        Layout {
            target: T,
            headers: H,
            ty: "struct __darwin_arm_exception_state64",
            size: 16,
            align: 8,
            members: &[("__far", 0), ("__esr", 8), ("__exception", 12)],
        },
        Layout {
            target: T,
            headers: H,
            ty: "struct __darwin_arm_thread_state64",
            size: 272,
            align: 8,
            members: &[
                ("__x", 0),
                ("__fp", 232),
                ("__lr", 240),
                ("__sp", 248),
                ("__pc", 256),
                ("__cpsr", 264),
                ("__pad", 268),
            ],
        },
        Layout {
            target: T,
            headers: H,
            ty: "struct __darwin_arm_neon_state64",
            size: 528,
            align: 16,
            members: &[("__v", 0), ("__fpsr", 512), ("__fpcr", 516)],
        },
    ]);
    check_values(
        T,
        H,
        &[
            ("sizeof(mcontext_t)", 8),
            ("offsetof(struct __darwin_mcontext64, __ss.__pc)", 272),
        ],
    );
}

/// si_code values: glibc's are the codes of the kernel's
/// <asm-generic/siginfo.h>, the macOS SDK numbers its own, and Windows
/// declares none.
#[test]
fn si_code_values_follow_the_c_library() {
    const LINUX: &[(&str, usize)] = &[
        ("-(SI_ASYNCNL)", 60),
        ("-(SI_DETHREAD)", 7),
        ("-(SI_TKILL)", 6),
        ("-(SI_SIGIO)", 5),
        ("-(SI_ASYNCIO)", 4),
        ("-(SI_MESGQ)", 3),
        ("-(SI_TIMER)", 2),
        ("-(SI_QUEUE)", 1),
        ("SI_USER", 0),
        ("SI_KERNEL", 0x80),
        ("ILL_ILLOPC", 1),
        ("ILL_ILLOPN", 2),
        ("ILL_ILLADR", 3),
        ("ILL_ILLTRP", 4),
        ("ILL_PRVOPC", 5),
        ("ILL_PRVREG", 6),
        ("ILL_COPROC", 7),
        ("ILL_BADSTK", 8),
        ("ILL_BADIADDR", 9),
        ("FPE_INTDIV", 1),
        ("FPE_INTOVF", 2),
        ("FPE_FLTDIV", 3),
        ("FPE_FLTOVF", 4),
        ("FPE_FLTUND", 5),
        ("FPE_FLTRES", 6),
        ("FPE_FLTINV", 7),
        ("FPE_FLTSUB", 8),
        ("FPE_FLTUNK", 14),
        ("FPE_CONDTRAP", 15),
        ("SEGV_MAPERR", 1),
        ("SEGV_ACCERR", 2),
        ("SEGV_BNDERR", 3),
        ("SEGV_PKUERR", 4),
        ("SEGV_ACCADI", 5),
        ("SEGV_ADIDERR", 6),
        ("SEGV_ADIPERR", 7),
        ("SEGV_MTEAERR", 8),
        ("SEGV_MTESERR", 9),
        ("SEGV_CPERR", 10),
        ("BUS_ADRALN", 1),
        ("BUS_ADRERR", 2),
        ("BUS_OBJERR", 3),
        ("BUS_MCEERR_AR", 4),
        ("BUS_MCEERR_AO", 5),
        ("TRAP_BRKPT", 1),
        ("TRAP_TRACE", 2),
        ("TRAP_BRANCH", 3),
        ("TRAP_HWBKPT", 4),
        ("TRAP_UNK", 5),
        ("TRAP_PERF", 6),
        ("CLD_EXITED", 1),
        ("CLD_KILLED", 2),
        ("CLD_DUMPED", 3),
        ("CLD_TRAPPED", 4),
        ("CLD_STOPPED", 5),
        ("CLD_CONTINUED", 6),
        ("POLL_IN", 1),
        ("POLL_OUT", 2),
        ("POLL_MSG", 3),
        ("POLL_ERR", 4),
        ("POLL_PRI", 5),
        ("POLL_HUP", 6),
        ("SYS_SECCOMP", 1),
        ("SYS_USER_DISPATCH", 2),
    ];
    const MACOS: &[(&str, usize)] = &[
        ("ILL_NOOP", 0),
        ("ILL_ILLOPC", 1),
        ("ILL_ILLTRP", 2),
        ("ILL_PRVOPC", 3),
        ("ILL_ILLOPN", 4),
        ("ILL_ILLADR", 5),
        ("ILL_PRVREG", 6),
        ("ILL_COPROC", 7),
        ("ILL_BADSTK", 8),
        ("FPE_NOOP", 0),
        ("FPE_FLTDIV", 1),
        ("FPE_FLTOVF", 2),
        ("FPE_FLTUND", 3),
        ("FPE_FLTRES", 4),
        ("FPE_FLTINV", 5),
        ("FPE_FLTSUB", 6),
        ("FPE_INTDIV", 7),
        ("FPE_INTOVF", 8),
        ("SEGV_NOOP", 0),
        ("SEGV_MAPERR", 1),
        ("SEGV_ACCERR", 2),
        ("BUS_NOOP", 0),
        ("BUS_ADRALN", 1),
        ("BUS_ADRERR", 2),
        ("BUS_OBJERR", 3),
        ("TRAP_BRKPT", 1),
        ("TRAP_TRACE", 2),
        ("CLD_NOOP", 0),
        ("CLD_EXITED", 1),
        ("CLD_KILLED", 2),
        ("CLD_DUMPED", 3),
        ("CLD_TRAPPED", 4),
        ("CLD_STOPPED", 5),
        ("CLD_CONTINUED", 6),
        ("POLL_IN", 1),
        ("POLL_OUT", 2),
        ("POLL_MSG", 3),
        ("POLL_ERR", 4),
        ("POLL_PRI", 5),
        ("POLL_HUP", 6),
        ("SI_USER", 0x10001),
        ("SI_QUEUE", 0x10002),
        ("SI_TIMER", 0x10003),
        ("SI_ASYNCIO", 0x10004),
        ("SI_MESGQ", 0x10005),
    ];
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        check_values(target, &["#define _GNU_SOURCE", "signal.h"], LINUX);
        // glibc's visibility: SEGV_BNDERR with the POSIX set, the SIGTRAP
        // codes for XSI and GNU sources, SYS_SECCOMP for GNU sources only.
        check_values(
            target,
            &[
                "signal.h",
                "#if defined(SYS_SECCOMP) || defined(TRAP_BRKPT)",
                "#error a GNU or XSI code is declared without its feature macro",
                "#endif",
            ],
            &[("SEGV_BNDERR", 3)],
        );
        check_values(
            target,
            &[
                "#define _XOPEN_SOURCE 700",
                "signal.h",
                "#ifdef SYS_SECCOMP",
                "#error SYS_SECCOMP is declared for an XSI source",
                "#endif",
            ],
            &[("TRAP_BRKPT", 1), ("SEGV_BNDERR", 3)],
        );
        check_values(
            target,
            &["#define _GNU_SOURCE", "signal.h"],
            &[("SYS_SECCOMP", 1), ("TRAP_BRKPT", 1), ("SEGV_BNDERR", 3)],
        );
    }
    check_values(Target::MacOSAarch64, &["signal.h"], MACOS);
    check_values(
        Target::WindowsX64,
        &[
            "signal.h",
            "#if defined(SI_USER) || defined(FPE_INTDIV) || defined(SEGV_MAPERR)",
            "#error si_code values are declared",
            "#endif",
        ],
        &[("sizeof(int)", 4)],
    );
}

#[test]
fn a_mismatched_layout_is_rejected() {
    let l = Layout {
        target: Target::LinuxX64,
        headers: &["sys/epoll.h"],
        ty: "struct epoll_event",
        size: 16,
        align: 8,
        members: &[("data", 8)],
    };
    assert!(compile(&source(&l), l.target).is_err());
}

/// The Windows SDK's base types and handles as `<windows.h>` spells them:
/// `DWORD` is `unsigned long`, the string pointers are const-correct, and
/// under `STRICT` each handle points at a struct of its own. The PE image
/// records take winnt.h's packing.
/// MSVC's name for XCR0's `_xgetbv` index.
#[cfg(feature = "inline-asm")]
#[test]
fn immintrin_h_names_the_xcr0_index() {
    for target in [Target::LinuxX64, Target::WindowsX64] {
        check_values(
            target,
            &["immintrin.h"],
            &[("_XCR_XFEATURE_ENABLED_MASK", 0)],
        );
    }
}

/// winnt.h's reasons a DLL entry point or a TLS callback is called for.
#[cfg(feature = "inline-asm")]
#[test]
fn windows_h_names_the_dll_entry_reasons() {
    for target in [Target::WindowsX64, Target::WindowsAarch64] {
        check_values(
            target,
            &["windows.h"],
            &[
                ("DLL_PROCESS_DETACH".to_string(), 0),
                ("DLL_PROCESS_ATTACH".to_string(), 1),
                ("DLL_THREAD_ATTACH".to_string(), 2),
                ("DLL_THREAD_DETACH".to_string(), 3),
                ("DLL_PROCESS_VERIFIER".to_string(), 4),
            ],
        );
    }
}

#[cfg(feature = "inline-asm")]
#[test]
fn windows_h_spells_the_sdk_types() {
    const H: &[&str] = &["windows.h"];
    let same =
        |ty: &str, spelled: &str| (format!("_Generic(({ty})0, {spelled}: 1, default: 0)"), 1);
    let size = |expr: &str, n: usize| (expr.to_string(), n);
    for target in [Target::WindowsX64, Target::WindowsAarch64] {
        check_values(
            target,
            H,
            &[
                same("DWORD", "unsigned long"),
                same("LONG", "long"),
                same("ULONG", "unsigned long"),
                same("HRESULT", "long"),
                same("NTSTATUS", "long"),
                same("LSTATUS", "long"),
                same("REGSAM", "unsigned long"),
                same("BOOL", "int"),
                same("UINT", "unsigned int"),
                same("WCHAR", "wchar_t"),
                same("LPDWORD", "unsigned long *"),
                same("LPCSTR", "const char *"),
                same("LPCWSTR", "const wchar_t *"),
                same("LPCVOID", "const void *"),
                same("SIZE_T", "unsigned long long"),
                same("LPARAM", "long long"),
                same("WPARAM", "unsigned long long"),
                same("HANDLE", "void *"),
                same("HMODULE", "struct HINSTANCE__ *"),
                same("HINSTANCE", "struct HINSTANCE__ *"),
                same("HWND", "struct HWND__ *"),
                same("HDC", "struct HDC__ *"),
                same("HKEY", "struct HKEY__ *"),
                same("HCURSOR", "struct HICON__ *"),
                same("HGDIOBJ", "void *"),
                same("HGLOBAL", "void *"),
                same("HCRYPTPROV", "unsigned long long"),
                same("LPSECURITY_ATTRIBUTES", "struct _SECURITY_ATTRIBUTES *"),
                same("LPOVERLAPPED", "struct _OVERLAPPED *"),
                same("LPTHREAD_START_ROUTINE", "unsigned long (*)(void *)"),
                same("FARPROC", "long long (*)()"),
                size("sizeof(struct HINSTANCE__)", 4),
                size("sizeof(IMAGE_DOS_HEADER)", 64),
                size("sizeof(IMAGE_FILE_HEADER)", 20),
                size("sizeof(IMAGE_OPTIONAL_HEADER64)", 240),
                size("sizeof(IMAGE_NT_HEADERS64)", 264),
                size("sizeof(IMAGE_SECTION_HEADER)", 40),
                size("sizeof(IMAGE_IMPORT_DESCRIPTOR)", 20),
                size("sizeof(IMAGE_THUNK_DATA64)", 8),
                size("sizeof(IMAGE_BASE_RELOCATION)", 8),
                size("sizeof(IMAGE_RESOURCE_DIRECTORY_ENTRY)", 8),
                size("sizeof(IMAGE_TLS_DIRECTORY64)", 40),
                size("offsetof(IMAGE_NT_HEADERS64, OptionalHeader)", 24),
                size("offsetof(IMAGE_OPTIONAL_HEADER64, ImageBase)", 24),
                size("offsetof(IMAGE_OPTIONAL_HEADER64, DataDirectory)", 112),
                size("IMAGE_NT_SIGNATURE", 0x4550),
                size("sizeof(OVERLAPPED)", 32),
                size("offsetof(OVERLAPPED, OffsetHigh)", 20),
                size("offsetof(OVERLAPPED, hEvent)", 24),
                size("sizeof(SYSTEM_INFO)", 48),
                size("offsetof(SYSTEM_INFO, wProcessorArchitecture)", 0),
                size("offsetof(SYSTEM_INFO, dwPageSize)", 4),
                size("sizeof(INPUT_RECORD)", 20),
                size("sizeof(CHAR_INFO)", 4),
                size("sizeof(STARTUPINFOA)", 104),
                size("sizeof(CRITICAL_SECTION)", 40),
                size("sizeof(REASON_CONTEXT)", 32),
            ],
        );
    }
    check_values(
        Target::WindowsX64,
        H,
        &[
            ("sizeof(RUNTIME_FUNCTION)", 12),
            ("offsetof(RUNTIME_FUNCTION, UnwindData)", 8),
        ],
    );
    check_values(
        Target::WindowsAarch64,
        H,
        &[
            ("sizeof(RUNTIME_FUNCTION)", 8),
            ("offsetof(RUNTIME_FUNCTION, UnwindData)", 4),
        ],
    );
}

/// `CONTEXT` is winnt.h's thread state of each architecture: the x64 record
/// at 1232 bytes with `Rip` at 248 and the XMM save area at 256, the AArch64
/// record at 912 bytes with `Fp`, `Lr`, `Sp`, `Pc` and the NEON block. Both
/// are 16-byte aligned, the tag is `_CONTEXT` on each, `ARM64_NT_CONTEXT`
/// is declared on both, and `EXCEPTION_POINTERS` points at the record.
#[cfg(feature = "inline-asm")]
#[test]
fn windows_h_context_follows_the_sdk() {
    const H: &[&str] = &["windows.h"];
    for target in [Target::WindowsX64, Target::WindowsAarch64] {
        check_values(
            target,
            H,
            &[
                ("_Alignof(CONTEXT)", 16),
                ("sizeof(M128A)", 16),
                ("_Alignof(M128A)", 16),
                ("sizeof(XSAVE_FORMAT)", 512),
                ("sizeof(ARM64_NT_NEON128)", 16),
                ("sizeof(ARM64_NT_CONTEXT)", 912),
                ("offsetof(ARM64_NT_CONTEXT, Pc)", 264),
                (
                    "_Generic((CONTEXT *)0, struct _CONTEXT *: 1, default: 0)",
                    1,
                ),
                ("sizeof(EXCEPTION_RECORD)", 152),
                ("offsetof(EXCEPTION_RECORD, ExceptionInformation)", 32),
                ("sizeof(EXCEPTION_POINTERS)", 16),
                (
                    "_Generic(((EXCEPTION_POINTERS *)0)->ContextRecord, CONTEXT *: 1, default: 0)",
                    1,
                ),
                ("EXCEPTION_BREAKPOINT == 0x80000003", 1),
                ("EXCEPTION_SINGLE_STEP == 0x80000004", 1),
                ("EXCEPTION_ACCESS_VIOLATION == 0xC0000005", 1),
                ("EXCEPTION_STACK_OVERFLOW == 0xC00000FD", 1),
                ("EXCEPTION_MAXIMUM_PARAMETERS", 15),
            ],
        );
    }
    check_values(
        Target::WindowsX64,
        H,
        &[
            ("sizeof(CONTEXT)", 1232),
            ("offsetof(CONTEXT, ContextFlags)", 48),
            ("offsetof(CONTEXT, SegCs)", 56),
            ("offsetof(CONTEXT, EFlags)", 68),
            ("offsetof(CONTEXT, Dr0)", 72),
            ("offsetof(CONTEXT, Rax)", 120),
            ("offsetof(CONTEXT, Rsp)", 152),
            ("offsetof(CONTEXT, Rbp)", 160),
            ("offsetof(CONTEXT, R15)", 240),
            ("offsetof(CONTEXT, Rip)", 248),
            ("offsetof(CONTEXT, FltSave)", 256),
            ("offsetof(CONTEXT, Xmm0)", 416),
            ("offsetof(CONTEXT, Xmm15)", 656),
            ("offsetof(CONTEXT, VectorRegister)", 768),
            ("offsetof(CONTEXT, VectorControl)", 1184),
            ("offsetof(CONTEXT, LastExceptionFromRip)", 1224),
            ("CONTEXT_FULL == 0x10000B", 1),
            ("CONTEXT_ALL == 0x10001F", 1),
        ],
    );
    check_values(
        Target::WindowsAarch64,
        H,
        &[
            ("sizeof(CONTEXT)", 912),
            ("offsetof(CONTEXT, Cpsr)", 4),
            ("offsetof(CONTEXT, X0)", 8),
            ("offsetof(CONTEXT, X)", 8),
            ("offsetof(CONTEXT, X28)", 232),
            ("offsetof(CONTEXT, Fp)", 240),
            ("offsetof(CONTEXT, Lr)", 248),
            ("offsetof(CONTEXT, Sp)", 256),
            ("offsetof(CONTEXT, Pc)", 264),
            ("offsetof(CONTEXT, V)", 272),
            ("offsetof(CONTEXT, Fpcr)", 784),
            ("offsetof(CONTEXT, Fpsr)", 788),
            ("offsetof(CONTEXT, Bcr)", 792),
            ("offsetof(CONTEXT, Bvr)", 824),
            ("offsetof(CONTEXT, Wcr)", 888),
            ("offsetof(CONTEXT, Wvr)", 896),
            ("CONTEXT_FULL == 0x400007", 1),
            ("CONTEXT_ALL == 0x40001F", 1),
        ],
    );
}

/// `MONITOR_DPI_TYPE` and its enumerators belong to `<shellscalingapi.h>`,
/// as in the SDK, so a unit that defines them after `<windows.h>` -- the
/// SDK header's own shape -- compiles.
#[cfg(feature = "inline-asm")]
#[test]
fn windows_h_leaves_the_dpi_enums_to_shellscalingapi_h() {
    let src = "#include <windows.h>\n\
               typedef enum MONITOR_DPI_TYPE { MDT_EFFECTIVE_DPI = 0 } MONITOR_DPI_TYPE;\n\
               int dpi(MONITOR_DPI_TYPE t) { return t == MDT_EFFECTIVE_DPI; }\n";
    for target in [Target::WindowsX64, Target::WindowsAarch64] {
        if let Err(err) = compile(src, target) {
            panic!("{}: {err}", target.id_str());
        }
    }
}

/// winnt.h's spin-wait hint, `YieldProcessor()`, is `_mm_pause` on x64 and
/// `__yield` on arm64, and `NtCurrentTeb()` reads gs:0x30 and x18, as the
/// SDK defines them.
#[cfg(feature = "inline-asm")]
#[test]
fn windows_h_defines_yield_processor_and_nt_current_teb() {
    let src = "#include <windows.h>\n#include <fibersapi.h>\n\
               void spin(volatile long *f) { while (!*f) YieldProcessor(); }\n\
               void *teb(void) { return NtCurrentTeb(); }\n";
    for target in [Target::WindowsX64, Target::WindowsAarch64] {
        if let Err(err) = compile(src, target) {
            panic!("{}: {err}", target.id_str());
        }
    }
}

/// `<stdint.h>` gives each target its platform's types: glibc's `long` for
/// `int64_t`, `intptr_t`, `intmax_t` and the fastest 16- and 32-bit types on
/// LP64 Linux; Apple's `long long`, `long`, `long`, `short` and `int`; and
/// Windows' `long long` for the first three and `int` for the last two. The
/// least- and fastest-width 64-bit types, the constant macros and the limits
/// take the same types, and the `<inttypes.h>` conversions the same length
/// modifier: `PRId64` is "ld" under glibc and "lld" elsewhere.
#[test]
fn stdint_types_are_the_platforms() {
    const LINUX: [&str; 5] = ["long", "long", "long", "long", "long"];
    const APPLE: [&str; 5] = ["long long", "long", "long", "short", "int"];
    const WINDOWS: [&str; 5] = ["long long", "long long", "long long", "int", "int"];
    const WASM: [&str; 5] = ["long long", "long", "long long", "short", "int"];
    const WASI: [&str; 5] = ["long long", "long", "long long", "int", "int"];
    for (target, [i64_ty, ptr_ty, max_ty, f16_ty, f32_ty]) in [
        (Target::LinuxX64, LINUX),
        (Target::LinuxAarch64, LINUX),
        (Target::MacOSAarch64, APPLE),
        (Target::WindowsX64, WINDOWS),
        (Target::WindowsAarch64, WINDOWS),
        (Target::Wasm32, WASM),
        (Target::Wasm64, WASM),
        (Target::Wasm32Wasi, WASI),
        (Target::Wasm64Wasi, WASI),
    ] {
        // A conversion string's size: length modifier, conversion, terminator.
        let len = |ty: &str| match ty {
            "int" => 2,
            "long long" => 4,
            _ => 3,
        };
        let (n64, nptr, nmax, n16, n32) = (
            len(i64_ty),
            len(ptr_ty),
            len(max_ty),
            len(f16_ty),
            len(f32_ty),
        );
        let src = format!(
            "#include <stdint.h>\n\
             #include <stddef.h>\n\
             #define IS(e, T) _Generic((e), T: 1, default: 0)\n\
             #define BOTH(t, T) (IS((t)0, T) && IS((u##t)0, unsigned T))\n\
             _Static_assert(BOTH(int64_t, {i64_ty}) && BOTH(int_least64_t, {i64_ty}), \"int64_t\");\n\
             _Static_assert(BOTH(int_fast64_t, {i64_ty}), \"int_fast64_t\");\n\
             _Static_assert(BOTH(intptr_t, {ptr_ty}) && BOTH(intmax_t, {max_ty}), \"intptr_t\");\n\
             _Static_assert(BOTH(int_fast16_t, {f16_ty}) && BOTH(int_fast32_t, {f32_ty}), \"fast\");\n\
             _Static_assert(IS(INT64_C(1), {i64_ty}) && IS(UINT64_C(1), unsigned {i64_ty}), \"INT64_C\");\n\
             _Static_assert(IS(INTMAX_C(1), {max_ty}) && IS(UINTMAX_C(1), unsigned {max_ty}), \"INTMAX_C\");\n\
             _Static_assert(IS(INT64_MIN, {i64_ty}) && IS(UINT64_MAX, unsigned {i64_ty}), \"INT64 limits\");\n\
             _Static_assert(IS(INTPTR_MAX, {ptr_ty}) && IS(UINTPTR_MAX, unsigned {ptr_ty}), \"INTPTR limits\");\n\
             _Static_assert(IS(INTMAX_MIN, {max_ty}) && IS(UINTMAX_MAX, unsigned {max_ty}), \"INTMAX limits\");\n\
             _Static_assert(IS(SIZE_MAX, size_t) && IS(PTRDIFF_MIN, ptrdiff_t), \"size limits\");\n\
             _Static_assert(IS(UINT32_MAX, unsigned), \"UINT32_MAX\");\n\
             _Static_assert(INT64_MAX == 0x7fffffffffffffff && UINT64_MAX + 1 == 0, \"values\");\n\
             _Static_assert(INT64_MIN < 0 && INTMAX_MIN < 0 && PTRDIFF_MIN < 0, \"minima\");\n\
             _Static_assert(INT_FAST16_MAX == (int_fast16_t)(UINT_FAST16_MAX >> 1), \"fast16 max\");\n\
             _Static_assert(INT_FAST32_MAX == (int_fast32_t)(UINT_FAST32_MAX >> 1), \"fast32 max\");\n\
             _Static_assert(INT_FAST16_MIN == -INT_FAST16_MAX - 1, \"fast16 min\");\n\
             _Static_assert((uint_fast16_t)-1 == UINT_FAST16_MAX, \"fast16 umax\");\n\
             _Static_assert((uint_fast32_t)-1 == UINT_FAST32_MAX, \"fast32 umax\");\n\
             #if !defined(__wasm__) || defined(__wasi__)\n\
             #include <inttypes.h>\n\
             static const char d64[] = PRId64, x64[] = PRIx64, s64[] = SCNu64;\n\
             static const char dmax[] = PRIdMAX, smax[] = SCNxMAX, uptr[] = PRIuPTR;\n\
             static const char df16[] = PRIdFAST16, sf16[] = SCNuFAST16;\n\
             static const char xf32[] = PRIxFAST32, sf32[] = SCNdFAST32;\n\
             _Static_assert(sizeof d64 == {n64} && sizeof x64 == {n64} && sizeof s64 == {n64}, \"64\");\n\
             _Static_assert(sizeof dmax == {nmax} && sizeof smax == {nmax}, \"MAX\");\n\
             _Static_assert(sizeof uptr == {nptr}, \"PTR\");\n\
             _Static_assert(sizeof df16 == {n16} && sizeof sf16 == {n16}, \"FAST16\");\n\
             _Static_assert(sizeof xf32 == {n32} && sizeof sf32 == {n32}, \"FAST32\");\n\
             #endif\n"
        );
        if let Err(err) = compile(&src, target) {
            panic!("{}: {err}", target.id_str());
        }
    }
}

/// The mutex types pthread_mutexattr_settype takes are the platform C
/// library's numbers: glibc's RECURSIVE is 1 and ERRORCHECK 2, Darwin's
/// the reverse. Darwin's values on Linux made a recursive mutex an
/// error-checking one there.
#[test]
fn mutex_types_take_the_platform_values() {
    for (target, recursive, errorcheck) in [
        (Target::LinuxX64, 1, 2),
        (Target::LinuxAarch64, 1, 2),
        (Target::MacOSAarch64, 2, 1),
    ] {
        let src = format!(
            "#include <pthread.h>\n\
             _Static_assert(PTHREAD_MUTEX_RECURSIVE == {recursive}, \"recursive\");\n\
             _Static_assert(PTHREAD_MUTEX_ERRORCHECK == {errorcheck}, \"errorcheck\");\n\
             _Static_assert(PTHREAD_MUTEX_NORMAL == 0 && PTHREAD_MUTEX_DEFAULT == 0, \"normal\");\n\
             int main(void) {{ return 0; }}\n"
        );
        if let Err(err) = compile(&src, target) {
            panic!("{}: {err}", target.id_str());
        }
    }
}

/// POSIX leaves the type of `pthread_t` open, and each platform's C
/// library fixes it: glibc's is `unsigned long`, Darwin's a pointer to
/// `struct _opaque_pthread_t`.
#[test]
fn pthread_t_is_the_platforms() {
    for (target, ty) in [
        (Target::LinuxX64, "unsigned long"),
        (Target::LinuxAarch64, "unsigned long"),
        (Target::MacOSAarch64, "struct _opaque_pthread_t *"),
    ] {
        let src = format!(
            "#include <pthread.h>\n\
             _Static_assert(_Generic((pthread_t)0, {ty}: 1, default: 0), \"pthread_t\");\n\
             _Static_assert(_Generic(pthread_self(), {ty}: 1, default: 0), \"pthread_self\");\n\
             int main(void) {{ return 0; }}\n"
        );
        if let Err(err) = compile(&src, target) {
            panic!("{}: {err}", target.id_str());
        }
    }
}

/// POSIX gives the mutex, condition-variable and attribute functions of
/// `<pthread.h>` pointers to their own object types, and `bind`, `connect`
/// and `accept` a `struct sockaddr` and a `socklen_t` length. A program
/// may repeat each POSIX prototype after the bundled headers on every
/// POSIX target with no diagnostic (C99 6.7p4); a declaration of another
/// type is a conflicting-types error.
#[test]
fn thread_and_socket_interfaces_take_the_posix_types() {
    use crate::c5::Compiler;
    let src = "#include <pthread.h>\n\
               #include <sys/socket.h>\n\
               int pthread_mutex_init(pthread_mutex_t *restrict, const pthread_mutexattr_t *restrict);\n\
               int pthread_mutex_lock(pthread_mutex_t *);\n\
               int pthread_mutex_trylock(pthread_mutex_t *);\n\
               int pthread_mutex_unlock(pthread_mutex_t *);\n\
               int pthread_mutex_destroy(pthread_mutex_t *);\n\
               int pthread_mutexattr_init(pthread_mutexattr_t *);\n\
               int pthread_mutexattr_settype(pthread_mutexattr_t *, int);\n\
               int pthread_mutexattr_destroy(pthread_mutexattr_t *);\n\
               int pthread_cond_init(pthread_cond_t *restrict, const pthread_condattr_t *restrict);\n\
               int pthread_cond_destroy(pthread_cond_t *);\n\
               int pthread_cond_wait(pthread_cond_t *restrict, pthread_mutex_t *restrict);\n\
               int pthread_cond_timedwait(pthread_cond_t *restrict, pthread_mutex_t *restrict,\n\
                                          const struct timespec *restrict);\n\
               int pthread_cond_signal(pthread_cond_t *);\n\
               int pthread_cond_broadcast(pthread_cond_t *);\n\
               int pthread_attr_init(pthread_attr_t *);\n\
               int pthread_attr_destroy(pthread_attr_t *);\n\
               int pthread_attr_setdetachstate(pthread_attr_t *, int);\n\
               int pthread_attr_setstacksize(pthread_attr_t *, size_t);\n\
               int pthread_attr_setscope(pthread_attr_t *, int);\n\
               int pthread_attr_setschedpolicy(pthread_attr_t *, int);\n\
               int pthread_attr_setschedparam(pthread_attr_t *restrict, const struct sched_param *restrict);\n\
               int pthread_attr_getschedparam(const pthread_attr_t *restrict, struct sched_param *restrict);\n\
               int pthread_attr_getguardsize(const pthread_attr_t *restrict, size_t *restrict);\n\
               int pthread_attr_getstack(const pthread_attr_t *restrict, void **restrict, size_t *restrict);\n\
               int pthread_attr_setinheritsched(pthread_attr_t *, int);\n\
               int bind(int, const struct sockaddr *, socklen_t);\n\
               int connect(int, const struct sockaddr *, socklen_t);\n\
               int accept(int, struct sockaddr *restrict, socklen_t *restrict);\n\
               int setsockopt(int, int, int, const void *, socklen_t);\n\
               int getsockopt(int, int, int, void *restrict, socklen_t *restrict);\n\
               ssize_t recv(int, void *, size_t, int);\n\
               ssize_t send(int, const void *, size_t, int);\n\
               ssize_t recvfrom(int, void *restrict, size_t, int, struct sockaddr *restrict,\n\
                                socklen_t *restrict);\n\
               ssize_t sendto(int, const void *, size_t, int, const struct sockaddr *, socklen_t);\n\
               #ifdef __linux__\n\
               int pthread_getattr_np(pthread_t, pthread_attr_t *);\n\
               int pthread_getcpuclockid(pthread_t, clockid_t *);\n\
               int pthread_condattr_setclock(pthread_condattr_t *, clockid_t);\n\
               int pthread_setaffinity_np(pthread_t, size_t, const cpu_set_t *);\n\
               int pthread_getaffinity_np(pthread_t, size_t, cpu_set_t *);\n\
               #endif\n";
    for target in [Target::LinuxX64, Target::LinuxAarch64, Target::MacOSAarch64] {
        let opts = CompileOptions::default().with_no_entry_point(true);
        let program = Compiler::with_options(src.to_string(), target, opts)
            .compile()
            .unwrap_or_else(|e| panic!("{}: {e}", target.id_str()));
        assert!(
            program.warnings.is_empty(),
            "{}: {:?}",
            target.id_str(),
            program.warnings
        );
    }
}

/// POSIX's memory-mapping and thread-specific interfaces traffic in
/// `void *`: `mmap` and `mremap` return one, `pthread_getspecific` too, and
/// the address, value and start-routine parameters take one, so their
/// results convert to any object pointer without a cast.
#[test]
fn memory_and_thread_interfaces_use_void_pointers() {
    for target in [Target::LinuxX64, Target::LinuxAarch64, Target::MacOSAarch64] {
        let mremap = if target == Target::MacOSAarch64 {
            ""
        } else {
            "_Static_assert(IS(mremap(0, 0, 0, 0), void *), \"mremap\");\n"
        };
        let src = format!(
            "#include <sys/mman.h>\n\
             #include <pthread.h>\n\
             #define IS(e, T) _Generic((e), T: 1, default: 0)\n\
             struct page {{ char b[64]; }};\n\
             static void *worker(void *arg) {{ return arg; }}\n\
             int f(pthread_key_t k, struct page *pg) {{\n\
             _Static_assert(IS(mmap(0, 0, 0, 0, -1, 0), void *), \"mmap\");\n\
             {mremap}\
             _Static_assert(IS(pthread_getspecific(k), void *), \"pthread_getspecific\");\n\
             struct page *p = mmap(0, sizeof *p, PROT_READ, MAP_PRIVATE | MAP_ANON, -1, 0);\n\
             struct page *q = pthread_getspecific(k);\n\
             pthread_t t;\n\
             void *ret;\n\
             pthread_setspecific(k, pg);\n\
             pthread_create(&t, 0, worker, pg);\n\
             pthread_join(t, &ret);\n\
             return munmap(p, sizeof *p) + (q == ret);\n\
             }}\n"
        );
        if let Err(err) = compile(&src, target) {
            panic!("{}: {err}", target.id_str());
        }
    }
}

/// The records of the POSIX.1-2008 and XSI headers each C library ships:
/// glibc's <utmpx.h> record with the 32-bit session and time words on
/// x86-64 and the generic one on aarch64, the SDK's with the user name
/// first, and wordexp_t, ENTRY, the catalog handle and ndbm's datum and
/// DBM, as gcc 16 and Apple clang 21 lay them out.
#[test]
fn xsi_records_follow_each_c_library() {
    const U: &[&str] = &["utmpx.h"];
    const T: &str = "struct utmpx";
    const X64: &[(&str, usize)] = &[
        ("ut_type", 0),
        ("ut_pid", 4),
        ("ut_line", 8),
        ("ut_id", 40),
        ("ut_user", 44),
        ("ut_host", 76),
        ("ut_session", 336),
        ("ut_tv", 340),
        ("ut_addr_v6", 348),
    ];
    const A64: &[(&str, usize)] = &[
        ("ut_type", 0),
        ("ut_pid", 4),
        ("ut_line", 8),
        ("ut_id", 40),
        ("ut_user", 44),
        ("ut_host", 76),
        ("ut_session", 336),
        ("ut_tv", 344),
        ("ut_addr_v6", 360),
    ];
    check(&[
        Layout {
            target: Target::LinuxX64,
            headers: U,
            ty: T,
            size: 384,
            align: 4,
            members: X64,
        },
        Layout {
            target: Target::LinuxAarch64,
            headers: U,
            ty: T,
            size: 400,
            align: 8,
            members: A64,
        },
        Layout {
            target: Target::MacOSAarch64,
            headers: U,
            ty: T,
            size: 640,
            align: 8,
            members: &[
                ("ut_user", 0),
                ("ut_id", 256),
                ("ut_line", 260),
                ("ut_pid", 292),
                ("ut_type", 296),
                ("ut_tv", 304),
                ("ut_host", 320),
                ("ut_pad", 576),
            ],
        },
    ]);
    for target in [Target::LinuxX64, Target::LinuxAarch64, Target::MacOSAarch64] {
        check(&[
            Layout {
                target,
                headers: &["wordexp.h"],
                ty: "wordexp_t",
                size: 24,
                align: 8,
                members: &[("we_wordc", 0), ("we_wordv", 8), ("we_offs", 16)],
            },
            Layout {
                target,
                headers: &["search.h"],
                ty: "ENTRY",
                size: 16,
                align: 8,
                members: &[("key", 0), ("data", 8)],
            },
        ]);
        check_values(
            target,
            &["nl_types.h"],
            &[("sizeof(nl_catd)", 8), ("sizeof(nl_item)", 4)],
        );
    }
    check(&[Layout {
        target: Target::MacOSAarch64,
        headers: &["ndbm.h"],
        ty: "datum",
        size: 16,
        align: 8,
        members: &[("dptr", 0), ("dsize", 8)],
    }]);
    check_values(
        Target::MacOSAarch64,
        &["ndbm.h"],
        &[("sizeof(DBM)", 68), ("_Alignof(DBM)", 1)],
    );
}

/// msvc_compat.h leaves `__declspec` to the compiler, so the alignment a
/// declaration asks for survives the header, as in MSVC's `M128A`.
#[test]
fn msvc_compat_keeps_the_declspec_alignment() {
    let src = "#include <msvc_compat.h>\n#include <stddef.h>\n\
               typedef struct __declspec(align(16)) { unsigned long long lo; long long hi; } m128a;\n\
               struct ctx { char c; m128a x; };\n\
               _Static_assert(_Alignof(m128a) == 16, \"align(16)\");\n\
               _Static_assert(offsetof(struct ctx, x) == 16, \"member offset\");\n";
    for target in [Target::WindowsX64, Target::WindowsAarch64] {
        compile(src, target).unwrap_or_else(|e| panic!("{target:?}: {e}"));
    }
}

/// msvc_compat.h presents MSVC under its default /Ze, so `_MSC_EXTENSIONS`
/// is defined beside `_MSC_VER`, as cl and clang-cl define it. A header that
/// names its unions only without it and completes a type only with it then
/// compiles, each member reached directly; off Windows the header is a no-op.
#[test]
fn msvc_compat_defines_ms_extensions() {
    let src = "#include <msvc_compat.h>\n\
        #if !defined(_MSC_EXTENSIONS)\n#define ANON u\n#else\n#define ANON\n#endif\n\
        #ifdef _MSC_EXTENSIONS\n\
        struct tagged { unsigned short kind;\n\
          union { union { int i; double d; } ANON; char pad[16]; }; };\n\
        #else\nstruct tagged;\n#endif\n\
        typedef union { struct { unsigned lo; int hi; } ANON; long long all; } split;\n\
        int pick(unsigned n, struct tagged t[]) { return t[n].i + t[n].kind; }\n\
        unsigned low(split s) { return s.lo; }\n\
        _Static_assert(sizeof(struct tagged) == 24, \"tagged\");\n";
    for target in [Target::WindowsX64, Target::WindowsAarch64] {
        compile(src, target).unwrap_or_else(|e| panic!("{target:?}: {e}"));
    }
    let off = "#include <msvc_compat.h>\n#if defined(_MSC_EXTENSIONS)\n#error on\n#endif\n";
    for target in [Target::LinuxX64, Target::MacOSAarch64] {
        compile(off, target).unwrap_or_else(|e| panic!("{target:?}: {e}"));
    }
}

/// `RAND_MAX`, `clock_t` and `CLOCKS_PER_SEC` are the C library's: msvcrt's
/// 15-bit `rand` and 32-bit millisecond `clock` on Windows, glibc's and
/// Darwin's 31-bit `rand` and microsecond `clock` elsewhere, Darwin's
/// `clock_t` unsigned.
#[test]
fn rand_and_clock_constants_are_the_c_librarys() {
    for (target, rand_max, clock_bytes, per_sec, unsigned) in [
        (Target::LinuxX64, 0x7FFF_FFFF, 8, 1_000_000, 0),
        (Target::LinuxAarch64, 0x7FFF_FFFF, 8, 1_000_000, 0),
        (Target::MacOSAarch64, 0x7FFF_FFFF, 8, 1_000_000, 1),
        (Target::WindowsX64, 0x7FFF, 4, 1000, 0),
        (Target::WindowsAarch64, 0x7FFF, 4, 1000, 0),
    ] {
        let src = alloc::format!(
            "#include <stdlib.h>\n#include <time.h>\n\
             _Static_assert(RAND_MAX == {rand_max}, \"RAND_MAX\");\n\
             _Static_assert(sizeof(clock_t) == {clock_bytes}, \"clock_t\");\n\
             _Static_assert(CLOCKS_PER_SEC == {per_sec}, \"CLOCKS_PER_SEC\");\n\
             _Static_assert(((clock_t)-1 > 0) == {unsigned}, \"signedness\");\n"
        );
        if let Err(err) = compile(&src, target) {
            panic!("{}: {err}", target.id_str());
        }
    }
}
