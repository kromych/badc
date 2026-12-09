//! End-to-end smoke tests for the multi-translation-unit
//! linker, exercised through the actual badc binary. Each
//! test writes two or more `.c` files to a per-test temp
//! directory, drives the binary through `-c` and through
//! `--ar` + `-L`/`-l`, and confirms the produced native
//! executable runs and returns the expected exit status.
//!
//! Tests that exec the produced binary are gated on the host
//! target matching what's being emitted: linux-{aarch64,x86_64}
//! runs an ELF directly; macos-aarch64 runs a Mach-O directly;
//! windows-{aarch64,x86_64} runs natively on a matching Windows
//! host, and via wine on a matching Linux host when
//! `BADC_RUN_WINE=1` is set.

use std::path::{Path, PathBuf};
use std::process::Command;

mod common;
use common::TempDir;

fn badc() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_badc"))
}

fn tempdir(name: &str) -> TempDir {
    TempDir::new(&format!("badc-linker-test-{name}"))
}

fn write_source(dir: &Path, name: &str, body: &str) -> PathBuf {
    let p = dir.join(name);
    std::fs::write(&p, body).expect("write source");
    p
}

/// `asm` with each of `names` spelled as the host's assembly spells a C
/// symbol: Mach-O names one with a leading underscore.
fn host_c_symbols(asm: &str, names: &[&str]) -> String {
    if !cfg!(target_vendor = "apple") {
        return asm.to_string();
    }
    let ident = |c: char| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '$');
    let mut out = String::with_capacity(asm.len());
    let mut rest = asm;
    while let Some(start) = rest.find(ident) {
        out.push_str(&rest[..start]);
        let len = rest[start..]
            .find(|c| !ident(c))
            .unwrap_or(rest.len() - start);
        let token = &rest[start..start + len];
        if names.contains(&token) {
            out.push('_');
        }
        out.push_str(token);
        rest = &rest[start + len..];
    }
    out.push_str(rest);
    out
}

fn run(cmd: &mut Command, what: &str) -> std::process::Output {
    let out = cmd.output().expect(what);
    if !out.status.success() {
        panic!(
            "{what} failed: status={} stdout={:?} stderr={:?}",
            out.status,
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
    out
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
/// The system C compiler: `$CC` when set, else `cc`, provided it runs.
fn host_cc() -> Option<std::ffi::OsString> {
    let cc = std::env::var_os("CC").unwrap_or_else(|| "cc".into());
    Command::new(&cc)
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
        .then_some(cc)
}

/// Whether `cc` is clang, whose System V classification of bit-fields
/// differs from gcc's, the Linux system compiler's.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn cc_is_clang(cc: &std::ffi::OsStr) -> bool {
    Command::new(cc)
        .args(["-dM", "-E", "-x", "c", "/dev/null"])
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("#define __clang__ "))
}

/// The system C compiler and, where it is not clang, a `clang` that runs:
/// the peers a convention gcc and clang place apart is checked against.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn host_cc_and_clang() -> Vec<std::ffi::OsString> {
    let mut ccs: Vec<std::ffi::OsString> = host_cc().into_iter().collect();
    if !ccs.iter().any(|cc| cc_is_clang(cc)) && cc_is_clang("clang".as_ref()) {
        ccs.push("clang".into());
    }
    ccs
}

// Gated on Linux: produces a Linux ELF that the test driver
// exec's directly, and the executable-link path through
// `link_native_objects` + `write_executable_elf64` is Linux-
// only today (the Mac / Windows backends consume bytecode `.o`
// shapes that `-c` no longer emits).
#[cfg(target_os = "linux")]
#[test]
fn two_sources_compile_separately_then_link() {
    let dir = tempdir("two-sources");
    let a = write_source(&dir, "a.c", "int add(int x, int y) { return x + y; }\n");
    let b = write_source(
        &dir,
        "b.c",
        "extern int add(int, int);\nint main() { return add(20, 22); }\n",
    );
    // -c each separately, then link the two .o files.
    run(
        Command::new(badc()).arg("-c").arg(&a).current_dir(&dir),
        "compile a.c",
    );
    run(
        Command::new(badc()).arg("-c").arg(&b).current_dir(&dir),
        "compile b.c",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("b.o"))
            .arg(dir.join("a.o"))
            .current_dir(&dir),
        "link",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(out.status.code(), Some(42), "exit code mismatch");
}

/// Two objects carrying the same `GRP_COMDAT` group, which
/// `.section ...,"axG",@progbits,<sig>,comdat` assembles to, link with the
/// first group of each signature kept and the second's definitions not
/// duplicates. The program reads the kept copies.
#[cfg(target_os = "linux")]
#[test]
fn a_comdat_group_in_two_objects_links_once() {
    let Some(cc) = host_cc() else {
        eprintln!("skipping a_comdat_group_in_two_objects_links_once: no cc");
        return;
    };
    let dir = tempdir("elf-comdat-groups");
    let seven = if cfg!(target_arch = "aarch64") {
        "mov w0, #7"
    } else {
        "movl $7, %eax"
    };
    let asm = write_source(
        &dir,
        "group.s",
        &format!(
            "\t.section .text.pick,\"axG\",@progbits,pick,comdat\n\
             \t.globl pick\n\t.type pick,@function\npick:\n\t{seven}\n\tret\n\
             \t.section .data.obj,\"awG\",@progbits,obj,comdat\n\
             \t.globl obj\nobj:\n\t.long 5\n"
        ),
    );
    let main = write_source(
        &dir,
        "main.c",
        "int pick(void);\nextern int obj;\nint main(void) { return pick() + obj - 12; }\n",
    );
    for o in ["g1.o", "g2.o"] {
        run(
            Command::new(&cc)
                .arg("-c")
                .arg(&asm)
                .arg("-o")
                .arg(dir.join(o)),
            "assemble the group",
        );
    }
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(&main)
            .args([dir.join("g1.o"), dir.join("g2.o")]),
        "link the two groups",
    );
    let status = Command::new(&exe).status().expect("run prog");
    assert_eq!(status.code(), Some(0));
}

/// A shared object named on the command line takes part in a script link
/// as it does in any other: it resolves the references it defines and is
/// recorded as a dependency (System V gABI, "Dynamic Linking"). The
/// driver's script link dropped the operand, so the link failed with an
/// undefined reference.
#[test]
fn a_shared_library_operand_takes_part_in_a_script_link() {
    let dir = tempdir("script-link-shared");
    let lib_src = write_source(&dir, "u.c", "int usym(void) { return 3; }\n");
    let unit_src = write_source(
        &dir,
        "n.s",
        "\t.text\n\t.globl _start\n_start:\tcall usym@PLT\n\tret\n",
    );
    let script = write_source(
        &dir,
        "s.lds",
        "SECTIONS { . = 0x400000; .text : { *(.text*) } .data : { *(.data*) } }\n",
    );
    let (lib, unit, image) = (dir.join("libu.so"), dir.join("n.o"), dir.join("t.elf"));
    let target = ["-q", "-w", "--target=linux-x64"];
    run(
        Command::new(badc())
            .args(target)
            .arg("-shared")
            .arg(&lib_src)
            .arg("-o")
            .arg(&lib),
        "build the shared library",
    );
    run(
        Command::new(badc())
            .args(target)
            .arg("-c")
            .arg(&unit_src)
            .arg("-o")
            .arg(&unit),
        "assemble the unit",
    );
    run(
        Command::new(badc())
            .args(target)
            .arg("-T")
            .arg(&script)
            .args([&unit, &lib])
            .arg("-o")
            .arg(&image),
        "link under the script",
    );
    let bytes = std::fs::read(&image).expect("read the image");
    let (tags, dynstr) = elf_dynamic_tags(&bytes);
    const DT_NEEDED: u64 = 1;
    let needed: Vec<&str> = (tags.iter().filter(|t| t.0 == DT_NEEDED))
        .map(|t| {
            let at = dynstr + t.1 as usize;
            let end = at + bytes[at..].iter().position(|&b| b == 0).unwrap();
            std::str::from_utf8(&bytes[at..end]).unwrap()
        })
        .collect();
    assert_eq!(needed, ["libu.so"]);
}

/// `n_sect` numbers a Mach-O image's sections in one byte
/// (`<mach-o/nlist.h>`, `MAX_SECT`). An image of more sections was written
/// with wrapped counts and indices, which the loader killed; it is refused,
/// and the most the writer can number links.
#[test]
fn a_mach_o_image_of_more_sections_than_n_sect_numbers_is_refused() {
    let dir = tempdir("macho-sections");
    let unit = |sections: usize| {
        let mut src = String::new();
        for i in 0..sections {
            src += &format!("__attribute__((section(\"s{i}\"), used)) int v{i} = {i};\n");
        }
        src + "__thread int t = 3;\nstatic int z[100];\n\
               int main(void) { z[5] = t; return z[5] + v0 - 3; }\n"
    };
    let link = |sections: usize| {
        let src = write_source(&dir, &format!("m{sections}.c"), &unit(sections));
        Command::new(badc())
            .args(["-q", "-g", "--target=macos-aarch64"])
            .arg(&src)
            .arg("-o")
            .arg(dir.join(format!("m{sections}")))
            .output()
            .expect("badc")
    };
    let most = link(239);
    assert!(
        most.status.success(),
        "{}",
        String::from_utf8_lossy(&most.stderr)
    );
    let past = link(240);
    let stderr = String::from_utf8_lossy(&past.stderr);
    assert!(
        !past.status.success()
            && stderr.contains("240 named sections")
            && stderr.contains("[B4002]"),
        "{stderr}"
    );
}

/// `ar x` writes a member to a file of the current directory named by the
/// last component of its name (POSIX `ar`, OPERANDS): a GNU short name, a BSD
/// `#1/` name and a GNU long name, with `..` components or absolute, land
/// beside one another and nowhere else, and a name with no last component
/// is refused. Each was written to the path its name spelled.
#[test]
fn ar_x_writes_each_member_under_the_last_component_of_its_name() {
    let dir = tempdir("ar-x-names");
    let (work, outside) = (dir.join("work"), dir.join("outside"));
    for d in [&work, &outside] {
        std::fs::create_dir_all(d).expect("create a directory");
    }
    let header = |name: &str, size: usize| {
        format!("{name:<16}{:<12}{:<6}{:<6}{:<8}{size:<10}`\n", 0, 0, 0, 644).into_bytes()
    };
    let member = |name: &str, body: &[u8]| {
        let mut m = header(name, body.len());
        m.extend_from_slice(body);
        if body.len() % 2 == 1 {
            m.push(b'\n');
        }
        m
    };
    let archive = |members: &[Vec<u8>]| [b"!<arch>\n".to_vec(), members.concat()].concat();
    let absolute = format!("{}/absolute.txt", outside.display());
    let long_names = format!("../outside/long_relative_name.txt/\n{absolute}/\n");
    let second = long_names.find('\n').unwrap() + 1;
    let bsd_name = "../outside/bsd.txt\0\0";
    let archives = [
        ("short.a", archive(&[member("../outside/s/", b"short")])),
        (
            "bsd.a",
            archive(&[member(
                &format!("#1/{}", bsd_name.len()),
                &[bsd_name.as_bytes(), b"bsd"].concat(),
            )]),
        ),
        (
            "long.a",
            archive(&[
                member("//", long_names.as_bytes()),
                member("/0", b"relative"),
                member(&format!("/{second}"), b"absolute"),
            ]),
        ),
    ];
    for (name, bytes) in &archives {
        std::fs::write(dir.join(name), bytes).expect("write an archive");
        run(
            Command::new(badc())
                .args(["--ar", "x"])
                .arg(dir.join(name))
                .current_dir(&work),
            "extract",
        );
    }
    let read = |name: &str| std::fs::read(work.join(name)).ok();
    assert_eq!(read("s").as_deref(), Some(&b"short"[..]));
    assert_eq!(read("bsd.txt").as_deref(), Some(&b"bsd"[..]));
    assert_eq!(
        read("long_relative_name.txt").as_deref(),
        Some(&b"relative"[..])
    );
    assert_eq!(read("absolute.txt").as_deref(), Some(&b"absolute"[..]));
    let escaped: Vec<_> = std::fs::read_dir(&outside)
        .expect("list")
        .flatten()
        .collect();
    assert!(
        escaped.is_empty(),
        "written outside the directory: {escaped:?}"
    );
    std::fs::write(dir.join("dots.a"), archive(&[member("../", b"none")])).expect("write");
    let refused = Command::new(badc())
        .args(["--ar", "x"])
        .arg(dir.join("dots.a"))
        .current_dir(&work)
        .output()
        .expect("badc");
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(
        !refused.status.success() && stderr.contains("names no file"),
        "{stderr}"
    );
}

/// A displaced `GRP_COMDAT` group goes with what its sections hold (System V
/// gABI, "Section Groups"): its relocations, so a symbol only the displaced
/// copy names is no undefined reference, and its `.init_array` entry, so the
/// kept constructor runs once. The link applied both.
#[test]
fn a_displaced_comdat_group_takes_its_relocations_and_constructor_with_it() {
    let dir = tempdir("displaced-group");
    let group = |value: u32, extra: &str| {
        format!(
            "\t.section .text.f,\"axG\",@progbits,f,comdat\n\
             \t.globl f\nf:\tmovl ${value:#x}, %eax\n{extra}\tret\n\
             \t.section .init_array.f,\"awG\",@init_array,f,comdat\n\
             \t.p2align 3\n\t.quad f\n"
        )
    };
    let kept = group(0x1111_1111, "")
        + "\t.text\n\t.globl main\nmain:\tcall f\n\txorl %eax, %eax\n\tret\n";
    let lost = group(0x2222_2222, "\tcall only_in_the_displaced_copy\n");
    let mut objects = Vec::new();
    for (name, text) in [("kept.s", kept), ("lost.s", lost)] {
        let src = write_source(&dir, name, &text);
        let obj = src.with_extension("o");
        run(
            Command::new(badc())
                .args(["-q", "--target=linux-x64", "-c"])
                .arg(&src)
                .arg("-o")
                .arg(&obj),
            "assemble a group",
        );
        objects.push(obj);
    }
    let image = dir.join("prog");
    run(
        Command::new(badc())
            .args(["-q", "--target=linux-x64"])
            .args(&objects)
            .arg("-o")
            .arg(&image),
        "link the kept and the displaced group",
    );
    let (tags, _) = elf_dynamic_tags(&std::fs::read(&image).expect("read the image"));
    const DT_INIT_ARRAYSZ: u64 = 27;
    let size = tags.iter().find(|t| t.0 == DT_INIT_ARRAYSZ).map(|t| t.1);
    assert_eq!(size, Some(8), "one constructor entry");
}

/// A displaced group's sections take no bytes in the image: its code, its
/// read-only, writable and thread-local data, and its zero fill, while the
/// sections the unit holds past them keep their contents and alignment.
#[test]
fn a_displaced_comdat_groups_bytes_stay_out_of_the_image() {
    let dir = tempdir("displaced-bytes");
    let group = |b: u8, zero_fill: usize| {
        format!(
            "\t.section .text.f,\"axG\",@progbits,f,comdat\n\
             \t.globl f\nf:\tmovl ${:#x}, %eax\n\tret\n\
             \t.section .rodata.f,\"aG\",@progbits,f,comdat\n\t.quad {:#x}\n\
             \t.section .data.f,\"awG\",@progbits,f,comdat\n\t.quad {:#x}\n\
             \t.section .tdata.f,\"awTG\",@progbits,f,comdat\n\t.long {:#x}\n\
             \t.section .tbss.f,\"awTG\",@nobits,f,comdat\n\t.zero {zero_fill}\n",
            u32::from_ne_bytes([b; 4]),
            u64::from_ne_bytes([b + 1; 8]),
            u64::from_ne_bytes([b + 2; 8]),
            u32::from_ne_bytes([b + 3; 4]),
        )
    };
    let kept = group(0x11, 8)
        + "\t.text\n\t.globl main\nmain:\tcall f\n\tcmpl $0x11111111, %eax\n\tjne 1f\n\
           \tcall h\n\tcmpl $0x66666666, %eax\n\tjne 1f\n\
           \tmovabsq $0x7777777777777777, %rcx\n\tcmpq k(%rip), %rcx\n\tjne 1f\n\
           \tmovabsq $0x7878787878787878, %rcx\n\tcmpq m(%rip), %rcx\n\tjne 1f\n\
           \tcmpl $5, %fs:w@tpoff\n\tjne 1f\n\
           \tmovl $3, %fs:z@tpoff\n\tcmpl $3, %fs:z@tpoff\n\tjne 1f\n\
           \txorl %eax, %eax\n\tret\n1:\tmovl $1, %eax\n\tret\n";
    let lost = "\t.text\n\t.globl g\ng:\tret\n".to_string()
        + &group(0x22, 64)
        + "\t.section .text.h,\"ax\",@progbits\n\t.p2align 4\n\t.globl h\n\
           h:\tmovl $0x66666666, %eax\n\tret\n\
           \t.section .rodata.k,\"a\",@progbits\n\t.p2align 3\n\t.globl k\n\
           k:\t.quad 0x7777777777777777\n\
           \t.section .data.m,\"aw\",@progbits\n\t.p2align 3\n\t.globl m\n\
           m:\t.quad 0x7878787878787878\n\
           \t.section .tdata.w,\"awT\",@progbits\n\t.p2align 2\n\t.globl w\nw:\t.long 5\n\
           \t.section .tbss.z,\"awT\",@nobits\n\t.p2align 2\n\t.globl z\nz:\t.zero 4\n";
    let mut objects = Vec::new();
    for (name, text) in [("kept.s", kept), ("lost.s", lost)] {
        let src = write_source(&dir, name, &text);
        let obj = src.with_extension("o");
        run(
            Command::new(badc())
                .args(["-q", "--target=linux-x64", "-c"])
                .arg(&src)
                .arg("-o")
                .arg(&obj),
            "assemble a unit",
        );
        objects.push(obj);
    }
    let image = dir.join("prog");
    run(
        Command::new(badc())
            .args(["-q", "--target=linux-x64"])
            .args(&objects)
            .arg("-o")
            .arg(&image),
        "link the kept and the displaced group",
    );
    let bytes = std::fs::read(&image).expect("read the image");
    let holds = |b: u8, n: usize| bytes.windows(n).any(|w| w.iter().all(|&x| x == b));
    for b in [0x11, 0x12, 0x13, 0x14] {
        assert!(holds(b, 4), "the kept group's {b:#x} bytes");
    }
    for b in [0x22, 0x23, 0x24, 0x25] {
        assert!(!holds(b, 4), "the displaced group's {b:#x} bytes");
    }
    let rd = |o: usize, n: usize| {
        (bytes[o..o + n].iter().rev()).fold(0u64, |v, &b| v << 8 | u64::from(b)) as usize
    };
    let tls = (0..rd(0x38, 2))
        .map(|i| rd(0x20, 8) + i * rd(0x36, 2))
        .find(|&ph| rd(ph, 4) == 7)
        .expect("a PT_TLS segment");
    assert!(
        rd(tls + 0x28, 8) < 64,
        "the displaced zero fill takes no room"
    );
    if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        let out = Command::new(&image).output().expect("run the image");
        assert_eq!(out.status.code(), Some(0));
    }
}

/// A header's `selectany` object and, on Windows, its inline function with a
/// non-`inline` prototype (C99 6.7.4p7) link to one definition from two units;
/// elsewhere the link reports the function twice defined.
#[test]
fn a_headers_selectany_object_and_inline_function_link_once_per_program() {
    let dir = tempdir("pick-any");
    write_source(
        &dir,
        "sel.h",
        "typedef struct { unsigned long a; unsigned short b, c; unsigned char d[8]; } GUID;\n\
         __declspec(selectany) const GUID IID_Probe = {1, 2, 3, {4}};\n\
         #ifdef WITH_INLINE\n\
         int IsZero(const char *b, unsigned long long n);\n\
         __forceinline int IsZero(const char *b, unsigned long long n)\n\
         { while (n--) if (*b++) return 0; return 1; }\n\
         #endif\n\
         int other(void);\nconst void *iid_there(void);\nvoid *iszero_there(void);\n",
    );
    write_source(
        &dir,
        "sel1.c",
        "#include \"sel.h\"\n\
         int main(void) {\n\
         #ifdef WITH_INLINE\n\
         char z[4] = {0};\n\
         if (!IsZero(z, 4) || iszero_there() != (void *)IsZero) return 2;\n\
         #endif\n\
         return !(IID_Probe.a == 1 && other() == 2 && iid_there() == &IID_Probe); }\n",
    );
    write_source(
        &dir,
        "sel2.c",
        "#include \"sel.h\"\n\
         int other(void) { return IID_Probe.b; }\n\
         const void *iid_there(void) { return &IID_Probe; }\n\
         #ifdef WITH_INLINE\n\
         void *iszero_there(void) { return (void *)IsZero; }\n\
         #endif\n",
    );
    let host = if cfg!(windows) && cfg!(target_arch = "x86_64") {
        Some("windows-x64")
    } else if cfg!(windows) {
        Some("windows-arm64")
    } else if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
        Some("linux-x64")
    } else if cfg!(target_os = "linux") {
        Some("linux-aarch64")
    } else {
        None
    };
    let targets = ["windows-x64", "windows-arm64", "linux-x64", "linux-aarch64"];
    for target in targets {
        let t = format!("--target={target}");
        let windows = target.starts_with("windows");
        let define = if windows { "-DWITH_INLINE" } else { "-DPLAIN" };
        for opt in ["-O0", "-O"] {
            let badc_with = || {
                let mut c = Command::new(badc());
                c.args([&t, opt, define]).current_dir(&dir);
                c
            };
            for unit in ["sel1", "sel2"] {
                run(
                    badc_with().args(["-c", &format!("{unit}.c"), "-o", &format!("{unit}.o")]),
                    "compile -c",
                );
            }
            for inputs in [["sel1.o", "sel2.o"], ["sel1.c", "sel2.c"]] {
                let exe = dir.join(format!("sel{opt}-{}.exe", inputs[0]));
                run(badc_with().args(inputs).arg("-o").arg(&exe), "link");
                if host == Some(target) {
                    let status = Command::new(&exe).status().expect("run the program");
                    assert_eq!(status.code(), Some(0), "{target} {opt} {inputs:?}");
                }
            }
        }
        if !windows {
            let out = Command::new(badc())
                .args([&t, "-DWITH_INLINE", "sel1.c", "sel2.c", "-o", "dup.exe"])
                .current_dir(&dir)
                .output()
                .expect("run badc");
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(
                err.contains("multiple definition of `IsZero`"),
                "{target}: {err}"
            );
        }
    }
}

/// An inline function of external linkage on the Windows targets, as MSVC
/// links one in C: each unit that references it emits a pick-any
/// definition, one function program-wide; a unit that does not emits none,
/// so what its body calls need not exist, even past a non-inline
/// declaration; a declaration spelling `extern` keeps it for other units.
#[test]
fn msvc_inline_functions_link_once_and_drop_unreferenced() {
    let dir = tempdir("msvc-inline");
    write_source(
        &dir,
        "inl.h",
        "void nowhere(void);\n\
         __inline int unused_plain(void) { nowhere(); return 1; }\n\
         __forceinline int unused_forced(void) { nowhere(); return 2; }\n\
         int declared_first(int x);\n\
         __inline int declared_first(int x) { nowhere(); return x; }\n\
         __inline int shared(int x) { return x * 3; }\n\
         __forceinline int forced(int x) { return x + 4; }\n\
         int (*shared_there(void))(int);\n\
         int (*forced_there(void))(int);\n\
         int kept_there(void);\n",
    );
    write_source(
        &dir,
        "inl1.c",
        "#include \"inl.h\"\n\
         extern __inline int kept(int x) { return x + 100; }\n\
         int main(void) {\n\
         if (shared(2) != 6 || forced(1) != 5) return 1;\n\
         if (shared_there() != shared || forced_there() != forced) return 2;\n\
         return kept_there() == 107 ? 0 : 3; }\n",
    );
    write_source(
        &dir,
        "inl2.c",
        "#include \"inl.h\"\n\
         int kept(int x);\n\
         int (*shared_there(void))(int) { return shared; }\n\
         int (*forced_there(void))(int) { return forced; }\n\
         int kept_there(void) { return kept(7); }\n",
    );
    let host = if cfg!(all(windows, target_arch = "x86_64")) {
        Some("windows-x64")
    } else if cfg!(windows) {
        Some("windows-arm64")
    } else {
        None
    };
    for target in ["windows-x64", "windows-arm64"] {
        let t = format!("--target={target}");
        for opt in ["-O0", "-O"] {
            let badc_with = || {
                let mut c = Command::new(badc());
                c.args([&t, opt]).current_dir(&dir);
                c
            };
            for unit in ["inl1", "inl2"] {
                run(
                    badc_with().args(["-c", &format!("{unit}.c"), "-o", &format!("{unit}.o")]),
                    "compile -c",
                );
            }
            for inputs in [["inl1.o", "inl2.o"], ["inl1.c", "inl2.c"]] {
                let exe = dir.join(format!("inl{opt}-{target}-{}.exe", inputs[0]));
                run(badc_with().args(inputs).arg("-o").arg(&exe), "link");
                if host == Some(target) {
                    let status = Command::new(&exe).status().expect("run the program");
                    assert_eq!(status.code(), Some(0), "{target} {opt} {inputs:?}");
                }
            }
        }
    }
}

/// The Windows SDK include directories on this host holding the full
/// `<windows.h>`, one per version, read in place.
#[cfg(windows)]
fn windows_sdk_includes() -> Vec<PathBuf> {
    let root = Path::new(r"C:\Program Files (x86)\Windows Kits\10\Include");
    let mut versions: Vec<PathBuf> = std::fs::read_dir(root)
        .into_iter()
        .flatten()
        .filter_map(|e| e.ok().map(|e| e.path()))
        .filter(|p| p.join("um").join("windows.h").is_file())
        .collect();
    versions.sort();
    versions
}

/// The SDK's full `<windows.h>` in two units with msvc_compat.h: each unit
/// emits the `FORCEINLINE` helpers it references and merges them at link
/// with the other's, so `RtlSecureZeroMemory` and `HandleToULong` are one
/// function each across the program, and drops the rest along with what
/// they call. winnt.h's `InterlockedCompareExchange` over a `LONG volatile *`
/// reaches the intrinsic, with nothing of msvc_compat.h's in its way.
#[cfg(windows)]
#[test]
fn two_units_including_the_sdk_windows_h_link_and_run() {
    let sdks = windows_sdk_includes();
    if sdks.is_empty() {
        eprintln!("skip: no Windows SDK");
    }
    let dir = tempdir("sdk-windows-h");
    write_source(
        &dir,
        "a.c",
        "#include <windows.h>\n\
         int b_side(PVOID (**zero)(PVOID, SIZE_T), unsigned long (*conv)(const void *));\n\
         int main(void) {\n\
         char buf[16];\n\
         for (int i = 0; i < 16; i++) buf[i] = (char)(i + 1);\n\
         if (SecureZeroMemory(buf, sizeof buf) != buf) return 1;\n\
         for (int i = 0; i < 16; i++) if (buf[i]) return 2;\n\
         if (HandleToULong((HANDLE)(ULONG_PTR)0x1234) != 0x1234) return 3;\n\
         PVOID (*zero)(PVOID, SIZE_T) = 0;\n\
         if (b_side(&zero, HandleToULong)) return 4;\n\
         return zero != RtlSecureZeroMemory ? 5 : 0;\n\
         }\n",
    );
    write_source(
        &dir,
        "b.c",
        "#include <windows.h>\n\
         static LONG volatile word = 3;\n\
         int b_side(PVOID (**zero)(PVOID, SIZE_T), unsigned long (*conv)(const void *)) {\n\
         *zero = RtlSecureZeroMemory;\n\
         if (InterlockedCompareExchange(&word, 9, 3) != 3 || word != 9) return 1;\n\
         if (InterlockedIncrement(&word) != 10 || InterlockedExchangeAdd(&word, 5) != 10) return 1;\n\
         return conv != HandleToULong || HandleToULong((HANDLE)(ULONG_PTR)7) != 7;\n\
         }\n",
    );
    for (k, sdk) in sdks.iter().enumerate() {
        for opt in ["-O0", "-O"] {
            let exe = dir.join(format!("sdk{k}{opt}.exe"));
            let out = Command::new(badc())
                .args([opt, "-include", "msvc_compat.h", "-I"])
                .arg(sdk.join("um"))
                .arg("-I")
                .arg(sdk.join("shared"))
                .args(["a.c", "b.c", "-o"])
                .arg(&exe)
                .current_dir(&dir)
                .output()
                .expect("run badc");
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(out.status.success(), "{} {opt}: {err}", sdk.display());
            let status = Command::new(&exe).status().expect("run the program");
            assert_eq!(status.code(), Some(0), "{} {opt}", sdk.display());
        }
    }
}

/// A call to another unit's function whose result the caller returns is a
/// sibling call at -O where the target takes one: the callee returns
/// straight to the caller's caller, with the arguments the caller set.
#[test]
fn a_returned_call_to_another_unit_returns_its_result() {
    let dir = tempdir("sibling-call");
    let a = write_source(
        &dir,
        "a.c",
        "long scale(long x, long k) { return x * k + 1; }\n",
    );
    let b = write_source(
        &dir,
        "b.c",
        "extern long scale(long, long);\n\
         __attribute__((noinline)) long via(long x) { return scale(x, 3); }\n\
         int main(void) { return via(13) == 40 ? 0 : 1; }\n",
    );
    for src in [&a, &b] {
        run(
            Command::new(badc())
                .args(["-O", "-c"])
                .arg(src)
                .current_dir(&dir),
            "compile",
        );
    }
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("b.o"))
            .arg(dir.join("a.o"))
            .current_dir(&dir),
        "link",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(out.status.code(), Some(0), "via(13) is 40");
}

#[test]
fn weak_alias_strong_override_wins_at_link() {
    // A call through a weak alias keeps its relocation under -O, so a
    // strong definition of the alias name in another object replaces
    // the target's body at link time; with no override the weak alias
    // binds to its target.
    let dir = tempdir("weak-alias-override");
    let a = write_source(
        &dir,
        "a.c",
        "int real_fn(void) { return 41; }\n\
         int alias_fn(void) __attribute__((weak, alias(\"real_fn\")));\n\
         int caller(void) { return alias_fn() + 1; }\n",
    );
    let b = write_source(
        &dir,
        "b.c",
        "extern int caller(void);\n\
         int alias_fn(void) { return 7; }\n\
         int main(void) { return caller(); }\n",
    );
    let c = write_source(
        &dir,
        "c.c",
        "extern int caller(void);\nint main(void) { return caller(); }\n",
    );
    for s in [&a, &b, &c] {
        run(
            Command::new(badc())
                .arg("-O")
                .arg("-c")
                .arg(s)
                .current_dir(&dir),
            "compile unit",
        );
    }
    let strong = dir.join("strong");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&strong)
            .arg(dir.join("a.o"))
            .arg(dir.join("b.o"))
            .current_dir(&dir),
        "link with override",
    );
    let out = Command::new(&strong).output().expect("run strong");
    assert_eq!(
        out.status.code(),
        Some(8),
        "the strong alias_fn must override the weak alias"
    );
    let weak = dir.join("weak");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&weak)
            .arg(dir.join("a.o"))
            .arg(dir.join("c.o"))
            .current_dir(&dir),
        "link without override",
    );
    let out = Command::new(&weak).output().expect("run weak");
    assert_eq!(
        out.status.code(),
        Some(42),
        "with no override the weak alias binds to its target"
    );
}

/// `#pragma weak name` binds a definition weak, before or after it and
/// through `_Pragma`, and `#pragma weak name = target` defines a weak
/// alias, as the `weak` and `alias` attributes do: a strong definition in
/// another unit overrides each, and with none the weak one binds.
#[test]
fn pragma_weak_binds_a_definition_or_an_alias_weak() {
    let dir = tempdir("pragma-weak");
    let weak = write_source(
        &dir,
        "weak.c",
        "#pragma weak before\n\
         int before = 1;\n\
         int after = 2;\n\
         _Pragma(\"weak after\")\n\
         int impl(void) { return 3; }\n\
         #pragma weak api = impl\n\
         int api(void);\n\
         int sum(void) { return before + after + api(); }\n",
    );
    let strong = write_source(
        &dir,
        "strong.c",
        "int sum(void);\n\
         int before = 10, after = 20;\n\
         int api(void) { return 30; }\n\
         int main(void) { return sum(); }\n",
    );
    let alone = write_source(
        &dir,
        "alone.c",
        "int sum(void);\nint main(void) { return sum(); }\n",
    );
    for opt in ["-O0", "-O"] {
        assert_eq!(
            link_units_and_run(&dir, opt, &[&weak, &strong]),
            Some(60),
            "{opt}"
        );
        assert_eq!(
            link_units_and_run(&dir, opt, &[&weak, &alone]),
            Some(6),
            "{opt}"
        );
    }
}

/// Compile each source with `-c` at `opt`, link the objects in order and
/// return the image's exit status.
fn link_units_and_run(dir: &Path, opt: &str, sources: &[&Path]) -> Option<i32> {
    let mut objects = Vec::new();
    for src in sources {
        run(
            Command::new(badc())
                .args([opt, "-c"])
                .arg(src)
                .current_dir(dir),
            "compile unit",
        );
        objects.push(src.with_extension("o"));
    }
    let exe = dir.join(format!("prog{opt}"));
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .args(&objects)
            .current_dir(dir),
        "link",
    );
    Command::new(&exe).output().expect("run prog").status.code()
}

/// A unit whose thread-local's initializer sets only its first byte.
const PARTIAL_TLS_PAD: &str = "_Thread_local char pad[5000] = {1};\n\
     char *pa(void) { return pad; }\n";

/// Another unit's thread-local, which the link places after `pad`.
const PARTIAL_TLS_T: &str = "_Thread_local int t = 7;\nint *pt(void) { return &t; }\n";

/// Exits 0 when `t` lies past the end of `pad` and both keep their values.
const PARTIAL_TLS_MAIN: &str = "char *pa(void);\nint *pt(void);\n\
     extern _Thread_local int t;\n\
     int main(void) {\n\
         int f = 0;\n\
         if ((char *)pt() - pa() < 5000) f |= 1;\n\
         if (pa()[0] != 1 || pa()[4999] != 0 || *pt() != 7) f |= 2;\n\
         if (&t != pt()) f |= 4;\n\
         t = 9;\n\
         if (*pt() != 9 || pa()[8] != 0) f |= 8;\n\
         return f;\n\
     }\n";

/// A thread-local whose initializer sets only its first byte stays whole
/// in its object, so another unit's thread-local lands past its end, both
/// in badc's link and, on Linux, in the system compiler's.
#[test]
fn a_partly_initialized_thread_local_keeps_other_units_past_its_end() {
    let dir = tempdir("tls-partial");
    let main = write_source(&dir, "main.c", PARTIAL_TLS_MAIN);
    let pad = write_source(&dir, "pad.c", PARTIAL_TLS_PAD);
    let t = write_source(&dir, "t.c", PARTIAL_TLS_T);
    for opt in ["-O0", "-O"] {
        let code = link_units_and_run(&dir, opt, &[&main, &pad, &t]);
        assert_eq!(code, Some(0), "{opt}: failure bitmask {code:?}");
    }
    #[cfg(target_os = "linux")]
    if let Some(cc) = host_cc() {
        for src in [&main, &t] {
            let obj = src.with_extension("cc.o");
            run(
                Command::new(&cc).arg("-c").arg(src).arg("-o").arg(&obj),
                "cc -c",
            );
        }
        let exe = dir.join("mixed");
        run(
            Command::new(&cc)
                .arg(dir.join("main.cc.o"))
                .arg(dir.join("pad.o"))
                .arg(dir.join("t.cc.o"))
                .arg("-o")
                .arg(&exe),
            "cc link",
        );
        let code = Command::new(&exe)
            .output()
            .expect("run mixed")
            .status
            .code();
        assert_eq!(code, Some(0), "badc's pad.o in the system link: {code:?}");
    }
}

/// Inline asm naming the C library's `optind`: `T` 1 takes its address, 2
/// loads it in place, 3 stores 7 to it in place. Exits 0 when each access
/// reaches the library's object.
#[cfg(any(target_os = "linux", target_os = "macos"))]
const ASM_LIBRARY_OBJECT: &str = r#"#include <unistd.h>
#if defined(__APPLE__)
#define OPTIND "_optind"
#else
#define OPTIND "optind"
#endif
int main(void) {
#if defined(__x86_64__)
#if T == 1
    int *p;
    __asm__("lea " OPTIND "(%%rip), %0" : "=r"(p));
    return p != &optind || *p != optind;
#elif T == 2
    int v;
    __asm__("movl " OPTIND "(%%rip), %0" : "=r"(v));
    return v != optind;
#elif T == 3
    __asm__ volatile("movl $7, " OPTIND "(%%rip)" ::: "memory");
    return optind != 7;
#else
    char *p;
    __asm__("lea " OPTIND "+4(%%rip), %0" : "=r"(p));
    return p != (char *)&optind + 4;
#endif
#else
#if T == 1
    int *p;
    __asm__("adrp %0, " OPTIND "\n\tadd %0, %0, :lo12:" OPTIND : "=r"(p));
    return p != &optind || *p != optind;
#elif T == 2
    long v;
    __asm__("adrp %0, " OPTIND "\n\tldr %w0, [%0, :lo12:" OPTIND "]" : "=r"(v));
    return (int)v != optind;
#elif T == 3
    long t;
    __asm__ volatile("mov w1, #7\n\tadrp %0, " OPTIND "\n\tstr w1, [%0, :lo12:" OPTIND "]"
                     : "=&r"(t) :: "x1", "memory");
    return optind != 7;
#else
    char *p;
    __asm__("adrp %0, " OPTIND "+4\n\tadd %0, %0, :lo12:" OPTIND "+4" : "=r"(p));
    return p != (char *)&optind + 4;
#endif
#endif
}
"#;

// Inline asm loading or storing a C library object in place reaches the
// object's own bytes in an ELF executable, which holds a copy bound to the
// library's by a copy relocation. Mach-O has no copy
// relocation, so the link refuses the use. Taking the address loads the
// object's GOT slot on both.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn an_asm_use_of_a_library_object_in_place_reaches_its_bytes() {
    let dir = tempdir("asm-library-object");
    let src = write_source(&dir, "optind.c", ASM_LIBRARY_OBJECT);
    for form in 1..=4 {
        for opt in ["-O0", "-O"] {
            let exe = dir.join(format!("optind-{form}{opt}"));
            let out = Command::new(badc())
                .arg(opt)
                .arg(format!("-DT={form}"))
                .arg("-o")
                .arg(&exe)
                .arg(&src)
                .output()
                .expect("run badc");
            let err = String::from_utf8_lossy(&out.stderr);
            if cfg!(target_os = "macos") && form > 1 {
                assert!(
                    !out.status.success() && err.contains("uses it in place or at an offset"),
                    "form {form} {opt}: {err}"
                );
                continue;
            }
            assert!(out.status.success(), "form {form} {opt}: {err}");
            let status = Command::new(&exe).status().expect("run the image");
            assert_eq!(status.code(), Some(0), "form {form} {opt}");
        }
    }
}

#[test]
fn a_weak_alias_spelling_a_renamed_static_reaches_it_from_another_unit() {
    // `alias` names its target by assembler name, so the alias of a static
    // function renamed by an asm label spells the label, less the C prefix
    // Mach-O spells. The alias is the definition's only reference; another
    // unit calls through it.
    let dir = tempdir("alias-renamed-static");
    let a = write_source(
        &dir,
        "a.c",
        "#if defined(__APPLE__)\n\
         static int impl(void) __asm__(\"_badc_alias_renamed_impl\");\n\
         #else\n\
         static int impl(void) __asm__(\"badc_alias_renamed_impl\");\n\
         #endif\n\
         static int impl(void) { return 9; }\n\
         int pub_name(void) __attribute__((weak, alias(\"badc_alias_renamed_impl\")));\n",
    );
    let b = write_source(
        &dir,
        "b.c",
        "int pub_name(void) __attribute__((weak));\n\
         int main(void) { int (*volatile fp)(void) = pub_name; return fp ? fp() : 100; }\n",
    );
    for opt in ["-O0", "-O"] {
        assert_eq!(link_units_and_run(&dir, opt, &[&a, &b]), Some(9), "{opt}");
    }
}

#[test]
fn an_asm_template_binds_its_units_renamed_static_over_an_external_namesake() {
    // The template in a.c names the assembler label of a.c's own static
    // function; b.c defines an external function under the same label. The
    // assembler resolves a name its object defines, so the address is
    // a.c's definition -- which no C expression references.
    let dir = tempdir("asm-template-renamed-static");
    let a = write_source(
        &dir,
        "a.c",
        "static int renamed(void) __asm__(\"badc_template_target\");\n\
         static int renamed(void) { return 7; }\n\
         void *address_by_name(void) {\n\
             void *p;\n\
         #if defined(__aarch64__)\n\
             __asm__(\"adr %x0, badc_template_target\" : \"=r\"(p));\n\
         #else\n\
             __asm__(\"lea badc_template_target(%%rip), %0\" : \"=r\"(p));\n\
         #endif\n\
             return p;\n\
         }\n",
    );
    let b = write_source(
        &dir,
        "b.c",
        "int other(void) __asm__(\"badc_template_target\");\n\
         int other(void) { return 99; }\n\
         void *address_by_name(void);\n\
         int main(void) { return ((int (*)(void))address_by_name())(); }\n",
    );
    for opt in ["-O0", "-O"] {
        assert_eq!(link_units_and_run(&dir, opt, &[&a, &b]), Some(7), "{opt}");
    }
}

/// The names in a Mach-O image's symbol table, as the file spells them.
fn mach_o_symbol_names(image: &[u8]) -> Vec<String> {
    mach_o_symbols(image)
        .into_iter()
        .map(|(name, _)| name)
        .collect()
}

/// Each entry of a Mach-O image's symbol table: its name and `n_type`.
fn mach_o_symbols(image: &[u8]) -> Vec<(String, u8)> {
    const LC_SYMTAB: usize = 0x2;
    let at = |o: usize| u32::from_le_bytes(image[o..o + 4].try_into().unwrap()) as usize;
    let mut cmd = 32;
    for _ in 0..at(16) {
        if at(cmd) == LC_SYMTAB {
            let (symoff, nsyms, stroff) = (at(cmd + 8), at(cmd + 12), at(cmd + 16));
            return (0..nsyms)
                .map(|i| {
                    let name = &image[stroff + at(symoff + 16 * i)..];
                    let end = name.iter().position(|&b| b == 0).unwrap();
                    let name = String::from_utf8_lossy(&name[..end]).into_owned();
                    (name, image[symoff + 16 * i + 4])
                })
                .collect();
        }
        cmd += at(cmd + 4);
    }
    panic!("no LC_SYMTAB");
}

/// A static function has a local symbol (`N_SECT`, no `N_EXT`) in a Mach-O
/// image, as ld64 keeps it: dladdr and the profilers name code by the
/// nearest symbol at or below it, which would otherwise be the function
/// laid out before it.
#[test]
fn a_mach_o_image_names_a_static_function_locally() {
    let dir = tempdir("mach-o-static-symbol");
    let src = write_source(
        &dir,
        "s.c",
        "static __attribute__((noinline)) int hidden(int x) { return x * 3; }\n\
         int main(int argc, char **argv) { (void)argv; return hidden(argc); }\n",
    );
    for opt in ["-O0", "-O"] {
        let out = dir.join(format!("s{opt}"));
        let mut cmd = Command::new(badc());
        cmd.args(["-q", "--target=macos-aarch64", opt, "-o"])
            .arg(&out)
            .arg(&src);
        run(cmd.current_dir(&dir), "build");
        let symbols = mach_o_symbols(&std::fs::read(&out).unwrap());
        assert!(
            symbols.contains(&(String::from("_hidden"), 0x0e)),
            "{opt}: {symbols:?}"
        );
    }
}

/// A unit defining `other_name` in file-scope asm, which branches to the
/// function C defines under the asm label `raw_f`, and a unit calling
/// `other_name` through an asm label.
const RAW_ASM_NAMES: [(&str, &str); 2] = [
    (
        "def.c",
        "__asm__(\".text\\n.globl other_name\\n.p2align 2\\nother_name:\\n    b raw_f\\n\");\n\
         int f(void) __asm__(\"raw_f\");\n\
         int f(void) { return 7; }\n",
    ),
    (
        "use.c",
        "int other(void) __asm__(\"other_name\");\n\
         int main(void) { return other() == 7 ? 0 : 1; }\n",
    ),
];

// An asm label is the symbol as written: Mach-O names a C identifier with a
// leading underscore, so `other_name` and `raw_f` are symbols without one.
// Linked from the sources and from their objects, the image's symbol table
// spells each as written.
#[test]
fn a_mach_o_asm_label_names_the_symbol_as_written() {
    let dir = tempdir("mach-o-asm-label");
    for (name, body) in RAW_ASM_NAMES {
        write_source(&dir, name, body);
    }
    let badc_in = |args: &[&str]| {
        let mut cmd = Command::new(badc());
        cmd.args(["-q", "--target=macos-aarch64"]).args(args);
        run(cmd.current_dir(&dir), &format!("badc {args:?}"));
    };
    badc_in(&["def.c", "use.c", "-o", "from-sources"]);
    badc_in(&["-c", "def.c", "use.c"]);
    badc_in(&["def.o", "use.o", "-o", "from-objects"]);
    for image in ["from-sources", "from-objects"] {
        let names = mach_o_symbol_names(&std::fs::read(dir.join(image)).expect("read the image"));
        let has = |n: &str| names.iter().any(|s| s == n);
        assert!(
            has("other_name") && has("raw_f") && has("_main"),
            "{image}: {names:?}"
        );
        assert!(!has("_other_name") && !has("_raw_f"), "{image}: {names:?}");
        if cfg!(all(target_os = "macos", target_arch = "aarch64")) {
            let status = Command::new(dir.join(image))
                .status()
                .expect("run the image");
            assert_eq!(status.code(), Some(0), "{image}");
        }
    }
}

// A library's export without the C underscore binds the asm label that
// spells it, and the image imports each symbol as the library ships it.
#[test]
fn a_mach_o_import_without_the_c_underscore_keeps_its_spelling() {
    let dir = tempdir("mach-o-raw-import");
    write_source(
        &dir,
        "main.c",
        "int raw(void) __asm__(\"raw_export\");\nint c_export(void);\n\
         int main(void) { return raw() + c_export(); }\n",
    );
    let stub = "--- !tapi-tbd\ntbd-version:     4\ntargets:         [ arm64-macos ]\n\
                install-name:    '/usr/lib/libdemo.dylib'\nexports:\n\
                \x20 - targets:         [ arm64-macos ]\n\
                \x20   symbols:         [ _c_export, raw_export ]\n...\n";
    std::fs::write(dir.join("libdemo.tbd"), stub).expect("write the stub");
    run(
        Command::new(badc())
            .args([
                "-q",
                "--target=macos-aarch64",
                "main.c",
                "libdemo.tbd",
                "-o",
                "prog",
            ])
            .current_dir(&dir),
        "link against the stub",
    );
    let names = mach_o_symbol_names(&std::fs::read(dir.join("prog")).expect("read the image"));
    let has = |n: &str| names.iter().any(|s| s == n);
    assert!(has("raw_export") && has("_c_export"), "{names:?}");
    assert!(!has("_raw_export") && !has(""), "{names:?}");
}

// The symbols another compiler's Mach-O object spells without the C
// underscore meet badc's references to them, from the object and from an
// archive whose index spells them so.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn a_mach_o_object_from_clang_defines_symbols_without_the_c_underscore() {
    let Some(cc) = host_cc().filter(|cc| cc_is_clang(cc)) else {
        return;
    };
    let dir = tempdir("mach-o-asm-label-clang");
    for (name, body) in RAW_ASM_NAMES {
        write_source(&dir, name, body);
    }
    run(
        Command::new(&cc)
            .args(["-c", "def.c", "-o", "def.o"])
            .current_dir(&dir),
        "clang -c def.c",
    );
    run(
        Command::new("ar")
            .args(["rcs", "libdef.a", "def.o"])
            .current_dir(&dir),
        "ar",
    );
    run(
        Command::new(badc())
            .args(["-q", "-c", "use.c"])
            .current_dir(&dir),
        "badc -c use.c",
    );
    for inputs in [&["use.o", "def.o"][..], &["use.o", "-L.", "-ldef"]] {
        run(
            Command::new(badc())
                .args(["-q", "-o", "prog"])
                .args(inputs)
                .current_dir(&dir),
            &format!("link {inputs:?}"),
        );
        let status = Command::new(dir.join("prog")).status().expect("run prog");
        assert_eq!(status.code(), Some(0), "{inputs:?}");
    }
}

#[test]
fn a_function_address_offset_outside_the_text_links() {
    // The link places a slot at its function's address plus the offset,
    // wherever the sum lands.
    let dir = tempdir("code-addend-outside-text");
    let a = write_source(
        &dir,
        "a.c",
        "#include <stdint.h>\n\
         static long f(void) { return 1; }\n\
         static char *neg = (char *)f - 100000;\n\
         static char *neg1 = (char *)f - 1;\n\
         static char *mid = (char *)f + 0x10000000;\n\
         static char *far = (char *)f + 0x100000000000;\n\
         static _Thread_local char *tneg = (char *)f - 100000;\n\
         int main(void) {\n\
             uintptr_t a = (uintptr_t)f;\n\
             return !(a - (uintptr_t)neg == 100000 && a - (uintptr_t)neg1 == 1 &&\n\
                 (uintptr_t)mid - a == 0x10000000 && (uintptr_t)far - a == 0x100000000000 &&\n\
                 a - (uintptr_t)tneg == 100000 && f() == 1);\n\
         }\n",
    );
    for opt in ["-O0", "-O"] {
        assert_eq!(link_units_and_run(&dir, opt, &[&a]), Some(0), "{opt}");
    }
}

#[test]
fn a_thread_local_slot_names_another_units_function_and_a_library_function() {
    // C11 6.7.9p4: a `_Thread_local` initializer's address constant may name
    // another unit's function, an inline definition's external one, or a
    // C-library function, whose slot holds what a `.data` slot holds
    // (C99 6.5.9p6).
    let dir = tempdir("tls-extern-function");
    let a = write_source(
        &dir,
        "a.c",
        "long ext_b(void) { return 7; }\nlong inl(void) { return 5; }\n",
    );
    let b = write_source(
        &dir,
        "b.c",
        "#include <string.h>\n\
         typedef long (*fn)(void);\n\
         typedef size_t (*lenfn)(const char *);\n\
         long ext_b(void);\n\
         inline long inl(void) { return 5; }\n\
         _Thread_local fn ta = ext_b;\n\
         _Thread_local fn ti = inl;\n\
         static _Thread_local lenfn t = strlen;\n\
         static lenfn s = strlen;\n\
         int main(void) { return ta() + ti() == 12 && t == s && t(\"abc\") == 3 ? 0 : 1; }\n",
    );
    for opt in ["-O0", "-O"] {
        assert_eq!(link_units_and_run(&dir, opt, &[&a, &b]), Some(0), "{opt}");
    }
}

#[test]
fn a_strong_definition_overrides_every_reference_to_a_weak_one() {
    // ELF/SysV symbol resolution: a strong definition in another unit
    // overrides a weak one (`weak` attribute or `.weak` directive) for each
    // reference the weak unit makes, from code, an initializer or asm, a
    // `_Thread_local` definition included.
    let dir = tempdir("weak-override");
    let a = write_source(
        &dir,
        "a.c",
        "struct pair { long a, b; };\n\
         __attribute__((weak)) long long wobj = 0;\n\
         __attribute__((weak)) struct pair ws = {0, 0};\n\
         __attribute__((weak)) long wf(void) { return 0; }\n\
         #if defined(__APPLE__)\n\
         __asm__(\".weak _xobj\");\n\
         #else\n\
         __asm__(\".weak xobj\");\n\
         #endif\n\
         long xobj = 0;\n\
         __attribute__((weak)) _Thread_local long tw = 0;\n\
         long rd_t(void) { return tw; }\n\
         long *addr_t(void) { return &tw; }\n\
         long long *pw = &wobj;\n\
         long *const pend = &ws.b + 1;\n\
         long (*pf)(void) = wf;\n\
         long long rd(void) { return wobj + ws.b + xobj; }\n\
         long *end_w(void) { return &ws.b + 1; }\n\
         long *get_pend(void) { return pend; }\n\
         long (*get_f(void))(void) { return wf; }\n\
         long call_f(void) { return wf(); }\n\
         long long rd_asm(void) {\n\
             long long v;\n\
         #if defined(__x86_64__)\n\
             __asm__(\"movq %1, %0\" : \"=r\"(v) : \"m\"(wobj));\n\
         #else\n\
             __asm__(\"ldr %0, %1\" : \"=r\"(v) : \"m\"(wobj));\n\
         #endif\n\
             return v;\n\
         }\n",
    );
    let b = write_source(
        &dir,
        "b.c",
        "struct pair { long a, b; };\n\
         long long wobj = 1;\n\
         struct pair ws = {1, 2};\n\
         long xobj = 4;\n\
         long wf(void) { return 8; }\n\
         _Thread_local long tw = 16;\n\
         long rd_t(void);\n\
         long *addr_t(void);\n\
         extern long long *pw;\n\
         extern long *const pend;\n\
         extern long (*pf)(void);\n\
         long long rd(void);\n\
         long *end_w(void);\n\
         long *get_pend(void);\n\
         long (*get_f(void))(void);\n\
         long call_f(void);\n\
         long long rd_asm(void);\n\
         int main(void) {\n\
             long *end = &ws.b + 1;\n\
             return rd() != 7 || *pw != 1 || pend != end || end_w() != end ||\n\
                 get_pend() != end || pf() != 8 || get_f()() != 8 || call_f() != 8 ||\n\
                 rd_asm() != 1 || rd_t() != 16 || addr_t() != &tw;\n\
         }\n",
    );
    for opt in ["-O0", "-O"] {
        assert_eq!(link_units_and_run(&dir, opt, &[&a, &b]), Some(0), "{opt}");
    }
}

/// A two-quad table in `.rodata`, a read-only named section, relro, `.data`,
/// a writable named section and `.bss`, each with a label at its end.
const END_LABEL_TABLES: &str = "\
.section .rodata\n.globl ro_tbl, ro_tbl_end\n.p2align 3\n\
ro_tbl: .quad 0x1111, 0x2222\nro_tbl_end:\n\
.section ro_named,\"a\"\n.globl rn_tbl, rn_tbl_end\n.p2align 3\n\
rn_tbl: .quad 0x3333, 0x4444\nrn_tbl_end:\n\
.section .data.rel.ro,\"aw\"\n.globl relro_tbl, relro_tbl_end\n.p2align 3\n\
relro_tbl: .quad 0x5555, 0x6666\nrelro_tbl_end:\n\
.data\n.globl rw_tbl, rw_tbl_end\n.p2align 3\n\
rw_tbl: .quad 0x7777, 0x8888\nrw_tbl_end:\n\
.section rw_named,\"aw\"\n.globl wn_tbl, wn_tbl_end\n.p2align 3\n\
wn_tbl: .quad 0x9999, 0xaaaa\nwn_tbl_end:\n\
.bss\n.globl bss_tbl, bss_tbl_end\n.p2align 3\n\
bss_tbl: .skip 16\nbss_tbl_end:\n";

/// Names each end label through inline asm, at its address and 8 bytes
/// before, and through pointer initializers. Exits with the count of wrong
/// addresses and values.
const END_LABEL_USES: &str = r#"#include <stdint.h>
extern const long long ro_tbl[], ro_tbl_end[], rn_tbl[], rn_tbl_end[];
extern const long long relro_tbl[], relro_tbl_end[];
extern long long rw_tbl[], rw_tbl_end[], wn_tbl[], wn_tbl_end[], bss_tbl[], bss_tbl_end[];
const long long *const ends[] = {ro_tbl_end, rn_tbl_end, relro_tbl_end,
                                 rw_tbl_end, wn_tbl_end, bss_tbl_end};
const long long *const lasts[] = {ro_tbl_end - 1, rn_tbl_end - 1, relro_tbl_end - 1,
                                  rw_tbl_end - 1, wn_tbl_end - 1, bss_tbl_end - 1};
const long long *const starts[] = {ro_tbl, rn_tbl, relro_tbl, rw_tbl, wn_tbl, bss_tbl};
#if defined(__APPLE__)
#define CSYM(name) "_" name
#else
#define CSYM(name) name
#endif
#if defined(__x86_64__)
#define ADDR(r, sym) __asm__("lea " CSYM(sym) "(%%rip), %0" : "=r"(r))
#define LOAD(r, sym) __asm__ volatile("movq " CSYM(sym) "(%%rip), %0" : "=r"(r) :: "memory")
#define SAME(r, sym, v) __asm__ volatile( \
    "movl $0, %0\n\tcmpq $" #v ", " CSYM(sym) "(%%rip)\n\tsete %b0" : "=&q"(r) :: "cc", "memory")
#else
#define ADDR(r, sym) __asm__("adrp %0, " CSYM(sym) "\n\tadd %0, %0, :lo12:" CSYM(sym) : "=r"(r))
#define LOAD(r, sym) \
    __asm__ volatile("adrp %0, " CSYM(sym) "\n\tldr %0, [%0, :lo12:" CSYM(sym) "]" : "=r"(r) :: "memory")
#define SAME(r, sym, v) (r = 1)
#endif
#define CHECK(t, last) do { \
    uintptr_t u_; long long v_; int s_; \
    ADDR(u_, #t "_tbl_end"); bad += u_ != (uintptr_t)(t##_tbl + 2); \
    ADDR(u_, #t "_tbl_end-8"); bad += u_ != (uintptr_t)(t##_tbl + 1); \
    LOAD(v_, #t "_tbl_end-8"); bad += v_ != last; \
    SAME(s_, #t "_tbl_end-8", last); bad += s_ != 1; \
    bad += t##_tbl_end - t##_tbl != 2; \
} while (0)
int main(void) {
    int bad = 0;
    bss_tbl[1] = 0x1234;
    CHECK(ro, 0x2222);
    CHECK(rn, 0x4444);
    CHECK(relro, 0x6666);
    CHECK(rw, 0x8888);
    CHECK(wn, 0xaaaa);
    CHECK(bss, 0x1234);
    for (int i = 0; i < 6; i++)
        bad += ends[i] != starts[i] + 2 || lasts[i] != starts[i] + 1 || *lasts[i] != starts[i][1];
    return bad;
}
"#;

#[test]
fn a_label_at_its_sections_end_names_that_sections_end() {
    let dir = tempdir("end-labels");
    let names = ["ro", "rn", "relro", "rw", "wn", "bss"]
        .map(|t| [format!("{t}_tbl"), format!("{t}_tbl_end")]);
    let names: Vec<&str> = names.iter().flatten().map(String::as_str).collect();
    let tables = host_c_symbols(END_LABEL_TABLES, &names);
    let tables = write_source(&dir, "tables.s", &tables);
    let uses = write_source(&dir, "uses.c", END_LABEL_USES);
    let (tables, uses) = (tables.as_path(), uses.as_path());
    for opt in ["-O0", "-O"] {
        for (order, units) in [("last", [uses, tables]), ("first", [tables, uses])] {
            let status = link_units_and_run(&dir, opt, &units);
            assert_eq!(status, Some(0), "{opt}, tables linked {order}");
        }
    }
}

/// A label in an empty named section after another empty one, and a label
/// at the end of `.data` that the next `.data` section follows in one run.
const SECTION_START_LABELS: &str = "\
.section aaa_empty,\"aw\"\n\
.section bbb_empty,\"aw\"\n.globl empty_lb\nempty_lb:\n\
.data\n.globl adj_a, adj_a_end\n.p2align 3\nadj_a: .quad 1\nadj_a_end:\n\
.section .data.next,\"aw\"\n.globl adj_b\n.p2align 3\nadj_b: .quad 2\n";

const SECTION_START_USES: &str = "extern char empty_lb[], __start_bbb_empty[];\n\
extern char adj_a[], adj_a_end[], adj_b[];\n\
int main(void) {\n\
    return (empty_lb != __start_bbb_empty) + 2 * (adj_a_end != adj_a + 8)\n\
        + 4 * (adj_b != adj_a_end);\n\
}\n";

#[test]
fn a_label_in_an_empty_section_names_that_section() {
    let dir = tempdir("empty-section-labels");
    let labels = host_c_symbols(
        SECTION_START_LABELS,
        &["empty_lb", "adj_a", "adj_a_end", "adj_b"],
    );
    let labels = write_source(&dir, "labels.s", &labels);
    let uses = write_source(&dir, "uses.c", SECTION_START_USES);
    let (labels, uses) = (labels.as_path(), uses.as_path());
    for (order, units) in [("last", [uses, labels]), ("first", [labels, uses])] {
        let status = link_units_and_run(&dir, "-O0", &units);
        assert_eq!(status, Some(0), "labels linked {order}");
    }
}

/// Records the order of the `.init` fragments, the constructor and the
/// destructor; the `.fini` fragment exits 7 when all ran in the gABI order.
#[cfg(target_os = "linux")]
const INIT_FINI_STEPS: &str = "#include <unistd.h>\n\
int seq;\n\
void step_a(void) { seq = seq * 10 + 1; }\n\
void step_b(void) { seq = seq * 10 + 2; }\n\
__attribute__((constructor)) static void ctor(void) { seq = seq * 10 + 3; }\n\
__attribute__((destructor)) static void dtor(void) { seq = seq * 10 + 4; }\n\
void fini_check(void) { _exit(seq == 1234 ? 7 : 9); }\n\
int main(void) { return seq == 123 ? 0 : 1; }\n";

// `.init` and `.fini` fragments run as crti.o and crtn.o bracket them: in
// input order, before the constructors and after the
// destructors. The first fragment's section is named without flags.
#[cfg(target_os = "linux")]
#[test]
fn init_and_fini_fragments_run_around_constructors_and_destructors() {
    let dir = tempdir("init-fini");
    let (call, progbits) = if cfg!(target_arch = "aarch64") {
        ("bl", "%progbits")
    } else {
        ("call", "@progbits")
    };
    let first = format!(
        ".section .init\n\t{call} step_a\n.section .fini,\"ax\",{progbits}\n\t{call} fini_check\n"
    );
    let second = format!(".section .init,\"ax\",{progbits}\n\t{call} step_b\n");
    let steps = write_source(&dir, "steps.c", INIT_FINI_STEPS);
    let first = write_source(&dir, "first.s", &first);
    let second = write_source(&dir, "second.s", &second);
    let units = [steps.as_path(), first.as_path(), second.as_path()];
    assert_eq!(link_units_and_run(&dir, "-O0", &units), Some(7));
}

// Gated on Linux: same end-to-end exec + native-ELF-only
// constraint as `two_sources_compile_separately_then_link`.
#[cfg(target_os = "linux")]
#[test]
fn archive_resolves_via_minus_l_search() {
    let dir = tempdir("archive-l");
    write_source(
        &dir,
        "util.c",
        "int doubled(int n) { return n + n; }\nint trebled(int n) { return n * 3; }\n",
    );
    write_source(
        &dir,
        "main.c",
        "extern int doubled(int);\nextern int trebled(int);\nint main() { return doubled(7) + trebled(8); }\n",
    );
    // Bundle util.c into libutil.a via --ar.
    run(
        Command::new(badc())
            .arg("--ar")
            .arg("-o")
            .arg(dir.join("libutil.a"))
            .arg(dir.join("util.c"))
            .current_dir(&dir),
        "build archive",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("main.c"))
            .arg("-L")
            .arg(&dir)
            .arg("-l")
            .arg("util")
            .current_dir(&dir),
        "link via -l util",
    );
    let out = Command::new(&exe).output().expect("run prog");
    // 14 + 24 = 38.
    assert_eq!(out.status.code(), Some(38), "exit code mismatch");
}

#[test]
fn archive_members_are_pulled_on_demand() {
    // Archive semantics (SysV ar / ELF linker practice): a member
    // joins the link iff it defines a still-undefined symbol,
    // iterated to a fixpoint. An unreferenced member must stay out
    // even when it carries an unresolvable reference of its own or
    // defines a name the program also defines.
    let dir = tempdir("archive-on-demand");
    write_source(
        &dir,
        "m1.c",
        "extern int chain(void);\nint used(void) { return 11 + chain(); }\n",
    );
    // Pulled only through m1's reference (fixpoint).
    write_source(&dir, "m2.c", "int chain(void) { return 20; }\n");
    // Never referenced: its undefined `never_defined` must not fail
    // the link.
    write_source(
        &dir,
        "m3.c",
        "extern int never_defined(void);\nint unused_entry(void) { return never_defined(); }\n",
    );
    // Never referenced: its `helper` must not collide with main.c's.
    write_source(&dir, "m4.c", "int helper(void) { return 99; }\n");
    write_source(
        &dir,
        "main.c",
        "extern int used(void);\nint helper(void) { return 1; }\n\
         int main(void) { return used() + helper(); }\n",
    );
    run(
        Command::new(badc())
            .arg("--ar")
            .arg("-o")
            .arg(dir.join("libt.a"))
            .arg(dir.join("m1.c"))
            .arg(dir.join("m2.c"))
            .arg(dir.join("m3.c"))
            .arg(dir.join("m4.c"))
            .current_dir(&dir),
        "build archive",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("main.c"))
            .arg(dir.join("libt.a"))
            .current_dir(&dir),
        "link against the archive",
    );
    let out = Command::new(&exe).output().expect("run prog");
    // 11 + 20 + 1 = 32.
    assert_eq!(
        out.status.code(),
        Some(32),
        "exit code mismatch: stderr={:?}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Build `libt.a` from `members`, link `main` against it, and run it.
fn link_with_archive(tag: &str, members: &[(&str, &str)], main: &str) -> Option<i32> {
    let dir = tempdir(tag);
    let mut ar = Command::new(badc());
    ar.arg("--ar")
        .arg("-o")
        .arg(dir.join("libt.a"))
        .current_dir(&dir);
    for (name, src) in members {
        write_source(&dir, name, src);
        ar.arg(dir.join(name));
    }
    run(&mut ar, "build archive");
    write_source(&dir, "main.c", main);
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("main.c"))
            .arg(dir.join("libt.a"))
            .current_dir(&dir),
        "link against the archive",
    );
    Command::new(&exe).output().expect("run prog").status.code()
}

/// gABI, Symbol Table: a member is extracted for a name still undefined
/// that it defines globally or weakly, as GNU ld 2.47 extracts it.
#[test]
fn archive_members_are_pulled_for_weak_definitions() {
    let code = link_with_archive(
        "archive-weak-def",
        &[("w.c", "__attribute__((weak)) int foo(void) { return 7; }\n")],
        "extern int foo(void);\nint main(void) { return foo(); }\n",
    );
    assert_eq!(code, Some(7));
}

/// An absolute definition is a definition: GNU ld 2.47 extracts the
/// member that sets one.
#[cfg(target_os = "linux")]
#[test]
fn archive_members_are_pulled_for_absolute_definitions() {
    let code = link_with_archive(
        "archive-abs-def",
        &[("a.c", "__asm__(\".globl absym\\n.set absym, 0x20\");\n")],
        "extern char absym[];\nint main(void) { return (int)(long)absym; }\n",
    );
    assert_eq!(code, Some(0x20));
}

/// gcc's and GNU ld's `-u <symbol>`: the archive member defining the
/// symbol joins the link though nothing references it, so its constructor
/// runs; without it the member stays out.
#[test]
fn minus_u_pulls_the_member_defining_the_symbol() {
    let dir = tempdir("archive-u");
    write_source(
        &dir,
        "member.c",
        "#include <stdio.h>\nint pulled_in(void) { return 0; }\n\
         __attribute__((constructor)) static void announce(void) { puts(\"pulled\"); }\n",
    );
    write_source(&dir, "main.c", "int main(void) { return 0; }\n");
    run(
        Command::new(badc())
            .args(["--ar", "-o"])
            .arg(dir.join("libu.a"))
            .arg(dir.join("member.c"))
            .current_dir(&dir),
        "build archive",
    );
    let forms: [&[&str]; 5] = [
        &[],
        &["-u", "pulled_in"],
        &["-upulled_in"],
        &["--undefined=pulled_in"],
        &["-Wl,-u,pulled_in"],
    ];
    for (k, form) in forms.into_iter().enumerate() {
        let exe = dir.join(format!("prog{k}"));
        run(
            Command::new(badc())
                .arg("-o")
                .arg(&exe)
                .arg(dir.join("main.c"))
                .args(form)
                .arg("-L")
                .arg(&dir)
                .arg("-lu")
                .current_dir(&dir),
            "link",
        );
        let out = Command::new(&exe).output().expect("run prog");
        let expect = if form.is_empty() { "" } else { "pulled" };
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).trim_end(),
            expect,
            "{form:?}"
        );
    }
}

// The embedded on-demand sources join the member pool only when
// selection over the real archives stalls with a symbol still
// undefined. Host-independent: cross-links windows-x64 PEs, where
// the pool is never preprocessed away, and reads the `rtlib` phase
// of the BADC_LINK_STATS report -- present iff the pool compiled.
#[test]
fn on_demand_runtime_sources_compile_only_when_a_symbol_needs_them() {
    let dir = tempdir("lazy-rtlib");
    write_source(&dir, "plain.c", "int main(void) { return 0; }\n");
    // fnmatch has no msvcrt definition; the bundled pattern.c
    // supplies it, so this link stalls until the pool joins.
    write_source(
        &dir,
        "match.c",
        "#include <fnmatch.h>\nint main(void) { return fnmatch(\"a*\", \"abc\", 0); }\n",
    );
    let stats = |src: &str| -> String {
        let out = run(
            Command::new(badc())
                .env("BADC_LINK_STATS", "1")
                .arg("--target=windows-x64")
                .arg("-o")
                .arg(dir.join(src).with_extension("exe"))
                .arg(dir.join(src))
                .current_dir(&dir),
            "link windows-x64",
        );
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(err.contains("link stats"), "no stats line: {err}");
        err
    };
    let plain = stats("plain.c");
    assert!(
        !plain.contains(" rtlib="),
        "a fully resolved link compiled the on-demand sources: {plain}"
    );
    let matched = stats("match.c");
    assert!(
        matched.contains(" rtlib="),
        "the stalled link did not compile the on-demand sources: {matched}"
    );
}

// A link replaces its output rather than rewriting it, so a program that is
// still running does not block its own relink (ETXTBSY on Linux) and keeps
// running the image it started with.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn a_link_replaces_a_running_executable() {
    use std::process::Stdio;
    let dir = tempdir("busy-output");
    let src = |code: i32| {
        format!(
            "#include <stdio.h>\nint main(void) {{ while (getchar() != EOF) ; return {code}; }}\n"
        )
    };
    let link = |what: &str| {
        run(
            Command::new(badc())
                .args(["-q", "p.c", "-o", "p"])
                .current_dir(&dir),
            what,
        );
    };
    write_source(&dir, "p.c", &src(3));
    link("link p");
    let mut old = Command::new(dir.join("p"))
        .stdin(Stdio::piped())
        .spawn()
        .expect("start p");
    write_source(&dir, "p.c", &src(4));
    link("link over the running p");
    drop(old.stdin.take());
    assert_eq!(old.wait().expect("wait for p").code(), Some(3));
    let new = Command::new(dir.join("p"))
        .stdin(Stdio::null())
        .status()
        .expect("run the new p");
    assert_eq!(new.code(), Some(4));
    let mut names: Vec<_> = std::fs::read_dir(&dir)
        .expect("list")
        .map(|e| e.expect("entry").file_name())
        .collect();
    names.sort();
    assert_eq!(names, ["p", "p.c"]);
}

// Inputs enter the link in command-line order: constructors of one priority
// run in that order, whether a unit comes as a source or an object, and a
// `--whole-archive` member joins the link unreferenced, at its archive's
// place.
#[test]
fn inputs_enter_the_link_in_command_line_order() {
    let dir = tempdir("link-order");
    for u in ["a", "b", "w"] {
        write_source(
            &dir,
            &format!("{u}.c"),
            &format!(
                "extern char order[8];\nextern int seen;\n\
                 __attribute__((constructor)) static void ctor_{u}(void) {{ order[seen++] = '{u}'; }}\n"
            ),
        );
    }
    write_source(
        &dir,
        "m.c",
        "#include <stdio.h>\nchar order[8];\nint seen;\n\
         int main(void) { fputs(order, stdout); return 0; }\n",
    );
    run(
        Command::new(badc())
            .args(["-q", "-c", "a.c", "b.c", "w.c"])
            .current_dir(&dir),
        "compile the units",
    );
    run(
        Command::new(badc())
            .args(["--ar", "-o", "libw.a", "w.o"])
            .current_dir(&dir),
        "archive w.o",
    );
    for (k, (inputs, want)) in [
        (&["m.c", "a.o", "b.o"][..], "ab"),
        (&["m.c", "b.o", "a.o"], "ba"),
        (&["b.c", "m.c", "a.o"], "ba"),
        (&["a.o", "m.c", "b.c"], "ab"),
        (&["m.c", "libw.a", "a.o"], "a"),
        (
            &[
                "b.o",
                "-Wl,--whole-archive",
                "libw.a",
                "-Wl,--no-whole-archive",
                "m.c",
                "a.o",
            ],
            "bwa",
        ),
    ]
    .into_iter()
    .enumerate()
    {
        // A program just run may still be mapped by a scanner, so each
        // link writes a new file.
        let exe = dir.join(format!("prog{k}{}", std::env::consts::EXE_SUFFIX));
        run(
            Command::new(badc())
                .arg("-q")
                .args(inputs)
                .arg("-o")
                .arg(&exe)
                .current_dir(&dir),
            "link",
        );
        let out = run(&mut Command::new(&exe), "run the program");
        assert_eq!(String::from_utf8_lossy(&out.stdout), want, "{inputs:?}");
    }
}

// An ELF link takes archives in order: an archive answers only the
// references made ahead of it, a group's archives rescan together, and a
// shared library answers the names it exports from its place on. A
// Mach-O link searches every archive, as ld64 does.
#[test]
fn an_elf_link_takes_archives_where_the_command_line_puts_them() {
    let dir = tempdir("archive-order");
    write_source(&dir, "x.c", "int pick(void) { return 1; }\n");
    write_source(&dir, "y.c", "int pick(void) { return 2; }\n");
    write_source(
        &dir,
        "s.c",
        "int pick(void);\nint second(void) { return pick(); }\n",
    );
    write_source(
        &dir,
        "m.c",
        "int second(void);\nint main(void) { return second(); }\n",
    );
    let badc_in = |args: &[&str]| {
        Command::new(badc())
            .arg("-q")
            .args(args)
            .current_dir(&dir)
            .output()
            .expect("run badc")
    };
    // The ELF objects come last: the map checks below read them.
    for target in ["--target=macos-aarch64", "--target=linux-x64"] {
        let out = badc_in(&[target, "-c", "x.c", "y.c", "s.c", "m.c"]);
        assert!(out.status.success(), "{target}: compile");
        for (lib, obj) in [("libx.a", "x.o"), ("liby.a", "y.o"), ("libs.a", "s.o")] {
            let out = badc_in(&[target, "--ar", "-o", lib, obj]);
            assert!(out.status.success(), "{target}: archive {obj}");
        }
        let elf = target.ends_with("linux-x64");
        let out = badc_in(&[target, "libs.a", "liby.a", "m.o", "-o", "z"]);
        assert_eq!(
            out.status.success(),
            !elf,
            "{target}: archives ahead of m.o"
        );
        if elf {
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(err.contains("undefined reference to `second`"), "{err}");
        }
        let out = badc_in(&[target, "m.o", "liby.a", "libs.a", "-o", "z"]);
        assert_eq!(out.status.success(), !elf, "{target}: liby.a ahead of s.o");
        for group in [
            &["-Wl,--start-group", "-ly", "-ls", "-Wl,--end-group"][..],
            &["-Wl,-(", "liby.a", "libs.a", "-Wl,-)"],
        ] {
            let out = badc_in(&[&[target, "m.o", "-L."][..], group, &["-o", "z"]].concat());
            assert!(out.status.success(), "{target}: {group:?}");
        }
    }
    // `pick` comes from the archive after its referrer; a shared library
    // ahead of an archive answers it instead.
    let out = badc_in(&[
        "--target=linux-x64",
        "-shared",
        "--export-all",
        "y.c",
        "-o",
        "libyy.so",
    ]);
    assert!(out.status.success(), "build libyy.so");
    for (inputs, pulled) in [
        (&["m.o", "libx.a", "s.o", "liby.a"][..], "liby.a(y.o)"),
        (&["m.o", "s.o", "libx.a", "liby.a"], "libx.a(x.o)"),
        (&["m.o", "-L.", "-lyy", "s.o", "libx.a"], ""),
    ] {
        let out = badc_in(
            &[
                &["--target=linux-x64"][..],
                inputs,
                &["-o", "z", "-Map", "z.map"],
            ]
            .concat(),
        );
        assert!(out.status.success(), "{inputs:?}");
        let map = std::fs::read_to_string(dir.join("z.map")).expect("read the map");
        for member in ["libx.a(x.o)", "liby.a(y.o)"] {
            assert_eq!(
                map.contains(member),
                member == pulled,
                "{inputs:?}: {member}"
            );
        }
    }
}

// A cross link reads none of the host's libraries. The host's C
// library exports names the target's does not -- `fnmatch` is one
// glibc has and msvcrt lacks -- and resolving a reference against the
// host's would import a name the target's C library cannot supply,
// producing an image the loader rejects. The bundled sources define it
// instead, so the name stays out of the import table.
#[test]
fn a_cross_link_does_not_import_host_libc_names() {
    let dir = tempdir("cross-host-libc");
    let src = write_source(
        &dir,
        "match.c",
        "#include <fnmatch.h>\nint main(void) { return fnmatch(\"a*\", \"abc\", 0); }\n",
    );
    let exe = dir.join("match.exe");
    run(
        Command::new(badc())
            .arg("--target=windows-x64")
            .arg("-o")
            .arg(&exe)
            .arg(&src)
            .current_dir(&dir),
        "link windows-x64",
    );
    let image = std::fs::read(&exe).expect("read the image");
    // An import name is the only place a PE image spells a symbol.
    assert!(
        !image.windows(b"fnmatch".len()).any(|w| w == b"fnmatch"),
        "`fnmatch` reached the import table of {}",
        exe.display()
    );
}

// A shared library resolves a reference into a load-time import of the
// library the image depends on, so one in another container or for
// another architecture cannot supply it: the reference would bind to a
// library the image never loads (on PE, to the C library its bindings
// name). Both mismatches are a diagnostic, not an image.
#[test]
fn a_shared_library_for_another_target_is_refused() {
    let dir = tempdir("foreign-shared-lib");
    let lib_src = write_source(&dir, "ext.c", "int ext_fn(void) { return 3; }\n");
    let main_src = write_source(
        &dir,
        "main.c",
        "int ext_fn(void);\nint main(void) { return ext_fn(); }\n",
    );
    // An ELF shared object under each spelling a `-l` search accepts.
    for name in ["libext.dll", "libext.so"] {
        run(
            Command::new(badc())
                .arg("--target=linux-x64")
                .arg("--shared")
                .arg("-o")
                .arg(dir.join(name))
                .arg(&lib_src)
                .current_dir(&dir),
            "build the ELF shared library",
        );
    }
    let refused = |target: &str, want: &str| {
        let out = Command::new(badc())
            .arg(format!("--target={target}"))
            .arg("-o")
            .arg(dir.join("out"))
            .arg(&main_src)
            .arg(format!("-L{}", dir.display()))
            .arg("-lext")
            .current_dir(&dir)
            .output()
            .expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(
            !out.status.success() && err.contains(want),
            "{target}: expected a diagnostic naming {want}, got status={} stderr={err}",
            out.status
        );
    };
    // Container mismatch: an ELF library cannot back a PE import.
    refused("windows-x64", "PE/COFF");
    // Architecture mismatch, both sides ELF.
    refused("linux-aarch64", "arm64");
}

// An archive-only invocation is a valid link: the members supply the
// objects and `main` is pulled by the runtime's reference to it. The
// input-emptiness check must count archives, not just sources/objects.
#[cfg(target_os = "linux")]
#[test]
fn archive_only_invocation_links_and_pulls_main() {
    let dir = tempdir("archive-only");
    write_source(&dir, "prog.c", "int main(void) { return 7; }\n");
    run(
        Command::new(badc())
            .arg("--ar")
            .arg("-o")
            .arg(dir.join("libprog.a"))
            .arg(dir.join("prog.c"))
            .current_dir(&dir),
        "build archive",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("libprog.a"))
            .current_dir(&dir),
        "link archive-only",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(out.status.code(), Some(7), "exit code mismatch");
}

// A freestanding image's entry may live in a pre-compiled object; the
// defined-entry check must run after `.o` inputs are parsed, not before.
#[cfg(target_os = "linux")]
#[test]
fn freestanding_entry_defined_in_object_links() {
    let dir = tempdir("freestanding-obj");
    write_source(&dir, "fs.c", "void __c5_entry(void) { }\n");
    run(
        Command::new(badc())
            .arg("-c")
            .arg(dir.join("fs.c"))
            .arg("-o")
            .arg(dir.join("fs.o"))
            .current_dir(&dir),
        "compile -c",
    );
    let bin = dir.join("fs.bin");
    run(
        Command::new(badc())
            .arg("--freestanding")
            .arg(dir.join("fs.o"))
            .arg("-o")
            .arg(&bin)
            .current_dir(&dir),
        "freestanding link with entry in object",
    );
    assert!(bin.exists(), "freestanding image was not produced");
}

// A slot may name the label that ends the text, or a function whose last
// byte ends it: the code length closes the link's pc map, as it closes the
// lowering's. Freestanding, so nothing follows the unit's code; linked for
// linux-x64 on every host and run there.
#[test]
fn a_slot_naming_the_end_of_the_text_links() {
    let dir = tempdir("text-end-slot");
    let pad = "__asm__(\".text\\n.p2align 4\\n.globl pad16\\npad16:\\n\"\n\
               \".byte 0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90,0x90\\n\"\n";
    let exit = "__asm__ volatile(\"syscall\" : : \"a\"(60L), \"D\"(code) : \"rcx\", \"r11\", \"memory\");\n\
                for (;;) {\n}\n";
    let end = write_source(
        &dir,
        "end.c",
        &format!(
            "{pad}\".byte 0xc3\\n.globl text_end_mark\\ntext_end_mark:\\n\");\n\
             extern char text_end_mark[];\nextern char pad16[];\n\
             static char *end_p = text_end_mark;\n\
             void __c5_entry(void) {{\nlong code = end_p - pad16;\n{exit}}}\n"
        ),
    );
    let last = write_source(
        &dir,
        "last.c",
        &format!(
            "{pad}\".globl one_byte_ret\\none_byte_ret:\\n.byte 0xc3\\n\");\n\
             void one_byte_ret(void);\nstatic void (*fp)(void) = one_byte_ret;\n\
             void __c5_entry(void) {{\nlong code = 7;\nfp();\n{exit}}}\n"
        ),
    );
    for (src, want) in [(&end, 16), (&last, 7)] {
        let bin = src.with_extension("bin");
        run(
            Command::new(badc())
                .args(["--freestanding", "--target=linux-x64", "-o"])
                .arg(&bin)
                .arg(src)
                .current_dir(&dir),
            "freestanding link",
        );
        if cfg!(all(target_os = "linux", target_arch = "x86_64")) {
            let out = Command::new(&bin).output().expect("run image");
            assert_eq!(out.status.code(), Some(want), "{}", src.display());
        }
    }
}

// The freestanding entry is a link root: an archive member that only
// defines the entry must be pulled so the image links.
#[cfg(target_os = "linux")]
#[test]
fn freestanding_entry_from_archive_is_pulled() {
    let dir = tempdir("freestanding-archive");
    write_source(&dir, "fs.c", "void __c5_entry(void) { }\n");
    run(
        Command::new(badc())
            .arg("--ar")
            .arg("-o")
            .arg(dir.join("libfs.a"))
            .arg(dir.join("fs.c"))
            .current_dir(&dir),
        "build archive",
    );
    let bin = dir.join("fs.bin");
    run(
        Command::new(badc())
            .arg("--freestanding")
            .arg(dir.join("libfs.a"))
            .arg("-o")
            .arg(&bin)
            .current_dir(&dir),
        "freestanding link with entry in archive",
    );
    assert!(bin.exists(), "freestanding image was not produced");
}

// `--entry=<sym>` / `--subsystem=<kind>` set the image entry and PE
// subsystem at the link step, so a link of precompiled `.o` inputs (which
// carry no `#pragma entrypoint` / `#pragma subsystem`) still stamps them.
// Host-independent: cross-compiles a windows-x64 PE and inspects its
// header. The link succeeding at all proves `--entry` was honored -- the
// object defines only `my_efi_entry`, so a freestanding link that ignored
// the flag would fail on the missing default `__c5_entry`.
#[test]
fn cli_entry_and_subsystem_stamp_a_precompiled_object_link() {
    let dir = tempdir("cli-entry-subsystem");
    let src = write_source(
        &dir,
        "ent.c",
        "unsigned long long my_efi_entry(void *h, void *st) { (void)h; (void)st; return 0; }\n",
    );
    run(
        Command::new(badc())
            .arg("-c")
            .arg("--target=windows-x64")
            .arg(&src)
            .arg("-o")
            .arg(dir.join("ent.o"))
            .current_dir(&dir),
        "compile -c windows-x64",
    );
    let efi = dir.join("app.efi");
    run(
        Command::new(badc())
            .arg("--freestanding")
            .arg("--target=windows-x64")
            .arg("--entry=my_efi_entry")
            .arg("--subsystem=efi_application")
            .arg(dir.join("ent.o"))
            .arg("-o")
            .arg(&efi)
            .current_dir(&dir),
        "link .o with --entry/--subsystem",
    );
    let b = std::fs::read(&efi).expect("read app.efi");
    let pe = u32::from_le_bytes(b[0x3c..0x40].try_into().unwrap()) as usize;
    assert_eq!(&b[pe..pe + 4], b"PE\0\0", "not a PE image");
    let opt = pe + 24;
    let magic = u16::from_le_bytes(b[opt..opt + 2].try_into().unwrap());
    assert_eq!(magic, 0x020b, "expected PE32+ (0x20b), got {magic:#x}");
    let subsystem = u16::from_le_bytes(b[opt + 68..opt + 70].try_into().unwrap());
    assert_eq!(
        subsystem, 10,
        "expected IMAGE_SUBSYSTEM_EFI_APPLICATION (10)"
    );
    let entry_rva = u32::from_le_bytes(b[opt + 16..opt + 20].try_into().unwrap());
    assert_ne!(
        entry_rva, 0,
        "AddressOfEntryPoint must resolve `my_efi_entry`"
    );
}

/// A named entry is a link root, as link.exe takes `/ENTRY`: a driver that
/// enters at a routine an archive member defines -- the WDK's
/// `GsDriverEntry`, in BufferOverflowFastFailK.lib -- pulls the member. An
/// entry nothing defines is the user's error, not the linker's.
#[test]
fn a_named_entry_pulls_the_archive_member_that_defines_it() {
    let dir = tempdir("a_named_entry_pulls_the_archive_member_that_defines_it");
    write_source(
        &dir,
        "gs.c",
        "long DriverEntry(void *d, void *r);\n\
         long GsDriverEntry(void *d, void *r) { return DriverEntry(d, r); }\n",
    );
    write_source(
        &dir,
        "drv.c",
        "long DriverEntry(void *d, void *r) { (void)d; (void)r; return 0; }\n",
    );
    for target in ["windows-x64", "windows-arm64"] {
        let t = format!("--target={target}");
        for unit in ["gs", "drv"] {
            run(
                Command::new(badc())
                    .args([&t, "-c", &format!("{unit}.c"), "-o", &format!("{unit}.o")])
                    .current_dir(&dir),
                "compile",
            );
        }
        std::fs::remove_file(dir.join("libgs.a")).ok();
        run(
            Command::new(badc())
                .args(["--ar", "rcs", "libgs.a", "gs.o"])
                .current_dir(&dir),
            "archive",
        );
        run(
            Command::new(badc())
                .args([&t, "--subsystem=driver", "--entry=GsDriverEntry"])
                .args(["drv.o", "libgs.a", "-o", "drv.sys"])
                .current_dir(&dir),
            "link with the entry in an archive member",
        );
        let image = std::fs::read(dir.join("drv.sys")).expect("read drv.sys");
        let opt = u32::from_le_bytes(image[0x3c..0x40].try_into().unwrap()) as usize + 24;
        let entry = u32::from_le_bytes(image[opt + 16..opt + 20].try_into().unwrap());
        assert_ne!(entry, 0, "{target}: the entry resolves");
        let out = Command::new(badc())
            .args([
                &t,
                "--subsystem=driver",
                "--entry=NoSuchEntry",
                "drv.o",
                "-o",
                "none.sys",
            ])
            .current_dir(&dir)
            .output()
            .expect("run badc");
        let text = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{target}: {text}");
        assert!(
            text.contains("the image entry `NoSuchEntry` is not defined in any input")
                && !text.contains("internal compiler error"),
            "{target}: {text}"
        );
    }
}

#[test]
fn compile_only_warns_when_link_pragmas_are_dropped() {
    // `#pragma subsystem` / `#pragma entrypoint` ride the in-memory
    // program of the invocation that links; an ET_REL object carries
    // neither. `-c` must say so instead of silently emitting an
    // object that later links as a console / default-entry image.
    let dir = tempdir("compile-only-pragmas");
    write_source(
        &dir,
        "gui.c",
        "#pragma subsystem(windows)\nint main(void) { return 0; }\n",
    );
    write_source(
        &dir,
        "ep.c",
        "#pragma entrypoint(my_entry)\nint my_entry(void) { return 0; }\n",
    );
    write_source(&dir, "plain.c", "int main(void) { return 0; }\n");
    let compile = |name: &str| -> String {
        let out = run(
            Command::new(badc())
                .arg("--target=windows-x64")
                .arg("-c")
                .arg(dir.join(name))
                .arg("-o")
                .arg(dir.join(name).with_extension("o"))
                .current_dir(&dir),
            "compile -c",
        );
        String::from_utf8_lossy(&out.stderr).into_owned()
    };
    let gui = compile("gui.c");
    assert!(gui.contains("#pragma subsystem"), "stderr: {gui}");
    let ep = compile("ep.c");
    assert!(ep.contains("#pragma entrypoint"), "stderr: {ep}");
    let plain = compile("plain.c");
    assert!(!plain.contains("warning"), "stderr: {plain}");
}

/// A PE program's entry function is the first of `main`, `wmain`, `WinMain`
/// and `wWinMain` its source, object or archive member defines, as link.exe
/// chooses; the ELF startup calls `main` alone, as glibc's does.
#[test]
fn a_pe_programs_entry_function_is_the_one_its_inputs_define() {
    let dir = tempdir("pe-entry-function");
    let units = [
        (
            "wm",
            "#include <wchar.h>\n\
             int __cdecl wmain(int argc, wchar_t *argv[])\n\
             { return argc == 1 && argv[0][0] != 0 ? 0 : 1; }\n",
        ),
        (
            "winm",
            "#include <windows.h>\n\
             int WINAPI WinMain(HINSTANCE h, HINSTANCE p, LPSTR cmd, int show)\n\
             { return h != 0 && p == 0 && cmd != 0 ? 0 : 1; }\n",
        ),
        (
            "wwinm",
            "#include <windows.h>\n\
             int WINAPI wWinMain(HINSTANCE h, HINSTANCE p, LPWSTR cmd, int show)\n\
             { return h != 0 && p == 0 && cmd != 0 ? 0 : 1; }\n",
        ),
    ];
    let host = if cfg!(target_arch = "x86_64") {
        "windows-x64"
    } else {
        "windows-arm64"
    };
    for target in ["windows-x64", "windows-arm64"] {
        for (name, body) in units {
            let src = write_source(&dir, &format!("{name}.c"), body);
            let obj = dir.join(format!("{name}-{target}.o"));
            let lib = dir.join(format!("lib{name}-{target}.a"));
            let badc_for = || {
                let mut c = Command::new(badc());
                c.arg(format!("--target={target}")).current_dir(&dir);
                c
            };
            run(
                badc_for().arg("-c").arg(&src).arg("-o").arg(&obj),
                "compile -c",
            );
            run(
                badc_for().arg("--ar").arg("-o").arg(&lib).arg(&obj),
                "archive",
            );
            let inputs: [&[&str]; 3] = [
                &[&format!("{name}.c")],
                &[&format!("{name}-{target}.o")],
                &["-L.", &format!("-l{name}-{target}")],
            ];
            for (k, args) in inputs.iter().enumerate() {
                let exe = dir.join(format!("{name}-{target}-{k}.exe"));
                run(badc_for().args(*args).arg("-o").arg(&exe), "link");
                if cfg!(windows) && target == host {
                    let status = Command::new(&exe).status().expect("run the image");
                    assert_eq!(status.code(), Some(0), "{name} {target} input {k}");
                }
            }
        }
    }
    let out = Command::new(badc())
        .args(["--target=linux-x64", "wm.c", "-o", "wm"])
        .current_dir(&dir)
        .output()
        .expect("run badc");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && err.contains("undefined reference to `main`"),
        "{err}"
    );
}

/// Without a stated subsystem a `WinMain` / `wWinMain` program is a GUI one and
/// any other a console one, as link.exe infers; `--subsystem=`, `-mwindows`,
/// `-mconsole` and `#pragma subsystem` state it.
#[test]
fn a_pe_programs_subsystem_follows_its_entry_function_unless_stated() {
    let dir = tempdir("pe-subsystem");
    let winmain = "#include <windows.h>\n\
                   int WINAPI WinMain(HINSTANCE h, HINSTANCE p, LPSTR c, int s) { return 0; }\n";
    let wwinmain = "#include <windows.h>\n\
                    int WINAPI wWinMain(HINSTANCE h, HINSTANCE p, LPWSTR c, int s) { return 0; }\n";
    let wmain = "#include <wchar.h>\nint wmain(int c, wchar_t **v) { return 0; }\n";
    let main = "int main(void) { return 0; }\n";
    let pragma = format!("#pragma subsystem(console)\n{winmain}");
    // The unit, the options, and IMAGE_SUBSYSTEM_WINDOWS_GUI (2) or _CUI (3).
    let cases: [(&str, &[&str], u16); 8] = [
        (winmain, &[], 2),
        (wwinmain, &[], 2),
        (wmain, &[], 3),
        (main, &[], 3),
        (winmain, &["--subsystem=console"], 3),
        (winmain, &["-mconsole"], 3),
        (main, &["-mwindows"], 2),
        (&pragma, &[], 3),
    ];
    let subsystem = |exe: &Path| {
        let image = std::fs::read(exe).unwrap();
        let pe = u32::from_le_bytes(image[0x3c..0x40].try_into().unwrap()) as usize;
        u16::from_le_bytes(image[pe + 92..pe + 94].try_into().unwrap())
    };
    for target in ["--target=windows-x64", "--target=windows-arm64"] {
        for (k, (src, opts, want)) in cases.iter().enumerate() {
            write_source(&dir, "u.c", src);
            let badc_for = || {
                let mut c = Command::new(badc());
                c.arg(target).args(*opts).current_dir(&dir);
                c
            };
            run(badc_for().args(["-c", "u.c", "-o", "u.o"]), "compile -c");
            let inputs: &[&str] = if k == 0 { &["u.c", "u.o"] } else { &["u.c"] };
            for input in inputs {
                let exe = dir.join("u.exe");
                run(badc_for().args([input, "-o"]).arg(&exe), "link");
                assert_eq!(subsystem(&exe), *want, "{target} {input} {opts:?}\n{src}");
            }
        }
    }
}

/// A `-l` naming a part of the target's C library that no search path holds
/// resolves through the C library badc describes -- glibc's, libSystem's
/// and on Windows libm and libpthread; a name the platform's toolchain does
/// not resolve is still refused, and a library on `-L` still wins.
#[test]
fn a_c_library_part_named_by_l_links_without_a_sysroot() {
    let dir = tempdir("c-library-parts");
    write_source(
        &dir,
        "p.c",
        "#include <math.h>\n#include <pthread.h>\n\
         int main(int argc, char **argv)\n\
         { (void)argv; return (int)sqrt(argc + 3.0) == 2 \
           && pthread_equal(pthread_self(), pthread_self()) ? 0 : 1; }\n",
    );
    write_source(&dir, "e.c", "int extra(void) { return 7; }\n");
    write_source(
        &dir,
        "x.c",
        "int extra(void);\nint main(void) { return extra() - 7; }\n",
    );
    let host = match (
        cfg!(target_os = "macos"),
        cfg!(windows),
        cfg!(target_arch = "aarch64"),
    ) {
        (true, _, _) => "macos-aarch64",
        (_, true, true) => "windows-arm64",
        (_, true, false) => "windows-x64",
        (_, _, true) => "linux-aarch64",
        _ => "linux-x64",
    };
    let elf: &[&str] = &["c", "m", "pthread", "dl", "rt", "util"];
    for (target, parts, refused) in [
        ("linux-x64", elf, "nosuch"),
        ("linux-aarch64", elf, "nosuch"),
        ("macos-aarch64", &["c", "m", "pthread", "dl"][..], "rt"),
        ("windows-x64", &["m", "pthread"][..], "dl"),
        ("windows-arm64", &["m", "pthread"][..], "dl"),
    ] {
        let t = format!("--target={target}");
        let exe = dir.join(format!("p-{target}.exe"));
        let ls: Vec<String> = parts.iter().map(|p| format!("-l{p}")).collect();
        run(
            Command::new(badc())
                .args([t.as_str(), "-q", "p.c"])
                .args(&ls)
                .arg("-o")
                .arg(&exe)
                .current_dir(&dir),
            &format!("{target} {ls:?}"),
        );
        if target == host {
            let status = Command::new(&exe).status().expect("run");
            assert_eq!(status.code(), Some(0), "{target}");
        }
        let out = Command::new(badc())
            .args([t.as_str(), "-q", "p.c", &format!("-l{refused}"), "-o"])
            .arg(&exe)
            .current_dir(&dir)
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains("cannot find"),
            "{target}: {err}"
        );
        let lib = dir.join(target);
        std::fs::create_dir_all(&lib).unwrap();
        let obj = lib.join("e.o");
        run(
            Command::new(badc())
                .args([t.as_str(), "-q", "-c", "e.c", "-o"])
                .arg(&obj)
                .current_dir(&dir),
            "compile -c",
        );
        run(
            Command::new(badc())
                .args(["--ar", "rcs"])
                .arg(lib.join("libm.a"))
                .arg(&obj)
                .current_dir(&dir),
            "archive",
        );
        run(
            Command::new(badc())
                .args([t.as_str(), "-q", "x.c", "-lm", "-o"])
                .arg(dir.join(format!("x-{target}.exe")))
                .arg(format!("-L{}", lib.display()))
                .current_dir(&dir),
            &format!("{target} -L libm.a"),
        );
    }
}

/// A unit with each way C and GNU C state a definition's visibility.
const VISIBILITY_UNIT: &str = "int counter = 5;\n\
    static int local(void) { return 1; }\n\
    __attribute__((visibility(\"hidden\"))) int hidden_fn(void) { return 2; }\n\
    __attribute__((visibility(\"default\"))) int api(void) { return 3 + local() + hidden_fn(); }\n\
    #pragma GCC visibility push(default)\n\
    int pushed(void) { return 4; }\n\
    #pragma GCC visibility pop\n\
    #pragma GCC visibility push(hidden)\n\
    int inner(void) { return 5; }\n\
    #pragma GCC visibility pop\n\
    extern int ext_decl(void);\n\
    int plain(void) { return 6; }\n";

/// An ELF or Mach-O shared library exports each external definition of
/// default visibility, functions and data; a hidden attribute or extent and
/// `-fvisibility=hidden` keep a name out, a default one keeps it in. A PE
/// DLL exports its `dllexport` names alone.
#[test]
fn a_shared_library_exports_its_default_visibility_definitions() {
    let dir = tempdir("shared-exports");
    write_source(&dir, "v.c", VISIBILITY_UNIT);
    write_source(
        &dir,
        "m.c",
        "int api(void);\nint plain(void);\nextern int counter;\n\
         int main(void) { return api() + plain() + counter - 17; }\n",
    );
    let names = [
        "api",
        "counter",
        "hidden_fn",
        "inner",
        "local",
        "plain",
        "pushed",
    ];
    let all: &[&str] = &["api", "counter", "plain", "pushed"];
    let host = if cfg!(target_os = "macos") {
        "macos-aarch64"
    } else if cfg!(target_arch = "aarch64") {
        "linux-aarch64"
    } else {
        "linux-x64"
    };
    for (target, lib) in [
        ("linux-x64", "libv.so"),
        ("linux-aarch64", "libv.so"),
        ("macos-aarch64", "libv.dylib"),
        ("windows-x64", "v.dll"),
    ] {
        for (opts, want) in [
            (&[][..], all),
            (&["-fvisibility=hidden"], &["api", "pushed"]),
        ] {
            let t = format!("--target={target}");
            let mut c = Command::new(badc());
            c.args([t.as_str(), "-q", "-shared"]).args(opts);
            run(
                c.args(["v.c", "-o", lib]).current_dir(&dir),
                "build the library",
            );
            let bytes = std::fs::read(dir.join(lib)).unwrap();
            let read = match target {
                "macos-aarch64" => badc::parse_mach_o_dylib(&bytes),
                "windows-x64" => badc::parse_pe_dll(&bytes),
                _ => badc::parse_shared_library(&bytes),
            };
            let read = read.expect("read the library");
            let exported: Vec<&str> = (names.iter().copied())
                .filter(|n| read.exports.contains(*n) || read.data_exports.contains(*n))
                .collect();
            let want = if target == "windows-x64" {
                &[][..]
            } else {
                want
            };
            assert_eq!(exported, want, "{target} {opts:?}");
            if opts.is_empty() && target == host && !cfg!(windows) {
                let exe = dir.join(format!("m-{target}"));
                run(
                    Command::new(badc())
                        .args([t.as_str(), "-q", "m.c", "-L.", "-lv", "-o"])
                        .arg(&exe)
                        .current_dir(&dir),
                    "link the program",
                );
                let status = Command::new(&exe)
                    .env("LD_LIBRARY_PATH", &*dir)
                    .env("DYLD_LIBRARY_PATH", &*dir)
                    .current_dir(&dir)
                    .status()
                    .expect("run");
                assert_eq!(status.code(), Some(0), "{target}");
            }
        }
    }
}

/// A dylib's reference no input defines fails the link, as under ld64's
/// default `-undefined error`. `-undefined warning`, `suppress` and
/// `dynamic_lookup`, given with `-Wl,` or to the driver, leave it for a
/// flat-namespace lookup at load time, `warning` naming it. An ELF shared
/// library allows the undefined name and links; `-undefined` is ld64's and
/// refused for an ELF or PE image.
#[test]
fn a_dylib_reference_no_input_defines_fails_as_under_ld64() {
    let dir = tempdir("macho-undefined");
    write_source(
        &dir,
        "bogus.c",
        "int nosuch_function_xyz(void);\nint f(void) { return nosuch_function_xyz(); }\n",
    );
    let link = |target: &str, args: &[&str]| {
        Command::new(badc())
            .arg(format!("--target={target}"))
            .args(["--shared", "bogus.c", "-o", "out.lib"])
            .args(args)
            .current_dir(&dir)
            .output()
            .expect("run badc")
    };
    let undefined = "undefined reference to `nosuch_function_xyz` [B6010]";
    let looked_up = "undefined reference to `nosuch_function_xyz`, looked up at load time [B6008]";
    for args in [&[][..], &["-Wl,-undefined,error"]] {
        let out = link("macos-aarch64", args);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains(undefined),
            "{args:?}: {err}"
        );
    }
    for (args, warns) in [
        (&["-Wl,-undefined,warning"][..], true),
        (&["-Wl,-undefined,suppress"], false),
        (&["-Wl,-undefined,dynamic_lookup"], false),
        (&["-undefined", "dynamic_lookup"], false),
    ] {
        let out = link("macos-aarch64", args);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{args:?}: {err}");
        assert_eq!(err.contains(looked_up), warns, "{args:?}: {err}");
    }
    let out = link("linux-x64", &[]);
    assert!(out.status.success(), "{out:?}");
    for target in ["linux-x64", "windows-x64"] {
        let out = link(target, &["-Wl,-undefined,dynamic_lookup"]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains("`-undefined` is not supported"),
            "{target}: {err}"
        );
    }
}

/// A dylib linked under `-undefined dynamic_lookup` takes the function it
/// leaves undefined from the program that loads it, through the flat
/// namespace.
#[test]
fn a_dynamic_lookup_dylib_takes_its_function_from_the_program() {
    let dir = tempdir("macho-dynamic-lookup");
    write_source(
        &dir,
        "plugin.c",
        "int host_value(void);\nint plugin_call(void) { return host_value() + 1; }\n",
    );
    write_source(
        &dir,
        "host.c",
        "#include <dlfcn.h>\n\
         int host_value(void) { return 41; }\n\
         int main(void)\n\
         { void *h = dlopen(\"./libplugin.dylib\", RTLD_NOW);\n\
           if (!h) return 2;\n\
           int (*call)(void) = (int (*)(void))dlsym(h, \"plugin_call\");\n\
           return call && call() == 42 ? 0 : 1; }\n",
    );
    let build = |args: &[&str]| {
        run(
            Command::new(badc())
                .arg("--target=macos-aarch64")
                .args(args)
                .current_dir(&dir),
            &format!("{args:?}"),
        )
    };
    build(&[
        "--shared",
        "plugin.c",
        "-Wl,-undefined,dynamic_lookup",
        "-o",
        "libplugin.dylib",
    ]);
    build(&["host.c", "-o", "host"]);
    if cfg!(target_os = "macos") {
        let status = Command::new(dir.join("host"))
            .current_dir(&dir)
            .status()
            .expect("run the program");
        assert_eq!(status.code(), Some(0));
    }
}

/// A `__try` scope table names a language handler. A UEFI image, which a
/// loader resolving no imports runs, takes one of its own and imports
/// nothing; a console image imports the C runtime's.
#[test]
fn an_efi_image_with_a_try_scope_imports_nothing() {
    let dir = tempdir("efi-seh");
    write_source(
        &dir,
        "seh.c",
        "#pragma entrypoint(efi_main)\n\
         static volatile int hits;\n\
         unsigned long long efi_main(void *image, void *table)\n\
         { __try { hits = 1; } __finally { hits += 2; }\n\
           return hits == 3 ? 0 : 1; }\n",
    );
    let import_dir = |image: &[u8]| {
        let pe = u32::from_le_bytes(image[0x3C..0x40].try_into().unwrap()) as usize;
        let entry = pe + 24 + 112 + 8;
        u64::from_le_bytes(image[entry..entry + 8].try_into().unwrap())
    };
    for target in ["windows-x64", "windows-arm64"] {
        let t = format!("--target={target}");
        run(
            Command::new(badc())
                .args([&t, "--subsystem=efi_application", "-ffreestanding"])
                .args(["seh.c", "-o", "seh.efi"])
                .current_dir(&dir),
            "efi link",
        );
        let image = std::fs::read(dir.join("seh.efi")).expect("read the image");
        assert_eq!(import_dir(&image), 0, "{target}: the EFI image imports");
        run(
            Command::new(badc())
                .args([&t, "--entry=efi_main", "seh.c", "-o", "seh.exe"])
                .current_dir(&dir),
            "console link",
        );
        let image = std::fs::read(dir.join("seh.exe")).expect("read the image");
        assert_ne!(
            import_dir(&image),
            0,
            "{target}: the console image imports nothing"
        );
        let text = String::from_utf8_lossy(&image);
        assert!(text.contains("__C_specific_handler"), "{target}");
    }
}

/// ld64's `-bundle` writes an `MH_BUNDLE` image that names itself by no
/// install name and enters nowhere; `-flat_namespace` clears `MH_TWOLEVEL`
/// and gives every import a flat lookup; `-bundle_loader` binds what the
/// executable exports to the main executable, which no load command names,
/// and an image that binds no library loads libSystem, as dyld requires of
/// one built against SDK 15.4 or later. A host `dlopen`s each form and the
/// bundle reaches the host's function.
/// A library carries no `MH_PIE`, and a non-Mach-O link refuses the options.
#[test]
fn a_bundle_loads_into_its_host() {
    const MH_BUNDLE: u32 = 0x8;
    const MH_TWOLEVEL: u32 = 0x80;
    const MH_PIE: u32 = 0x20_0000;
    const LC_MAIN: u32 = 0x8000_0028;
    const LC_ID_DYLIB: u32 = 0xD;
    const LC_LOAD_DYLIB: u32 = 0xC;
    let dir = tempdir("macho-bundle");
    write_source(
        &dir,
        "plugin.c",
        "int host_value(void);\nint plugin_fn(int x) { return x * 10 + host_value(); }\n",
    );
    write_source(
        &dir,
        "host.c",
        "#include <dlfcn.h>\n\
         int host_value(void) { return 7; }\n\
         int main(int argc, char **argv)\n\
         { void *h = dlopen(argv[1], RTLD_NOW);\n\
           if (!h) return 2;\n\
           int (*f)(int) = (int (*)(int))dlsym(h, \"plugin_fn\");\n\
           return f && f(4) == 47 ? 0 : 1; }\n",
    );
    let build = |args: &[&str]| {
        run(
            Command::new(badc())
                .arg("--target=macos-aarch64")
                .args(args)
                .current_dir(&dir),
            &format!("{args:?}"),
        )
    };
    build(&["host.c", "-o", "host"]);
    let u32le = |b: &[u8], o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    for (form, flat) in [
        (&["-undefined", "dynamic_lookup"][..], false),
        (&["-flat_namespace", "-undefined", "suppress"], true),
        (&["-bundle_loader", "host"], false),
    ] {
        build(&[&["-bundle", "plugin.c", "-o", "p.bundle"][..], form].concat());
        let image = std::fs::read(dir.join("p.bundle")).expect("read the bundle");
        let (filetype, ncmds, flags) = (u32le(&image, 12), u32le(&image, 16), u32le(&image, 24));
        assert_eq!(filetype, MH_BUNDLE, "{form:?}");
        assert_eq!(flags & MH_TWOLEVEL == 0, flat, "{form:?}: flags {flags:#x}");
        assert_eq!(flags & MH_PIE, 0, "{form:?}: flags {flags:#x}");
        let (mut off, mut loads) = (32, 0);
        for _ in 0..ncmds {
            let cmd = u32le(&image, off);
            assert!(
                cmd != LC_MAIN && cmd != LC_ID_DYLIB,
                "{form:?}: command {cmd:#x}"
            );
            if cmd == LC_LOAD_DYLIB {
                let name = &image[off + u32le(&image, off + 8) as usize..];
                assert!(!name.starts_with(b"host\0"), "{form:?}: loads the host");
                loads += 1;
            }
            off += u32le(&image, off + 4) as usize;
        }
        assert!(loads > 0, "{form:?}: loads no library");
        if cfg!(target_os = "macos") {
            let status = Command::new(dir.join("host"))
                .arg("./p.bundle")
                .current_dir(&dir)
                .status()
                .expect("run the host");
            assert_eq!(status.code(), Some(0), "{form:?}");
        }
    }
    for args in [
        &["--target=linux-x64", "-bundle"][..],
        &[
            "--target=macos-aarch64",
            "-bundle",
            "-bundle_loader",
            "p.bundle",
        ],
    ] {
        let out = Command::new(badc())
            .args(args)
            .args(["plugin.c", "-o", "p2"])
            .current_dir(&dir)
            .output()
            .expect("run badc");
        assert!(!out.status.success(), "{args:?} links");
    }
}

/// ld64 gives only an executable `__PAGEZERO` and `LC_LOAD_DYLINKER`: a
/// dylib's or a bundle's first segment is `__TEXT`, at address 0.
#[test]
fn a_mach_o_library_starts_at_zero_without_pagezero_or_a_dynamic_linker() {
    const LC_SEGMENT_64: u32 = 0x19;
    const LC_LOAD_DYLINKER: u32 = 0xE;
    let dir = tempdir("macho-library-base");
    write_source(&dir, "lib.c", "int lib_fn(int x) { return x + 1; }\n");
    write_source(&dir, "main.c", "int main(void) { return 0; }\n");
    let u32le = |b: &[u8], o: usize| u32::from_le_bytes(b[o..o + 4].try_into().unwrap());
    for (args, library) in [
        (&["-shared", "lib.c", "-o", "lib.dylib"][..], true),
        (&["-bundle", "lib.c", "-o", "lib.dylib"], true),
        (&["main.c", "-o", "lib.dylib"], false),
    ] {
        run(
            Command::new(badc())
                .arg("--target=macos-aarch64")
                .args(args)
                .current_dir(&dir),
            &format!("{args:?}"),
        );
        let image = std::fs::read(dir.join("lib.dylib")).expect("read the image");
        let (mut off, mut segments, mut dylinker) = (32, Vec::new(), false);
        for _ in 0..u32le(&image, 16) {
            match u32le(&image, off) {
                LC_SEGMENT_64 => {
                    let name = &image[off + 8..off + 24];
                    let name = String::from_utf8_lossy(name)
                        .trim_end_matches('\0')
                        .to_string();
                    let vmaddr = u64::from_le_bytes(image[off + 24..off + 32].try_into().unwrap());
                    segments.push((name, vmaddr));
                }
                LC_LOAD_DYLINKER => dylinker = true,
                _ => {}
            }
            off += u32le(&image, off + 4) as usize;
        }
        let first = if library {
            ("__TEXT".to_string(), 0)
        } else {
            ("__PAGEZERO".to_string(), 0)
        };
        assert_eq!(segments[0], first, "{args:?}: {segments:?}");
        assert_eq!(dylinker, !library, "{args:?}");
    }
}

/// A weak reference no input defines fails a Mach-O link, an executable's
/// or a dylib's, as ld64 reports it; under `-undefined dynamic_lookup` it
/// is a flat-namespace weak import, which dyld sets to 0 when no loaded
/// image defines it. An ELF link resolves it to 0, the gABI's value for an
/// unresolved weak symbol.
#[test]
fn a_weak_reference_no_input_defines_fails_a_mach_o_link() {
    let dir = tempdir("macho-weak-undefined");
    write_source(
        &dir,
        "fn.c",
        "int w_fn(void) __attribute__((weak));\nint main(void) { return w_fn ? 1 : 42; }\n",
    );
    write_source(
        &dir,
        "obj.c",
        "extern int w_obj __attribute__((weak_import));\nint main(void) { return &w_obj ? 1 : 42; }\n",
    );
    let link = |target: &str, src: &str, args: &[&str]| {
        Command::new(badc())
            .arg(format!("--target={target}"))
            .args([src, "-o", "img"])
            .args(args)
            .current_dir(&dir)
            .output()
            .expect("run badc")
    };
    for (src, name) in [("fn.c", "w_fn"), ("obj.c", "w_obj")] {
        let undefined = format!("undefined reference to `{name}` [B6010]");
        for args in [&[][..], &["--shared"], &["-Wl,-undefined,error"]] {
            let out = link("macos-aarch64", src, args);
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(
                !out.status.success() && err.contains(&undefined),
                "{src} {args:?}: {err}"
            );
        }
        let out = link("macos-aarch64", src, &["-Wl,-undefined,dynamic_lookup"]);
        assert!(out.status.success(), "{src}: {out:?}");
        if cfg!(target_os = "macos") {
            let status = Command::new(dir.join("img")).status().expect("run img");
            assert_eq!(status.code(), Some(42), "{src}");
        }
    }
    let out = link("linux-x64", "fn.c", &[]);
    assert!(out.status.success(), "{out:?}");
}

/// A weak reference a linked dylib defines binds as a weak import, as
/// under ld64: the program runs against the dylib, and against one of the
/// same install name lacking the names, each reference reading 0.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn a_weak_import_from_a_dylib_reads_zero_when_the_dylib_lacks_it() {
    let dir = tempdir("macos-weak-import");
    let lacking = dir.join("lacking");
    std::fs::create_dir_all(&lacking).expect("create the directory");
    let dep = "int dep_fn(void) { return 7; }\nint dep_var = 9;\n";
    write_source(&dir, "dep.c", dep);
    write_source(&lacking, "dep.c", "int dep_other(void) { return 0; }\n");
    write_source(
        &dir,
        "main.c",
        "int dep_fn(void) __attribute__((weak_import));\n\
         extern int dep_var __attribute__((weak));\n\
         int main(void)\n\
         { if (dep_fn && &dep_var) return dep_fn() == 7 && dep_var == 9 ? 0 : 1;\n\
           return dep_fn || &dep_var ? 2 : 42; }\n",
    );
    let install_name = dir.join("libdep.dylib");
    for d in [&*dir, &lacking] {
        let ok = Command::new("cc")
            .args(["-dynamiclib", "dep.c", "-o", "libdep.dylib"])
            .arg("-install_name")
            .arg(&install_name)
            .current_dir(d)
            .output()
            .is_ok_and(|o| o.status.success());
        if !ok {
            return; // no platform toolchain on this host
        }
    }
    run(
        Command::new(badc())
            .args(["main.c", "-L.", "-ldep", "-o", "prog"])
            .current_dir(&dir),
        "link against the dylib",
    );
    let status = Command::new(dir.join("prog")).status().expect("run prog");
    assert_eq!(status.code(), Some(0), "with the dylib's names");
    std::fs::rename(lacking.join("libdep.dylib"), &install_name).expect("swap the dylib");
    let status = Command::new(dir.join("prog")).status().expect("run prog");
    assert_eq!(status.code(), Some(42), "without the dylib's names");
}

/// A link input whose suffix names no kind, such as `X.OBJ`, `libx.LIB` or a
/// versioned `libx.so.1`, is read by content; a text file or a missing one
/// is still refused by name.
#[test]
fn a_link_input_of_an_unlisted_suffix_is_read_by_content() {
    let dir = tempdir("unlisted-suffix");
    write_source(&dir, "x.c", "int x(void) { return 3; }\n");
    write_source(
        &dir,
        "m.c",
        "int x(void);\nint main(void) { return x() - 3; }\n",
    );
    std::fs::write(dir.join("notes.txt"), "int x;\n").unwrap();
    let host = if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else {
        "x64"
    };
    for (os, shared) in [("linux", "libx.so.1"), ("windows", "X.Dll")] {
        let target = format!("--target={os}-{host}");
        let badc_for = |args: &[&str]| {
            let mut c = Command::new(badc());
            c.arg(&target).args(args).current_dir(&dir);
            c
        };
        run(&mut badc_for(&["-c", "x.c", "-o", "X.OBJ"]), "compile -c");
        run(
            Command::new(badc())
                .args(["--ar", "rcs", "libx.LIB", "X.OBJ"])
                .current_dir(&dir),
            "archive",
        );
        run(
            &mut badc_for(&["-shared", "--export-all", "x.c", "-o", shared]),
            "build the shared library",
        );
        for (k, input) in ["X.OBJ", "libx.LIB", shared].into_iter().enumerate() {
            let exe = format!("m-{os}-{k}.exe");
            run(
                &mut badc_for(&["m.c", input, "-o", &exe]),
                &format!("{target} {input}"),
            );
            let native =
                cfg!(target_os = "linux") && os == "linux" || cfg!(windows) && os == "windows";
            if native {
                let status = Command::new(dir.join(&exe))
                    .env("LD_LIBRARY_PATH", &*dir)
                    .current_dir(&dir)
                    .status()
                    .expect("run");
                assert_eq!(status.code(), Some(0), "{target} {input}");
            }
        }
        for (input, why) in [
            ("notes.txt", "none of them"),
            ("gone.LIB", "cannot read it"),
        ] {
            let out = badc_for(&["m.c", input, "-o", "m.exe"]).output().unwrap();
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(
                !out.status.success() && err.contains(why),
                "{target} {input}: {err}"
            );
        }
    }
}

#[test]
fn unresolved_extern_function_fails_link() {
    let dir = tempdir("unresolved");
    write_source(
        &dir,
        "only.c",
        "extern int missing(int);\nint main() { return missing(7); }\n",
    );
    let result = Command::new(badc())
        .arg("-o")
        .arg(dir.join("prog"))
        .arg(dir.join("only.c"))
        .current_dir(&dir)
        .output()
        .expect("invoke badc");
    assert!(
        !result.status.success(),
        "link should have failed: stderr={:?}",
        String::from_utf8_lossy(&result.stderr)
    );
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("undefined reference") && stderr.contains("missing"),
        "expected 'undefined reference to missing' in stderr, got: {stderr}"
    );
}

/// The ar persona follows POSIX ar: two `q` calls build the library one `rcs`
/// call does, and `t`, `r`, `d` and `x` list, replace, delete and extract;
/// argv[0] `*-ar` and `*-ranlib` select the personas beside `--ar -o`.
#[test]
fn the_ar_persona_builds_a_library_over_several_calls() {
    let dir = tempdir("ar-persona");
    write_source(&dir, "a1.c", "int f(void) { return 1; }\n");
    write_source(&dir, "b1.c", "int g(void) { return 2; }\n");
    write_source(
        &dir,
        "m.c",
        "int f(void); int g(void);\nint main(void) { return f() + g(); }\n",
    );
    let badc_in = |args: &[&str]| {
        let mut c = Command::new(badc());
        c.args(args).current_dir(&dir);
        run(&mut c, &format!("badc {args:?}"))
    };
    let links = std::cell::Cell::new(0);
    let status_with = |lib: &str| {
        // A new image per link: rewriting the one just run failed on Windows
        // arm64 with os error 5.
        links.set(links.get() + 1);
        let exe = dir.join(format!("m{}{}", links.get(), std::env::consts::EXE_SUFFIX));
        let mut c = Command::new(badc());
        c.args(["-q", "m.c", "-L."])
            .arg(format!("-l{lib}"))
            .arg("-o")
            .arg(&exe);
        run(c.current_dir(&dir), "link");
        Command::new(&exe).status().expect("run").code()
    };
    for unit in ["a1", "b1"] {
        badc_in(&["-q", "-c", &format!("{unit}.c"), "-o", &format!("{unit}.o")]);
    }
    badc_in(&["--ar", "qc", "libab.a", "a1.o"]);
    badc_in(&["--ar", "q", "libab.a", "b1.o"]);
    badc_in(&["--ar", "rcs", "libone.a", "a1.o", "b1.o"]);
    let list =
        |lib: &str| String::from_utf8_lossy(&badc_in(&["--ar", "t", lib]).stdout).into_owned();
    assert_eq!(list("libab.a"), "a1.o\nb1.o\n");
    assert_eq!(status_with("ab"), Some(3));
    assert_eq!(status_with("one"), Some(3));
    write_source(&dir, "a1.c", "int f(void) { return 10; }\n");
    badc_in(&["-q", "-c", "a1.c", "-o", "a1.o"]);
    let out = badc_in(&["--ar", "rv", "libab.a", "a1.o"]);
    assert_eq!(String::from_utf8_lossy(&out.stdout), "r - a1.o\n");
    assert_eq!(status_with("ab"), Some(12));
    badc_in(&["--ar", "d", "libab.a", "b1.o"]);
    assert_eq!(list("libab.a"), "a1.o\n");
    std::fs::create_dir_all(dir.join("x")).unwrap();
    run(
        Command::new(badc())
            .args(["--ar", "x", "../libab.a", "a1.o"])
            .current_dir(dir.join("x")),
        "extract",
    );
    assert_eq!(
        std::fs::read(dir.join("x/a1.o")).unwrap(),
        std::fs::read(dir.join("a1.o")).unwrap()
    );
    // The personas by program name. A copy's write descriptor, inherited by
    // a child another test forks, fails exec with ETXTBSY until that child
    // execs (Linux), so Unix names the binary through a symlink.
    for name in ["cross-ar", "cross-ranlib"] {
        let path = dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        #[cfg(unix)]
        std::os::unix::fs::symlink(badc(), &path).unwrap();
        #[cfg(not(unix))]
        if std::fs::hard_link(badc(), &path).is_err() {
            std::fs::copy(badc(), &path).unwrap();
        }
    }
    let persona = |name: &str, args: &[&str]| {
        let path = dir.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        run(Command::new(path).args(args).current_dir(&dir), name)
    };
    persona("cross-ar", &["rcs", "libz.a", "b1.o", "a1.o"]);
    persona("cross-ranlib", &["libz.a"]);
    assert_eq!(
        String::from_utf8_lossy(&persona("cross-ar", &["t", "libz.a"]).stdout),
        "b1.o\na1.o\n"
    );
    assert_eq!(status_with("z"), Some(12));
    badc_in(&["-q", "--ar", "-o", "libsrc.a", "a1.c", "b1.c"]);
    assert_eq!(status_with("src"), Some(12));
}

/// `-dM -E` prints gcc's `#define` lines for the macros the unit ends with,
/// `-pthread` defines `_REENTRANT` and links, and `-arch arm64` builds for
/// the macOS target, as `CC=badc` builds pass them.
#[test]
fn gcc_driver_options_from_build_systems_take_effect() {
    let dir = tempdir("driver-options");
    write_source(
        &dir,
        "m.c",
        "#define EMPTY\n#define ADD(a, b) ((a) + (b))\n#define VA(x, ...) f(x, __VA_ARGS__)\n\
         #define NAMED(x, rest...) g(x, rest)\n#define GONE 1\n#undef GONE\n",
    );
    write_source(
        &dir,
        "t.c",
        "#ifndef _REENTRANT\n#error no _REENTRANT\n#endif\nint main(void) { return 0; }\n",
    );
    let out = run(
        Command::new(badc())
            .args(["--target=linux-x64", "-dM", "-E", "m.c"])
            .current_dir(&dir),
        "-dM -E",
    );
    let text = String::from_utf8_lossy(&out.stdout);
    let lines: Vec<&str> = text.lines().collect();
    for want in [
        "#define EMPTY ",
        "#define ADD(a,b) ((a) + (b))",
        "#define VA(x,...) f(x, __VA_ARGS__)",
        "#define NAMED(x,rest...) g(x, rest)",
        "#define __x86_64__ 1",
    ] {
        assert!(lines.contains(&want), "{want:?} not in:\n{text}");
    }
    assert!(
        !text.contains("GONE") && !text.contains("__LINE__"),
        "{text}"
    );
    assert!(lines.windows(2).all(|w| w[0] <= w[1]), "sorted");
    for target in ["linux-x64", "windows-x64", "macos-aarch64"] {
        run(
            Command::new(badc())
                .args([
                    &format!("--target={target}"),
                    "-pthread",
                    "t.c",
                    "-o",
                    "t.exe",
                ])
                .current_dir(&dir),
            "-pthread",
        );
    }
    run(
        Command::new(badc())
            .args([
                "--target=macos-aarch64",
                "-arch",
                "arm64",
                "-pedantic",
                "-c",
                "t.c",
            ])
            .arg("-pthread")
            .current_dir(&dir),
        "-arch arm64 -pedantic",
    );
}

/// A link reports every name it finds undefined, once each and in the
/// order of their first references, before it fails, whether the units
/// are compiled in the link or given as objects.
#[test]
fn a_link_reports_every_undefined_name_once() {
    let dir = tempdir("undefined-every-name");
    write_source(
        &dir,
        "two.c",
        "long A1(void);\nlong A2(void);\nextern long A3(void);\n\
         long (*hook)(void) = A3;\n\
         int main(void) { return (int)(A1() + A2() + A1() + hook()); }\n",
    );
    let want = [
        "badc: error: undefined reference to `A1` [B6010] [undefined-symbol]",
        "badc: error: undefined reference to `A2` [B6010] [undefined-symbol]",
        "badc: error: undefined reference to `A3` (data initializer) [B6010] [undefined-symbol]",
    ];
    let targets = [
        "linux-x64",
        "linux-aarch64",
        "macos-aarch64",
        "windows-x64",
        "windows-arm64",
    ];
    for target in targets {
        let t = format!("--target={target}");
        run(
            Command::new(badc())
                .args([&t, "-c", "two.c", "-o", "two.o"])
                .current_dir(&dir),
            "compile -c",
        );
        for input in ["two.c", "two.o"] {
            let out = Command::new(badc())
                .args([&t, input, "-o", "two.exe"])
                .current_dir(&dir)
                .output()
                .expect("run badc");
            let err = String::from_utf8_lossy(&out.stderr);
            let lines: Vec<&str> = err.lines().collect();
            assert!(!out.status.success(), "{target} {input}");
            assert_eq!(lines, want, "{target} {input}");
        }
    }
}

/// A hard link error carries its catalog code and no `-W` tail: the
/// row is not controllable, so no option moves it. `-Wno-dead-store`
/// stands for an accepted `-W` spelling here; the selector grammar
/// itself is the driver's to implement.
#[test]
fn a_hard_link_error_carries_its_code_and_no_option_moves_it() {
    let dir = tempdir("hard_link_error_code");
    write_source(
        &dir,
        "only.c",
        "extern int missing(int);\nint main() { return missing(7); }\n",
    );
    for extra in [&[][..], &["-Wno-dead-store"][..]] {
        let result = Command::new(badc())
            .args(extra)
            .arg("-o")
            .arg(dir.join("prog"))
            .arg(dir.join("only.c"))
            .current_dir(&dir)
            .output()
            .expect("invoke badc");
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            !result.status.success(),
            "link should have failed: {stderr}"
        );
        assert!(
            stderr.contains("undefined reference to `missing`") && stderr.contains("[B6010]"),
            "expected the coded undefined-symbol error, got: {stderr}"
        );
        assert!(
            !stderr.contains("[-W"),
            "a hard row must not print an option tail: {stderr}"
        );
    }
}

#[test]
fn jit_runs_one_unit_and_passes_extra_inputs_as_argv() {
    // `--jit` / `--interp` compile a single translation unit; any
    // further command-line inputs are the hosted program's argv,
    // not additional units to link. The unit reports its own argc,
    // so passing two extra paths after the source must yield argc
    // == 3 (the unit path plus the two trailing tokens) and the
    // extra paths must never be opened or compiled.
    let dir = tempdir("jit-one-unit-argv");
    let main = write_source(
        &dir,
        "main.c",
        "int main(int argc, char **argv) { return argc; }\n",
    );
    let out = Command::new(badc())
        .arg("--jit")
        .arg(&main)
        .arg("first.c")
        .arg("second")
        .current_dir(&dir)
        .output()
        .expect("invoke badc --jit");
    assert_eq!(
        out.status.code(),
        Some(3),
        "argc mismatch: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// `--jit` and `--interp` run against the process's C library and link
/// nothing else: a `-l` naming a part of it passes, a library found on the
/// search path is refused by name rather than ignored, and a missing one is
/// reported as the native link reports it.
#[test]
fn in_process_runs_refuse_a_library_they_would_not_link() {
    let dir = tempdir("jit-libraries");
    let main = write_source(&dir, "main.c", "int main(void) { return 0; }\n");
    let lib = write_source(&dir, "lib.c", "int lib_value(void) { return 7; }\n");
    run(
        Command::new(badc())
            .args(["-q", "--ar", "-o", "libfoo.a"])
            .arg(&lib)
            .current_dir(&dir),
        "archive the library",
    );
    let run_with = |mode: &str, args: &[&str]| {
        Command::new(badc())
            .arg(mode)
            .args(args)
            .arg(&main)
            .current_dir(&dir)
            .output()
            .expect("invoke badc")
    };
    for mode in ["--jit", "--interp"] {
        let out = run_with(mode, &["-lm", "-lpthread"]);
        assert!(out.status.success(), "{mode}: {out:?}");
        let out = run_with(mode, &["-L.", "-lfoo"]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success()
                && err.contains(&format!(
                    "{mode} links no library but the C library's: `-lfoo` is `"
                ))
                && err.contains("libfoo.a`"),
            "{mode}: {err}"
        );
        let out = run_with(mode, &["-L.", "-lnosuch"]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains("cannot find"),
            "{mode}: {err}"
        );
    }
}

#[test]
fn a_block_scope_extern_thread_local_reaches_the_other_units_definition() {
    // C11 6.7.1p3: an object declared `extern _Thread_local` only at block
    // scope is the thread-local object another unit defines.
    let dir = tempdir("block-extern-tls");
    write_source(
        &dir,
        "a.c",
        "long get(void) { extern __thread long tv; return tv; }\n",
    );
    write_source(
        &dir,
        "b.c",
        "__thread long tv = 5;\nint main(void) { long get(void); return get() != 5; }\n",
    );
    let exe = dir.join(format!("prog{}", std::env::consts::EXE_SUFFIX));
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("a.c"))
            .arg(dir.join("b.c"))
            .current_dir(&dir),
        "link block-scope extern thread-local",
    );
    let out = Command::new(&exe).output().expect("run");
    assert_eq!(out.status.code(), Some(0));
}

#[test]
fn a_pc_relative_text_word_naming_data_is_fixed_at_link() {
    // `.long data - .` in an executable section is a distance within the
    // image, which the link fixes on every output format.
    let dir = tempdir("pcrel-text-word");
    let src = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/c/asm_pcrel_words_name_text_and_data.c");
    for opt in ["-O0", "-O"] {
        let exe = dir.join(format!("prog{opt}{}", std::env::consts::EXE_SUFFIX));
        run(
            Command::new(badc()).arg(opt).arg("-o").arg(&exe).arg(&src),
            "link pc-relative text words",
        );
        let out = Command::new(&exe).output().expect("run");
        assert_eq!(out.status.code(), Some(0), "{opt}");
    }
}

#[test]
fn a_definition_takes_precedence_over_a_data_binding_of_its_name() {
    // A `#pragma binding(data ...)` names a C-library object; a definition
    // with an initializer under the binding's name is the image's own, on
    // every output format, as on the paths with no link step.
    let (lib, host) = if cfg!(windows) {
        ("msvcrt", "_environ")
    } else if cfg!(target_os = "macos") {
        ("libc", "_environ")
    } else {
        ("libc", "environ")
    };
    let dir = tempdir("data-binding-definition");
    write_source(
        &dir,
        "d.c",
        &format!(
            "#include <stdlib.h>\n#pragma binding(data {lib}::dup_env, \"{host}\")\n\
             char **dup_env = (char **)0x1234;\n\
             int main(void) {{ return dup_env != (char **)0x1234; }}\n"
        ),
    );
    let exe = dir.join(format!("prog{}", std::env::consts::EXE_SUFFIX));
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("d.c"))
            .current_dir(&dir),
        "link a definition under a data binding",
    );
    let out = Command::new(&exe).output().expect("run");
    assert_eq!(out.status.code(), Some(0));
}

/// The address of an object a DLL exports is the object's, read from the
/// import address table, the PE import convention for
/// `__declspec(dllimport)` data. The arm64 msvcrt exports no `_environ`,
/// which the headers reach there through an accessor function.
#[cfg(all(windows, target_arch = "x86_64"))]
#[test]
fn an_imported_objects_address_is_the_objects_in_a_pe_image() {
    let dir = tempdir("pe-import-address");
    write_source(
        &dir,
        "e.c",
        "#include <stdlib.h>\n\
         int main(void) { char ***pe = &_environ; return *pe != _environ; }\n",
    );
    let exe = dir.join("prog.exe");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("e.c"))
            .current_dir(&dir),
        "link the address of an imported object",
    );
    let out = Command::new(&exe).output().expect("run");
    assert_eq!(out.status.code(), Some(0));
}

/// A PE loader writes an imported object's address into the import address
/// table alone, so a static initializer cannot hold it -- MSVC refuses one
/// as not constant -- and a link of the unit says so rather than storing the
/// address of the import's call stub, linked from the source or an object.
#[test]
fn a_static_initializer_cannot_hold_an_imported_objects_address_in_a_pe_image() {
    let dir = tempdir("pe-import-address-init");
    let src = write_source(
        &dir,
        "s.c",
        "#include <stdlib.h>\nchar ***spe = &_environ;\nint main(void) { return spe != 0; }\n",
    );
    run(
        Command::new(badc())
            .args(["-c", "--target=windows-x64"])
            .arg(&src)
            .arg("-o")
            .arg(dir.join("s.o"))
            .current_dir(&dir),
        "compile -c windows-x64",
    );
    for input in ["s.c", "s.o"] {
        let out = Command::new(badc())
            .args(["--target=windows-x64", "-o", "prog.exe", input])
            .current_dir(&dir)
            .output()
            .expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains("the address of the imported object `_environ`"),
            "{input}: {err}"
        );
    }
}

/// A data binding whose C name differs from the library's symbol links as
/// data in a position-dependent executable: no PLT entry, no function
/// symbol for it.
#[cfg(target_os = "linux")]
#[test]
fn a_renamed_data_binding_links_as_data_without_pie() {
    let dir = tempdir("renamed-data-binding");
    write_source(
        &dir,
        "o.c",
        "#include <stdio.h>\n#pragma binding(data libc::my_optind, \"optind\")\n\
         extern int my_optind;\n\
         int main(void) { printf(\"%d\\n\", my_optind); return my_optind != 1; }\n",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .args(["-no-pie", "-o"])
            .arg(&exe)
            .arg(dir.join("o.c"))
            .current_dir(&dir),
        "link a renamed data binding",
    );
    let out = Command::new(&exe).output().expect("run");
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "1\n");
}

#[test]
fn duplicate_thread_local_definition_fails_link() {
    // C99 6.9p5: two units each defining one `_Thread_local` object fail
    // the link with `multiple definition`, whatever the target.
    let dir = tempdir("dup-tls");
    write_source(
        &dir,
        "a.c",
        "_Thread_local long tz = 1;\nlong rd_z(void) { return tz; }\n",
    );
    write_source(
        &dir,
        "b.c",
        "_Thread_local long tz = 2;\nlong rd_z(void);\n\
         int main(void) { return (int)rd_z() + (int)tz; }\n",
    );
    let result = Command::new(badc())
        .arg("-o")
        .arg(dir.join("prog"))
        .arg(dir.join("a.c"))
        .arg(dir.join("b.c"))
        .current_dir(&dir)
        .output()
        .expect("invoke badc");
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        !result.status.success() && stderr.contains("multiple definition of `tz`"),
        "expected `multiple definition of `tz``, got: {stderr}"
    );
}

#[test]
fn duplicate_function_definition_fails_link() {
    // Two TUs each defining `foo` with conflicting bodies must
    // hard-fail at link time with a `multiple definition` error.
    // Pre-fix the linker silently kept whichever definition it
    // saw last; the produced binary returned 2 (from b.c) rather
    // than failing.
    let dir = tempdir("dup-fn");
    write_source(&dir, "a.c", "int foo(void) { return 1; }\n");
    write_source(
        &dir,
        "b.c",
        "int foo(void) { return 2; }\nint main() { return foo(); }\n",
    );
    let result = Command::new(badc())
        .arg("-o")
        .arg(dir.join("prog"))
        .arg(dir.join("a.c"))
        .arg(dir.join("b.c"))
        .current_dir(&dir)
        .output()
        .expect("invoke badc");
    assert!(
        !result.status.success(),
        "link should have failed: stderr={:?}",
        String::from_utf8_lossy(&result.stderr)
    );
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("multiple definition") && stderr.contains("foo"),
        "expected `multiple definition of foo` in stderr, got: {stderr}"
    );
    assert!(
        !stderr.contains("internal compiler error"),
        "duplicate-definition diagnostic must not be tagged as ICE: {stderr}"
    );
}

#[test]
fn static_inline_helper_in_shared_header_links_across_tus() {
    // C99 6.7.4 + 6.2.2: a `static inline` function at file scope
    // has internal linkage. A header that defines such a helper
    // and is included by two TUs creates a private copy of the
    // body in each TU's object; the linker must therefore see
    // two distinct internal-linkage symbols, not a duplicate
    // definition of the same external name.
    let dir = tempdir("static-inline-multi-tu");
    write_source(
        &dir,
        "h.h",
        "#ifndef _H\n#define _H\nstatic inline int helper(int x) { return x * 3 + 1; }\n#endif\n",
    );
    write_source(
        &dir,
        "a.c",
        "#include \"h.h\"\nint call_a(int x) { return helper(x); }\n",
    );
    write_source(
        &dir,
        "b.c",
        "#include \"h.h\"\nint call_b(int x) { return helper(x) + 100; }\n",
    );
    write_source(
        &dir,
        "main.c",
        "extern int call_a(int);\nextern int call_b(int);\n\
         int main(void) {\n\
         \tint a = call_a(2);\n\
         \tint b = call_b(2);\n\
         \treturn (a == 7 && b == 107) ? 0 : 1;\n\
         }\n",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-I")
            .arg(&dir)
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("a.c"))
            .arg(dir.join("b.c"))
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "link multi-TU with static inline header",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(
        out.status.code(),
        Some(0),
        "exit code mismatch: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

// C99 6.7.9p23: function-pointer initializers like
// `static const VTable v = { .fp = doubled };` must carry
// the target function's runtime VA. The ET_REL writer emits
// a `.rela.data` `R_X86_64_64` / `R_AARCH64_ABS64` against
// the `.text` section symbol with `r_addend = native offset
// of the target function`; the link / final-image writer
// pair patches the slot to `text_vaddr + offset`.
/// Regression: a function whose `return <int-literal>` statement
/// had its constant value live in a spill slot at allocation time
/// dropped the value on the floor at the epilogue. The x86_64 SSA
/// emit's return path only staged `Place::IntReg` returns into rcx
/// before the GPR restore, so spill-resident returns left rax with
/// whatever the body parked there (typically the last libc call's
/// `int` return). Surfaced as a module-registration function whose
/// `return 1` -- a result count the caller reads to know how many
/// values were produced -- reached the caller as zero, so the
/// registration saw an empty result and recorded nothing instead
/// of the intended table.
#[cfg(target_arch = "x86_64")]
#[test]
fn int_literal_return_survives_libc_call_in_body() {
    let dir = tempdir("ret-literal");
    let src = write_source(
        &dir,
        "main.c",
        "#include <stdio.h>\n\
         int returns_one(void) {\n\
             /* Push an external call between the body and the\n\
                return so the allocator parks the return value\n\
                in a spill slot; without the fix rax keeps the\n\
                libc int return (printf's char count) and the\n\
                caller observes the wrong value. */\n\
             printf(\"side effect\\n\");\n\
             return 1;\n\
         }\n\
         int main(void) {\n\
             int v = returns_one();\n\
             return v == 1 ? 42 : 7;\n\
         }\n",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(&src)
            .current_dir(&dir),
        "compile",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(
        out.status.code(),
        Some(42),
        "expected return-1 to propagate through rax; got status={:?} stdout={:?}",
        out.status,
        String::from_utf8_lossy(&out.stdout),
    );
}

#[cfg(target_os = "linux")]
#[test]
fn function_pointer_initializer_resolves_at_link_time() {
    let dir = tempdir("fp-init");
    write_source(
        &dir,
        "lib.c",
        "int doubled(int n) { return n + n; }\n\
         typedef int (*fp_t)(int);\n\
         const fp_t vtable[] = { doubled };\n",
    );
    write_source(
        &dir,
        "main.c",
        "typedef int (*fp_t)(int);\n\
         extern const fp_t vtable[];\n\
         int main(void) { return vtable[0](21); }\n",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("lib.c"))
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "link function-pointer initializer across TUs",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(
        out.status.code(),
        Some(42),
        "exit code mismatch: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

// Cross-TU function-pointer argument: qsort in main.c gets a
// `cmp` defined in another TU. `Inst::ImmCode(target_bc_pc)`
// lowered to an adrp+add against a placeholder bc_pc with no
// `bytecode_to_native` entry; the codegen ICE'd until the
// fixup pass partitioned extern targets into the same
// named-symbol channel that data extern refs use.
#[cfg(target_os = "linux")]
#[test]
fn qsort_with_cross_tu_compare() {
    let dir = tempdir("qsort-xtu");
    write_source(
        &dir,
        "cmp.c",
        "int cmp(const void *a, const void *b) {\n\
         \treturn *(const int*)a - *(const int*)b;\n\
         }\n",
    );
    write_source(
        &dir,
        "main.c",
        "#include <stdlib.h>\n\
         extern int cmp(const void *, const void *);\n\
         int main(void) {\n\
         \tint a[] = { 5, 3, 8, 1, 9, 2, 7 };\n\
         \tqsort(a, 7, sizeof(int), cmp);\n\
         \treturn a[0] == 1 && a[6] == 9 ? 0 : 1;\n\
         }\n",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("cmp.c"))
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "link qsort cross-TU compare",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(
        out.status.code(),
        Some(0),
        "exit code mismatch: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

// stdio buffers were lost when the writer's `_start` stub
// called `exit_group` via syscall, bypassing libc's atexit
// chain. The embedded runtime (`libc/lib/runtime.c`) now exports
// `__c5_exit` which calls libc `exit`; the writer's stub
// routes the tail through it when the symbol is present.
// Redirecting stdout to a file forces full buffering, so the
// test would have surfaced an empty file under the bug.
#[cfg(target_os = "linux")]
#[test]
fn printf_output_survives_redirected_stdout() {
    let dir = tempdir("stdio-flush");
    write_source(
        &dir,
        "main.c",
        "#include <stdio.h>\n\
         int main(void) {\n\
         \tprintf(\"hello\\n\");\n\
         \treturn 0;\n\
         }\n",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "link stdio-flush program",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(
        out.status.code(),
        Some(0),
        "exit code mismatch: stderr={:?}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).as_ref(),
        "hello\n",
        "stdout mismatch: stdout={:?}",
        String::from_utf8_lossy(&out.stdout)
    );
}

// AArch64 calling convention: a libc / dylib call must use
// `BL` (branch-with-link) so the callee's `RET` returns into
// the caller. The SSA emit's PLT call placeholder used `B`
// (unconditional branch); the apply_plt_call_fixups patcher
// only rewrote the imm26 and left the opcode as B. Result:
// the libc call became a tail jump, the callee `ret`'d to
// `_start`'s lr (post-`bl main`), and main's epilogue never
// ran -- the exit-group syscall picked up the libc call's
// return value as the program's exit code.
#[cfg(target_os = "linux")]
#[test]
fn libc_call_then_return_constant() {
    let dir = tempdir("libc-then-return");
    write_source(
        &dir,
        "main.c",
        "#include <stdio.h>\n\
         int main(void) {\n\
         \tint n = printf(\"hi\\n\");\n\
         \treturn n + 100;\n\
         }\n",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "link libc call + return",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(
        out.status.code(),
        Some(103),
        "exit code mismatch: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

// C99 7.16: a variadic function's prototype carries the
// trailing `...`. c5's variadic ABI is custom -- args go on
// the c5 stack at 16-byte stride, the callee skips the host-
// arg-reg spill step -- so caller and callee must agree on
// `is_variadic`. The per-arch lowerer's `variadic_targets`
// set used to ride on `FunctionSsa::is_variadic` only, which
// missed cross-TU extern callees (their bodies live in a
// sibling TU). Folding `Symbol::is_variadic` into the set
// closes the gap.
#[cfg(target_os = "linux")]
#[test]
fn variadic_call_resolves_across_tus() {
    let dir = tempdir("variadic-xtu");
    write_source(
        &dir,
        "vad.c",
        "#include <stdarg.h>\n\
         int va_test(int n, ...) {\n\
         \tva_list ap; va_start(ap, n);\n\
         \tint s = 0;\n\
         \tfor (int i = 0; i < n; i++) s += va_arg(ap, int);\n\
         \tva_end(ap);\n\
         \treturn s;\n\
         }\n",
    );
    write_source(
        &dir,
        "use.c",
        "extern int va_test(int, ...);\n\
         int main(void) {\n\
         \tint a = va_test(2, 10, 20);\n\
         \tint b = va_test(4, 1, 2, 3, 4);\n\
         \treturn a + b;\n\
         }\n",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("vad.c"))
            .arg(dir.join("use.c"))
            .current_dir(&dir),
        "link variadic call cross-TU",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(
        out.status.code(),
        Some(40),
        "exit code mismatch: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

// C99 6.5.16: `fp = some_function;` reduces to taking the
// function's address. The aarch64 emitter lowers
// `&some_function` to an `adrp + add` pair whose
// `R_AARCH64_ADR_PREL_PG_HI21 + ADD_ABS_LO12_NC` immediates
// depend on the runtime VA of `.text`. The `.text` segment's
// vmaddr in a c5-produced ELF is `BASE + ELF header + 2
// program headers = 0x4000b0` -- non-page-aligned -- so the
// link step has to defer the patch to the final-image writer
// (which knows `text_vaddr`).
#[cfg(target_os = "linux")]
#[test]
fn function_pointer_runtime_assign_targets_local_function() {
    let dir = tempdir("fp-runtime-assign");
    write_source(
        &dir,
        "fns.c",
        "int alpha(int n) { return n + 1; }\n\
         int beta(int n) { return n * 2; }\n\
         typedef int (*fp_t)(int);\n\
         fp_t current = alpha;\n\
         void set_beta(void) { current = beta; }\n",
    );
    write_source(
        &dir,
        "use.c",
        "typedef int (*fp_t)(int);\n\
         extern fp_t current;\n\
         extern void set_beta(void);\n\
         int main(void) {\n\
         \tint a = current(5);\n\
         \tset_beta();\n\
         \tint b = current(5);\n\
         \treturn (a == 6 && b == 10) ? 0 : 1;\n\
         }\n",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("fns.c"))
            .arg(dir.join("use.c"))
            .current_dir(&dir),
        "link function-pointer runtime assignment",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(
        out.status.code(),
        Some(0),
        "exit code mismatch: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

// C99 6.3.2.1p3: an array name in a non-lvalue context
// decays to a pointer to its first element. The global
// initializer parser used to reject bare-array RHS as
// `constant integer expected`; now it emits the same
// DataReloc as `&arr[0]` would.
#[cfg(target_os = "linux")]
#[test]
fn array_to_pointer_decay_in_global_initializer() {
    let dir = tempdir("array-decay");
    write_source(
        &dir,
        "lib.c",
        "int a = 1, b = 2, c = 3;\n\
         int *arr2[] = { &a, &b, &c };\n\
         int **pparr = arr2;\n",
    );
    write_source(
        &dir,
        "use.c",
        "extern int **pparr;\n\
         int main(void) { return (*pparr[0]) + (*pparr[1]) + (*pparr[2]); }\n",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("lib.c"))
            .arg(dir.join("use.c"))
            .current_dir(&dir),
        "link array-decay-as-pointer global initializer",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(
        out.status.code(),
        Some(6),
        "exit code mismatch: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

// C99 6.2.2p2: an inline definition's identifier keeps external
// linkage, so `&f` denotes one function program-wide even though
// 6.7.4p6 lets the unit implement its own calls from the local body.
// The unit holding the inline definition and the unit holding the
// external definition must agree on the pointer.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn inline_definition_address_is_the_same_across_tus() {
    for opt in ["", "-O"] {
        let dir = tempdir(&format!("inline-addr{}", opt.len()));
        write_source(
            &dir,
            "inl.c",
            "inline int f(int x) { return x + 1; }\n\
             int (*pa)(int) = f;\n\
             int ca(void) { return f(1); }\n",
        );
        write_source(
            &dir,
            "ext.c",
            "int f(int x) { return x + 1; }\n\
             int (*pb)(int) = f;\n",
        );
        write_source(
            &dir,
            "main.c",
            "extern int (*pa)(int);\n\
             extern int (*pb)(int);\n\
             extern int ca(void);\n\
             int main(void) { return (pa == pb) && ca() == 2 ? 42 : 1; }\n",
        );
        let exe = dir.join("prog");
        let mut cmd = Command::new(badc());
        if !opt.is_empty() {
            cmd.arg(opt);
        }
        run(
            cmd.arg("-o")
                .arg(&exe)
                .arg(dir.join("inl.c"))
                .arg(dir.join("ext.c"))
                .arg(dir.join("main.c"))
                .current_dir(&dir),
            "link inline definition + external definition",
        );
        let out = Command::new(&exe).output().expect("run prog");
        assert_eq!(
            out.status.code(),
            Some(42),
            "{opt}: the two units disagree on `&f`: stdout={:?} stderr={:?}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

// The address escaping as an external reference means a program that
// never defines the function fails to link.
#[test]
fn a_static_function_no_body_defines_is_an_undefined_reference() {
    // C99 6.9p3: a used function with internal linkage needs a definition
    // in the unit. Each use of one with none is an undefined reference at
    // the link, never another function's address; a use only a dropped
    // object holds links.
    let dir = tempdir("static-undefined");
    for (name, body) in [
        (
            "call.c",
            "static long g(void);\nint main(void) { return g() == 0; }\n",
        ),
        (
            "code.c",
            "static long g(void);\nint main(void) { long (*p)(void) = g; return p != 0; }\n",
        ),
        (
            "slot.c",
            "static long g(void);\nstatic long (*dp)(void) = g;\nint main(void) { return dp != 0; }\n",
        ),
        (
            "tls.c",
            "static long g(void);\nstatic _Thread_local long (*tp)(void) = g;\nint main(void) { return tp != 0; }\n",
        ),
    ] {
        let src = write_source(&dir, name, body);
        let out = Command::new(badc())
            .arg("-o")
            .arg(dir.join("prog"))
            .arg(&src)
            .current_dir(&dir)
            .output()
            .expect("invoke badc");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && stderr.contains("undefined reference to `g`"),
            "{name}: {stderr}"
        );
    }
    let dead = write_source(
        &dir,
        "dead.c",
        "static long g(void);\nstatic long (*dead)(void) = g;\nint main(void) { return 0; }\n",
    );
    for opt in ["-O0", "-O"] {
        assert_eq!(link_units_and_run(&dir, opt, &[&dead]), Some(0), "{opt}");
    }
}

/// C99 6.7.4p7: the address of an inline definition names the external
/// definition, which no unit provides here. The PE targets take MSVC's
/// linkage, where the address emits the unit's own pick-any definition.
#[test]
fn inline_definition_address_without_an_external_definition_fails_link() {
    let dir = tempdir("inline-addr-undef");
    write_source(
        &dir,
        "only.c",
        "inline int f(int x) { return x + 1; }\n\
         int (*p)(int) = f;\n\
         int main(void) { return p(41); }\n",
    );
    for target in ["linux-x64", "linux-aarch64", "macos-aarch64"] {
        let result = Command::new(badc())
            .arg(format!("--target={target}"))
            .arg("-o")
            .arg(dir.join("prog"))
            .arg(dir.join("only.c"))
            .current_dir(&dir)
            .output()
            .expect("invoke badc");
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            !result.status.success(),
            "{target}: link should have failed: {stderr}"
        );
        assert!(
            stderr.contains("undefined reference") && stderr.contains('f'),
            "{target}: expected an undefined reference to `f`, got: {stderr}"
        );
    }
    for target in ["windows-x64", "windows-arm64"] {
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .arg("-o")
                .arg(dir.join(format!("prog-{target}.exe")))
                .arg(dir.join("only.c"))
                .current_dir(&dir),
            target,
        );
    }
}

// C99 6.7.9p23 + 6.2.2: a function-pointer initializer whose
// target lives in another TU must resolve to the defining
// unit's `.text` offset. The native ET_REL writer emits the
// `.rela.data` row against the named UNDEF function symbol
// (not the `.text` section symbol); the link / final-image
// writer pair resolves the slot to `text_vaddr + target`.
#[cfg(target_os = "linux")]
#[test]
fn function_pointer_init_targets_extern_function() {
    let dir = tempdir("fp-init-extern");
    write_source(&dir, "def.c", "int add(int a, int b) { return a + b; }\n");
    write_source(
        &dir,
        "refer.c",
        "extern int add(int, int);\n\
         int (*const fp)(int,int) = add;\n\
         int main(void) { return fp(20, 22); }\n",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("def.c"))
            .arg(dir.join("refer.c"))
            .current_dir(&dir),
        "link function-pointer init -> extern function",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(
        out.status.code(),
        Some(42),
        "exit code mismatch: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

// C99 6.7.9p23: a static-storage-duration object initialized
// with the address of another static-storage object resolves
// at translation-unit-load time. The native ET_REL writer
// emits a `.rela.data` `R_X86_64_64` / `R_AARCH64_ABS64`
// against the target's `.data` offset; the link / final-image
// writer pair patches the slot to hold the target's runtime
// VA before the executable runs.
#[cfg(target_os = "linux")]
#[test]
fn pointer_to_global_initializer_resolves_at_link_time() {
    let dir = tempdir("ptr-to-global");
    write_source(&dir, "ptr.c", "int storage = 42;\nint *gp = &storage;\n");
    write_source(
        &dir,
        "deref.c",
        "extern int *gp;\nint main(void) { return *gp; }\n",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("ptr.c"))
            .arg(dir.join("deref.c"))
            .current_dir(&dir),
        "link pointer-to-global initializer across TUs",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(
        out.status.code(),
        Some(42),
        "exit code mismatch: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

#[test]
fn extern_deferred_size_array_decays_in_other_tu() {
    // C99 6.7.5.2 + 6.2.2: `extern T x[];` declares an array of
    // unknown size; the defining declaration with the actual size
    // lives in another TU. The header form is the standard idiom
    // for cross-TU lookup tables. Within the consuming TU, every
    // use of `x` must decay to `T *` so `x[i]` and pointer
    // arithmetic resolve against the defining TU's storage at
    // link time.
    let dir = tempdir("extern-deferred-array");
    write_source(
        &dir,
        "table.c",
        "const unsigned char table[4] = { 10, 20, 30, 40 };\n",
    );
    write_source(
        &dir,
        "main.c",
        "extern const unsigned char table[];\n\
         int main(void) {\n\
         \tint sum = 0;\n\
         \tfor (int i = 0; i < 4; i++) sum += table[i];\n\
         \treturn sum == 100 ? 0 : 1;\n\
         }\n",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("table.c"))
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "link extern-deferred-array across TUs",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(
        out.status.code(),
        Some(0),
        "exit code mismatch: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Compile a two-function source and assert `.debug_line`
/// places a row at each function's entry PC, not just at the
/// first body instruction. Without the per-function-entry seed,
/// a breakpoint at low_pc has no covering line entry and lldb
/// shows no source -- the row coverage starts past the prologue.
#[test]
fn debug_line_covers_each_function_entry_pc() {
    use std::path::Path;
    let dir = tempdir("dwarf-line-entry");
    let src = write_source(
        &dir,
        "f.c",
        "int helper(int x) {\n    int y = x + 1;\n    return y;\n}\n\
         int main(void) {\n    return helper(41);\n}\n",
    );
    let out = dir.join("f");
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-o")
            .arg(&out)
            .arg(&src)
            .current_dir(&dir),
        "compile",
    );
    assert!(out.exists(), "expected {} to exist", out.display());
    // dwarfdump is part of every Xcode CLT install on macOS and
    // every binutils install on Linux. Skip the assertion if it
    // isn't on PATH so the test still runs in a stripped image;
    // the rest of the test surface (file emission, exit code)
    // still guards the underlying behavior.
    let dd = Command::new("dwarfdump")
        .arg("--debug-line")
        .arg(&out)
        .output();
    // posix_spawnp on glibc returns Ok with exit 127 when the
    // binary is missing, so a missing-tool image lands here with
    // a non-zero status and empty stdout instead of an Err. Bail
    // on either signal so the test still runs on stripped images.
    let Ok(dd_out) = dd else {
        return;
    };
    if !dd_out.status.success() || dd_out.stdout.is_empty() {
        return;
    }
    let out_text = String::from_utf8_lossy(&dd_out.stdout).into_owned();
    // Extract every (Address, Line) pair from the table body.
    let mut rows: Vec<(u64, u32)> = Vec::new();
    for line in out_text.lines() {
        // Lines look like: "0x000000010000076c    4    0    1    0   ..."
        let trimmed = line.trim_start();
        if let Some(rest) = trimmed.strip_prefix("0x") {
            let mut parts = rest.split_ascii_whitespace();
            let addr_hex = parts.next().unwrap_or("");
            let line_str = parts.next().unwrap_or("");
            if let (Ok(addr), Ok(ln)) = (u64::from_str_radix(addr_hex, 16), line_str.parse::<u32>())
            {
                rows.push((addr, ln));
            }
        }
    }
    assert!(!rows.is_empty(), "expected at least one line row");
    // Use `nm` to recover each function's start address; the
    // assertion is that every function has a row at-or-before
    // its low_pc. `nm` is in the same toolchain as dwarfdump.
    let nm_out = Command::new("nm")
        .arg(&out)
        .output()
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
        .unwrap_or_default();
    let _ = Path::new("/usr/bin/nm");
    let mut func_pcs: Vec<u64> = Vec::new();
    for ln in nm_out.lines() {
        // nm format: "<hex> T _name" or "<hex> T name".
        let mut parts = ln.split_ascii_whitespace();
        let Some(addr) = parts.next() else { continue };
        let Some(kind) = parts.next() else { continue };
        let Some(name) = parts.next() else { continue };
        if kind != "T" && kind != "t" {
            continue;
        }
        let stripped_name = name.strip_prefix('_').unwrap_or(name);
        if stripped_name != "helper" && stripped_name != "main" {
            continue;
        }
        if let Ok(a) = u64::from_str_radix(addr, 16) {
            func_pcs.push(a);
        }
    }
    if func_pcs.is_empty() {
        return; // `nm` not in expected format; skip the strict assert.
    }
    for pc in func_pcs {
        let covered = rows.iter().any(|&(a, _)| a == pc);
        assert!(
            covered,
            "expected a .debug_line row at function entry {pc:#x}; rows = {rows:?}",
        );
    }
}

/// DWARF 4 section 6.2.5.3: the first row whose address is past
/// the prologue should carry the `prologue_end` flag so debuggers
/// land `break main` past the function prologue rather than at the
/// entry PC. Both the amalg and multi-TU paths set the flag on the
/// first real source row after each function-entry synthetic row.
#[test]
fn debug_line_flags_prologue_end_per_function() {
    let dir = tempdir("dwarf-line-prologue-end");
    let src = write_source(
        &dir,
        "f.c",
        "int helper(int x) {\n    int y = x + 1;\n    return y;\n}\n\
         int main(void) {\n    return helper(41);\n}\n",
    );
    let out = dir.join("f");
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-o")
            .arg(&out)
            .arg(&src)
            .current_dir(&dir),
        "compile",
    );
    let mut dd = Command::new("llvm-dwarfdump");
    dd.arg("--debug-line").arg(&out);
    let out_text = match dd.output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => {
            let alt = Command::new("dwarfdump")
                .arg("--debug-line")
                .arg("--verbose")
                .arg(&out)
                .output();
            match alt {
                Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
                _ => return,
            }
        }
    };
    let lower = out_text.to_ascii_lowercase();
    assert!(
        lower.contains("prologue_end"),
        "expected `prologue_end` flag in .debug_line for at least one row:\n{out_text}",
    );
}

/// Locks the multi-TU DWARF link path: each input unit's
/// compile-unit DIE should survive the merge with its own
/// `DW_AT_name`, its `Abbrev Offset` should advance into the
/// merged `.debug_abbrev`, `DW_AT_stmt_list` should index into
/// the merged `.debug_line`, and `DW_AT_low_pc` should point at
/// the function's actual runtime address. Regressions historically
/// surfaced as zeroed address slots or a stray null-DIE hiding
/// every CU past the first; both fall out of the assertions
/// below.
#[test]
fn multi_tu_link_preserves_per_unit_dwarf_cu() {
    let dir = tempdir("multi-tu-dwarf");
    write_source(&dir, "helper.c", "int helper(int x) { return x + 1; }\n");
    write_source(
        &dir,
        "main.c",
        "extern int helper(int);\nint main(void) { return helper(0); }\n",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("helper.c"))
            .current_dir(&dir),
        "compile helper.c",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "compile main.c",
    );
    let out = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-o")
            .arg(&out)
            .arg(dir.join("main.o"))
            .arg(dir.join("helper.o"))
            .current_dir(&dir),
        "link main.o helper.o",
    );
    assert!(out.exists(), "expected {} to exist", out.display());
    // `dwarfdump` (BSD) / `llvm-dwarfdump` / GNU `objdump
    // --dwarf=info` all walk `.debug_info` by the CU header's
    // `unit_length`; pick whichever is on PATH first.
    let mut dd = Command::new("dwarfdump");
    dd.arg("--debug-info").arg(&out);
    let out_text = match dd.output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => {
            let alt = Command::new("llvm-dwarfdump")
                .arg("--debug-info")
                .arg(&out)
                .output();
            match alt {
                Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
                _ => return,
            }
        }
    };
    // Every source file the linker pulled in should surface as a
    // CU. Runtime helpers (`runtime.c`) get appended to the
    // input set; the user-source CUs are the strict subset the
    // assertion targets.
    for name in ["main.c", "helper.c"] {
        assert!(
            out_text.contains(name),
            "expected CU DIE for `{name}` in merged .debug_info:\n{out_text}",
        );
    }
    // Past the first CU the linker has to rebase the abbrev
    // offset; a zero here means the rebase pass silently
    // skipped the slot. `Abbrev Offset` is the column name
    // both dumpers use.
    let nonzero_abbrev_offsets = out_text
        .lines()
        .filter(|l| l.contains("Abbrev Offset:") || l.contains("abbr_offset ="))
        .filter(|l| !(l.contains(": 0x0\n") || l.ends_with(": 0")))
        .count();
    assert!(
        nonzero_abbrev_offsets >= 1,
        "expected at least one CU's Abbrev Offset to land past the first abbrev table:\n{out_text}",
    );
    // Each user CU should carry a DW_TAG_subprogram DIE naming
    // its defined function. Without the subprogram emit in
    // `dwarf_reloc.rs`, debuggers fall back to the static
    // symbol table for function names and can't drive
    // `frame variable` / `info locals` at non-line-row
    // breakpoints.
    let subprog_count = out_text.matches("DW_TAG_subprogram").count();
    assert!(
        subprog_count >= 2,
        "expected at least two DW_TAG_subprogram DIEs (helper + main) in merged .debug_info, \
         got {subprog_count}:\n{out_text}",
    );
    for name in ["\"helper\"", "\"main\""] {
        assert!(
            out_text.contains(name),
            "expected subprogram DW_AT_name {name} in merged .debug_info:\n{out_text}",
        );
    }
    // Helper takes `int x`, so its subprogram DIE should carry
    // a DW_TAG_formal_parameter child with a DW_OP_fbreg
    // location pointing at the first stack-arg slot. Without
    // DW_AT_frame_base + DW_TAG_formal_parameter / variable
    // DIEs, the debugger can't walk locals through `frame
    // variable`.
    assert!(
        out_text.contains("DW_TAG_formal_parameter"),
        "expected DW_TAG_formal_parameter DIE for `int x` in helper's subprogram:\n{out_text}",
    );
    assert!(
        out_text.contains("DW_AT_frame_base") && out_text.contains("DW_OP_reg"),
        "expected DW_AT_frame_base on subprograms with children:\n{out_text}",
    );
    assert!(
        out_text.contains("DW_OP_fbreg"),
        "expected formal_parameter DW_AT_location as DW_OP_fbreg:\n{out_text}",
    );
    // The type catalog (`DW_TAG_base_type` per distinct
    // leaf scalar type, plus pointer wrappers) lets the
    // debugger print typed values for parameters and locals.
    // Both fixture functions take `int` and the test runs the
    // helper through main, so an `int` base_type DIE must land
    // in each CU that names a function. Per-CU duplication is
    // fine (the type catalog isn't deduped across CUs).
    let base_type_count = out_text.matches("DW_TAG_base_type").count();
    assert!(
        base_type_count >= 2,
        "expected at least one DW_TAG_base_type per user CU (helper + main), \
         got {base_type_count}:\n{out_text}",
    );
    assert!(
        out_text.contains("DW_AT_type") && out_text.contains("DW_ATE_signed"),
        "expected DW_AT_type cross-refs + DW_ATE_signed encoding on int base_type:\n{out_text}",
    );
}

/// Aggregate types (`struct Point { int x; int y; }`) surface
/// as `DW_TAG_structure_type` DIEs with `DW_TAG_member` children
/// in the merged debug_info, with each member's `DW_AT_type`
/// pointing at the scalar catalog earlier in the same CU. The
/// regression watches for the dependency-emit-order bug that
/// surfaced when the catalog was first wired -- struct fields
/// must reach their type DIE through a backward `DW_FORM_ref4`.
#[test]
fn multi_tu_link_emits_struct_dies() {
    let dir = tempdir("multi-tu-struct-dies");
    write_source(
        &dir,
        "helper.c",
        "struct Point { int x; int y; };\n\
         int helper(struct Point p) { return p.x + p.y; }\n",
    );
    write_source(
        &dir,
        "main.c",
        "struct Point { int x; int y; };\n\
         extern int helper(struct Point);\n\
         int main(void) { struct Point p; p.x = 2; p.y = 3; return helper(p); }\n",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("helper.c"))
            .current_dir(&dir),
        "compile helper.c",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "compile main.c",
    );
    let out = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-o")
            .arg(&out)
            .arg(dir.join("main.o"))
            .arg(dir.join("helper.o"))
            .current_dir(&dir),
        "link main.o helper.o",
    );
    let mut dd = Command::new("dwarfdump");
    dd.arg("--debug-info").arg(&out);
    let out_text = match dd.output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => {
            let alt = Command::new("llvm-dwarfdump")
                .arg("--debug-info")
                .arg(&out)
                .output();
            match alt {
                Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
                _ => return,
            }
        }
    };
    assert!(
        out_text.contains("DW_TAG_structure_type"),
        "expected DW_TAG_structure_type DIE for `struct Point`:\n{out_text}",
    );
    assert!(
        out_text.contains("\"Point\""),
        "expected DW_AT_name `Point` on the structure_type:\n{out_text}",
    );
    let member_count = out_text.matches("DW_TAG_member").count();
    assert!(
        member_count >= 2,
        "expected at least two DW_TAG_member DIEs (x + y), got {member_count}:\n{out_text}",
    );
    for field in ["\"x\"", "\"y\""] {
        assert!(
            out_text.contains(field),
            "expected DW_AT_name {field} on a member:\n{out_text}",
        );
    }
    assert!(
        out_text.contains("DW_AT_data_member_location"),
        "expected DW_AT_data_member_location on struct members:\n{out_text}",
    );
}

/// Nested aggregate-as-field types (struct embedded inside
/// another struct) need the type catalog to emit the inner
/// struct before the outer one so the outer's
/// `DW_TAG_member` can DW_AT_type-reference the inner DIE's
/// CU-relative offset. The topological sort over the
/// aggregate-id dependency graph drives the emit order;
/// pointer-to-aggregate fields don't contribute edges (their
/// pointer_type wrappers forward-ref4 cleanly).
#[test]
fn multi_tu_link_emits_nested_struct_dies() {
    let dir = tempdir("multi-tu-nested-struct");
    write_source(
        &dir,
        "helper.c",
        "struct Inner { int x; int y; };\n\
         struct Outer { int tag; struct Inner inner; };\n\
         int helper(struct Outer o) { return o.tag + o.inner.x + o.inner.y; }\n",
    );
    write_source(
        &dir,
        "main.c",
        "struct Inner { int x; int y; };\n\
         struct Outer { int tag; struct Inner inner; };\n\
         extern int helper(struct Outer);\n\
         int main(void) {\n\
             struct Outer o; o.tag = 7; o.inner.x = 2; o.inner.y = 3;\n\
             return helper(o);\n\
         }\n",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("helper.c"))
            .current_dir(&dir),
        "compile helper.c",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "compile main.c",
    );
    let out = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-o")
            .arg(&out)
            .arg(dir.join("main.o"))
            .arg(dir.join("helper.o"))
            .current_dir(&dir),
        "link main.o helper.o",
    );
    let mut dd = Command::new("dwarfdump");
    dd.arg("--debug-info").arg(&out);
    let out_text = match dd.output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => {
            let alt = Command::new("llvm-dwarfdump")
                .arg("--debug-info")
                .arg(&out)
                .output();
            match alt {
                Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
                _ => return,
            }
        }
    };
    for name in ["\"Inner\"", "\"Outer\""] {
        assert!(
            out_text.contains(name),
            "expected DW_AT_name {name} on a structure_type DIE:\n{out_text}",
        );
    }
    // The outer struct's `inner` member should DW_AT_type to
    // the inner struct's DIE -- evidence the topological sort
    // placed Inner ahead of Outer so the ref4 is a backward
    // reference.
    assert!(
        out_text.contains("\"inner\""),
        "expected nested `inner` member's DW_AT_name in merged debug_info:\n{out_text}",
    );
    let outer_member_inner = out_text
        .lines()
        .skip_while(|l| !l.contains("\"inner\""))
        .take(3)
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        outer_member_inner.contains("\"Inner\""),
        "expected `inner` member to DW_AT_type-reference the Inner struct DIE:\n{outer_member_inner}",
    );
}

/// Amalg dwarf.rs counterpart of the multi-TU enum DIE test.
/// Single-source compile must also emit DW_TAG_enumeration_type
/// for tagged enums; the amalg path keeps the names inline via
/// DW_FORM_string to avoid extending the sealed catalog string
/// table.
#[test]
fn amalg_compile_emits_enumeration_type_for_tagged_enum() {
    let dir = tempdir("amalg-enum-die");
    let src = write_source(
        &dir,
        "f.c",
        "enum Mode { Off, On = 7 };\n\
         int main(void) { return On; }\n",
    );
    let out = dir.join("f");
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-o")
            .arg(&out)
            .arg(&src)
            .current_dir(&dir),
        "compile",
    );
    let mut dd = Command::new("dwarfdump");
    dd.arg("--debug-info").arg(&out);
    let out_text = match dd.output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => {
            let alt = Command::new("llvm-dwarfdump")
                .arg("--debug-info")
                .arg(&out)
                .output();
            match alt {
                Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
                _ => return,
            }
        }
    };
    assert!(
        out_text.contains("DW_TAG_enumeration_type"),
        "expected DW_TAG_enumeration_type for `enum Mode` in amalg compile:\n{out_text}",
    );
    assert!(
        out_text.contains("\"Mode\""),
        "expected DW_AT_name `Mode`:\n{out_text}",
    );
    for cname in ["\"Off\"", "\"On\""] {
        assert!(
            out_text.contains(cname),
            "expected enumerator {cname}:\n{out_text}",
        );
    }
}

/// Tagged enums emit DW_TAG_enumeration_type with one
/// DW_TAG_enumerator per constant. C99 6.7.2.2 enums collapse to
/// `int` in c5's type system, so the DIE is standalone (no
/// variable references it via DW_AT_type) but `(gdb) ptype enum
/// Tag` still resolves the named constants. Anonymous enums
/// (no tag) skip emission.
#[test]
fn multi_tu_link_emits_enumeration_type_for_tagged_enum() {
    let dir = tempdir("multi-tu-enum-die");
    write_source(
        &dir,
        "helper.c",
        "enum Color { Red, Green = 10, Blue };\n\
         int helper(int c) { return c + Red + Green + Blue; }\n",
    );
    write_source(
        &dir,
        "main.c",
        "extern int helper(int);\nint main(void) { return helper(0); }\n",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("helper.c"))
            .current_dir(&dir),
        "compile helper.c",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "compile main.c",
    );
    let out = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-o")
            .arg(&out)
            .arg(dir.join("main.o"))
            .arg(dir.join("helper.o"))
            .current_dir(&dir),
        "link main.o helper.o",
    );
    let mut dd = Command::new("dwarfdump");
    dd.arg("--debug-info").arg(&out);
    let out_text = match dd.output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => {
            let alt = Command::new("llvm-dwarfdump")
                .arg("--debug-info")
                .arg(&out)
                .output();
            match alt {
                Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
                _ => return,
            }
        }
    };
    assert!(
        out_text.contains("DW_TAG_enumeration_type"),
        "expected DW_TAG_enumeration_type for `enum Color`:\n{out_text}",
    );
    assert!(
        out_text.contains("\"Color\""),
        "expected DW_AT_name `Color` on the enumeration_type:\n{out_text}",
    );
    for cname in ["\"Red\"", "\"Green\"", "\"Blue\""] {
        assert!(
            out_text.contains(cname),
            "expected enumerator {cname}:\n{out_text}",
        );
    }
}

/// DW_AT_decl_file on variable + formal_parameter DIEs lets the
/// debugger show the declaration's source file. Symbol::decl_file
/// is captured at parse time from the lexer's intern_source_file
/// index; the emit pass adds 1 to convert from c5's 0-indexed
/// table to DWARF's 1-indexed file_names slot.
#[test]
fn multi_tu_link_emits_decl_file_on_locals() {
    let dir = tempdir("multi-tu-decl-file");
    write_source(
        &dir,
        "helper.c",
        "int helper(int x) {\n    int y = x + 1;\n    return y;\n}\n",
    );
    write_source(
        &dir,
        "main.c",
        "extern int helper(int);\nint main(void) { return helper(0); }\n",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("helper.c"))
            .current_dir(&dir),
        "compile helper.c",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "compile main.c",
    );
    let out = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-o")
            .arg(&out)
            .arg(dir.join("main.o"))
            .arg(dir.join("helper.o"))
            .current_dir(&dir),
        "link main.o helper.o",
    );
    let mut dd = Command::new("dwarfdump");
    dd.arg("--debug-info").arg(&out);
    let out_text = match dd.output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => {
            let alt = Command::new("llvm-dwarfdump")
                .arg("--debug-info")
                .arg(&out)
                .output();
            match alt {
                Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
                _ => return,
            }
        }
    };
    assert!(
        out_text.contains("DW_AT_decl_file"),
        "expected DW_AT_decl_file on at least one variable / formal_parameter DIE:\n{out_text}",
    );
}

/// Every subprogram DIE carries DW_AT_calling_convention =
/// DW_CC_normal (1) per DWARF 4 section 3.3.1.1. SysV / Win64 /
/// AAPCS64 all fall under the C standard convention as far as
/// debuggers are concerned.
#[test]
fn multi_tu_link_emits_calling_convention_on_subprograms() {
    let dir = tempdir("multi-tu-calling-convention");
    write_source(&dir, "helper.c", "int helper(int x) { return x + 1; }\n");
    write_source(
        &dir,
        "main.c",
        "extern int helper(int);\nint main(void) { return helper(0); }\n",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("helper.c"))
            .current_dir(&dir),
        "compile helper.c",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "compile main.c",
    );
    let out = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-o")
            .arg(&out)
            .arg(dir.join("main.o"))
            .arg(dir.join("helper.o"))
            .current_dir(&dir),
        "link main.o helper.o",
    );
    let mut dd = Command::new("dwarfdump");
    dd.arg("--debug-info").arg(&out);
    let out_text = match dd.output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => {
            let alt = Command::new("llvm-dwarfdump")
                .arg("--debug-info")
                .arg(&out)
                .output();
            match alt {
                Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
                _ => return,
            }
        }
    };
    assert!(
        out_text.contains("DW_AT_calling_convention"),
        "expected DW_AT_calling_convention on at least one subprogram:\n{out_text}",
    );
    // DW_CC_normal renders as `DW_CC_normal` in llvm-dwarfdump's
    // verbose output and `(DW_CC_normal)` in macOS dwarfdump.
    assert!(
        out_text.contains("DW_CC_normal"),
        "expected DW_CC_normal value on at least one subprogram:\n{out_text}",
    );
}

/// Amalg dwarf.rs counterpart of
/// `multi_tu_link_emits_array_type_for_struct_field_arrays`.
/// Single-source compile through the amalg path also needs to
/// render struct fields declared as `int xs[N]` as `int [N]`.
#[test]
fn amalg_compile_emits_array_type_for_struct_field_arrays() {
    let dir = tempdir("amalg-struct-array");
    let src = write_source(
        &dir,
        "f.c",
        "struct Buf { int xs[8]; };\n\
         int main(void) { struct Buf b; b.xs[0] = 9; return b.xs[0]; }\n",
    );
    let out = dir.join("f");
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-o")
            .arg(&out)
            .arg(&src)
            .current_dir(&dir),
        "compile",
    );
    let mut dd = Command::new("dwarfdump");
    dd.arg("--debug-info").arg(&out);
    let out_text = match dd.output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => {
            let alt = Command::new("llvm-dwarfdump")
                .arg("--debug-info")
                .arg(&out)
                .output();
            match alt {
                Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
                _ => return,
            }
        }
    };
    assert!(
        out_text.contains("DW_TAG_array_type"),
        "expected DW_TAG_array_type for struct field `int xs[8]` in amalg compile:\n{out_text}",
    );
    assert!(
        out_text.contains("\"xs\""),
        "expected member DW_AT_name `xs`:\n{out_text}",
    );
}

/// Struct fields declared as fixed-size arrays (e.g.
/// `struct S { int xs[8]; }`) need to reference a
/// DW_TAG_array_type DIE rather than decaying to the element
/// type. Without it `(gdb) ptype struct S` shows `int xs;`
/// instead of `int xs[8]`.
#[test]
fn multi_tu_link_emits_array_type_for_struct_field_arrays() {
    let dir = tempdir("multi-tu-struct-array");
    write_source(
        &dir,
        "helper.c",
        "struct Buf { int xs[8]; };\n\
         int helper(struct Buf *b) { return b->xs[0]; }\n",
    );
    write_source(
        &dir,
        "main.c",
        "struct Buf { int xs[8]; };\n\
         extern int helper(struct Buf *);\n\
         int main(void) { struct Buf b; b.xs[0] = 9; return helper(&b); }\n",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("helper.c"))
            .current_dir(&dir),
        "compile helper.c",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "compile main.c",
    );
    let out = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-o")
            .arg(&out)
            .arg(dir.join("main.o"))
            .arg(dir.join("helper.o"))
            .current_dir(&dir),
        "link main.o helper.o",
    );
    let mut dd = Command::new("dwarfdump");
    dd.arg("--debug-info").arg(&out);
    let out_text = match dd.output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => {
            let alt = Command::new("llvm-dwarfdump")
                .arg("--debug-info")
                .arg(&out)
                .output();
            match alt {
                Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
                _ => return,
            }
        }
    };
    // The DW_TAG_array_type must exist and the `xs` member must
    // sit downstream of an array DIE (proxied by the presence of
    // both tags together).
    assert!(
        out_text.contains("DW_TAG_array_type"),
        "expected DW_TAG_array_type for struct field `int xs[8]`:\n{out_text}",
    );
    assert!(
        out_text.contains("\"xs\""),
        "expected member DW_AT_name `xs`:\n{out_text}",
    );
}

/// Single-source compile through the amalg dwarf.rs path emits
/// DW_TAG_array_type for true local arrays. Mirrors the multi-TU
/// coverage in `multi_tu_link_emits_array_type_for_local_arrays`.
#[test]
fn amalg_compile_emits_array_type_for_local_arrays() {
    let dir = tempdir("amalg-array-type");
    let src = write_source(
        &dir,
        "f.c",
        "int main(void) {\n    int xs[5];\n    xs[0] = 7;\n    return xs[0];\n}\n",
    );
    let out = dir.join("f");
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-o")
            .arg(&out)
            .arg(&src)
            .current_dir(&dir),
        "compile",
    );
    let mut dd = Command::new("dwarfdump");
    dd.arg("--debug-info").arg(&out);
    let out_text = match dd.output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => {
            let alt = Command::new("llvm-dwarfdump")
                .arg("--debug-info")
                .arg(&out)
                .output();
            match alt {
                Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
                _ => return,
            }
        }
    };
    assert!(
        out_text.contains("DW_TAG_array_type"),
        "expected DW_TAG_array_type for `int xs[5]` in amalg compile:\n{out_text}",
    );
    assert!(
        out_text.contains("DW_TAG_subrange_type"),
        "expected DW_TAG_subrange_type child:\n{out_text}",
    );
}

/// True local arrays (`int xs[N]`) get DW_TAG_array_type with a
/// DW_TAG_subrange_type child carrying DW_AT_upper_bound = N - 1
/// per DWARF 4 section 5.13. `ptype xs` in gdb then shows
/// `int [N]` rather than just `int`. Parameters decay to pointers
/// per C99 6.7.5.3p7 and keep their pointer-type DIE.
#[test]
fn multi_tu_link_emits_array_type_for_local_arrays() {
    let dir = tempdir("multi-tu-array-type");
    write_source(
        &dir,
        "helper.c",
        "int helper(void) {\n    int xs[5];\n    xs[0] = 7;\n    return xs[0];\n}\n",
    );
    write_source(
        &dir,
        "main.c",
        "extern int helper(void);\nint main(void) { return helper(); }\n",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("helper.c"))
            .current_dir(&dir),
        "compile helper.c",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "compile main.c",
    );
    let out = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-o")
            .arg(&out)
            .arg(dir.join("main.o"))
            .arg(dir.join("helper.o"))
            .current_dir(&dir),
        "link main.o helper.o",
    );
    let mut dd = Command::new("dwarfdump");
    dd.arg("--debug-info").arg(&out);
    let out_text = match dd.output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => {
            let alt = Command::new("llvm-dwarfdump")
                .arg("--debug-info")
                .arg(&out)
                .output();
            match alt {
                Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
                _ => return,
            }
        }
    };
    assert!(
        out_text.contains("DW_TAG_array_type"),
        "expected DW_TAG_array_type for `int xs[5]`:\n{out_text}",
    );
    assert!(
        out_text.contains("DW_TAG_subrange_type"),
        "expected DW_TAG_subrange_type child of the array_type DIE:\n{out_text}",
    );
    assert!(
        out_text.contains("DW_AT_upper_bound"),
        "expected DW_AT_upper_bound on the subrange_type DIE:\n{out_text}",
    );
}

/// DW_AT_prototyped (DWARF 4 3.3.3.7) is true on a subprogram whose type
/// has a prototype and false on an old-style definition's (C99 6.9.1p7);
/// a debugger calling the function promotes its arguments by it.
#[test]
fn multi_tu_link_emits_prototyped_flag_on_subprograms() {
    let dir = tempdir("multi-tu-prototyped");
    write_source(
        &dir,
        "helper.c",
        "int helper(int x) { return x + 1; }\nint old_style(x) int x; { return x - 1; }\n",
    );
    write_source(
        &dir,
        "main.c",
        "extern int helper(int);\nint main(void) { return helper(0); }\n",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("helper.c"))
            .current_dir(&dir),
        "compile helper.c",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "compile main.c",
    );
    let out = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-o")
            .arg(&out)
            .arg(dir.join("main.o"))
            .arg(dir.join("helper.o"))
            .current_dir(&dir),
        "link main.o helper.o",
    );
    let mut dd = Command::new("dwarfdump");
    dd.arg("--debug-info").arg(&out);
    let out_text = match dd.output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => {
            let alt = Command::new("llvm-dwarfdump")
                .arg("--debug-info")
                .arg(&out)
                .output();
            match alt {
                Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
                _ => return,
            }
        }
    };
    // The flag follows the subprogram's name in its DIE.
    let flag_after = |name: &str| {
        let at = out_text.find(&format!("DW_AT_name\t(\"{name}\")"))?;
        let rest = &out_text[at..];
        let p = rest.find("DW_AT_prototyped\t(")? + "DW_AT_prototyped\t(".len();
        Some(rest[p..].split(')').next()?.to_string())
    };
    assert_eq!(flag_after("helper").as_deref(), Some("0x01"), "{out_text}");
    assert_eq!(
        flag_after("old_style").as_deref(),
        Some("0x00"),
        "{out_text}"
    );
}

/// DW_AT_decl_line on variable + formal_parameter DIEs lets the
/// debugger show the declaration's source line in `info args`
/// / `info locals`. Symbol::decl_line is captured at parse time
/// and threads through VariableInfo + SubprogVar to both DWARF
/// emitters.
#[test]
fn multi_tu_link_emits_decl_line_on_locals() {
    let dir = tempdir("multi-tu-decl-line");
    write_source(
        &dir,
        "helper.c",
        "int helper(int x) {\n    int y = x + 1;\n    return y;\n}\n",
    );
    write_source(
        &dir,
        "main.c",
        "extern int helper(int);\nint main(void) { return helper(0); }\n",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("helper.c"))
            .current_dir(&dir),
        "compile helper.c",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "compile main.c",
    );
    let out = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-o")
            .arg(&out)
            .arg(dir.join("main.o"))
            .arg(dir.join("helper.o"))
            .current_dir(&dir),
        "link main.o helper.o",
    );
    let mut dd = Command::new("dwarfdump");
    dd.arg("--debug-info").arg(&out);
    let out_text = match dd.output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => {
            let alt = Command::new("llvm-dwarfdump")
                .arg("--debug-info")
                .arg(&out)
                .output();
            match alt {
                Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
                _ => return,
            }
        }
    };
    assert!(
        out_text.contains("DW_AT_decl_line"),
        "expected DW_AT_decl_line on at least one variable / formal_parameter DIE:\n{out_text}",
    );
}

/// Multi-TU subprogram DIEs need DW_AT_external (DWARF 4
/// section 3.3.1) so debuggers honor cross-CU name resolution
/// for user-defined functions. Without it (gdb) call helper()
/// from main's frame may fail to find the helper symbol when
/// the two functions live in different translation units.
#[test]
fn multi_tu_link_emits_external_flag_on_subprograms() {
    let dir = tempdir("multi-tu-external-flag");
    write_source(&dir, "helper.c", "int helper(int x) { return x + 1; }\n");
    write_source(
        &dir,
        "main.c",
        "extern int helper(int);\nint main(void) { return helper(0); }\n",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("helper.c"))
            .current_dir(&dir),
        "compile helper.c",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "compile main.c",
    );
    let out = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-o")
            .arg(&out)
            .arg(dir.join("main.o"))
            .arg(dir.join("helper.o"))
            .current_dir(&dir),
        "link main.o helper.o",
    );
    let mut dd = Command::new("dwarfdump");
    dd.arg("--debug-info").arg(&out);
    let out_text = match dd.output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => {
            let alt = Command::new("llvm-dwarfdump")
                .arg("--debug-info")
                .arg(&out)
                .output();
            match alt {
                Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
                _ => return,
            }
        }
    };
    assert!(
        out_text.contains("DW_AT_external"),
        "expected DW_AT_external on at least one subprogram:\n{out_text}",
    );
}

/// A variadic function's subprogram DIE needs a trailing
/// DW_TAG_unspecified_parameters child (DWARF 4 section 3.4.2)
/// so debuggers render the `...` of the prototype. Without it
/// gdb / lldb show the function as taking only the fixed params,
/// which silently breaks vararg-aware frame inspection.
#[test]
fn multi_tu_link_emits_unspecified_parameters_for_variadic() {
    let dir = tempdir("multi-tu-variadic-die");
    write_source(&dir, "helper.c", "int sum_n(int n, ...) { return n; }\n");
    write_source(
        &dir,
        "main.c",
        "extern int sum_n(int, ...);\n\
         int main(void) { return sum_n(0); }\n",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("helper.c"))
            .current_dir(&dir),
        "compile helper.c",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "compile main.c",
    );
    let out = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-o")
            .arg(&out)
            .arg(dir.join("main.o"))
            .arg(dir.join("helper.o"))
            .current_dir(&dir),
        "link main.o helper.o",
    );
    let mut dd = Command::new("dwarfdump");
    dd.arg("--debug-info").arg(&out);
    let out_text = match dd.output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => {
            let alt = Command::new("llvm-dwarfdump")
                .arg("--debug-info")
                .arg(&out)
                .output();
            match alt {
                Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
                _ => return,
            }
        }
    };
    assert!(
        out_text.contains("DW_TAG_unspecified_parameters"),
        "expected DW_TAG_unspecified_parameters under the variadic subprogram:\n{out_text}",
    );
}

/// Multi-TU links populate `.debug_frame` from the merged
/// Text-section symbol set: `synth_build.rs` walks every defined
/// symbol and surfaces its `(ent_pc, name)` to `dwarf::emit`,
/// which builds one FDE per function on top of the linker-merged
/// `.debug_info` / `.debug_line` streams. Without this, the
/// merged image carried an empty `.debug_frame` and unwinders
/// fell back to frame-pointer chasing.
#[test]
fn multi_tu_link_populates_debug_frame() {
    let dir = tempdir("multi-tu-frame");
    write_source(&dir, "helper.c", "int helper(int x) { return x + 1; }\n");
    write_source(
        &dir,
        "main.c",
        "extern int helper(int);\nint main(void) { return helper(0); }\n",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("helper.c"))
            .current_dir(&dir),
        "compile helper.c",
    );
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-c")
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "compile main.c",
    );
    let out = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-o")
            .arg(&out)
            .arg(dir.join("main.o"))
            .arg(dir.join("helper.o"))
            .current_dir(&dir),
        "link main.o helper.o",
    );
    // `dwarfdump --debug-frame` (BSD) and `llvm-dwarfdump
    // --debug-frame` both decode CIE + FDE entries from ELF and
    // Mach-O alike; pick whichever is on PATH. An FDE per
    // user-defined function lands as `00000000 ffffffff CIE`
    // followed by lines naming `helper` / `main` in the FDE
    // header. Skip when neither tool is available so the suite
    // still runs on bare Linux images.
    let mut dd = Command::new("dwarfdump");
    dd.arg("--debug-frame").arg(&out);
    let frame_text = match dd.output() {
        Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
        _ => {
            let alt = Command::new("llvm-dwarfdump")
                .arg("--debug-frame")
                .arg(&out)
                .output();
            match alt {
                Ok(o) if o.status.success() => String::from_utf8_lossy(&o.stdout).into_owned(),
                _ => return,
            }
        }
    };
    // Both dumpers print the section as the second line of output
    // when populated and emit no FDE bodies when empty. `FDE`
    // tokens count both `FDE cie=` (BSD) and `FDE cie=0x...` (LLVM).
    let fde_count = frame_text.matches("FDE").count();
    assert!(
        fde_count >= 2,
        "expected at least two FDEs (helper + main) in merged .debug_frame, \
         got {fde_count}:\n{frame_text}",
    );
    // Each FDE should advance past the prologue before installing
    // the post-prologue CFA rule. Without the synthetic
    // prologue-end symbols, `prologue_size_for` returns 0 on the
    // merged path and the FDE installs the rule at the function's
    // first byte (wrong for the prologue range).
    let advance_loc_count = frame_text.matches("DW_CFA_advance_loc").count();
    assert!(
        advance_loc_count >= 2,
        "expected at least two DW_CFA_advance_loc opcodes \
         (one per user function's prologue) in merged .debug_frame, \
         got {advance_loc_count}:\n{frame_text}",
    );
}

#[test]
fn compile_only_writes_relocatable_elf() {
    let dir = tempdir("co-native");
    // `-c` flows through
    // `Compiler::with_options(.., no_entry_point=true)`, so a
    // standalone helper (no main / wmain / WinMain) compiles
    // cleanly into an ET_REL `.o` for the linker to pick the
    // entry point from later. Native ELF is the only `-c`
    // output today; the legacy badc-format `.o` writer has
    // retired.
    let src = write_source(&dir, "foo.c", "int seven(void) { return 7; }\n");
    let out = dir.join("foo-native.o");
    run(
        Command::new(badc())
            .arg("-c")
            .arg("-o")
            .arg(&out)
            .arg(&src)
            .current_dir(&dir),
        "compile-only",
    );
    assert!(out.exists(), "expected {} to exist", out.display());
    let bytes = std::fs::read(&out).expect("read .o");
    assert!(
        bytes.len() > 64 && &bytes[0..4] == b"\x7fELF",
        "expected ELF magic; got {:?}",
        bytes.get(..16),
    );
    // ELF64 ET_REL (e_type = 1) at offset 0x10.
    let e_type = u16::from_le_bytes([bytes[16], bytes[17]]);
    assert_eq!(e_type, 1, "expected ET_REL (e_type=1), got {e_type}");
    // ELF class is 64-bit.
    assert_eq!(bytes[4], 2, "expected ELFCLASS64");
    // Little-endian.
    assert_eq!(bytes[5], 1, "expected ELFDATA2LSB");
}

/// DWARF is off by default and opt-in via `-g` / `--debug`. A default build
/// links a DWARF-free executable -- the shipped binary stays small -- while
/// `-g` carries the `.debug_*` sections through. The `debug_abbrev`
/// substring matches both the ELF `.debug_abbrev` and the Mach-O
/// `__debug_abbrev` section names.
#[test]
fn debug_info_is_off_by_default_and_enabled_by_g() {
    let dir = tempdir("dwarf-default-off");
    let src = write_source(&dir, "f.c", "int main(void) { int x = 1; return x; }\n");

    let plain = dir.join("plain");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&plain)
            .arg(&src)
            .current_dir(&dir),
        "build without -g",
    );
    let plain_bytes = std::fs::read(&plain).expect("read plain");
    assert!(
        !plain_bytes.windows(12).any(|w| w == b"debug_abbrev"),
        "a default build must link a DWARF-free executable",
    );

    let dbg = dir.join("dbg");
    run(
        Command::new(badc())
            .arg("-g")
            .arg("-o")
            .arg(&dbg)
            .arg(&src)
            .current_dir(&dir),
        "build with -g",
    );
    let dbg_bytes = std::fs::read(&dbg).expect("read dbg");
    assert!(
        dbg_bytes.windows(12).any(|w| w == b"debug_abbrev"),
        "`-g` must carry DWARF (.debug_abbrev) into the executable",
    );
    assert!(
        dbg_bytes.len() > plain_bytes.len(),
        "the `-g` executable ({}) should be larger than the default ({})",
        dbg_bytes.len(),
        plain_bytes.len(),
    );
}

/// `-c` must plumb `-D`, `-I`, and `-include` to the
/// preprocessor. A prior CLI build seeded the per-TU compile
/// with `CompileOptions::default()`, dropping every flag --
/// the preprocessor then never expanded `#include` directives
/// nor saw the user's `-D` macros, and a typedef chain like a
/// `sizeof(uint16_t) == 2 ? 1 : -1` array probe folded against
/// an undefined typedef. C99 6.10.2 requires
/// the include search path to be the implementation-defined
/// set the driver was invoked with.
#[test]
fn compile_only_propagates_preprocessor_flags() {
    let dir = tempdir("co-pp-flags");
    std::fs::create_dir_all(dir.join("inc")).expect("mkdir inc");
    std::fs::write(dir.join("inc").join("k.h"), "#define K 7\n").expect("write header");
    std::fs::write(dir.join("inc").join("forced.h"), "typedef int forced_t;\n")
        .expect("write force-include");
    let src = write_source(
        &dir,
        "u.c",
        "#include \"k.h\"\nforced_t pick(void) { return K + GATE; }\n",
    );
    let out = dir.join("u.o");
    run(
        Command::new(badc())
            .arg("-c")
            .arg("-DGATE=1")
            .arg("-Iinc")
            .arg("-include")
            .arg("forced.h")
            .arg("-o")
            .arg(&out)
            .arg(&src)
            .current_dir(&dir),
        "compile-only with -D/-I/-include",
    );
    assert!(out.exists(), "expected {} to exist", out.display());
    let bytes = std::fs::read(&out).expect("read .o");
    assert!(
        bytes.len() > 64 && &bytes[0..4] == b"\x7fELF",
        "expected ELF magic; got {:?}",
        bytes.get(..16),
    );
}

#[test]
fn compile_only_with_minus_o_writes_named_object() {
    let dir = tempdir("co-o");
    let src = write_source(&dir, "foo.c", "int seven() { return 7; }\n");
    let out = dir.join("bar.o");
    run(
        Command::new(badc())
            .arg("-c")
            .arg("-o")
            .arg(&out)
            .arg(&src)
            .current_dir(&dir),
        "compile-only with -o",
    );
    assert!(out.exists(), "expected {} to exist", out.display());
    // First bytes are the ELF magic.
    let bytes = std::fs::read(&out).expect("read .o");
    assert!(
        bytes.len() > 4 && &bytes[0..4] == b"\x7fELF",
        "expected ELF magic; got {:?}",
        bytes.get(..16)
    );
}

/// Cross-TU end-to-end: compile two C sources separately via
/// `-c` (no shared `main`, no link-time gluing), then drive
/// both files through the public `parse_native_elf` +
/// `link_native_objects` API and assert the merger resolves
/// the cross-unit `helper` reference in place. Pins the
/// writer -> reader -> linker chain: a regression on either
/// side breaks here before the runtime SIGSEGVs.
#[cfg(target_os = "linux")]
#[test]
fn emit_native_then_link_native_resolves_cross_unit_call() {
    use badc::{NativeSymSection, link_native_objects, parse_native_elf};
    let dir = tempdir("emit-link-native");
    let a = write_source(
        &dir,
        "a.c",
        "int helper(void); int caller(void) { return helper() + 35; }\n",
    );
    let b = write_source(&dir, "b.c", "int helper(void) { return 7; }\n");
    let a_o = dir.join("a.o");
    let b_o = dir.join("b.o");
    run(
        Command::new(badc())
            .arg("-c")
            .arg("--target=linux-x64")
            .arg("-o")
            .arg(&a_o)
            .arg(&a)
            .current_dir(&dir),
        "compile a.c (-c)",
    );
    run(
        Command::new(badc())
            .arg("-c")
            .arg("--target=linux-x64")
            .arg("-o")
            .arg(&b_o)
            .arg(&b)
            .current_dir(&dir),
        "compile b.c (-c)",
    );
    let a_bytes = std::fs::read(&a_o).expect("read a.o");
    let b_bytes = std::fs::read(&b_o).expect("read b.o");
    let a_obj = parse_native_elf(&a_bytes).expect("parse a.o");
    let b_obj = parse_native_elf(&b_bytes).expect("parse b.o");
    // a.o has a cross-TU call to `helper` so its reloc list
    // carries an entry against an UNDEF symbol named "helper".
    let unresolved = a_obj
        .text_relocs
        .iter()
        .find(|r| {
            a_obj
                .symbols
                .get(r.sym_idx)
                .map(|s| s.name == "helper" && matches!(s.section, NativeSymSection::Undef))
                .unwrap_or(false)
        })
        .expect("a.o should carry an UNDEF `helper` reloc");
    let _ = unresolved;

    let merged = link_native_objects(&[a_obj, b_obj]).expect("link");
    let helper = merged
        .defined
        .get("helper")
        .expect("helper resolves in merged table");
    assert!(matches!(helper.section, NativeSymSection::Text));
    // The cross-TU CALL26 / PLT32 to `helper` is resolved in
    // place by the link pass; the import list must NOT carry
    // helper as a leftover.
    for p in &merged.pending_imports {
        let name = &merged.imports[p.import_index];
        assert_ne!(
            name, "helper",
            "expected helper reloc to resolve in place, but it parked as import",
        );
    }
}

// macOS arm64 -.o link path through the synthesizer. Compiles
// two sources with `-c`, links the two .o into a Mach-O
// executable, and execs to verify the runtime behavior round-
// trip works. The writer signs the image ad hoc.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn macos_native_link_two_sources_with_libc() {
    let dir = tempdir("macos-native-link");
    write_source(&dir, "helper.c", "int helper(int x) { return x * 6; }\n");
    write_source(
        &dir,
        "main.c",
        "#include <stdio.h>\n\
         extern int helper(int);\n\
         int main(void) {\n\
             int r = helper(7);\n\
             printf(\"answer=%d\\n\", r);\n\
             return r - 42;\n\
         }\n",
    );
    run(
        Command::new(badc())
            .arg("-c")
            .arg(dir.join("helper.c"))
            .current_dir(&dir),
        "compile helper.c",
    );
    run(
        Command::new(badc())
            .arg("-c")
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "compile main.c",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("main.o"))
            .arg(dir.join("helper.o"))
            .current_dir(&dir),
        "link main.o helper.o",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(out.status.code(), Some(0), "exit status mismatch");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("answer=42"), "unexpected stdout: {stdout}");
}

/// A universal (fat) static library and a fat `.o` archive member both
/// resolve to their arm64 slice on the macos target. The fixtures come
/// from the platform toolchain (`cc -arch` + `lipo` + `ar`), which is
/// what produces such archives in the wild; hosts without it skip.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn macos_universal_archive_and_fat_member_link() {
    let dir = tempdir("macos-fat-archive");
    write_source(&dir, "forty.c", "int forty(void) { return 40; }\n");
    write_source(
        &dir,
        "main.c",
        "extern int forty(void);\nint main(void) { return forty() + 2; }\n",
    );
    for (arch, obj) in [("arm64", "forty_arm64.o"), ("x86_64", "forty_x86.o")] {
        let ok = Command::new("cc")
            .args(["-c", "-arch", arch, "forty.c", "-o", obj])
            .current_dir(&dir)
            .output()
            .is_ok_and(|o| o.status.success());
        if !ok {
            return; // no multi-arch platform toolchain on this host
        }
    }
    // A fat archive: one thin archive per arch, joined by lipo.
    for (ar_name, obj) in [
        ("thin_arm64.a", "forty_arm64.o"),
        ("thin_x86.a", "forty_x86.o"),
    ] {
        run(
            Command::new("ar")
                .args(["rc", ar_name, obj])
                .current_dir(&dir),
            "ar per-arch archive",
        );
    }
    let ok = Command::new("lipo")
        .args([
            "-create",
            "thin_arm64.a",
            "thin_x86.a",
            "-output",
            "libuniv.a",
        ])
        .current_dir(&dir)
        .output()
        .is_ok_and(|o| o.status.success());
    if !ok {
        return; // lipo refuses archives on some toolchain versions
    }
    // An archive whose member is itself a fat object.
    run(
        Command::new("lipo")
            .args([
                "-create",
                "forty_arm64.o",
                "forty_x86.o",
                "-output",
                "forty_fat.o",
            ])
            .current_dir(&dir),
        "lipo fat member",
    );
    run(
        Command::new("ar")
            .args(["rc", "libfatmem.a", "forty_fat.o"])
            .current_dir(&dir),
        "ar fat-member archive",
    );
    for lib in ["univ", "fatmem"] {
        let exe = dir.join(format!("prog_{lib}"));
        run(
            Command::new(badc())
                .arg("-o")
                .arg(&exe)
                .args(["-L.", &format!("-l{lib}")])
                .arg(dir.join("main.c"))
                .current_dir(&dir),
            "link against the fat archive",
        );
        let out = Command::new(&exe).output().expect("run prog");
        assert_eq!(out.status.code(), Some(42), "-l{lib} exit status");
    }
}

// Windows arm64 PE .o link path through the synthesizer. Compiles
// two sources with `-c --target=windows-aarch64`, links into a PE
// executable, and execs (natively on Windows arm64, via wine on
// linux-aarch64 when `BADC_RUN_WINE=1`).
#[cfg(any(
    all(target_os = "windows", target_arch = "aarch64"),
    all(target_os = "linux", target_arch = "aarch64"),
))]
#[test]
fn windows_aarch64_native_link_two_sources_with_libc() {
    if cfg!(target_os = "linux")
        && !matches!(std::env::var("BADC_RUN_WINE"), Ok(v) if !v.is_empty() && v != "0")
    {
        eprintln!("skipping: BADC_RUN_WINE not set");
        return;
    }
    let dir = tempdir("windows-arm64-native-link");
    write_source(&dir, "helper.c", "int helper(int x) { return x * 6; }\n");
    write_source(
        &dir,
        "main.c",
        "#include <stdio.h>\n\
         extern int helper(int);\n\
         int main(void) {\n\
             int r = helper(7);\n\
             printf(\"answer=%d\\n\", r);\n\
             return r - 42;\n\
         }\n",
    );
    run(
        Command::new(badc())
            .arg("-c")
            .arg("--target=windows-aarch64")
            .arg(dir.join("helper.c"))
            .current_dir(&dir),
        "compile helper.c",
    );
    run(
        Command::new(badc())
            .arg("-c")
            .arg("--target=windows-aarch64")
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "compile main.c",
    );
    let exe = dir.join("prog.exe");
    run(
        Command::new(badc())
            .arg("--target=windows-aarch64")
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("main.o"))
            .arg(dir.join("helper.o"))
            .current_dir(&dir),
        "link main.o helper.o",
    );
    let out = {
        #[cfg(target_os = "windows")]
        {
            Command::new(&exe).output().expect("run prog")
        }
        #[cfg(target_os = "linux")]
        {
            Command::new("/usr/bin/wine")
                .arg(&exe)
                .env("WINEDEBUG", "-all")
                .output()
                .expect("run prog under wine")
        }
    };
    assert_eq!(out.status.code(), Some(0), "exit status mismatch");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("answer=42"), "unexpected stdout: {stdout}");
}

// Windows x64 PE .o link path through the synthesizer. Mirror of
// the arm64 variant. Runs natively on Windows x86_64; on
// linux-x86_64 with `BADC_RUN_WINE=1` set, drives through wine.
// macOS hosts can't exercise this lane locally -- wine64 under
// Rosetta throws "rosetta error: invalid gdt selector index 5"
// before the user code starts; CI's windows-2022 (x86_64) runner
// is the canonical home for this test.
#[cfg(any(
    all(target_os = "windows", target_arch = "x86_64"),
    all(target_os = "linux", target_arch = "x86_64"),
))]
#[test]
fn windows_x64_native_link_two_sources_with_libc() {
    if cfg!(target_os = "linux")
        && !matches!(std::env::var("BADC_RUN_WINE"), Ok(v) if !v.is_empty() && v != "0")
    {
        eprintln!("skipping: BADC_RUN_WINE not set");
        return;
    }
    let dir = tempdir("windows-x64-native-link");
    write_source(&dir, "helper.c", "int helper(int x) { return x * 6; }\n");
    write_source(
        &dir,
        "main.c",
        "#include <stdio.h>\n\
         extern int helper(int);\n\
         int main(void) {\n\
             int r = helper(7);\n\
             printf(\"answer=%d\\n\", r);\n\
             return r - 42;\n\
         }\n",
    );
    run(
        Command::new(badc())
            .arg("-c")
            .arg("--target=windows-x64")
            .arg(dir.join("helper.c"))
            .current_dir(&dir),
        "compile helper.c",
    );
    run(
        Command::new(badc())
            .arg("-c")
            .arg("--target=windows-x64")
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "compile main.c",
    );
    let exe = dir.join("prog.exe");
    run(
        Command::new(badc())
            .arg("--target=windows-x64")
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("main.o"))
            .arg(dir.join("helper.o"))
            .current_dir(&dir),
        "link main.o helper.o",
    );
    let out = {
        #[cfg(target_os = "windows")]
        {
            Command::new(&exe).output().expect("run prog")
        }
        #[cfg(target_os = "linux")]
        {
            Command::new("/usr/bin/wine")
                .arg(&exe)
                .env("WINEDEBUG", "-all")
                .output()
                .expect("run prog under wine")
        }
    };
    assert_eq!(out.status.code(), Some(0), "exit status mismatch");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(stdout.contains("answer=42"), "unexpected stdout: {stdout}");
}

/// Each descriptor in a PE32+ image's import directory: the DLL name
/// and the symbols imported from it, in table order, an ordinal import
/// as `#<ordinal>`. Empty when the image imports nothing.
fn pe_import_directory(pe: &[u8]) -> Vec<(String, Vec<String>)> {
    pe_import_tables(pe, false)
}

/// The same of the delay-load import directory.
fn pe_delay_import_directory(pe: &[u8]) -> Vec<(String, Vec<String>)> {
    pe_import_tables(pe, true)
}

fn pe_import_tables(pe: &[u8], delay: bool) -> Vec<(String, Vec<String>)> {
    // Data directory 1 holds `IMAGE_IMPORT_DESCRIPTOR`s (lookup table,
    // name, address table at 0, 12, 16), 13 `ImgDelayDescr`s (4, 16, 12).
    let (entry, size, name_at, ilt_at, iat_at) = match delay {
        false => (1, 20, 12, 0, 16),
        true => (13, 32, 4, 16, 12),
    };
    let pe_off = u32::from_le_bytes(pe[0x3c..0x40].try_into().unwrap()) as usize;
    let opt = pe_off + 24;
    let n_sec = u16::from_le_bytes(pe[pe_off + 6..pe_off + 8].try_into().unwrap()) as usize;
    let so_hdr = u16::from_le_bytes(pe[pe_off + 20..pe_off + 22].try_into().unwrap()) as usize;
    let sec = pe_off + 24 + so_hdr;
    let imp = opt + 112 + 8 * entry;
    let imp_rva = u32::from_le_bytes(pe[imp..imp + 4].try_into().unwrap());
    if imp_rva == 0 {
        return Vec::new();
    }
    let rva2off = |rva: u32| -> Option<usize> {
        for i in 0..n_sec {
            let s = sec + i * 40;
            let va = u32::from_le_bytes(pe[s + 12..s + 16].try_into().unwrap());
            let vs = u32::from_le_bytes(pe[s + 8..s + 12].try_into().unwrap());
            let raw = u32::from_le_bytes(pe[s + 20..s + 24].try_into().unwrap());
            let rs = u32::from_le_bytes(pe[s + 16..s + 20].try_into().unwrap());
            let span = vs.max(rs);
            if rva >= va && rva < va + span {
                return Some((raw + (rva - va)) as usize);
            }
        }
        None
    };
    let cstr = |at: usize| -> String {
        let end = pe[at..].iter().position(|&b| b == 0).unwrap() + at;
        String::from_utf8_lossy(&pe[at..end]).into_owned()
    };
    let mut off = rva2off(imp_rva).expect("import dir rva");
    let mut dlls = Vec::new();
    loop {
        let u32_at = |at: usize| u32::from_le_bytes(pe[at..at + 4].try_into().unwrap());
        // The lookup and address tables; an all-zero descriptor ends the list.
        let (name_rva, ilt, iat) = (
            u32_at(off + name_at),
            u32_at(off + ilt_at),
            u32_at(off + iat_at),
        );
        if name_rva == 0 && ilt == 0 && iat == 0 {
            break;
        }
        // The lookup table names each import; a writer may omit it and
        // carry the names in the address table alone.
        let mut thunk = rva2off(if ilt != 0 { ilt } else { iat }).expect("thunk rva");
        let mut symbols = Vec::new();
        loop {
            let entry = u64::from_le_bytes(pe[thunk..thunk + 8].try_into().unwrap());
            if entry == 0 {
                break;
            }
            symbols.push(if entry & (1 << 63) != 0 {
                format!("#{}", entry & 0xffff)
            } else {
                // A hint/name entry is a 2-byte hint then the name.
                cstr(rva2off((entry & 0x7fff_ffff) as u32).expect("hint/name rva") + 2)
            });
            thunk += 8;
        }
        dlls.push((cstr(rva2off(name_rva).expect("import name rva")), symbols));
        off += size;
        if dlls.len() > 32 {
            break;
        }
    }
    dlls
}

/// Returns the lowercased DLL names in a PE32+ image's import
/// directory (empty when the image imports nothing).
fn pe_import_dll_names(pe: &[u8]) -> Vec<String> {
    pe_import_directory(pe)
        .into_iter()
        .map(|(dll, _)| dll.to_lowercase())
        .collect()
}

/// Every `(dll, symbol)` pair a PE32+ image imports.
fn pe_imports(pe: &[u8]) -> Vec<(String, String)> {
    pe_import_directory(pe)
        .into_iter()
        .flat_map(|(dll, symbols)| symbols.into_iter().map(move |s| (dll.clone(), s)))
        .collect()
}

/// The file offset of `rva` in a PE32+ image.
fn pe_rva_offset(pe: &[u8], rva: u32) -> Option<usize> {
    let word = |at: usize| u32::from_le_bytes(pe[at..at + 4].try_into().unwrap());
    let pe_off = word(0x3c) as usize;
    let n_sec = u16::from_le_bytes(pe[pe_off + 6..pe_off + 8].try_into().unwrap()) as usize;
    let so_hdr = u16::from_le_bytes(pe[pe_off + 20..pe_off + 22].try_into().unwrap()) as usize;
    (0..n_sec).find_map(|i| {
        let s = pe_off + 24 + so_hdr + i * 40;
        let (va, span, raw) = (word(s + 12), word(s + 8).max(word(s + 16)), word(s + 20));
        (rva >= va && rva < va + span).then(|| (raw + rva - va) as usize)
    })
}

/// The RVA of the import address table slot `dll` fills with `symbol`.
fn pe_iat_slot(pe: &[u8], dll: &str, symbol: &str) -> Option<u32> {
    let word = |at: usize| u32::from_le_bytes(pe[at..at + 4].try_into().unwrap());
    let opt = word(0x3c) as usize + 24;
    let mut desc = pe_rva_offset(pe, word(opt + 120))?;
    for (name, symbols) in pe_import_directory(pe) {
        let iat = word(desc + 16);
        if name.eq_ignore_ascii_case(dll)
            && let Some(i) = symbols.iter().position(|s| s == symbol)
        {
            return Some(iat + 8 * i as u32);
        }
        desc += 20;
    }
    None
}

/// An image-relative field (ADDR32NB) naming an imported function, as a
/// `.xdata` record names its language handler, holds the RVA of the
/// import's stub inside the image, which jumps through the import's
/// address table slot: `jmp [rip + disp]` on x64, `adrp x16; ldr x16;
/// br x16` on arm64.
#[test]
fn an_image_relative_field_naming_an_import_takes_its_stub() {
    const MAGIC: [u8; 4] = [0x5E, 0xB5, 0xEB, 0x5E];
    let rows: [(&str, u16, u16); 2] = [("windows-x64", 0x8664, 3), ("windows-arm64", 0xAA64, 2)];
    for (target, machine, addr32nb) in rows {
        let dir = tempdir(&format!("addr32nb-import-{target}"));
        let rdata = [MAGIC, [0; 4]].concat();
        let relocs = [(4, 1, addr32nb)];
        let object = coff_relocatable(
            machine,
            &[(".rdata", 0x4030_0040, &rdata, &relocs)],
            &[("seh_table", 1, 0, 2), ("__C_specific_handler", 0, 0x20, 2)],
        );
        std::fs::write(dir.join("table.coff"), object).expect("write object");
        let main = write_source(
            &dir,
            "main.c",
            "extern const unsigned seh_table[2];\n\
             int main(void) { return seh_table[1] == 0; }\n",
        );
        let exe = dir.join("t.exe");
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .arg(&main)
                .arg(dir.join("table.coff"))
                .arg("-o")
                .arg(&exe),
            "link the table",
        );
        let pe = std::fs::read(&exe).expect("read image");
        let at = pe
            .windows(4)
            .position(|w| w == MAGIC)
            .expect("the table in the image");
        let field = u32::from_le_bytes(pe[at + 4..at + 8].try_into().unwrap());
        let slot = pe_iat_slot(&pe, "msvcrt.dll", "__C_specific_handler").expect("the import");
        let stub = pe_rva_offset(&pe, field).expect("the field names an RVA in the image");
        let insn =
            |i: usize| u32::from_le_bytes(pe[stub + 4 * i..stub + 4 * i + 4].try_into().unwrap());
        let reached = if machine == 0x8664 {
            assert_eq!(
                pe[stub..stub + 2],
                [0xFF, 0x25],
                "{target}: no `jmp [rip + disp]`"
            );
            let disp = i32::from_le_bytes(pe[stub + 2..stub + 6].try_into().unwrap());
            (i64::from(field) + 6 + i64::from(disp)) as u32
        } else {
            let (adrp, ldr) = (insn(0), insn(1));
            assert_eq!(adrp & 0x9F00_001F, 0x9000_0010, "{target}: no `adrp x16`");
            assert_eq!(
                ldr & 0xFFC0_03FF,
                0xF940_0210,
                "{target}: no `ldr x16, [x16]`"
            );
            assert_eq!(insn(2), 0xD61F_0200, "{target}: no `br x16`");
            let pages = (((adrp >> 5) & 0x7_FFFF) << 2 | (adrp >> 29) & 3) as i32;
            let page = (field & !0xFFF) as i64 + ((i64::from(pages) << 44) >> 32);
            (page + i64::from((ldr >> 10) & 0xFFF) * 8) as u32
        };
        assert_eq!(
            reached, slot,
            "{target}: the stub reaches {reached:#x}, the slot is {slot:#x}"
        );
    }
}

/// `-l<name>` naming a Windows system DLL badc describes resolves with no
/// import library or DLL on the search path: each name the program declares
/// itself is imported from the named DLL that exports it, and a name none of
/// them exports stays undefined.
#[test]
fn a_system_dll_resolves_without_a_file() {
    for target in ["windows-x64", "windows-arm64"] {
        let dir = tempdir(&format!("system-dll-{target}"));
        let src = write_source(
            &dir,
            "prog.c",
            "char *CharUpperA(char *);\nvoid *GetStockObject(int);\n\
             unsigned short htons(unsigned short);\n\
             int main(void) { char s[] = \"a\"; CharUpperA(s);\n\
             return GetStockObject(0) != 0 && htons(1) == 256; }\n",
        );
        let image = dir.join("prog.exe");
        let link = |libs: &[&str]| {
            (Command::new(badc())
                .arg(format!("--target={target}"))
                .arg(&src))
            .args(libs)
            .arg("-o")
            .arg(&image)
            .output()
            .expect("run badc")
        };
        let out = link(&["-luser32", "-lGDI32", "-lws2_32"]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{target}: {err}");
        let imports: Vec<(String, String)> = pe_imports(&std::fs::read(&image).unwrap())
            .into_iter()
            .map(|(dll, name)| (dll.to_lowercase(), name))
            .collect();
        for (dll, name) in [
            ("user32.dll", "CharUpperA"),
            ("gdi32.dll", "GetStockObject"),
            ("ws2_32.dll", "htons"),
        ] {
            assert!(
                imports.contains(&(dll.into(), name.into())),
                "{target}: {imports:?}"
            );
        }
        let out = link(&["-luser32", "-lgdi32"]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains("`htons`"),
            "{target}: {err}"
        );
    }
}

/// A unit's default libraries, `#pragma comment(lib, ...)` here, resolve as
/// `-l<name>` does, after the inputs: on ELF a shared library on `-L` becomes
/// a `DT_NEEDED` entry, as lld takes `.deplibs`, and a part of the C library
/// needs nothing; on PE a system DLL badc describes needs no file. A library
/// found nowhere is passed over, and its names stay undefined.
#[test]
fn default_libraries_resolve_as_l_does() {
    let dir = tempdir("default-libraries");
    let lib = write_source(&dir, "foo.c", "int foo_value(void) { return 7; }\n");
    let so = dir.join("libfoo.so");
    run(
        Command::new(badc())
            .args(["--target=linux-x64", "-shared"])
            .arg(&lib)
            .arg("-o")
            .arg(&so),
        "link libfoo.so",
    );
    let user = write_source(
        &dir,
        "use.c",
        "#pragma comment(lib, \"foo\")\n#pragma comment(lib, \"m\")\n\
         int foo_value(void);\nint main(void) { return foo_value() - 7; }\n",
    );
    let exe = dir.join("use");
    let link = |extra: &[&str]| {
        (Command::new(badc())
            .arg("--target=linux-x64")
            .args(extra)
            .arg(&user))
        .arg("-o")
        .arg(&exe)
        .output()
        .expect("run badc")
    };
    let out = link(&[&format!("-L{}", dir.display())]);
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let needed = elf_needed(&std::fs::read(&exe).unwrap());
    assert!(needed.iter().any(|n| n == "libfoo.so"), "{needed:?}");
    let out = link(&[]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && err.contains("`foo_value`"),
        "{err}"
    );
    let win = write_source(
        &dir,
        "win.c",
        "#pragma comment(lib, \"user32\")\n#pragma comment(lib, \"gdi32.lib\")\n\
         char *CharUpperA(char *);\nvoid *GetStockObject(int);\n\
         int main(void) { char s[] = \"a\"; CharUpperA(s); return GetStockObject(0) == 0; }\n",
    );
    for target in ["windows-x64", "windows-arm64"] {
        let image = dir.join(format!("win-{target}.exe"));
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .arg(&win)
                .arg("-o")
                .arg(&image),
            &format!("{target}: link"),
        );
        let dlls = pe_import_dll_names(&std::fs::read(&image).unwrap());
        for dll in ["user32.dll", "gdi32.dll"] {
            assert!(dlls.iter().any(|d| d == dll), "{target}: {dlls:?}");
        }
    }
}

/// `<windows.h>` declares `MessageBoxA` and `MessageBoxW`, bound to
/// user32.dll, with the message-box constants: a GUI program calling one
/// links with no other declaration and imports it from user32.dll.
#[test]
fn windows_h_declares_the_message_box() {
    let dir = tempdir("message-box");
    let src = write_source(
        &dir,
        "gui.c",
        "#include <windows.h>\n\
         int WINAPI WinMain(HINSTANCE i, HINSTANCE p, LPSTR c, int s) {\n\
         (void)i; (void)p; (void)c; (void)s;\n\
         return MessageBox(NULL, \"text\", \"caption\", MB_OK | MB_ICONINFORMATION) == IDOK;\n\
         }\n",
    );
    for target in ["windows-x64", "windows-arm64"] {
        let image = dir.join(format!("gui-{target}.exe"));
        let out = Command::new(badc())
            .args([&format!("--target={target}"), "-Werror", "-mwindows"])
            .arg(&src)
            .arg("-o")
            .arg(&image)
            .output()
            .expect("run badc");
        assert!(
            out.status.success(),
            "{target}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let imports = pe_imports(&std::fs::read(&image).unwrap());
        assert!(
            imports.contains(&("user32.dll".into(), "MessageBoxA".into())),
            "{target}: {imports:?}"
        );
    }
}

/// A function of glibc's libm or libdl that the program declares itself, as
/// C99 7.1.4p2 lets it, resolves as libc's do: the image needs the part
/// that exports it.
#[test]
fn a_self_declared_function_of_a_c_library_part_links() {
    let dir = tempdir("self-declared-c-library-parts");
    let src = write_source(
        &dir,
        "parts.c",
        "double cos(double);\nvoid *dlopen(const char *, int);\n\
         int main(void) { return (int)cos(0.0) - 1 + (dlopen(0, 2) == 0); }\n",
    );
    for target in ["linux-x64", "linux-aarch64"] {
        let exe = dir.join(format!("parts-{target}"));
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .arg(&src)
                .arg("-o")
                .arg(&exe),
            &format!("{target}: link"),
        );
        let needed = elf_needed(&std::fs::read(&exe).unwrap());
        for lib in ["libm.so.6", "libdl.so.2"] {
            assert!(needed.iter().any(|n| n == lib), "{target}: {needed:?}");
        }
    }
}

/// A kernel-mode (native-subsystem) image takes the language handler, and
/// the rest of the C runtime it calls, from ntoskrnl.exe.
/// A driver takes the C runtime it imports, `__C_specific_handler` among it,
/// from ntoskrnl.exe and a native application from ntdll.dll; neither imports
/// any other DLL.
#[test]
fn a_native_image_takes_the_c_runtime_from_its_system_module() {
    for target in ["windows-x64", "windows-arm64"] {
        for (kind, module) in [("driver", "ntoskrnl.exe"), ("native", "ntdll.dll")] {
            let dir = tempdir(&format!("native-crt-{kind}-{target}"));
            let src = write_source(
                &dir,
                "image.c",
                &format!(
                    "#pragma subsystem({kind})\n#pragma entrypoint(Entry)\n\
                     #include <windows.h>\n#include <string.h>\n\
                     long Entry(void *a, void *b)\n\
                     {{ long r; (void)b;\n\
                       __try {{ r = (long)strlen((const char *)a); }}\n\
                       __except (EXCEPTION_EXECUTE_HANDLER) {{ r = -1; }}\n\
                       return r; }}\n"
                ),
            );
            let image = dir.join("image.sys");
            run(
                Command::new(badc())
                    .arg(format!("--target={target}"))
                    .arg(&src)
                    .arg("-o")
                    .arg(&image),
                "link the image",
            );
            let pe = std::fs::read(&image).expect("read image");
            let imports = pe_imports(&pe);
            for name in ["__C_specific_handler", "strlen"] {
                assert!(
                    imports.contains(&(module.into(), name.into())),
                    "{target} {kind}: {imports:?}"
                );
            }
            assert_eq!(
                pe_import_dll_names(&pe),
                [module],
                "{target} {kind}: {imports:?}"
            );
        }
    }
}

/// A kernel32 function the unit declares itself, with no header or binding,
/// imports from kernel32.dll, which a Windows image links by default as
/// link.exe does through the C runtime library's `/DEFAULTLIB:kernel32.lib`.
/// The image gains no other import, and runs on a host of its machine.
#[test]
fn a_self_declared_kernel32_function_imports_from_kernel32() {
    let host = if cfg!(target_arch = "aarch64") {
        "windows-arm64"
    } else {
        "windows-x64"
    };
    for target in ["windows-x64", "windows-arm64"] {
        let dir = tempdir(&format!("self-declared-kernel32-{target}"));
        write_source(&dir, "plain.c", "int main(void) { return 0; }\n");
        write_source(
            &dir,
            "own.c",
            "typedef unsigned long DWORD;\ntypedef void *HMODULE;\n\
             __declspec(dllimport) DWORD __stdcall GetLastError(void);\n\
             __declspec(dllimport) HMODULE __stdcall GetModuleHandleA(const char *name);\n\
             int __stdcall lstrlenA(const char *s);\n\
             int main(void)\n\
             { if (!GetModuleHandleA(0)) return 1;\n\
               if (lstrlenA(\"abcd\") != 4) return 2;\n\
               return (int)GetLastError() * 0; }\n",
        );
        let link = |src: &str| {
            let exe = dir.join(src.replace(".c", ".exe"));
            run(
                Command::new(badc())
                    .arg(format!("--target={target}"))
                    .args([src, "-o"])
                    .arg(&exe)
                    .current_dir(&dir),
                &format!("link {src} for {target}"),
            );
            exe
        };
        let plain = pe_imports(&std::fs::read(link("plain.c")).unwrap());
        let exe = link("own.c");
        let mut own = pe_imports(&std::fs::read(&exe).unwrap());
        for name in ["GetLastError", "GetModuleHandleA", "lstrlenA"] {
            let import = ("kernel32.dll".to_string(), name.to_string());
            assert!(own.contains(&import), "{target}: {own:?}");
            if !plain.contains(&import) {
                own.retain(|i| *i != import);
            }
        }
        own.sort();
        let mut plain = plain;
        plain.sort();
        assert_eq!(own, plain, "{target}: the imports besides the three");
        if cfg!(windows) && target == host {
            let status = Command::new(&exe).status().expect("run the image");
            assert_eq!(status.code(), Some(0), "{target}");
        }
    }
}

/// A self-declared function kernel32.dll does not export stays an undefined
/// reference: an unknown name, and a user32 one, which link.exe does not
/// link by default either.
#[test]
fn a_name_kernel32_does_not_export_is_undefined() {
    for target in ["windows-x64", "windows-arm64"] {
        let dir = tempdir(&format!("kernel32-undefined-{target}"));
        write_source(
            &dir,
            "u.c",
            "int __stdcall MessageBoxA(void *, const char *, const char *, unsigned);\n\
             void NotInKernel32(void);\n\
             int main(void) { NotInKernel32(); return MessageBoxA(0, \"\", \"\", 0); }\n",
        );
        let out = Command::new(badc())
            .arg(format!("--target={target}"))
            .args(["u.c", "-o", "u.exe"])
            .current_dir(&dir)
            .output()
            .expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr);
        for name in ["NotInKernel32", "MessageBoxA"] {
            let want = format!("undefined reference to `{name}` [B6010]");
            assert!(
                !out.status.success() && err.contains(&want),
                "{target}: {err}"
            );
        }
    }
}

/// A driver or a native application cannot load kernel32.dll and takes none
/// of its functions by default: a self-declared one is undefined.
#[test]
fn a_native_image_takes_no_kernel32_function() {
    for target in ["windows-x64", "windows-arm64"] {
        for kind in ["driver", "native"] {
            let dir = tempdir(&format!("native-no-kernel32-{kind}-{target}"));
            write_source(
                &dir,
                "image.c",
                &format!(
                    "#pragma subsystem({kind})\n#pragma entrypoint(Entry)\n\
                     unsigned long __stdcall GetLastError(void);\n\
                     long Entry(void *a, void *b) {{ (void)a; (void)b; \
                     return (long)GetLastError(); }}\n"
                ),
            );
            let out = Command::new(badc())
                .arg(format!("--target={target}"))
                .args(["image.c", "-o", "image.sys"])
                .current_dir(&dir)
                .output()
                .expect("run badc");
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(
                !out.status.success()
                    && err.contains("undefined reference to `GetLastError` [B6010]"),
                "{target} {kind}: {err}"
            );
        }
    }
}

/// A C runtime name the system module of a native-subsystem image does not
/// export is an undefined reference naming the module, unless an import
/// library on the command line supplies it.
#[test]
fn a_native_image_refuses_a_name_its_system_module_does_not_export() {
    for (target, machine) in [("windows-x64", 0x8664), ("windows-arm64", 0xaa64)] {
        let dir = tempdir(&format!("native-crt-refused-{target}"));
        let source = |kind: &str, call: &str| {
            format!(
                "#pragma subsystem({kind})\n#pragma entrypoint(Entry)\n#include <stdlib.h>\n\
                 long Entry(void *a, void *b) {{ (void)b; return (long){call}; }}\n"
            )
        };
        write_source(
            &dir,
            "drv.c",
            &source("driver", "strtol((const char *)a, 0, 10)"),
        );
        write_source(
            &dir,
            "app.c",
            &source("native", "(long long)malloc((size_t)a)"),
        );
        let lib = short_import_library("ntoskrnl.exe", &[(machine, "strtol", None)]);
        std::fs::write(dir.join("krnl.lib"), lib).unwrap();
        let link = |args: &[&str]| {
            Command::new(badc())
                .arg(format!("--target={target}"))
                .args(args)
                .current_dir(&dir)
                .output()
                .expect("run badc")
        };
        for (src, want) in [
            (
                "drv.c",
                "undefined reference to `strtol`: a driver takes the C runtime from \
                 ntoskrnl.exe, which does not export it",
            ),
            (
                "app.c",
                "undefined reference to `malloc`: a native application takes the C runtime \
                 from ntdll.dll, which does not export it",
            ),
        ] {
            let out = link(&[src, "-o", "image.sys"]);
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(
                !out.status.success() && err.contains(want),
                "{target} {src}: {err}"
            );
        }
        let out = link(&["drv.c", "krnl.lib", "-o", "drv.sys"]);
        assert!(out.status.success(), "{target}: {out:?}");
        let pe = std::fs::read(dir.join("drv.sys")).expect("read image");
        let imports = pe_imports(&pe);
        assert!(
            imports.contains(&("ntoskrnl.exe".into(), "strtol".into())),
            "{target}: {imports:?}"
        );
    }
}

/// An EFI image has no C runtime and a freestanding image no C library
/// (C17 5.1.2.1): a name only the C library defines is an undefined
/// reference, and the program may define it itself.
#[test]
fn an_image_without_a_c_library_refuses_a_c_library_name() {
    let efi = (
        ["--subsystem=efi_application", "--entry=efi_main"],
        "efi_main",
        "an EFI image has no C runtime",
    );
    let elf = (
        ["--freestanding", "--entry=_start"],
        "_start",
        "a freestanding image has no C library",
    );
    for (target, (args, entry, want)) in [
        ("windows-x64", efi),
        ("windows-arm64", efi),
        ("linux-x64", elf),
        ("linux-aarch64", elf),
    ] {
        let dir = tempdir(&format!("no-c-library-{target}"));
        let body = format!(
            "const char *volatile name = \"hello\";\n\
             unsigned long long {entry}(void *a, void *b) {{ return strlen(name); }}\n"
        );
        write_source(&dir, "a.c", &format!("#include <string.h>\n{body}"));
        let own = "unsigned long strlen(const char *s) { unsigned long n = 0; \
                   while (s[n]) n++; return n; }\n";
        write_source(&dir, "own.c", &format!("{own}{body}"));
        let link = |src: &str| {
            Command::new(badc())
                .arg(format!("--target={target}"))
                .args(args)
                .args([src, "-o", "image"])
                .current_dir(&dir)
                .output()
                .expect("run badc")
        };
        let out = link("a.c");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains(&format!("`strlen`: {want}")),
            "{target}: {err}"
        );
        let out = link("own.c");
        assert!(out.status.success(), "{target}: {out:?}");
    }
}

/// An import library on the command line that supplies a name the bundled
/// headers bind to the C runtime outranks the binding: the image imports
/// the name from the library's DLL.
#[test]
fn an_import_library_outranks_a_header_binding() {
    for (target, machine) in [("windows-x64", 0x8664), ("windows-arm64", 0xaa64)] {
        let dir = tempdir(&format!("pe-import-library-precedence-{target}"));
        write_source(
            &dir,
            "main.c",
            "#include <string.h>\n\
             int main(int argc, char **argv) { (void)argc; return (int)strlen(argv[0]); }\n",
        );
        let lib = short_import_library("mycrt.dll", &[(machine, "strlen", None)]);
        std::fs::write(dir.join("mycrt.lib"), lib).unwrap();
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .args(["main.c", "mycrt.lib", "-o", "main.exe"])
                .current_dir(&dir),
            "link with the import library",
        );
        let pe = std::fs::read(dir.join("main.exe")).expect("read image");
        let imports = pe_imports(&pe);
        assert!(
            imports.contains(&("mycrt.dll".into(), "strlen".into()))
                && !imports.contains(&("msvcrt.dll".into(), "strlen".into())),
            "{target}: {imports:?}"
        );
    }
}

/// A machine-neutral COFF object whose one weak external of the alias kind
/// (`IMAGE_WEAK_EXTERN_SEARCH_ALIAS`) makes `alias` stand for `target`, as
/// each member of MSVC's oldnames.lib is.
fn coff_alias_object(alias: &str, target: &str) -> Vec<u8> {
    let mut strings = vec![0u8; 4];
    let mut record = |name: &str, class: u8, aux: u8| {
        let mut r = [0u8; 4].to_vec();
        r.extend((strings.len() as u32).to_le_bytes());
        strings.extend([name.as_bytes(), b"\0"].concat());
        r.extend([0u8; 4]);
        r.extend([0u8; 2]);
        r.extend([0u8; 2]);
        r.extend([class, aux]);
        r
    };
    let mut symbols = record(target, 2, 0);
    symbols.extend(record(alias, 105, 1));
    // The auxiliary record: the default's index, then the search kind.
    symbols.extend(0u32.to_le_bytes());
    symbols.extend(3u32.to_le_bytes());
    symbols.extend([0u8; 10]);
    let len = strings.len() as u32;
    strings[..4].copy_from_slice(&len.to_le_bytes());
    let mut out = [0u8; 4].to_vec();
    out.extend(0u32.to_le_bytes());
    out.extend(20u32.to_le_bytes());
    out.extend(3u32.to_le_bytes());
    out.extend([0u8; 4]);
    out.extend(symbols);
    out.extend(strings);
    out
}

/// A reference to a name only a COFF alias weak external in an archive
/// member supplies pulls the member and binds to the alias's target, here a
/// function an import library exports, as link.exe resolves the POSIX names
/// MSVC's oldnames.lib maps onto the C runtime's: the call and an
/// import-address slot, `__imp_fileno` standing for `__imp__fileno`. The C
/// library the bundled headers name does not take the alias's name.
#[test]
fn a_coff_alias_weak_external_binds_to_its_import() {
    for (target, machine) in [("windows-x64", 0x8664), ("windows-arm64", 0xaa64)] {
        let dir = tempdir(&format!("pe-alias-weak-external-{target}"));
        write_source(
            &dir,
            "main.c",
            "int fileno(void *);\n__declspec(dllimport) int isatty(int);\n\
             int main(void) { return fileno(0) + isatty(1); }\n",
        );
        let member = |name: &str, body: &[u8]| {
            let header = format!(
                "{:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
                name,
                0,
                0,
                0,
                644,
                body.len()
            );
            let mut m = header.into_bytes();
            m.extend(body);
            if body.len() % 2 == 1 {
                m.push(b'\n');
            }
            m
        };
        let mut aliases = b"!<arch>\n".to_vec();
        aliases.extend(member(
            "fileno.obj/",
            &coff_alias_object("fileno", "_fileno"),
        ));
        aliases.extend(member(
            "isatty.obi/",
            &coff_alias_object("__imp_isatty", "__imp__isatty"),
        ));
        std::fs::write(dir.join("aliases.lib"), aliases).unwrap();
        let crt = short_import_library(
            "crt.dll",
            &[(machine, "_fileno", None), (machine, "_isatty", None)],
        );
        std::fs::write(dir.join("crt.lib"), crt).unwrap();
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .args(["main.c", "aliases.lib", "crt.lib", "-o", "main.exe"])
                .current_dir(&dir),
            "link through the aliases",
        );
        let imports = pe_imports(&std::fs::read(dir.join("main.exe")).expect("read image"));
        for name in ["_fileno", "_isatty"] {
            assert!(
                imports.contains(&("crt.dll".into(), name.into())),
                "{target}: {imports:?}"
            );
        }
        let elsewhere = |(dll, n): &(String, String)| {
            dll != "crt.dll" && (n.ends_with("fileno") || n.ends_with("isatty"))
        };
        assert!(!imports.iter().any(elsewhere), "{target}: {imports:?}");
    }
}

/// A program whose link supplies the UCRT (ucrt.lib names its startup
/// interface) starts through it, as the VC startup code does: the app type,
/// the argument vector and environment in the entry's width, `_crt_atexit`
/// for the destructors and the program's `atexit`, and the UCRT's `exit`.
/// msvcrt.dll, the C library otherwise, is not loaded beside it.
#[test]
fn a_pe_link_that_supplies_the_ucrt_starts_through_it() {
    const UCRT: &str = "ucrtbase.dll";
    let names = [
        "exit",
        "_crt_atexit",
        "_set_app_type",
        "_configure_narrow_argv",
        "_configure_wide_argv",
        "_initialize_narrow_environment",
        "_initialize_wide_environment",
        "__p___argc",
        "__p___argv",
        "__p___wargv",
        "__p__environ",
        "__p__wenviron",
    ];
    for (target, machine) in [("windows-x64", 0x8664), ("windows-arm64", 0xaa64)] {
        let dir = tempdir(&format!("pe-ucrt-startup-{target}"));
        write_source(
            &dir,
            "narrow.c",
            "int atexit(void (*)(void));\nstatic void bye(void) {}\n\
             int main(int argc, char **argv) { (void)argv; atexit(bye); return argc; }\n",
        );
        write_source(
            &dir,
            "wide.c",
            "int wmain(int argc, unsigned short **argv) { (void)argv; return argc; }\n",
        );
        let members: Vec<(u16, &str, Option<u16>)> =
            names.iter().map(|&n| (machine, n, None)).collect();
        std::fs::write(dir.join("ucrt.lib"), short_import_library(UCRT, &members)).unwrap();
        for (src, width, wanted, environ) in [
            ("narrow.c", "narrow", "_crt_atexit", "__p__environ"),
            ("wide.c", "wide", "_configure_wide_argv", "__p__wenviron"),
        ] {
            run(
                Command::new(badc())
                    .arg(format!("--target={target}"))
                    .args([src, "ucrt.lib", "-o", "a.exe"])
                    .current_dir(&dir),
                &format!("{target} {src}"),
            );
            let imports = pe_imports(&std::fs::read(dir.join("a.exe")).expect("read image"));
            for name in ["exit", "_set_app_type", wanted, environ] {
                assert!(
                    imports.contains(&(UCRT.into(), name.into())),
                    "{target} {src}: {imports:?}"
                );
            }
            let env = format!("_initialize_{width}_environment");
            assert!(
                imports.contains(&(UCRT.into(), env)),
                "{target} {src}: {imports:?}"
            );
            assert!(
                !imports.iter().any(|(dll, _)| dll == "msvcrt.dll"),
                "{target} {src}: {imports:?}"
            );
        }
        // Without it the startup takes msvcrt.dll's interface.
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .args(["wide.c", "-o", "a.exe"])
                .current_dir(&dir),
            &format!("{target} msvcrt"),
        );
        let imports = pe_imports(&std::fs::read(dir.join("a.exe")).expect("read image"));
        let wgetmainargs = ("msvcrt.dll".into(), "__wgetmainargs".into());
        assert!(imports.contains(&wgetmainargs), "{target}: {imports:?}");
    }
}

/// Objects cl compiled with `__except` and `__finally` (seh_cl.c beside
/// them) link with badc and handle exceptions at run time, raised in the
/// cl function itself and in badc functions it calls, so the unwinder
/// passes badc frames and runs a `__finally` for an exception. A cl filter
/// funclet decides over badc frames, and a badc filter funclet over a cl
/// frame and over a cl filter that passed the exception on. A badc
/// `__finally` runs between a raise and a cl `__except`, a cl one between a
/// badc raise and a badc `__except`, and cl's `return` through a
/// `__finally` reaches msvcrt's `_local_unwind`.
#[cfg(windows)]
#[test]
fn cl_objects_with_structured_exception_handling_catch_at_run_time() {
    let (target, object) = if cfg!(target_arch = "aarch64") {
        ("windows-arm64", "seh_cl.arm64.coff")
    } else {
        ("windows-x64", "seh_cl.x64.coff")
    };
    let object = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/coff")
        .join(object);
    let dir = tempdir("cl-seh-objects");
    let main = write_source(
        &dir,
        "main.c",
        "#include <windows.h>\n\
         int cl_read_or_minus_one(volatile int *p);\n\
         int cl_finally(int *flag, void (*fn)(void));\n\
         unsigned long cl_catch(void (*fn)(void));\n\
         int cl_filter(void (*fn)(void), unsigned long want, int *seen);\n\
         void cl_store(volatile int *p, int v);\n\
         static volatile int seven = 7;\n\
         static int flag;\n\
         static void nothing(void) {}\n\
         static void fault(void) { *(volatile int *)0 = 1; }\n\
         static void raise_code(void) { RaiseException(0xE0001234, 0, 0, 0); }\n\
         static void finally_inside(void) { cl_finally(&flag, fault); }\n\
         __attribute__((noinline)) static void raise_deep(int n)\n\
         {\n\
             volatile int local = n;\n\
             if (local) raise_deep(local - 1); else RaiseException(0xE0000099, 0, 0, 0);\n\
         }\n\
         static void raise_99(void) { raise_deep(3); }\n\
         static void raise_aa(void) { RaiseException(0xE00000AA, 0, 0, 0); }\n\
         static int badc_over_cl(void)\n\
         {\n\
             int code = 0;\n\
             __try {\n\
                 cl_store(0, 5);\n\
             } __except (code = GetExceptionCode(), code == EXCEPTION_ACCESS_VIOLATION) {\n\
                 code += 1;\n\
             }\n\
             return code == EXCEPTION_ACCESS_VIOLATION + 1;\n\
         }\n\
         static int badc_over_cl_filter(void)\n\
         {\n\
             int seen = -1, outer = 0;\n\
             __try {\n\
                 cl_filter(raise_aa, 0xE0000099, &seen);\n\
             } __except (outer = seen, GetExceptionCode() == 0xE00000AA) {\n\
                 outer += 100;\n\
             }\n\
             return outer == 110;\n\
         }\n\
         int cl_return_through(int *flag, int (*fn)(void));\n\
         static int finally_flag;\n\
         static void badc_finally_raiser(void)\n\
         {\n\
             __try {\n\
                 RaiseException(0xE00000BB, 0, 0, 0);\n\
             } __finally {\n\
                 finally_flag = AbnormalTermination() ? 2 : 1;\n\
             }\n\
         }\n\
         static int forty(void) { return 40; }\n\
         static int raise_int(void) { RaiseException(0xE00000CC, 0, 0, 0); return 0; }\n\
         static int finally_interop(void)\n\
         {\n\
             int flag = 0, r = 0;\n\
             if (cl_catch(badc_finally_raiser) != 0xE00000BB || finally_flag != 2) return 1;\n\
             __try {\n\
                 cl_finally(&flag, raise_code);\n\
             } __except (EXCEPTION_EXECUTE_HANDLER) {\n\
                 r = GetExceptionCode() == 0xE0001234;\n\
             }\n\
             if (!r || flag != 2) return 2;\n\
             flag = 0;\n\
             if (cl_return_through(&flag, forty) != 41 || flag != 11) return 3;\n\
             flag = 0;\n\
             r = 0;\n\
             __try {\n\
                 cl_return_through(&flag, raise_int);\n\
             } __except (EXCEPTION_EXECUTE_HANDLER) {\n\
                 r = GetExceptionCode() == 0xE00000CC;\n\
             }\n\
             return !r || flag != 11 ? 4 : 0;\n\
         }\n\
         int main(void)\n\
         {\n\
             int seen = 0, fi = finally_interop();\n\
             if (fi) return 20 + fi;\n\
             if (cl_read_or_minus_one(&seven) != 7) return 1;\n\
             if (cl_read_or_minus_one(0) != -1) return 2;\n\
             if (cl_finally(&flag, nothing) != 0 || flag != 1) return 3;\n\
             if (cl_catch(raise_code) != 0xE0001234) return 4;\n\
             if (cl_catch(fault) != EXCEPTION_ACCESS_VIOLATION) return 5;\n\
             flag = 0;\n\
             if (cl_catch(finally_inside) != EXCEPTION_ACCESS_VIOLATION || flag != 2) return 6;\n\
             if (cl_filter(raise_99, 0xE0000099, &seen) != -1 || seen != 11) return 7;\n\
             if (cl_filter(nothing, 0xE0000099, &seen) != 2) return 8;\n\
             if (!badc_over_cl()) return 9;\n\
             if (!badc_over_cl_filter()) return 10;\n\
             return 0;\n\
         }\n",
    );
    for opt in ["-O0", "-O"] {
        let exe = dir.join(format!("seh{opt}.exe"));
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .arg(opt)
                .arg(&main)
                .arg(&object)
                .arg("-o")
                .arg(&exe),
            "link the cl objects",
        );
        let out = Command::new(&exe).output().expect("run the image");
        assert_eq!(out.status.code(), Some(0), "{target} {opt}: {out:?}");
    }
}

/// A PE image imports through one descriptor per DLL, so two units may
/// take one name from two DLLs: each import keeps its own DLL, and the
/// program reaches both.
#[test]
fn two_units_import_one_name_from_two_dlls() {
    let dir = tempdir("pe-import-two-dlls");
    let a = write_source(
        &dir,
        "a.c",
        "#pragma dylib(msvcrt, \"msvcrt.dll\")\n\
         #pragma binding(msvcrt::strlen, \"strlen\")\n\
         unsigned long long strlen(const char *);\n\
         unsigned long long a_len(const char *s) { return strlen(s); }\n",
    );
    let b = write_source(
        &dir,
        "b.c",
        "#pragma dylib(ntdll, \"ntdll.dll\")\n\
         #pragma binding(ntdll::strlen, \"strlen\")\n\
         unsigned long long strlen(const char *);\n\
         unsigned long long a_len(const char *);\n\
         static const char *volatile hello = \"hello\";\n\
         int main(void) { return a_len(hello + 2) == 3 && strlen(hello) == 5 ? 0 : 1; }\n",
    );
    for target in ["windows-x64", "windows-arm64"] {
        let exe = dir.join(format!("two-{target}.exe"));
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .args([a.as_os_str(), b.as_os_str(), "-o".as_ref(), exe.as_os_str()]),
            &format!("link {target}"),
        );
        let pe = std::fs::read(&exe).expect("read image");
        let from = |dll: &str| {
            (pe_import_directory(&pe).into_iter())
                .find(|(d, _)| d.eq_ignore_ascii_case(dll))
                .is_some_and(|(_, names)| names.iter().any(|n| n == "strlen"))
        };
        assert!(
            from("msvcrt.dll") && from("ntdll.dll"),
            "{target}: {:?}",
            pe_import_directory(&pe)
        );
        if cfg!(windows)
            && target.ends_with(
                std::env::consts::ARCH
                    .replace("aarch64", "arm64")
                    .replace("x86_64", "x64")
                    .as_str(),
            )
        {
            let out = Command::new(&exe).output().expect("run the image");
            assert_eq!(out.status.code(), Some(0), "{target}");
        }
    }
}

/// A name import's hint/name entry takes the hint the import library's
/// member states, as link.exe writes it: lib.exe numbered seh_dll_cl's
/// exports 0, 1 and 2 in name order.
#[test]
fn an_import_takes_its_hint_from_the_import_library() {
    let coff = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/coff");
    let dir = tempdir("pe-import-hints");
    let src = write_source(
        &dir,
        "hint.c",
        "void cl_dll_raise(unsigned long, int *);\n\
         unsigned long cl_dll_catch(void (*)(int *), int *);\n\
         void cl_dll_through(void (*)(int *), int *);\n\
         int main(void) { return !cl_dll_raise + !cl_dll_catch + !cl_dll_through; }\n",
    );
    let exe = dir.join("hint.exe");
    let out = Command::new(badc())
        .arg("--target=windows-x64")
        .args([
            src.as_os_str(),
            coff.join("seh_dll_cl.x64.lib").as_os_str(),
            "-o".as_ref(),
            exe.as_os_str(),
        ])
        .output()
        .expect("run badc");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let pe = std::fs::read(&exe).expect("read image");
    let u16_at = |off: usize| u16::from_le_bytes([pe[off], pe[off + 1]]) as usize;
    let u32_at = |off: usize| u32::from_le_bytes(pe[off..off + 4].try_into().unwrap()) as usize;
    let coff_hdr = u32_at(0x3c) + 4;
    let opt = coff_hdr + 20;
    let table = opt + u16_at(coff_hdr + 16);
    let file = |rva: usize| {
        (0..u16_at(coff_hdr + 2))
            .map(|i| table + 40 * i)
            .find(|&h| (u32_at(h + 12)..u32_at(h + 12) + u32_at(h + 8)).contains(&rva))
            .map(|h| u32_at(h + 20) + rva - u32_at(h + 12))
            .expect("RVA in a section")
    };
    let mut hints = std::collections::BTreeMap::new();
    let mut desc = file(u32_at(opt + 112 + 8));
    while u32_at(desc + 12) != 0 {
        let mut ilt = file(u32_at(desc));
        while u32_at(ilt) != 0 || u32_at(ilt + 4) != 0 {
            let entry = file(u32_at(ilt));
            let name: Vec<u8> = pe[entry + 2..]
                .iter()
                .take_while(|&&b| b != 0)
                .copied()
                .collect();
            hints.insert(String::from_utf8(name).unwrap(), u16_at(entry));
            ilt += 8;
        }
        desc += 20;
    }
    for (name, hint) in [
        ("cl_dll_catch", 0),
        ("cl_dll_raise", 1),
        ("cl_dll_through", 2),
    ] {
        assert_eq!(hints.get(name), Some(&hint), "{name}: {hints:?}");
    }
}

/// A cvtres object's resources (rsrc_cvtres.rc beside it) become the image's
/// `.rsrc`: an ID and a named entry reached by type, name and language, and
/// on Windows `FindResourceW` and `LoadStringW` find them.
#[test]
fn a_cvtres_object_gives_the_image_its_resources() {
    let coff = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/coff");
    let dir = tempdir("pe-cvtres");
    let src = write_source(
        &dir,
        "probe.c",
        "#include <windows.h>\n#include <string.h>\n#include <wchar.h>\n\
         static int has(HRSRC r, const char *want)\n\
         {\n\
             HGLOBAL g = r ? LoadResource(NULL, r) : NULL;\n\
             const char *p = g ? (const char *)LockResource(g) : NULL;\n\
             return p && SizeofResource(NULL, r) == strlen(want) && !memcmp(p, want, strlen(want));\n\
         }\n\
         int main(void)\n\
         {\n\
             wchar_t buf[16];\n\
             if (!has(FindResourceW(NULL, MAKEINTRESOURCEW(1), (LPCWSTR)RT_RCDATA), \"badc-rsrc-probe\"))\n\
                 return 1;\n\
             if (!has(FindResourceW(NULL, L\"ALPHA\", L\"PROBE\"), \"named-entry\"))\n\
                 return 2;\n\
             return LoadStringW(NULL, 7, buf, 16) == 5 && !wcscmp(buf, L\"seven\") ? 0 : 3;\n\
         }\n",
    );
    for (target, arch) in [("windows-x64", "x64"), ("windows-arm64", "arm64")] {
        let exe = dir.join(format!("probe-{arch}.exe"));
        let obj = coff.join(format!("rsrc_cvtres.{arch}.coff"));
        let out = Command::new(badc())
            .arg(format!("--target={target}"))
            .args([
                src.as_os_str(),
                obj.as_os_str(),
                "-o".as_ref(),
                exe.as_os_str(),
            ])
            .output()
            .expect("run badc");
        assert!(
            out.status.success(),
            "{target}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let pe = std::fs::read(&exe).expect("read image");
        let u16_at = |off: usize| u16::from_le_bytes([pe[off], pe[off + 1]]) as usize;
        let u32_at = |off: usize| u32::from_le_bytes(pe[off..off + 4].try_into().unwrap()) as usize;
        let coff_hdr = u32_at(0x3c) + 4;
        let opt = coff_hdr + 20;
        // The resource directory is data directory 2 of PE32+.
        let rsrc_rva = u32_at(opt + 112 + 2 * 8);
        let table = opt + u16_at(coff_hdr + 16);
        let (va, raw) = (0..u16_at(coff_hdr + 2))
            .map(|i| table + 40 * i)
            .map(|h| (u32_at(h + 12), u32_at(h + 20)))
            .find(|&(va, _)| va == rsrc_rva)
            .unwrap_or_else(|| panic!("{target}: no section at the resource directory"));
        let at = |rva: usize| raw + rva - va;
        // The entry of directory `dir` (offset in `.rsrc`) whose key is `id`
        // or, for a string key, `name`; its target offset.
        let lookup = |dir: usize, id: Option<usize>, name: &str| -> usize {
            let n = u16_at(raw + dir + 12) + u16_at(raw + dir + 14);
            (0..n)
                .map(|i| raw + dir + 16 + 8 * i)
                .find(|&e| match (u32_at(e), id) {
                    (w, Some(id)) => w == id,
                    (w, None) if w & 0x8000_0000 != 0 => {
                        let s = raw + (w & 0x7fff_ffff);
                        let units: Vec<u16> = (0..u16_at(s))
                            .map(|k| u16_at(s + 2 + 2 * k) as u16)
                            .collect();
                        String::from_utf16_lossy(&units) == name
                    }
                    _ => false,
                })
                .map(|e| u32_at(e + 4) & 0x7fff_ffff)
                .unwrap_or_else(|| panic!("{target}: no entry {id:?} {name}"))
        };
        let data = |entry: usize| {
            let (rva, size) = (u32_at(raw + entry), u32_at(raw + entry + 4));
            pe[at(rva)..at(rva) + size].to_vec()
        };
        let rcdata = lookup(
            lookup(lookup(0, Some(10), ""), Some(1), ""),
            Some(0x409),
            "",
        );
        assert_eq!(data(rcdata), b"badc-rsrc-probe", "{target}");
        let named = lookup(
            lookup(lookup(0, None, "PROBE"), None, "ALPHA"),
            Some(0x409),
            "",
        );
        assert_eq!(data(named), b"named-entry", "{target}");
        if cfg!(windows) && cfg!(target_arch = "aarch64") == (arch == "arm64") {
            let run = Command::new(&exe).output().expect("run the image");
            assert_eq!(run.status.code(), Some(0), "{target}: {run:?}");
        }
    }
}

/// Structured exception handling across a DLL boundary, both ways: a cl
/// executable calls a badc DLL, and a badc executable a cl DLL (seh_host_cl.c
/// and seh_dll_cl.c beside the images). Each side raises and the other
/// catches with `__except`, the `__finally` blocks of both sides run during
/// the unwind, innermost first, and a badc `longjmp` to a badc `setjmp` runs
/// the `__finally` block of the cl frame between them.
#[cfg(windows)]
#[test]
fn structured_exceptions_cross_a_dll_boundary() {
    let (target, arch) = if cfg!(target_arch = "aarch64") {
        ("windows-arm64", "arm64")
    } else {
        ("windows-x64", "x64")
    };
    let coff = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/coff");
    let dir = tempdir("seh-dll-boundary");
    let dll_src = write_source(
        &dir,
        "seh_badc.c",
        "#include <windows.h>\n#include <setjmp.h>\n\
         #define NOTE(f) (*(f) = *(f) * 10 + (AbnormalTermination() ? 4 : 3))\n\
         static jmp_buf jb;\n\
         __declspec(dllexport) void badc_raise(unsigned long code, int *flag)\n\
         {\n\
             __try { RaiseException(code, 0, 0, 0); } __finally { NOTE(flag); }\n\
         }\n\
         __declspec(dllexport) unsigned long badc_catch(void (*fn)(int *), int *flag)\n\
         {\n\
             unsigned long code = 0;\n\
             __try {\n\
                 __try { fn(flag); } __finally { NOTE(flag); }\n\
             } __except (code = GetExceptionCode(), code >= 0xE0000000) {\n\
                 *flag = *flag * 10 + 7;\n\
             }\n\
             return code;\n\
         }\n\
         static void badc_longjmp(int *flag) { *flag = *flag * 10 + 5; longjmp(jb, 1); }\n\
         __declspec(dllexport) int badc_jump_across(void (*fn)(void (*)(int *), int *), int *flag)\n\
         {\n\
             if (setjmp(jb) == 0) { fn(badc_longjmp, flag); return -1; }\n\
             return *flag;\n\
         }\n",
    );
    let main_src = write_source(
        &dir,
        "main.c",
        "#include <windows.h>\n#include <setjmp.h>\n\
         __declspec(dllimport) void cl_dll_raise(unsigned long code, int *flag);\n\
         __declspec(dllimport) unsigned long cl_dll_catch(void (*fn)(int *), int *flag);\n\
         __declspec(dllimport) void cl_dll_through(void (*fn)(int *), int *flag);\n\
         #define NOTE(f) (*(f) = *(f) * 10 + (AbnormalTermination() ? 4 : 3))\n\
         static int flag;\n\
         static jmp_buf jb;\n\
         static void badc_raiser(int *f)\n\
         {\n\
             __try { RaiseException(0xE0000B02, 0, 0, 0); } __finally { NOTE(f); }\n\
         }\n\
         static void badc_longjmp(int *f) { *f = *f * 10 + 5; longjmp(jb, 1); }\n\
         static void nothing(int *f) { (void)f; }\n\
         int main(void)\n\
         {\n\
             int caught = 0;\n\
             __try {\n\
                 __try { cl_dll_raise(0xE0000C01, &flag); } __finally { NOTE(&flag); }\n\
             } __except (GetExceptionCode() == 0xE0000C01) {\n\
                 caught = 1;\n\
             }\n\
             if (!caught || flag != 24) return 1;\n\
             flag = 0;\n\
             if (cl_dll_catch(badc_raiser, &flag) != 0xE0000B02 || flag != 426) return 2;\n\
             flag = 0;\n\
             if (setjmp(jb) == 0) { cl_dll_through(badc_longjmp, &flag); return 3; }\n\
             if (flag != 52) return 4;\n\
             flag = 0;\n\
             cl_dll_through(nothing, &flag);\n\
             return flag == 1 ? 0 : 5;\n\
         }\n",
    );
    for opt in ["-O0", "-O"] {
        let run_dir = dir.join(format!("run{opt}"));
        std::fs::create_dir_all(&run_dir).expect("run directory");
        let copy = |from: String, to: &str| {
            std::fs::copy(coff.join(&from), run_dir.join(to)).expect(&from);
        };
        copy(format!("seh_host_cl.{arch}.pe"), "host.exe");
        copy(
            format!("seh_dll_cl.{arch}.pe"),
            &format!("seh_dll_cl.{arch}.dll"),
        );
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .arg(opt)
                .arg("-shared")
                .arg(&dll_src)
                .arg("-o")
                .arg(run_dir.join("seh_badc.dll")),
            "build the badc DLL",
        );
        let exe = run_dir.join("main.exe");
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .arg(opt)
                .arg(&main_src)
                .arg(coff.join(format!("seh_dll_cl.{arch}.lib")))
                .arg("-o")
                .arg(&exe),
            "link against the cl DLL",
        );
        for image in [run_dir.join("host.exe"), exe] {
            let out = Command::new(&image).output().expect("run the image");
            assert_eq!(
                out.status.code(),
                Some(0),
                "{target} {opt} {}: {out:?}",
                image.display()
            );
        }
    }
}

/// Whether the host runs images of the Windows `target`.
fn runs_windows(target: &str) -> bool {
    cfg!(windows) && (target == "windows-arm64") == cfg!(target_arch = "aarch64")
}

/// `--delayload` binds the imports from a DLL through its delay-load
/// descriptor rather than the import table: the DLL loads on the first
/// call, the notify hook sees each step once, the failure hook supplies a
/// missing export, and a missing DLL raises `VcppException(ERROR_SEVERITY_ERROR,
/// ERROR_MOD_NOT_FOUND)` through the tail merge's frame. A DLL the link
/// imports nothing from draws B6009.
#[test]
fn imports_of_a_delay_loaded_dll_resolve_on_first_call() {
    let dir = tempdir("pe-delay-load");
    let src = write_source(
        &dir,
        "delay.c",
        "#include <delayimp.h>\n\
         #pragma dylib(shlwapi, \"shlwapi.dll\")\n\
         #pragma binding(shlwapi::PathIsRelativeA, \"PathIsRelativeA\")\n\
         #pragma binding(shlwapi::shlwapi_lacks, \"BadcNoSuchExport\")\n\
         BOOL WINAPI PathIsRelativeA(LPCSTR);\n\
         int shlwapi_lacks(void);\n\
         #pragma dylib(absent, \"badc_absent.dll\")\n\
         #pragma binding(absent::absent_fn, \"absent_fn\")\n\
         int absent_fn(void);\n\
         static int notes[8], failures[8];\n\
         static FARPROC WINAPI note(unsigned what, PDelayLoadInfo dli) { notes[what]++; return NULL; }\n\
         static int substitute(void) { return 42; }\n\
         static FARPROC WINAPI fail(unsigned what, PDelayLoadInfo dli)\n\
         {\n\
             failures[what]++;\n\
             return what == dliFailGetProc ? (FARPROC)substitute : NULL;\n\
         }\n\
         const PfnDliHook __pfnDliNotifyHook2 = note;\n\
         const PfnDliHook __pfnDliFailureHook2 = fail;\n\
         int main(void)\n\
         {\n\
             if (GetModuleHandleA(\"shlwapi.dll\")) return 1;\n\
             if (!PathIsRelativeA(\"a\\\\b\") || PathIsRelativeA(\"C:\\\\a\")) return 2;\n\
             if (!GetModuleHandleA(\"shlwapi.dll\")) return 3;\n\
             PathIsRelativeA(\"x\");\n\
             if (notes[dliStartProcessing] != 1 || notes[dliNotePreLoadLibrary] != 1) return 4;\n\
             if (shlwapi_lacks() != 42 || failures[dliFailGetProc] != 1) return 5;\n\
             if (notes[dliNotePreLoadLibrary] != 1 || notes[dliNoteEndProcessing] != 2) return 6;\n\
             DWORD code = 0;\n\
             __try { absent_fn(); } __except (code = GetExceptionCode(), EXCEPTION_EXECUTE_HANDLER) {}\n\
             if (code != VcppException(ERROR_SEVERITY_ERROR, ERROR_MOD_NOT_FOUND)) return 7;\n\
             return failures[dliFailLoadLib] == 1 ? 0 : 8;\n\
         }\n",
    );
    for target in ["windows-x64", "windows-arm64"] {
        let exe = dir.join(format!("delay-{target}.exe"));
        let out = run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .arg("-Wl,--delayload=shlwapi.dll,--delayload=badc_absent.dll")
                .args(["-Wl,--delayload", "-Wl,unused.dll"])
                .args([src.as_os_str(), "-o".as_ref(), exe.as_os_str()]),
            &format!("link {target}"),
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("[B6009]") && stderr.contains("`unused.dll`"),
            "{target}: {stderr}"
        );
        let pe = std::fs::read(&exe).expect("read image");
        let names = |v: &[&str]| v.iter().map(|n| n.to_string()).collect::<Vec<_>>();
        assert_eq!(
            pe_delay_import_directory(&pe),
            [
                (
                    "shlwapi.dll".to_string(),
                    names(&["BadcNoSuchExport", "PathIsRelativeA"])
                ),
                ("badc_absent.dll".to_string(), names(&["absent_fn"])),
            ],
            "{target}"
        );
        let imported = pe_import_dll_names(&pe);
        assert!(
            !imported
                .iter()
                .any(|d| d == "shlwapi.dll" || d == "badc_absent.dll"),
            "{target}: {imported:?}"
        );
        if runs_windows(target) {
            let out = Command::new(&exe).output().expect("run the image");
            assert_eq!(out.status.code(), Some(0), "{target}: {out:?}");
        }
    }
}

/// A delay-loaded DLL an import library names: a `__declspec(dllimport)`
/// reference reads its slot `__imp_X` and a plain call jumps through the
/// thunk `X`; the cl-built DLL loads on the first of them, and an exception
/// raised inside it reaches its `__except`. An import by ordinal takes an
/// ordinal entry in the name table, and the DLL behind it, never called,
/// never loads.
#[test]
fn a_delay_loaded_dll_of_an_import_library_loads_on_first_call() {
    let coff = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/coff");
    let dir = tempdir("pe-delay-load-implib");
    let src = write_source(
        &dir,
        "main.c",
        "#include <windows.h>\n\
         __declspec(dllimport) unsigned long cl_dll_catch(void (*fn)(int *), int *flag);\n\
         void cl_dll_through(void (*fn)(int *), int *flag);\n\
         void ord_fn(void);\n\
         static void raiser(int *f) { (void)f; RaiseException(0xE0000B02, 0, 0, 0); }\n\
         static void nothing(int *f) { (void)f; }\n\
         int main(int argc, char **argv)\n\
         {\n\
             int flag = 0;\n\
             (void)argv;\n\
             if (GetModuleHandleA(DLL)) return 1;\n\
             if (cl_dll_catch(raiser, &flag) != 0xE0000B02 || flag != 26) return 2;\n\
             if (!GetModuleHandleA(DLL)) return 3;\n\
             flag = 0;\n\
             cl_dll_through(nothing, &flag);\n\
             if (argc > 5) ord_fn();\n\
             return flag == 1 ? 0 : 4;\n\
         }\n",
    );
    for (target, arch, machine) in [
        ("windows-x64", "x64", 0x8664u16),
        ("windows-arm64", "arm64", 0xaa64),
    ] {
        let dll = format!("seh_dll_cl.{arch}.dll");
        let ord = dir.join(format!("ord-{arch}.lib"));
        std::fs::write(
            &ord,
            short_import_library("ord.dll", &[(machine, "ord_fn", Some(7))]),
        )
        .expect("write the ordinal import library");
        let run_dir = dir.join(arch);
        std::fs::create_dir_all(&run_dir).expect("run directory");
        std::fs::copy(
            coff.join(format!("seh_dll_cl.{arch}.pe")),
            run_dir.join(&dll),
        )
        .expect("copy the DLL");
        let exe = run_dir.join("main.exe");
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .arg(format!("-DDLL=\"{dll}\""))
                .arg(format!("-Wl,--delayload={dll},--delayload=ord.dll"))
                .arg(&src)
                .arg(coff.join(format!("seh_dll_cl.{arch}.lib")))
                .arg(&ord)
                .arg("-o")
                .arg(&exe),
            &format!("link {target}"),
        );
        let pe = std::fs::read(&exe).expect("read image");
        let calls = ["cl_dll_catch", "cl_dll_through"]
            .map(String::from)
            .to_vec();
        assert_eq!(
            pe_delay_import_directory(&pe),
            [
                (dll.clone(), calls),
                ("ord.dll".to_string(), vec!["#7".to_string()])
            ],
            "{target}"
        );
        if runs_windows(target) {
            let out = Command::new(&exe).output().expect("run the image");
            assert_eq!(out.status.code(), Some(0), "{target}: {out:?}");
        }
    }
}

/// `--delayload` names a DLL, which only a PE image loads.
#[test]
fn delay_loading_is_refused_outside_a_pe_image() {
    let dir = tempdir("delay-load-elf");
    let src = write_source(&dir, "a.c", "int main(void) { return 0; }\n");
    let out = Command::new(badc())
        .args(["--target=linux-x64", "-Wl,--delayload=x.dll"])
        .arg(&src)
        .arg("-o")
        .arg(dir.join("a"))
        .output()
        .expect("run badc");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && stderr.contains("only a PE image loads"),
        "{stderr}"
    );
}

/// A COFF section `base$suffix` joins `base`, its contributions from every
/// unit contiguous and ordered by suffix (PE/COFF specification 4.2), so a
/// table bracketed by its `$a` and `$z` entries holds the `$m` ones between.
/// `/merge:from=to` folds `from` into `to`; one into a standard section of
/// other protection is refused.
#[test]
fn grouped_sections_join_their_base_in_suffix_order() {
    let dir = tempdir("pe-grouped-sections");
    let a = write_source(
        &dir,
        "a.c",
        "#pragma section(\"grp$a\", read)\n\
         #pragma section(\"grp$m\", read)\n\
         #pragma section(\"grp$z\", read)\n\
         __declspec(allocate(\"grp$z\")) const int last = 99;\n\
         __declspec(allocate(\"grp$a\")) const int first = 1;\n\
         __declspec(allocate(\"grp$m\")) const int mid_a = 10;\n\
         #pragma code_seg(\"hot$b\")\n\
         int twice(int x) { return 2 * x; }\n\
         #pragma code_seg(\"hot$a\")\n\
         int thrice(int x) { return 3 * x; }\n\
         #pragma code_seg()\n\
         #ifdef MERGE\n\
         #pragma comment(linker, \"/merge:grp=\" MERGE)\n\
         #pragma comment(linker, \"/merge:hot=.text\")\n\
         #endif\n\
         int main(void)\n\
         {\n\
             int sum = 0;\n\
             for (const int *p = &first + 1; p < &last; p++) sum += *p;\n\
             return sum == 30 && twice(2) + thrice(1) == 7 ? 0 : 1;\n\
         }\n",
    );
    let b = write_source(
        &dir,
        "b.c",
        "#pragma section(\"grp$m\", read)\n\
         __declspec(allocate(\"grp$m\")) const int mid_b = 20;\n",
    );
    for target in ["windows-x64", "windows-arm64"] {
        for (define, own) in [(None, true), (Some("-DMERGE=\".rdata\""), false)] {
            let exe = dir.join(format!("grouped-{target}-{own}.exe"));
            run(
                Command::new(badc())
                    .arg(format!("--target={target}"))
                    .args(define)
                    .args([&a, &b])
                    .arg("-o")
                    .arg(&exe),
                &format!("link {target}"),
            );
            let names = pe_section_names(&std::fs::read(&exe).expect("read image"));
            for group in ["grp", "hot"] {
                assert_eq!(
                    names.iter().any(|(n, _)| n == group),
                    own,
                    "{target} {define:?}: {names:?}"
                );
            }
            if runs_windows(target) {
                let out = Command::new(&exe).output().expect("run the image");
                assert_eq!(out.status.code(), Some(0), "{target} {define:?}: {out:?}");
            }
        }
    }
    let out = Command::new(badc())
        .args(["--target=windows-x64", "-DMERGE=\".data\""])
        .args([&a, &b])
        .arg("-o")
        .arg(dir.join("refused.exe"))
        .output()
        .expect("run badc");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && stderr.contains("holds read-only data, which `.data` does not"),
        "{stderr}"
    );
}

/// An import library of short import members (PE/COFF specification), each
/// `(machine, name, ordinal)` importing a function from `dll`.
fn short_import_library(dll: &str, members: &[(u16, &str, Option<u16>)]) -> Vec<u8> {
    let typed: Vec<_> = (members.iter())
        .map(|&(machine, name, ordinal)| (machine, name, ordinal, 0))
        .collect();
    short_import_members(dll, &typed)
}

/// [`short_import_library`] with each member's import type: 0 code, 1 data,
/// 2 const.
fn short_import_members(dll: &str, members: &[(u16, &str, Option<u16>, u8)]) -> Vec<u8> {
    let mut out = b"!<arch>\n".to_vec();
    for &(machine, name, ordinal, kind) in members {
        let payload = [name.as_bytes(), b"\0", dll.as_bytes(), b"\0"].concat();
        let mut member = [0u16.to_le_bytes(), 0xffffu16.to_le_bytes(), [0, 0]].concat();
        member.extend(machine.to_le_bytes());
        member.extend(0u32.to_le_bytes());
        member.extend((payload.len() as u32).to_le_bytes());
        // The ordinal or hint, then the import type and the name type.
        member.extend(ordinal.unwrap_or(0).to_le_bytes());
        member.extend([kind | u8::from(ordinal.is_none()) << 2, 0]);
        member.extend(&payload);
        let header = format!(
            "{:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
            format!("{dll}/"),
            0,
            0,
            0,
            644,
            member.len()
        );
        out.extend(header.as_bytes());
        out.extend(&member);
        if member.len() % 2 == 1 {
            out.push(b'\n');
        }
    }
    out
}

/// A CONST member of an import library binds its plain name to the import's
/// address slot, as `__imp_` binds, the binding link.exe and lld give it: a
/// header declares the DLL's object through a pointer, `extern int
/// *lib_value;`, and the name's address is the slot's.
#[test]
fn a_const_import_names_its_address_slot() {
    let dir = tempdir("pe-const-import");
    write_source(
        &dir,
        "lib.c",
        "__declspec(dllexport) int lib_value = 42;\n\
         __declspec(dllexport) int lib_get(void) { return lib_value; }\n",
    );
    write_source(
        &dir,
        "user.c",
        "extern int *lib_value;\n\
         extern int *__imp_lib_value;\n\
         int lib_get(void);\n\
         int main(void) {\n\
           int **volatile name = &lib_value, **volatile slot = &__imp_lib_value;\n\
           if (*lib_value != 42 || name != slot) return 1;\n\
           *lib_value = 7;\n\
           return lib_get() == 7 ? 0 : 2;\n\
         }\n",
    );
    let host = if cfg!(target_arch = "x86_64") {
        "windows-x64"
    } else {
        "windows-arm64"
    };
    for (target, machine) in [("windows-x64", 0x8664u16), ("windows-arm64", 0xaa64)] {
        let t = format!("--target={target}");
        run(
            Command::new(badc())
                .args([&t, "--shared", "lib.c", "-o", "lib.dll"])
                .current_dir(&dir),
            &format!("{target}: DLL"),
        );
        let members = [
            (machine, "lib_get", None, 0),
            (machine, "lib_value", None, 2),
        ];
        std::fs::write(
            dir.join("lib.lib"),
            short_import_members("lib.dll", &members),
        )
        .unwrap();
        for opt in ["-O0", "-O"] {
            run(
                Command::new(badc())
                    .args([&t, opt, "user.c", "lib.lib", "-o", "user.exe"])
                    .current_dir(&dir),
                &format!("{target} {opt}: link"),
            );
            let imports = pe_imports(&std::fs::read(dir.join("user.exe")).expect("read image"));
            assert!(
                imports.contains(&("lib.dll".into(), "lib_value".into())),
                "{target} {opt}: {imports:?}"
            );
            if cfg!(windows) && target == host {
                let status = Command::new(dir.join("user.exe")).status().expect("run");
                assert_eq!(status.code(), Some(0), "{target} {opt}");
            }
        }
    }
}

/// `--out-implib` writes a DLL's import library, as link.exe writes one
/// beside the DLL: a function export defines its name and `__imp_` slot, a
/// data export the slot alone. A consumer naming it by `#pragma
/// comment(lib, ...)` imports both from the DLL. The option is refused on
/// an executable.
#[test]
fn a_dll_link_writes_its_import_library() {
    let dir = tempdir("pe-out-implib");
    write_source(
        &dir,
        "lib.c",
        "__declspec(dllexport) int lib_value = 42;\n\
         __declspec(dllexport) int lib_fn(int x) { return x + lib_value; }\n",
    );
    write_source(
        &dir,
        "user.c",
        "#pragma comment(lib, \"lib.lib\")\n\
         __declspec(dllimport) extern int lib_value;\n\
         __declspec(dllimport) int lib_fn(int x);\n\
         int main(void) { return lib_fn(1) - 43 + lib_value - 42; }\n",
    );
    for target in ["windows-x64", "windows-arm64"] {
        let badc_for = || {
            let mut c = Command::new(badc());
            c.arg(format!("--target={target}")).current_dir(&dir);
            c
        };
        run(
            badc_for().args([
                "--shared",
                "lib.c",
                "-Wl,--out-implib,lib.lib",
                "-o",
                "lib.dll",
            ]),
            &format!("{target}: DLL"),
        );
        let lib = std::fs::read(dir.join("lib.lib")).expect("import library written");
        let members: Vec<(String, bool)> = (lib.windows(4))
            .enumerate()
            .filter(|(_, w)| *w == [0, 0, 0xff, 0xff])
            .map(|(at, _)| {
                let kind = u16::from_le_bytes([lib[at + 18], lib[at + 19]]);
                let names = &lib[at + 20..];
                let end = names.iter().position(|&b| b == 0).unwrap();
                (
                    String::from_utf8_lossy(&names[..end]).into_owned(),
                    kind & 3 == 1,
                )
            })
            .collect();
        assert_eq!(
            members,
            [
                ("lib_fn".to_string(), false),
                ("lib_value".to_string(), true)
            ],
            "{target}"
        );
        run(
            badc_for().args(["user.c", "-L.", "-o", "user.exe"]),
            &format!("{target}: consumer"),
        );
        let imports = pe_imports(&std::fs::read(dir.join("user.exe")).expect("read image"));
        for name in ["lib_fn", "lib_value"] {
            assert!(
                imports.contains(&("lib.dll".into(), name.into())),
                "{target}: {imports:?}"
            );
        }
        let out = badc_for()
            .args(["user.c", "-L.", "-Wl,--out-implib,x.lib", "-o", "x.exe"])
            .output()
            .expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains("--out-implib applies to a PE shared library"),
            "{target}: {err}"
        );
    }
}

/// On a Windows host a program linked against the system's ucrtbase.dll
/// starts with the stdio options the VC startup code gives a module: a `%s`
/// in a wide format takes a wide string. The program reads the options as
/// the UCRT headers' inline function does, from storage it defines too.
#[cfg(windows)]
#[test]
fn a_ucrt_program_starts_with_the_legacy_wide_specifiers() {
    let dir = tempdir("pe-ucrt-stdio-options");
    write_source(
        &dir,
        "w.c",
        "#include <stdarg.h>\n\
         __declspec(noinline) __inline unsigned long long *__local_stdio_printf_options(void) {\n\
         static unsigned long long options; return &options; }\n\
         int __stdio_common_vswprintf(unsigned long long, unsigned short *, unsigned long long,\n\
         const unsigned short *, void *, va_list);\n\
         static int fmt(unsigned short *b, unsigned long long n, const unsigned short *f, ...) {\n\
         va_list ap; va_start(ap, f);\n\
         int r = __stdio_common_vswprintf(*__local_stdio_printf_options(), b, n, f, 0, ap);\n\
         va_end(ap); return r; }\n\
         int main(void) { unsigned short b[16];\n\
         return fmt(b, 16, L\"%s\", L\"wide\") == 4 && b[3] == 'e' ? 0 : 1; }\n",
    );
    let system = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
    let ucrtbase = format!(r"{system}\System32\ucrtbase.dll");
    run(
        Command::new(badc())
            .args(["w.c", &ucrtbase, "-o", "w.exe"])
            .current_dir(&dir),
        "link against ucrtbase.dll",
    );
    let status = Command::new(dir.join("w.exe"))
        .status()
        .expect("run the image");
    assert_eq!(status.code(), Some(0));
}

/// On a Windows host `__security_cookie` is set before `main`, as the C
/// runtime's `__security_init_cookie` sets it from its entry point: a
/// `/GS` frame of a linked object compares its canary with a value that
/// is not the link-time default, and whose top 16 bits are zero.
#[cfg(windows)]
#[test]
fn the_security_cookie_is_set_before_main() {
    let dir = tempdir("pe-security-cookie");
    write_source(
        &dir,
        "c.c",
        "extern unsigned long long __security_cookie;\n\
         int main(void) {\n\
         return __security_cookie != 0x2B992DDFA232ULL && __security_cookie >> 48 == 0 ? 0 : 1; }\n",
    );
    run(
        Command::new(badc())
            .args(["c.c", "-o", "c.exe"])
            .current_dir(&dir),
        "build the program",
    );
    let status = Command::new(dir.join("c.exe"))
        .status()
        .expect("run the image");
    assert_eq!(status.code(), Some(0));
}

/// MSVC's `#pragma section` declares a section and `__declspec(allocate)`
/// places an object in it, which the image keeps as its own section under
/// the name's first eight bytes, as link.exe writes it.
#[test]
fn declspec_allocate_places_an_object_in_its_named_section() {
    let dir = tempdir("pe-declspec-allocate");
    write_source(
        &dir,
        "sect.c",
        "#pragma section(\"StateTable\", read, write)\n\
         __declspec(allocate(\"StateTable\")) int marker = 0x12345678;\n\
         __declspec(dllexport) int get(void) { return marker; }\n",
    );
    for target in ["windows-x64", "windows-arm64"] {
        let out = Command::new(badc())
            .arg(format!("--target={target}"))
            .args(["--shared", "sect.c", "-o", "sect.dll"])
            .current_dir(&dir)
            .output()
            .expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            out.status.success() && !err.contains("warning"),
            "{target}: {err}"
        );
        let pe = std::fs::read(dir.join("sect.dll")).expect("read DLL");
        let u16_at = |off: usize| u16::from_le_bytes([pe[off], pe[off + 1]]) as usize;
        let u32_at = |off: usize| u32::from_le_bytes(pe[off..off + 4].try_into().unwrap()) as usize;
        let coff = u32_at(0x3c) + 4;
        let table = coff + 20 + u16_at(coff + 16);
        let body = (0..u16_at(coff + 2))
            .map(|i| table + 40 * i)
            .find(|&h| &pe[h..h + 8] == b"StateTab")
            .map(|h| &pe[u32_at(h + 20)..u32_at(h + 20) + 4]);
        assert_eq!(body, Some(&0x12345678u32.to_le_bytes()[..]), "{target}");
    }
}

/// MSVC's `data_seg`, `const_seg` and `bss_seg` pragmas name the section of
/// the definitions after them by kind, with `push` / `pop` frames; `_Pragma`
/// and `__pragma` spell the same, and a block-scope static follows them too.
#[test]
fn segment_pragmas_place_definitions_in_their_named_sections() {
    let dir = tempdir("pe-segment-pragmas");
    write_source(
        &dir,
        "seg.c",
        "#pragma data_seg(\"SEGDATA\")\n\
         int x = 0x11111111;\n\
         #pragma data_seg()\n\
         int y = 4;\n\
         #pragma const_seg(\"SEGCONST\")\n\
         const int c = 0x22222222;\n\
         #pragma bss_seg(push, saved, \"SEGBSS\")\n\
         int z;\n\
         #pragma bss_seg(pop, saved)\n\
         int w;\n\
         _Pragma(\"data_seg(\\\"VIAOP\\\")\") int a = 0x33333333;\n\
         __pragma(data_seg(\"VIAMS\")) int b = 0x44444444;\n\
         #pragma data_seg()\n\
         int f(void) {\n\
         #pragma data_seg(\"LOCALS\")\n\
         static int s = 0x55555555;\n\
         #pragma data_seg()\n\
         return s;\n\
         }\n\
         int main(void) { return f() + x + y + c + z + w + a + b; }\n",
    );
    for target in ["windows-x64", "windows-arm64"] {
        let out = Command::new(badc())
            .arg(format!("--target={target}"))
            .args(["seg.c", "-o", "seg.exe"])
            .current_dir(&dir)
            .output()
            .expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            out.status.success() && !err.contains("warning"),
            "{target}: {err}"
        );
        let pe = std::fs::read(dir.join("seg.exe")).expect("read image");
        let u16_at = |off: usize| u16::from_le_bytes([pe[off], pe[off + 1]]) as usize;
        let u32_at = |off: usize| u32::from_le_bytes(pe[off..off + 4].try_into().unwrap()) as usize;
        let coff = u32_at(0x3c) + 4;
        let table = coff + 20 + u16_at(coff + 16);
        // A section's virtual size and first four file bytes.
        let section = |name: &[u8]| {
            (0..u16_at(coff + 2))
                .map(|i| table + 40 * i)
                .find(|&h| {
                    pe[h..h + 8].starts_with(name)
                        && pe[h + name.len()..h + 8].iter().all(|&b| b == 0)
                })
                .map(|h| {
                    let raw = (u32_at(h + 16) > 0).then(|| u32_at(h + 20));
                    (
                        u32_at(h + 8),
                        raw.map(|r| u32::from_le_bytes(pe[r..r + 4].try_into().unwrap())),
                    )
                })
        };
        for (name, value) in [
            (&b"SEGDATA"[..], 0x11111111u32),
            (b"SEGCONST", 0x22222222),
            (b"VIAOP", 0x33333333),
            (b"VIAMS", 0x44444444),
            (b"LOCALS", 0x55555555),
        ] {
            assert_eq!(
                section(name),
                Some((4, Some(value))),
                "{target}: {}",
                String::from_utf8_lossy(name)
            );
        }
        assert!(
            matches!(section(b"SEGBSS"), Some((4, _))),
            "{target}: SEGBSS"
        );
    }
}

/// `code_seg` and `alloc_text` give the functions after them code sections
/// of their own in the image, ahead of `.text`, which keeps the entry point;
/// a function with a frame there has its unwind row in `.pdata`.
#[test]
fn code_seg_and_alloc_text_place_functions_in_code_sections() {
    let dir = tempdir("pe-code-seg");
    write_source(
        &dir,
        "code.c",
        "__declspec(noinline) int leaf(volatile int *p) { return *p; }\n\
         #pragma code_seg(\"PAGE\")\n\
         int framed(int x) { volatile int b[16]; b[x & 15] = x; return leaf(&b[3]); }\n\
         #pragma code_seg()\n\
         #pragma alloc_text(\"INIT\", early)\n\
         int early(void) { return 1; }\n\
         int main(void) { return framed(3) + early(); }\n",
    );
    for target in ["windows-x64", "windows-arm64"] {
        let out = Command::new(badc())
            .arg(format!("--target={target}"))
            .args(["code.c", "-o", "code.exe"])
            .current_dir(&dir)
            .output()
            .expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            out.status.success() && !err.contains("warning"),
            "{target}: {err}"
        );
        let pe = std::fs::read(dir.join("code.exe")).expect("read image");
        let u16_at = |off: usize| u16::from_le_bytes([pe[off], pe[off + 1]]) as usize;
        let u32_at = |off: usize| u32::from_le_bytes(pe[off..off + 4].try_into().unwrap()) as usize;
        let coff = u32_at(0x3c) + 4;
        let table = coff + 20 + u16_at(coff + 16);
        // Name, RVA, virtual size, file offset and characteristics per section.
        let sections: Vec<(String, usize, usize, usize, usize)> = (0..u16_at(coff + 2))
            .map(|i| table + 40 * i)
            .map(|h| {
                let name = String::from_utf8_lossy(&pe[h..h + 8])
                    .trim_end_matches('\0')
                    .to_string();
                (
                    name,
                    u32_at(h + 12),
                    u32_at(h + 8),
                    u32_at(h + 20),
                    u32_at(h + 36),
                )
            })
            .collect();
        let names: Vec<&str> = sections.iter().map(|s| s.0.as_str()).collect();
        assert_eq!(names[..3], ["INIT", "PAGE", ".text"], "{target}");
        const CODE: usize = 0x20 | 0x2000_0000 | 0x4000_0000;
        assert!(
            sections[..3].iter().all(|s| s.4 & CODE == CODE),
            "{target}: {sections:?}"
        );
        let entry = u32_at(coff + 20 + 16);
        let text = &sections[2];
        assert!(
            (text.1..text.1 + text.2).contains(&entry),
            "{target}: entry {entry:#x}"
        );
        let file = |rva: usize| {
            let s = sections
                .iter()
                .find(|s| (s.1..s.1 + s.2).contains(&rva))
                .unwrap();
            s.3 + rva - s.1
        };
        let pdata = sections.iter().find(|s| s.0 == ".pdata").expect(".pdata");
        // RUNTIME_FUNCTION: 12 bytes on x64, 8 on ARM64.
        let size = if target == "windows-x64" { 12 } else { 8 };
        let row = (0..pdata.2 / size)
            .map(|k| pdata.3 + size * k)
            .find(|&r| u32_at(r) == sections[1].1)
            .unwrap_or_else(|| panic!("{target}: no unwind row at PAGE"));
        if target == "windows-x64" {
            // UNWIND_INFO's CountOfCodes: the frame's pushes and allocation.
            assert!(
                pe[file(u32_at(row + 8)) + 2] > 0,
                "{target}: PAGE row is a leaf's"
            );
        }
    }
}

/// The `.seh_*` directives in a `.s` unit give its function a PE
/// unwind row, on x64 and arm64, so an exception raised past the
/// function's frame reaches a handler beyond it; the `.def` / `.scl` /
/// `.type` / `.endef` block gcc writes for the symbol is accepted.
#[test]
fn seh_directives_in_an_assembly_unit_unwind_its_function() {
    let dir = tempdir("pe-asm-seh");
    let asm = write_source(
        &dir,
        "through.s",
        "\t.text\n\t.globl call_through\n\t.def call_through; .scl 2; .type 32; .endef\n\
         \t.seh_proc call_through\ncall_through:\n\tpushq %rbp\n\t.seh_pushreg %rbp\n\
         \tpushq %rbx\n\t.seh_pushreg %rbx\n\tsubq $48, %rsp\n\t.seh_stackalloc 48\n\
         \tleaq 32(%rsp), %rbp\n\t.seh_setframe %rbp, 32\n\t.seh_endprologue\n\
         \tmovq $0x1234, %rbx\n\tcall *%rcx\n\tmovq %rbx, %rax\n\taddq $48, %rsp\n\
         \tpopq %rbx\n\tpopq %rbp\n\tret\n\t.seh_endproc\n",
    );
    let main = write_source(
        &dir,
        "main.c",
        "#include <windows.h>\nlong long call_through(void (*)(void));\n\
         static void fault(void) { *(volatile int *)0 = 1; }\nstatic void fine(void) {}\n\
         int main(void) {\n  if (call_through(fine) != 0x1234) return 3;\n  int r = 0;\n\
           __try { call_through(fault); } __except (EXCEPTION_EXECUTE_HANDLER) { r = 1; }\n\
           return r == 1 ? 0 : 2; }\n",
    );
    let exe = dir.join("through.exe");
    let out = Command::new(badc())
        .arg("--target=windows-x64")
        .args([
            main.as_os_str(),
            asm.as_os_str(),
            "-o".as_ref(),
            exe.as_os_str(),
        ])
        .output()
        .expect("run badc");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    // The function's row: push, push, allocation and frame register.
    let pe = std::fs::read(&exe).expect("read image");
    let u16_at = |off: usize| u16::from_le_bytes([pe[off], pe[off + 1]]) as usize;
    let u32_at = |off: usize| u32::from_le_bytes(pe[off..off + 4].try_into().unwrap()) as usize;
    let coff = u32_at(0x3c) + 4;
    let table = coff + 20 + u16_at(coff + 16);
    let sections: Vec<(String, usize, usize, usize)> = (0..u16_at(coff + 2))
        .map(|i| table + 40 * i)
        .map(|h| {
            let name = String::from_utf8_lossy(&pe[h..h + 8])
                .trim_end_matches('\0')
                .to_string();
            (name, u32_at(h + 12), u32_at(h + 8), u32_at(h + 20))
        })
        .collect();
    let file = |rva: usize| {
        let s = sections
            .iter()
            .find(|s| (s.1..s.1 + s.2).contains(&rva))
            .unwrap();
        s.3 + rva - s.1
    };
    let pdata = sections.iter().find(|s| s.0 == ".pdata").expect(".pdata");
    let rows: Vec<(u8, u8)> = (0..pdata.2 / 12)
        .map(|k| file(u32_at(pdata.3 + 12 * k + 8)))
        .map(|info| (pe[info + 2], pe[info + 3]))
        .collect();
    assert!(
        rows.contains(&(4, 0x25)),
        "no row with four codes and rbp at 32: {rows:?}"
    );
    if cfg!(all(windows, target_arch = "x86_64")) {
        let run = Command::new(&exe).output().expect("run the image");
        assert_eq!(run.status.code(), Some(0), "{run:?}");
    }
    // arm64's form: a step per prologue instruction and a described
    // epilogue; an instruction no directive follows is refused.
    let a64 = "\t.text\n\t.globl call_through\n\t.seh_proc call_through\ncall_through:\n\
               \tstp x29, x30, [sp, #-32]!\n\t.seh_save_fplr_x 32\n\tstr x19, [sp, #16]\n\
               \t.seh_save_reg x19, 16\n\tmov x29, sp\n\t.seh_set_fp\n\t.seh_endprologue\n\
               \tmov x19, #0x1234\n\tblr x0\n\tmov x0, x19\n\t.seh_startepilogue\n\
               \tldr x19, [sp, #16]\n\t.seh_save_reg x19, 16\n\tldp x29, x30, [sp], #32\n\
               \t.seh_save_fplr_x 32\n\t.seh_endepilogue\n\tret\n\t.seh_endproc\n";
    let a64_src = write_source(&dir, "through-a64.s", a64);
    let a64_exe = dir.join("through-a64.exe");
    let out = Command::new(badc())
        .arg("--target=windows-arm64")
        .args([
            main.as_os_str(),
            a64_src.as_os_str(),
            "-o".as_ref(),
            a64_exe.as_os_str(),
        ])
        .output()
        .expect("run badc");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    if cfg!(all(windows, target_arch = "aarch64")) {
        let run = Command::new(&a64_exe).output().expect("run the image");
        assert_eq!(run.status.code(), Some(0), "{run:?}");
    }
    let gap = a64.replace("\t.seh_save_reg x19, 16\n\tmov x29", "\tmov x29");
    let out = Command::new(badc())
        .args(["--target=windows-arm64", "-c", "-o"])
        .arg(dir.join("gap.o"))
        .arg(write_source(&dir, "gap.s", &gap))
        .output()
        .expect("run badc");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && err.contains("`.seh_nop` stands for one"),
        "{err}"
    );
}

/// A PE link supplies the image's TLS index slot and directory itself, so a
/// library member defining `_tls_index` or `_tls_used` (the MSVC runtime's
/// `tlssup.obj`) is not pulled for them: here the member also defines
/// `main`, which would collide.
#[test]
fn a_library_member_is_not_pulled_for_the_tls_support() {
    let dir = tempdir("pe-tls-support");
    write_source(
        &dir,
        "tlssup.c",
        "int _tls_index;
int _tls_used;
int main(void) { return 1; }
",
    );
    let app = write_source(
        &dir,
        "app.c",
        "__declspec(thread) int t = 3;
\
         #pragma comment(linker, \"/INCLUDE:_tls_used\")\n\
         int main(void) { return t == 3 ? 0 : 2; }\n",
    );
    for target in ["windows-x64", "windows-arm64"] {
        let lib = dir.join(format!("libtlssup-{target}.a"));
        let out = Command::new(badc())
            .args([&format!("--target={target}"), "--ar", "-o"])
            .arg(&lib)
            .arg(dir.join("tlssup.c"))
            .output()
            .expect("run badc --ar");
        assert!(
            out.status.success(),
            "{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let out = Command::new(badc())
            .arg(format!("--target={target}"))
            .arg(&app)
            .arg(&lib)
            .arg("-o")
            .arg(dir.join("app.exe"))
            .output()
            .expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{target}: {err}");
    }
}

/// An `/INCLUDE:` name must be defined, as link.exe requires (LNK2001):
/// one nothing defines is reported at its directive, and `_tls_used`
/// names the image's TLS directory.
#[test]
fn an_include_nothing_defines_is_undefined() {
    let dir = tempdir("pe-include-undefined");
    let bad = write_source(
        &dir,
        "bad.c",
        "#pragma comment(linker, \"/INCLUDE:nothing_defines_this\")\n\
         int main(void) { return 0; }\n",
    );
    let good = write_source(
        &dir,
        "good.c",
        "#pragma comment(linker, \"/INCLUDE:_tls_used\")\n\
         int main(void) { return 0; }\n",
    );
    for target in ["windows-x64", "windows-arm64"] {
        let link = |src: &std::path::Path| {
            Command::new(badc())
                .arg(format!("--target={target}"))
                .arg(src)
                .arg("-o")
                .arg(dir.join("x.exe"))
                .output()
                .expect("run badc")
        };
        let out = link(&bad);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{target}: {err}");
        assert!(
            err.contains("undefined reference to `nothing_defines_this` (an `/INCLUDE` of"),
            "{target}: {err}"
        );
        let out = link(&good);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{target}: {err}");
    }
}

/// A name a unit defines in a `.CRT$XI*` table entry labels the entry's
/// slot, linked from the source or from its object: an `/INCLUDE:` of it is
/// defined, it reads the function the entry holds, and the entry runs
/// before `main`.
#[test]
fn a_crt_table_entry_name_labels_its_slot() {
    let dir = tempdir("pe-include-crt-table");
    let src = write_source(
        &dir,
        "t.c",
        "static volatile int ran;\n\
         static int initializer(void) { ran = 1; return 0; }\n\
         #pragma comment(linker, \"/INCLUDE:p_initializer\")\n\
         #pragma section(\".CRT$XIU\", long, read)\n\
         __declspec(allocate(\".CRT$XIU\")) int (*p_initializer)(void) = initializer;\n\
         int main(void) { return !ran ? 3 : p_initializer != initializer ? 4 : 0; }\n",
    );
    for target in ["windows-x64", "windows-arm64"] {
        let obj = dir.join(format!("{target}.obj"));
        let badc_for = |input: &std::path::Path, out: &std::path::Path, compile: bool| {
            let mut cmd = Command::new(badc());
            cmd.arg(format!("--target={target}"));
            if compile {
                cmd.arg("-c");
            }
            cmd.arg(input)
                .arg("-o")
                .arg(out)
                .output()
                .expect("run badc")
        };
        let out = badc_for(&src, &obj, true);
        assert!(out.status.success(), "{target}: {out:?}");
        for (input, name) in [(&src, "from-source"), (&obj, "from-object")] {
            let exe = dir.join(format!("{target}-{name}.exe"));
            let out = badc_for(input, &exe, false);
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(out.status.success(), "{target} {name}: {err}");
            if runs_windows(target) {
                let out = Command::new(&exe).output().expect("run the image");
                assert_eq!(out.status.code(), Some(0), "{target} {name}: {out:?}");
            }
        }
    }
}

/// An export names a definition, as link.exe requires (LNK2001): a DLL
/// linked from a module-definition file whose exports nothing defines, or
/// an export under another name whose target is undefined, is refused with
/// each name reported; a forwarder to another DLL needs no definition.
#[test]
fn an_export_nothing_defines_is_undefined() {
    let dir = tempdir("pe-def-undefined");
    let def = write_source(
        &dir,
        "x.def",
        "LIBRARY x\nEXPORTS\n  add @1\n  counter DATA\n",
    );
    let src = write_source(&dir, "x.c", "int add(int a, int b) { return a + b; }\n");
    let alias = write_source(
        &dir,
        "y.def",
        "EXPORTS\n  add\n  plus=add\n  ticks=kernel32.GetTickCount\n  minus=sub\n",
    );
    for target in ["windows-x64", "windows-arm64"] {
        let out = Command::new(badc())
            .args([&format!("--target={target}"), "--shared"])
            .arg(&def)
            .arg("-o")
            .arg(dir.join("x.dll"))
            .output()
            .expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{target}: {err}");
        for name in ["add", "counter"] {
            assert!(
                err.contains(&format!("undefined reference to `{name}` (an export of")),
                "{target}: {err}"
            );
        }
        let out = Command::new(badc())
            .args([&format!("--target={target}"), "--shared"])
            .args([&src, &alias])
            .arg("-o")
            .arg(dir.join("y.dll"))
            .output()
            .expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains("undefined reference to `sub`"),
            "{target}: {err}"
        );
        assert!(
            !err.contains("`add`") && !err.contains("GetTickCount"),
            "{target}: {err}"
        );
    }
}

/// A module-definition file among a PE link's inputs gives the DLL its
/// exports as link.exe takes them: `LIBRARY` names it, an ordinal places an
/// export, `NONAME` drops its name, `PRIVATE` keeps it out of the import
/// library, and a client links through that library, on Windows running.
#[test]
fn a_module_definition_file_gives_the_dll_its_exports() {
    let dir = tempdir("pe-def-file");
    let dll_src = write_source(
        &dir,
        "probe.c",
        "int zeta(void) { return 26; }\nint alpha(void) { return 1; }\n\
         int beta(void) { return 2; }\nint gamma = 3;\nint delta(void) { return 4; }\n\
         int inner(void) { return 9; }\nint epsilon(void) { return 5; }\n",
    );
    let def = dir.join("probe.def");
    std::fs::write(
        &def,
        "LIBRARY probe.dll\nEXPORTS\n  zeta @5\n  alpha\n  beta @2 NONAME\n  gamma DATA\n\
         delta PRIVATE\n  outer = inner\n  epsilon @9\n",
    )
    .unwrap();
    let client = write_source(
        &dir,
        "client.c",
        "#include <windows.h>\nint alpha(void);\nint zeta(void);\nint beta(void);\nint outer(void);\n\
         __declspec(dllimport) extern int gamma;\n\
         int main(void) {\n\
           HMODULE m = GetModuleHandleA(\"probe.dll\");\n\
           if (alpha() != 1 || zeta() != 26 || beta() != 2 || outer() != 9 || gamma != 3) return 1;\n\
           return GetProcAddress(m, \"delta\") && !GetProcAddress(m, \"beta\") ? 0 : 2; }\n",
    );
    for (target, arch) in [("windows-x64", "x64"), ("windows-arm64", "arm64")] {
        let sub = dir.join(arch);
        std::fs::create_dir_all(&sub).unwrap();
        let (dll, lib, exe) = (
            sub.join("probe-out.dll"),
            sub.join("probe.lib"),
            sub.join("client.exe"),
        );
        let link = |args: &[&std::ffi::OsStr]| {
            let out = Command::new(badc())
                .arg(format!("--target={target}"))
                .args(args)
                .output()
                .expect("run badc");
            assert!(
                out.status.success(),
                "{target}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
        };
        link(&[
            "-shared".as_ref(),
            "-o".as_ref(),
            dll.as_os_str(),
            "--out-implib".as_ref(),
            lib.as_os_str(),
            dll_src.as_os_str(),
            def.as_os_str(),
        ]);
        link(&[
            "-o".as_ref(),
            exe.as_os_str(),
            client.as_os_str(),
            lib.as_os_str(),
        ]);
        let pe = std::fs::read(&dll).expect("read DLL");
        let u16_at = |off: usize| u16::from_le_bytes([pe[off], pe[off + 1]]) as usize;
        let u32_at = |off: usize| u32::from_le_bytes(pe[off..off + 4].try_into().unwrap()) as usize;
        let coff = u32_at(0x3c) + 4;
        let opt = coff + 20;
        let edata = u32_at(opt + 112);
        let table = opt + u16_at(coff + 16);
        let file = |rva: usize| {
            (0..u16_at(coff + 2))
                .map(|i| table + 40 * i)
                .find(|&h| (u32_at(h + 12)..u32_at(h + 12) + u32_at(h + 8)).contains(&rva))
                .map(|h| u32_at(h + 20) + rva - u32_at(h + 12))
                .expect("RVA in a section")
        };
        let dir_at = file(edata);
        let name_at = file(u32_at(dir_at + 12));
        assert_eq!(
            &pe[name_at..name_at + 10],
            b"probe.dll\0",
            "{target}: LIBRARY names the DLL"
        );
        // Base 2, ordinals 2..=9 and six names, as link.exe gives them.
        assert_eq!(
            (
                u32_at(dir_at + 16),
                u32_at(dir_at + 20),
                u32_at(dir_at + 24)
            ),
            (2, 8, 6),
            "{target}"
        );
        if cfg!(windows) && cfg!(target_arch = "aarch64") == (arch == "arm64") {
            std::fs::copy(&dll, sub.join("probe.dll")).unwrap();
            let run = Command::new(&exe)
                .current_dir(&sub)
                .output()
                .expect("run the client");
            assert_eq!(run.status.code(), Some(0), "{target}: {run:?}");
        }
    }
}

/// `#pragma detect_mismatch` gives the object cl's `/FAILIFMISMATCH` pair:
/// two units disagreeing on a key fail the PE link, agreeing ones link. Its
/// operands are macro-expanded, as cl expands them.
#[test]
fn detect_mismatch_fails_a_link_whose_units_disagree() {
    let dir = tempdir("pe-detect-mismatch");
    write_source(
        &dir,
        "a.c",
        "#define KEY \"probe_\" \"ver\"\n#define S(x) #x\n\
         #pragma detect_mismatch(KEY, S(1))\nint a(void) { return 0; }\n",
    );
    for (unit, value, links) in [("same.c", "1", true), ("other.c", "2", false)] {
        write_source(
            &dir,
            unit,
            &format!(
                "#pragma detect_mismatch(\"probe_ver\", \"{value}\")\n\
                 int a(void);\nint main(void) {{ return a(); }}\n"
            ),
        );
        let out = Command::new(badc())
            .args(["--target=windows-x64", "a.c", unit, "-o", "t.exe"])
            .current_dir(&dir)
            .output()
            .expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(out.status.success(), links, "{unit}: {err}");
        assert!(!err.contains("warning"), "{unit}: {err}");
        assert_eq!(err.contains("`probe_ver` is `1`"), !links, "{unit}: {err}");
    }
}

/// A DLL whose `DllMain` one of several units defines enters there, as a
/// single-unit DLL does: AddressOfEntryPoint is the function's RVA, which
/// the export table gives where the test exports it.
#[test]
fn a_linked_dll_enters_at_its_dllmain() {
    let dir = tempdir("pe-dll-dllmain-entry");
    write_source(
        &dir,
        "work.c",
        "__declspec(dllexport) int work(int x) { return x + 1; }\n",
    );
    write_source(
        &dir,
        "main.c",
        "__declspec(dllexport) int DllMain(void *h, unsigned long r, void *p) {\n\
         (void)h; (void)r; (void)p; return 1; }\n",
    );
    for target in ["windows-x64", "windows-arm64"] {
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .args(["--shared", "work.c", "main.c", "-o", "two.dll"])
                .current_dir(&dir),
            &format!("{target}: DLL"),
        );
        let pe = std::fs::read(dir.join("two.dll")).expect("read DLL");
        let u32_at = |off: usize| u32::from_le_bytes(pe[off..off + 4].try_into().unwrap());
        let opt = u32_at(0x3c) as usize + 24;
        let entry = u32_at(opt + 16);
        let exports = pe_rva_offset(&pe, u32_at(opt + 112)).expect("export directory");
        let (count, functions, names, ordinals) = (
            u32_at(exports + 24) as usize,
            u32_at(exports + 28),
            u32_at(exports + 32),
            u32_at(exports + 36),
        );
        let rva_of = |want: &str| {
            (0..count).find_map(|i| {
                let name = pe_rva_offset(&pe, u32_at(pe_rva_offset(&pe, names)? + 4 * i))?;
                let end = pe[name..].iter().position(|&b| b == 0)?;
                (&pe[name..name + end] == want.as_bytes()).then(|| {
                    let at = pe_rva_offset(&pe, ordinals).unwrap() + 2 * i;
                    let ordinal = u16::from_le_bytes([pe[at], pe[at + 1]]) as usize;
                    u32_at(pe_rva_offset(&pe, functions).unwrap() + 4 * ordinal)
                })
            })
        };
        assert_eq!(Some(entry), rva_of("DllMain"), "{target}");
    }
}

/// One entry of a compiled resource file as rc.exe writes it: sizes, the
/// type and name as ordinals, the fixed fields, then the data.
fn res_entry(ty: u16, name: u16, language: u16, data: &[u8]) -> Vec<u8> {
    let mut e = (data.len() as u32).to_le_bytes().to_vec();
    e.extend(32u32.to_le_bytes());
    for id in [ty, name] {
        e.extend([0xff, 0xff]);
        e.extend(id.to_le_bytes());
    }
    e.extend(0u32.to_le_bytes());
    e.extend(0x30u16.to_le_bytes());
    e.extend(language.to_le_bytes());
    e.extend([0u8; 8]);
    e.extend(data);
    e.resize(e.len().next_multiple_of(4), 0);
    e
}

/// A compiled resource file among the link's inputs becomes the image's
/// `.rsrc` section, which the resource data directory names and whose
/// tree leads by type, name and language to each resource's bytes, as
/// link.exe takes rc.exe's output; the loader reads the manifest from it
/// and finds a resource by them.
#[test]
fn a_compiled_resource_file_becomes_the_images_rsrc() {
    let dir = tempdir("pe-rsrc");
    let manifest: &[u8] = b"<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\
        <assembly xmlns=\"urn:schemas-microsoft-com:asm.v1\" manifestVersion=\"1.0\"></assembly>";
    let res = [
        res_entry(0, 0, 0, &[]),
        res_entry(24, 1, 0x409, manifest),
        res_entry(10, 7, 0x409, b"seven"),
    ]
    .concat();
    std::fs::write(dir.join("app.res"), res).expect("write .res");
    write_source(
        &dir,
        "app.c",
        "__declspec(dllimport) void *__stdcall FindResourceA(void *, const char *, const char *);\n\
         __declspec(dllimport) unsigned long __stdcall SizeofResource(void *, void *);\n\
         int main(void) {\n\
         void *r = FindResourceA(0, (const char *)7, (const char *)10);\n\
         return r && SizeofResource(0, r) == 5 ? 0 : 1; }\n",
    );
    for target in ["windows-x64", "windows-arm64"] {
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .args(["app.c", "app.res", "-o", "app.exe"])
                .current_dir(&dir),
            &format!("{target}: link"),
        );
        let pe = std::fs::read(dir.join("app.exe")).expect("read image");
        let u32_at = |off: usize| u32::from_le_bytes(pe[off..off + 4].try_into().unwrap());
        let u16_at = |off: usize| u16::from_le_bytes([pe[off], pe[off + 1]]) as u32;
        let opt = u32_at(0x3c) as usize + 24;
        let (root_rva, size) = (u32_at(opt + 128), u32_at(opt + 132));
        let table = opt + u16_at(opt - 4) as usize;
        let rsrc = (0..u16_at(opt - 18) as usize)
            .map(|i| table + 40 * i)
            .find(|&h| &pe[h..h + 8] == b".rsrc\0\0\0");
        assert_eq!(rsrc.map(|h| u32_at(h + 12)), Some(root_rva), "{target}");
        let root = pe_rva_offset(&pe, root_rva).expect("resource directory");
        let child = |table: usize, id: u32| {
            let n = u16_at(table + 12) + u16_at(table + 14);
            (0..n as usize)
                .map(|i| table + 16 + 8 * i)
                .find(|&e| u32_at(e) == id)
                .map(|e| root + (u32_at(e + 4) & 0x7fff_ffff) as usize)
                .unwrap_or_else(|| panic!("{target}: no entry {id}"))
        };
        let data_of = |ty: u32, name: u32| {
            let entry = child(child(child(root, ty), name), 0x409);
            let at = pe_rva_offset(&pe, u32_at(entry)).expect("data rva");
            assert!(
                u32_at(entry) + u32_at(entry + 4) <= root_rva + size,
                "{target}"
            );
            pe[at..at + u32_at(entry + 4) as usize].to_vec()
        };
        assert_eq!(data_of(24, 1), manifest, "{target}");
        assert_eq!(data_of(10, 7), b"seven", "{target}");
    }
    if cfg!(windows) {
        run(
            Command::new(badc())
                .args(["app.c", "app.res", "-o", "host.exe"])
                .current_dir(&dir),
            "host link",
        );
        let status = Command::new(dir.join("host.exe"))
            .status()
            .expect("run the image");
        assert_eq!(status.code(), Some(0));
    }
}

/// `#pragma comment(linker, ...)` carries link.exe options from a unit to
/// the link, as cl writes them to `.drectve`: `/EXPORT:name=dll.export`
/// forwards an export, `,DATA` makes its import library entry a data
/// import, `/EXPORT:name=target` exports a definition under another name,
/// and `/alternatename:` gives an undefined name its stand-in. On a Windows
/// host a program importing the forwarder reaches the function it names.
#[test]
fn pragma_comment_linker_forwards_aliases_and_alternates() {
    let dir = tempdir("pe-pragma-comment-linker");
    write_source(
        &dir,
        "fwd.c",
        "#define FORWARD(name, how) \\\n\
         __pragma(comment(linker, \"/EXPORT:\" #name \"=kernel32.\" #name how))\n\
         FORWARD(GetTickCount, \"\")\n\
         FORWARD(SomeData, \",DATA\")\n\
         #pragma comment(linker, \"/EXPORT:twice=add_two\")\n\
         #pragma comment(linker, \"/alternatename:enabled=enabled_default\")\n\
         extern int enabled;\n\
         int enabled_default = 7;\n\
         int add_two(int x) { return x + 2 + enabled - 7; }\n",
    );
    write_source(
        &dir,
        "user.c",
        "#pragma comment(lib, \"fwd.lib\")\n\
         __declspec(dllimport) unsigned long __stdcall GetTickCount(void);\n\
         __declspec(dllimport) int twice(int);\n\
         int main(void) { return GetTickCount() != 0 && twice(3) == 5 ? 0 : 1; }\n",
    );
    for target in ["windows-x64", "windows-arm64"] {
        let badc_for = || {
            let mut c = Command::new(badc());
            c.arg(format!("--target={target}")).current_dir(&dir);
            c
        };
        run(
            badc_for().args([
                "--shared",
                "fwd.c",
                "-Wl,--out-implib,fwd.lib",
                "-o",
                "fwd.dll",
            ]),
            &format!("{target}: DLL"),
        );
        let pe = std::fs::read(dir.join("fwd.dll")).expect("read DLL");
        let u32_at = |off: usize| u32::from_le_bytes(pe[off..off + 4].try_into().unwrap());
        let opt = u32_at(0x3c) as usize + 24;
        let (dir_rva, dir_size) = (u32_at(opt + 112), u32_at(opt + 116));
        let exports = pe_rva_offset(&pe, dir_rva).expect("export directory");
        let cstr = |at: usize| {
            let end = pe[at..].iter().position(|&b| b == 0).unwrap();
            String::from_utf8_lossy(&pe[at..at + end]).into_owned()
        };
        let (count, functions, names, ordinals) = (
            u32_at(exports + 24) as usize,
            u32_at(exports + 28),
            u32_at(exports + 32),
            u32_at(exports + 36),
        );
        let listed: Vec<(String, String)> = (0..count)
            .map(|i| {
                let name = cstr(
                    pe_rva_offset(&pe, u32_at(pe_rva_offset(&pe, names).unwrap() + 4 * i)).unwrap(),
                );
                let at = pe_rva_offset(&pe, ordinals).unwrap() + 2 * i;
                let ordinal = u16::from_le_bytes([pe[at], pe[at + 1]]) as usize;
                let rva = u32_at(pe_rva_offset(&pe, functions).unwrap() + 4 * ordinal);
                let forward = if rva >= dir_rva && rva < dir_rva + dir_size {
                    cstr(pe_rva_offset(&pe, rva).unwrap())
                } else {
                    String::new()
                };
                (name, forward)
            })
            .collect();
        assert_eq!(
            listed,
            [
                ("GetTickCount".into(), "kernel32.GetTickCount".into()),
                ("SomeData".into(), "kernel32.SomeData".into()),
                ("twice".into(), String::new()),
            ],
            "{target}"
        );
        let lib = std::fs::read(dir.join("fwd.lib")).expect("import library written");
        let data: Vec<(String, bool)> = (lib.windows(4))
            .enumerate()
            .filter(|(_, w)| *w == [0, 0, 0xff, 0xff])
            .map(|(at, _)| {
                let kind = u16::from_le_bytes([lib[at + 18], lib[at + 19]]);
                let names = &lib[at + 20..];
                let end = names.iter().position(|&b| b == 0).unwrap();
                (
                    String::from_utf8_lossy(&names[..end]).into_owned(),
                    kind & 3 == 1,
                )
            })
            .collect();
        assert_eq!(
            data,
            [
                ("GetTickCount".into(), false),
                ("SomeData".into(), true),
                ("twice".into(), false)
            ],
            "{target}"
        );
    }
    if cfg!(windows) {
        run(
            Command::new(badc())
                .args([
                    "--shared",
                    "fwd.c",
                    "-Wl,--out-implib,fwd.lib",
                    "-o",
                    "fwd.dll",
                ])
                .current_dir(&dir),
            "host DLL",
        );
        run(
            Command::new(badc())
                .args(["user.c", "-L.", "-o", "user.exe"])
                .current_dir(&dir),
            "host program",
        );
        let status = Command::new(dir.join("user.exe"))
            .current_dir(&dir)
            .status()
            .expect("run the program");
        assert_eq!(status.code(), Some(0));
    }
}

/// Outside a PE link `#pragma comment(linker, ...)` has no effect, which
/// the compile reports.
#[test]
fn pragma_comment_linker_is_ignored_outside_pe() {
    let dir = tempdir("pragma-comment-linker-elf");
    write_source(
        &dir,
        "u.c",
        "#pragma comment(linker, \"/EXPORT:f\")\nint f(void) { return 0; }\n",
    );
    let out = Command::new(badc())
        .args(["--target=linux-x64", "-c", "u.c", "-o", "u.o"])
        .current_dir(&dir)
        .output()
        .expect("run badc");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        out.status.success() && err.contains("takes effect in a PE link only"),
        "{err}"
    );
}

/// `--stack reserve[,commit]` sizes a PE image's initial thread stack in
/// the optional header, as link.exe's `/STACK` does; without it the image
/// reserves 8 MiB, and a commit past the reserve is refused.
#[test]
fn a_pe_link_takes_the_stack_size() {
    let dir = tempdir("pe-stack-size");
    write_source(&dir, "s.c", "int main(void) { return 0; }\n");
    for target in ["windows-x64", "windows-arm64"] {
        for (option, want) in [
            (None, (0x80_0000u64, 0x1000u64)),
            (Some("-Wl,--stack,2000000"), (2_000_000, 0x1000)),
            (Some("-Wl,--stack=0x400000"), (0x40_0000, 0x1000)),
        ] {
            let mut cmd = Command::new(badc());
            cmd.arg(format!("--target={target}")).current_dir(&dir);
            cmd.args(option).args(["s.c", "-o", "s.exe"]);
            run(&mut cmd, &format!("{target}: {option:?}"));
            let pe = std::fs::read(dir.join("s.exe")).expect("read image");
            let opt = u32::from_le_bytes(pe[0x3c..0x40].try_into().unwrap()) as usize + 24;
            let u64_at = |off: usize| u64::from_le_bytes(pe[off..off + 8].try_into().unwrap());
            assert_eq!(
                (u64_at(opt + 72), u64_at(opt + 80)),
                want,
                "{target}: {option:?}"
            );
        }
        let out = Command::new(badc())
            .arg(format!("--target={target}"))
            .args(["--stack=4096,8192", "s.c", "-o", "s.exe"])
            .current_dir(&dir)
            .output()
            .expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains("--stack takes reserve[,commit]"),
            "{target}: {err}"
        );
    }
}

/// `--force-integrity`, link.exe's `/INTEGRITYCHECK`, sets
/// `IMAGE_DLLCHARACTERISTICS_FORCE_INTEGRITY`, which the kernel requires of a
/// driver registering process, thread or object callbacks: without it
/// `PsSetCreateProcessNotifyRoutineEx` and `ObRegisterCallbacks` return
/// STATUS_ACCESS_DENIED. An image linked without the option does not carry it.
#[test]
fn a_pe_link_forces_integrity_checks_on_request() {
    let dir = tempdir("pe-force-integrity");
    write_source(&dir, "s.c", "int main(void) { return 0; }\n");
    for target in ["windows-x64", "windows-arm64"] {
        for (option, want) in [(None, 0), (Some("-Wl,--force-integrity"), 0x80)] {
            let mut cmd = Command::new(badc());
            cmd.arg(format!("--target={target}")).current_dir(&dir);
            cmd.args(option).args(["s.c", "-o", "s.exe"]);
            run(&mut cmd, &format!("{target}: {option:?}"));
            let pe = std::fs::read(dir.join("s.exe")).expect("read image");
            let opt = u32::from_le_bytes(pe[0x3c..0x40].try_into().unwrap()) as usize + 24;
            let chars = u16::from_le_bytes(pe[opt + 70..opt + 72].try_into().unwrap());
            assert_eq!(chars & 0x80, want, "{target}: {option:?}: {chars:#06x}");
            assert_eq!(
                chars & 0x0160,
                0x0160,
                "{target}: the ASLR and NX flags stay"
            );
        }
    }
}

/// A DLL link resolves a function only against what the link supplies --
/// an import library, or the C library the bundled headers bind a
/// self-declared `puts` to -- and reports any other reference undefined,
/// as an executable link does: a PE import names its DLL.
#[test]
fn a_dll_link_reports_a_function_no_library_supplies() {
    let dir = tempdir("pe-dll-undefined");
    write_source(
        &dir,
        "bogus.c",
        "int nosuch_function_xyz(void);\n#pragma export(f)\n\
         int f(void) { return nosuch_function_xyz(); }\n",
    );
    write_source(
        &dir,
        "say.c",
        "int puts(const char *);\n#pragma export(f)\nint f(void) { return puts(\"x\"); }\n",
    );
    for (target, machine) in [("windows-x64", 0x8664), ("windows-arm64", 0xaa64)] {
        let link = |args: &[&str]| {
            Command::new(badc())
                .arg(format!("--target={target}"))
                .arg("--shared")
                .args(args)
                .current_dir(&dir)
                .output()
                .expect("run badc")
        };
        let out = link(&["bogus.c", "-o", "bogus.dll"]);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains("undefined reference to `nosuch_function_xyz`"),
            "{target}: {err}"
        );
        let lib = short_import_library("nosuch.dll", &[(machine, "nosuch_function_xyz", None)]);
        std::fs::write(dir.join("nosuch.lib"), lib).unwrap();
        for (args, dll, import) in [
            (
                &["bogus.c", "nosuch.lib", "-o", "bogus.dll"][..],
                "bogus.dll",
                ("nosuch.dll", "nosuch_function_xyz"),
            ),
            (
                &["say.c", "-o", "say.dll"][..],
                "say.dll",
                ("msvcrt.dll", "puts"),
            ),
        ] {
            let out = link(args);
            assert!(
                out.status.success(),
                "{target} {args:?}: {}",
                String::from_utf8_lossy(&out.stderr)
            );
            let imports = pe_imports(&std::fs::read(dir.join(dll)).unwrap());
            let want = (import.0.to_string(), import.1.to_string());
            assert!(imports.contains(&want), "{target} {dll}: {imports:?}");
        }
    }
}

/// A PE link imports through what Windows toolchains name a library by:
/// `#pragma comment(lib, ...)` in a badc unit, compiled in the link or
/// from `-c`, searched on `-L` and on the `;`-separated `LIB` directories
/// (link.exe, lld-link); `-l<name>` probing GNU ld's Windows spellings,
/// `<name>.lib` among them; and a DLL itself, positional or by `-l`, whose
/// export table gives the names, data in a non-executable section. The
/// import library's ARM64EC member is passed over, and its import by ordinal
/// takes `IMAGE_ORDINAL_FLAG64` in the lookup table.
#[test]
fn a_pe_link_imports_through_default_libraries_import_libraries_and_dlls() {
    let dir = tempdir("pe-import-inputs");
    let libs = dir.join("libs");
    std::fs::create_dir_all(&libs).unwrap();
    write_source(
        &dir,
        "imp.c",
        "__declspec(dllimport) long __stdcall NtClose(void *Handle);\n\
         #pragma comment(lib, \"nt\" \"dll.lib\")\n\
         int main(void) { return NtClose((void *)0) == 0; }\n",
    );
    write_source(
        &dir,
        "plain.c",
        "long NtClose(void *);\nint main(void) { return NtClose((void *)0) == 0; }\n",
    );
    write_source(
        &dir,
        "ord.c",
        "long NtClose(void *);\nlong NtByOrdinal(void);\n\
         int main(void) { return (int)(NtClose((void *)0) + NtByOrdinal()); }\n",
    );
    write_source(
        &dir,
        "lib.c",
        "__declspec(dllexport) int lib_add(int x) { return x + 1; }\n\
         __declspec(dllexport) int lib_obj = 41;\n",
    );
    write_source(
        &dir,
        "uselib.c",
        "int lib_add(int);\n__declspec(dllimport) extern int lib_obj;\n\
         int main(void) { return lib_add(lib_obj) - 42; }\n",
    );
    let nt_close = [("ntdll.dll".to_string(), "NtClose".to_string())];
    let lib_imports = [
        ("libsq.dll".to_string(), "lib_add".to_string()),
        ("libsq.dll".to_string(), "lib_obj".to_string()),
    ];
    let by_ordinal = [
        ("ntdll.dll".to_string(), "NtClose".to_string()),
        ("ntdll.dll".to_string(), "#7".to_string()),
    ];
    let wants = [&nt_close[..], &lib_imports[..], &by_ordinal[..]];
    for (target, machine) in [("windows-x64", 0x8664), ("windows-arm64", 0xaa64)] {
        let t = format!("--target={target}");
        std::fs::write(
            libs.join("ntdll.lib"),
            short_import_library(
                "ntdll.dll",
                &[
                    (0xa641, "NtClose", None),
                    (machine, "NtClose", None),
                    (machine, "NtByOrdinal", Some(7)),
                ],
            ),
        )
        .unwrap();
        run(
            Command::new(badc())
                .args([&t, "-c", "imp.c", "-o", "imp.o"])
                .current_dir(&dir),
            "compile -c",
        );
        run(
            Command::new(badc())
                .args([&t, "-shared", "lib.c", "-o", "libs/libsq.dll"])
                .current_dir(&dir),
            "build the DLL",
        );
        // The inputs, the `LIB` value, and the index of the imports wanted.
        let links: [(&[&str], &str, usize); 8] = [
            (&["imp.c", "-Llibs"], "", 0),
            (&["imp.o", "-Llibs"], "", 0),
            (&["imp.o"], "absent;libs", 0),
            (&["plain.c", "-Llibs", "-lntdll"], "", 0),
            (&["uselib.c", "libs/libsq.dll"], "", 1),
            (&["uselib.c", "-Llibs", "-lsq"], "", 1),
            (&["uselib.c", "-Llibs", "-llibsq"], "", 1),
            (&["ord.c", "-Llibs", "-lntdll"], "", 2),
        ];
        for (args, lib, want) in links {
            let want = wants[want];
            let exe = dir.join("out.exe");
            run(
                Command::new(badc())
                    .arg(&t)
                    .args(args)
                    .arg("-o")
                    .arg(&exe)
                    .env("LIB", lib)
                    .current_dir(&dir),
                "link",
            );
            let imports = pe_imports(&std::fs::read(&exe).unwrap());
            for w in want {
                assert!(
                    imports.contains(w),
                    "{target} {args:?}: {w:?} not in {imports:?}"
                );
            }
        }
    }
    // On a Windows host the images run, one against the system's own DLL.
    #[cfg(windows)]
    {
        let machine: u16 = if cfg!(target_arch = "x86_64") {
            0x8664
        } else {
            0xaa64
        };
        std::fs::write(
            libs.join("ntdll.lib"),
            short_import_library("ntdll.dll", &[(machine, "NtClose", None)]),
        )
        .unwrap();
        run(
            Command::new(badc())
                .args(["-shared", "lib.c", "-o", "libs/libsq.dll"])
                .current_dir(&dir),
            "build the DLL",
        );
        let system = std::env::var("SystemRoot").unwrap_or_else(|_| r"C:\Windows".into());
        let ntdll = format!(r"{system}\System32\ntdll.dll");
        let links: [&[&str]; 3] = [
            &["imp.c", "-Llibs"],
            &["plain.c", &ntdll],
            &["uselib.c", "libs/libsq.dll"],
        ];
        for (k, args) in links.into_iter().enumerate() {
            let exe = libs.join(format!("run{k}.exe"));
            run(
                Command::new(badc())
                    .args(args)
                    .arg("-o")
                    .arg(&exe)
                    .env_remove("LIB")
                    .current_dir(&dir),
                "link for the host",
            );
            let status = Command::new(&exe).status().expect("run the image");
            assert_eq!(status.code(), Some(0), "{args:?}");
        }
    }
}

/// The C runtime libraries cl and clang-cl name are left to badc's runtime in
/// each spelling and on each search path: one under their names is never read.
#[test]
fn a_pe_link_leaves_the_c_runtime_default_libraries_to_its_runtime() {
    let dir = tempdir("pe-crt-default-libs");
    let libs = dir.join("libs");
    std::fs::create_dir_all(&libs).unwrap();
    let names = ["LIBCMT", "msvcrtd.lib", "ucrtd", "libvcruntime", "OLDNAMES"];
    let mut src: String = (names.iter())
        .map(|n| format!("#pragma comment(lib, \"{n}\")\n"))
        .collect();
    src.push_str("int main(void) { return 0; }\n");
    write_source(&dir, "crt.c", &src);
    let unreadable = [
        b"!<arch>\n".as_slice(),
        b"x.obj/          0           0     0     644     4         `\n",
        b"junk",
    ]
    .concat();
    for n in names {
        let file = if n.ends_with(".lib") {
            n.to_string()
        } else {
            format!("{n}.lib")
        };
        std::fs::write(libs.join(file), &unreadable).unwrap();
    }
    for target in ["--target=windows-x64", "--target=windows-arm64"] {
        for (args, lib) in [(&["crt.c", "-Llibs"][..], ""), (&["crt.c"][..], "libs")] {
            run(
                Command::new(badc())
                    .arg(target)
                    .args(args)
                    .args(["-o", "crt.exe"])
                    .env("LIB", lib)
                    .current_dir(&dir),
                &format!("{target} {args:?} LIB={lib}"),
            );
        }
    }
}

/// A COFF object for `machine`: `sections` of `(name, characteristics,
/// content)` and external `symbols` of `(name, 1-based section, is a
/// function)`, each at the start of its section.
fn coff_object(
    machine: u16,
    sections: &[(&str, u32, &[u8])],
    symbols: &[(&str, i16, bool)],
) -> Vec<u8> {
    let sections: Vec<CoffSection> = (sections.iter())
        .map(|&(name, flags, content)| (name, flags, content, &[][..]))
        .collect();
    let symbols: Vec<CoffSymbol> = (symbols.iter())
        .map(|&(name, section, function)| (name, section, u16::from(function) * 0x20, 2))
        .collect();
    coff_relocatable(machine, &sections, &symbols)
}

/// A section of [`coff_relocatable`]: name (8 bytes at most),
/// characteristics, content and `(offset, symbol index, type)` relocations.
type CoffSection<'a> = (&'a str, u32, &'a [u8], CoffRelocs<'a>);
type CoffRelocs<'a> = &'a [(u32, u32, u16)];
/// A symbol record at the start of its section: name, 1-based section (0
/// undefined), type and storage class.
type CoffSymbol<'a> = (&'a str, i16, u16, u8);

/// A COFF object for `machine` (PE/COFF specification): the section table,
/// each section's content then its relocations, the symbol table and the
/// string table holding the symbol names over 8 bytes.
fn coff_relocatable(machine: u16, sections: &[CoffSection], symbols: &[CoffSymbol]) -> Vec<u8> {
    let mut strings = vec![0u8; 4];
    let mut name8 = |name: &str| {
        let mut field = [0u8; 8];
        if name.len() <= 8 {
            field[..name.len()].copy_from_slice(name.as_bytes());
        } else {
            field[4..].copy_from_slice(&(strings.len() as u32).to_le_bytes());
            strings.extend([name.as_bytes(), b"\0"].concat());
        }
        field
    };
    let mut at = 20 + 40 * sections.len();
    let mut body = Vec::new();
    let mut headers = Vec::new();
    for &(name, flags, content, relocs) in sections {
        let raw = at + body.len();
        body.extend(content);
        let rel = at + body.len();
        for &(offset, symbol, kind) in relocs {
            body.extend(offset.to_le_bytes());
            body.extend(symbol.to_le_bytes());
            body.extend(kind.to_le_bytes());
        }
        headers.extend(name8(name));
        headers.extend([0; 8]);
        headers.extend((content.len() as u32).to_le_bytes());
        headers.extend((raw as u32).to_le_bytes());
        headers.extend((rel as u32).to_le_bytes());
        headers.extend([0; 4]);
        headers.extend((relocs.len() as u16).to_le_bytes());
        headers.extend([0; 2]);
        headers.extend(flags.to_le_bytes());
    }
    at += body.len();
    for &(name, section, kind, class) in symbols {
        body.extend(name8(name));
        body.extend(0u32.to_le_bytes());
        body.extend(section.to_le_bytes());
        body.extend(kind.to_le_bytes());
        body.extend([class, 0]);
    }
    let len = strings.len() as u32;
    strings[..4].copy_from_slice(&len.to_le_bytes());
    let mut out = machine.to_le_bytes().to_vec();
    out.extend((sections.len() as u16).to_le_bytes());
    out.extend(0u32.to_le_bytes());
    out.extend((at as u32).to_le_bytes());
    out.extend((symbols.len() as u32).to_le_bytes());
    out.extend([0; 4]);
    out.extend(headers);
    out.extend(body);
    out.extend(strings);
    out
}

/// GNU dlltool's import library for `dll` (`dlltool -l`): a head member
/// holding the import directory entry, whose Name field (offset 12)
/// addresses the DLL name the tail member defines, and for each `(name,
/// data, ordinal)` a member whose `.idata$5` slot holds a hint/name RVA or
/// an ordinal, a code import's beside its `jmp` thunk. The import members'
/// `.idata$` sections name no content type, as dlltool writes them.
fn dlltool_import_library(
    machine: u16,
    dll: &str,
    imports: &[(&str, bool, Option<u16>)],
) -> Vec<u8> {
    const IDATA: u32 = 0xC030_0000;
    const IDATA_CNT: u32 = IDATA | 0x40;
    const TEXT: u32 = 0x6030_0020;
    // adrp x16, __imp_<name>; ldr x16, [x16, :lo12:__imp_<name>]; br x16
    let arm64_thunk = [0x9000_0010u32, 0xF940_0210, 0xD61F_0200]
        .map(u32::to_le_bytes)
        .concat();
    let (nb, thunk, thunk_relocs): (u16, &[u8], CoffRelocs) = if machine == 0x8664 {
        (3, &[0xFF, 0x25, 0, 0, 0, 0, 0x90, 0x90], &[(2, 1, 4)])
    } else {
        (2, &arm64_thunk, &[(0, 1, 4), (4, 1, 7)])
    };
    let name = format!("{dll}\0").into_bytes();
    let head = coff_relocatable(
        machine,
        &[
            (
                ".idata$2",
                IDATA_CNT,
                &[0; 20],
                &[(0, 0, nb), (12, 3, nb), (16, 1, nb)],
            ),
            (".idata$5", IDATA_CNT, &[], &[]),
            (".idata$4", IDATA_CNT, &[], &[]),
        ],
        &[
            (".idata$4", 3, 0, 3),
            (".idata$5", 2, 0, 3),
            ("_head_libtest_a", 1, 0, 2),
            ("__libtest_a_iname", 0, 0, 2),
        ],
    );
    let tail = coff_relocatable(
        machine,
        &[
            (".idata$4", IDATA_CNT, &[0; 8], &[]),
            (".idata$5", IDATA_CNT, &[0; 8], &[]),
            (".idata$7", IDATA_CNT, &name, &[]),
        ],
        &[("__libtest_a_iname", 3, 0, 2)],
    );
    let mut members = vec![
        (
            "libtesth.o".to_string(),
            head,
            vec!["_head_libtest_a".to_string()],
        ),
        (
            "libtestt.o".to_string(),
            tail,
            vec!["__libtest_a_iname".to_string()],
        ),
    ];
    // `.idata$5` / `.idata$4` address `.idata$6`, `.idata$7` the head.
    let (hint_name_reloc, head_reloc) = ([(0, 0, nb)], [(0, 2, nb)]);
    for (k, &(symbol, data, ordinal)) in imports.iter().enumerate() {
        let slot = ordinal
            .map_or(0, |n| 1u64 << 63 | u64::from(n))
            .to_le_bytes();
        let by_name: CoffRelocs = if ordinal.is_none() {
            &hint_name_reloc
        } else {
            &[]
        };
        let hint_name = [&[0, 0], symbol.as_bytes(), b"\0"].concat();
        let imp = format!("__imp_{symbol}");
        let mut sections: Vec<CoffSection> = vec![
            (".idata$7", IDATA, &[0; 4], &head_reloc),
            (".idata$5", IDATA, &slot, by_name),
            (".idata$4", IDATA, &slot, by_name),
            (".idata$6", IDATA, &hint_name, &[]),
        ];
        let mut symbols: Vec<CoffSymbol> = vec![
            (".idata$6", 4, 0, 3),
            (&imp, 2, 0, 2),
            ("_head_libtest_a", 0, 0, 2),
        ];
        let mut names = vec![imp.clone()];
        if !data {
            sections.push((".text", TEXT, thunk, thunk_relocs));
            symbols.push((symbol, 5, 0x20, 2));
            names.push(symbol.to_string());
        }
        let object = coff_relocatable(machine, &sections, &symbols);
        members.push((format!("libtests{k:05}.o"), object, names));
    }
    let names: Vec<Vec<&str>> = (members.iter())
        .map(|m| m.2.iter().map(String::as_str).collect())
        .collect();
    let members: Vec<(&str, Vec<u8>, &[&str])> = (members.iter().zip(&names))
        .map(|(m, n)| (m.0.as_str(), m.1.clone(), &n[..]))
        .collect();
    indexed_archive(&members)
}

/// An archive in lib.exe's layout: the two `/` indexes and, for an ARM64X
/// library, `/<ECSYMBOLS>/`, ahead of `members`.
fn lib_archive(members: &[(&str, Vec<u8>)], arm64x: bool) -> Vec<u8> {
    let mut out = b"!<arch>\n".to_vec();
    let mut add = |name: &str, body: &[u8]| {
        let header = format!(
            "{name:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
            0,
            0,
            0,
            644,
            body.len()
        );
        out.extend(header.as_bytes());
        out.extend(body);
        if body.len() % 2 == 1 {
            out.push(b'\n');
        }
    };
    add("/", &[0; 4]);
    add("/", &[0; 8]);
    if arm64x {
        add("/<ECSYMBOLS>/", &[0; 4]);
    }
    for (name, body) in members {
        add(&format!("{name}/"), body);
    }
    out
}

/// An archive whose SysV `/` index lists, for each of `members`, its
/// names, each entry the offset of the member's header (ar(5)).
fn indexed_archive(members: &[(&str, Vec<u8>, &[&str])]) -> Vec<u8> {
    let padded = |n: usize| n + n % 2;
    let names: Vec<(usize, &str)> = (members.iter().enumerate())
        .flat_map(|(i, m)| m.2.iter().map(move |n| (i, *n)))
        .collect();
    let index_len = 4 + 4 * names.len() + names.iter().map(|n| n.1.len() + 1).sum::<usize>();
    let mut at = 8 + 60 + padded(index_len);
    let headers: Vec<usize> = (members.iter())
        .map(|m| {
            let header = at;
            at += 60 + padded(m.1.len());
            header
        })
        .collect();
    let mut index = (names.len() as u32).to_be_bytes().to_vec();
    index.extend(
        names
            .iter()
            .flat_map(|n| (headers[n.0] as u32).to_be_bytes()),
    );
    index.extend(names.iter().flat_map(|n| [n.1.as_bytes(), b"\0"].concat()));
    let mut out = b"!<arch>\n".to_vec();
    let bodies = std::iter::once(("/".to_string(), &index))
        .chain((members.iter()).map(|m| (format!("{}/", m.0), &m.1)));
    for (name, body) in bodies {
        let header = format!(
            "{name:<16}{:<12}{:<6}{:<6}{:<8}{:<10}`\n",
            0,
            0,
            0,
            644,
            body.len()
        );
        out.extend(header.as_bytes());
        out.extend(body);
        if body.len() % 2 == 1 {
            out.push(b'\n');
        }
    }
    out
}

/// A link reads an archive member once the archive's symbol index lists a
/// name the link still needs: a member that is
/// no object fails the link only when a reference reaches it. An archive
/// without an index has every member read.
#[test]
fn an_archive_member_is_read_when_the_link_pulls_it() {
    let dir = tempdir("pe-archive-lazy");
    write_source(
        &dir,
        "pick.c",
        "int pick(void);\nint main(void) { return pick() - 5; }\n",
    );
    write_source(
        &dir,
        "junk.c",
        "int junk(void);\nint main(void) { return junk(); }\n",
    );
    const TEXT: u32 = 0x6030_0020;
    let x64 = [0xB8, 5, 0, 0, 0, 0xC3];
    let pick = coff_object(0x8664, &[(".text", TEXT, &x64)], &[("pick", 1, true)]);
    let junk = b"not an object".to_vec();
    let members = [
        ("pick.obj", pick.clone(), &["pick"][..]),
        ("junk.obj", junk.clone(), &["junk"][..]),
    ];
    std::fs::write(dir.join("indexed.lib"), indexed_archive(&members)).unwrap();
    let plain = [("pick.obj", pick), ("junk.obj", junk)];
    std::fs::write(dir.join("plain.lib"), lib_archive(&plain, false)).unwrap();
    let link = |src: &str, lib: &str| {
        Command::new(badc())
            .args(["--target=windows-x64", src, lib, "-o"])
            .arg(dir.join("a.exe"))
            .current_dir(&dir)
            .output()
            .expect("run badc")
    };
    let out = link("pick.c", "indexed.lib");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    for (src, lib) in [("junk.c", "indexed.lib"), ("pick.c", "plain.lib")] {
        let out = link(src, lib);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains("member `junk.obj`"),
            "{src} {lib}: {err}"
        );
    }
}

/// A driver links against GNU dlltool's import library:
/// a call through the thunk, a dllimport call, a data import and an import
/// by ordinal each import from the DLL the descriptor names, and an import
/// nothing references is not imported.
#[test]
fn a_pe_link_imports_through_a_traditional_import_library() {
    let dir = tempdir("pe-traditional-imports");
    write_source(
        &dir,
        "drv.c",
        "#pragma subsystem(driver)\n#pragma entrypoint(DriverEntry)\n\
         unsigned long DbgPrint(const char *, ...);\n\
         __declspec(dllimport) unsigned long DbgPrintEx(unsigned long, unsigned long, \
         const char *, ...);\n\
         __declspec(dllimport) extern unsigned char KdDebuggerEnabled;\n\
         void ByOrdinal(void);\n\
         long DriverEntry(void *d, void *r) {\n\
         ByOrdinal();\n DbgPrintEx(0, 0, \"x\");\n\
         return (long)DbgPrint(\"%d\", KdDebuggerEnabled);\n}\n",
    );
    let imports = [
        ("DbgPrint", false, None),
        ("DbgPrintEx", false, None),
        ("KdDebuggerEnabled", true, None),
        ("ByOrdinal", false, Some(7)),
        ("Unused", false, None),
    ];
    let mut want: Vec<(String, String)> = ["#7", "DbgPrint", "DbgPrintEx", "KdDebuggerEnabled"]
        .map(|s| ("ntoskrnl.exe".to_string(), s.to_string()))
        .into();
    want.sort();
    for (target, machine) in [("windows-x64", 0x8664), ("windows-arm64", 0xaa64)] {
        let lib = dlltool_import_library(machine, "ntoskrnl.exe", &imports);
        std::fs::write(dir.join("libntoskrnl.a"), lib).unwrap();
        let sys = dir.join(format!("{target}.sys"));
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .args(["drv.c", "libntoskrnl.a", "-o"])
                .arg(&sys)
                .current_dir(&dir),
            &format!("link for {target}"),
        );
        let mut got = pe_imports(&std::fs::read(&sys).unwrap());
        got.sort();
        assert_eq!(got, want, "{target}");
    }
}

/// An archive member the link pulls through a name another pulled member
/// only lists, as the WDK's memset.obj lists `memset_$fo$`, links with the
/// section defining it, which names no content type and no memory flag
/// besides COMDAT: it is placed as read-only data.
#[test]
fn a_pulled_section_without_a_content_type_is_placed() {
    let dir = tempdir("pe-no-content-type");
    write_source(
        &dir,
        "main.c",
        "int fill(void);\nint main(void) { return fill() - 5; }\n",
    );
    const TEXT: u32 = 0x6050_0020;
    let x64 = [0xB8, 5, 0, 0, 0, 0xC3];
    let fill = coff_relocatable(
        0x8664,
        &[(".text$mn", TEXT, &x64, &[])],
        &[("fill", 1, 0x20, 2), ("fill_$fo$", 0, 0, 2)],
    );
    let fo = coff_relocatable(
        0x8664,
        &[("fill_$fo_bdd$", 0x1000, &[7; 48], &[])],
        &[("fill_$fo$", 1, 0, 2)],
    );
    let members = [
        ("fill.obj", fill, &["fill"][..]),
        ("fo.obj", fo, &["fill_$fo$"][..]),
    ];
    std::fs::write(dir.join("fill.lib"), indexed_archive(&members)).unwrap();
    let exe = dir.join("fill.exe");
    run(
        Command::new(badc())
            .args(["--target=windows-x64", "main.c", "fill.lib", "-o"])
            .arg(&exe)
            .current_dir(&dir),
        "link the members",
    );
    let image = std::fs::read(&exe).unwrap();
    assert!(
        image.windows(48).any(|w| w == [7; 48]),
        "the section's bytes"
    );
    if cfg!(all(windows, target_arch = "x86_64")) {
        let status = Command::new(&exe).status().expect("run the image");
        assert_eq!(status.code(), Some(0));
    }
}

/// A PE link takes from an archive the members link.exe gives its machine:
/// of an ARM64X library, whose `pick` exists for arm64, ARM64EC and x64,
/// the arm64 one; and on either machine an `IMAGE_FILE_MACHINE_UNKNOWN`
/// object, which the PE format applies to any machine, here holding data
/// and a `.debug$S` section.
#[test]
fn an_archive_gives_a_pe_link_the_members_for_its_machine() {
    let dir = tempdir("pe-archive-machines");
    write_source(
        &dir,
        "main.c",
        "int pick(void);\nextern const int any_data;\n\
         int main(void) { return pick() + any_data - 47; }\n",
    );
    const TEXT: u32 = 0x6030_0020;
    const RDATA: u32 = 0x4030_0040;
    const DEBUG: u32 = 0x4210_0040;
    let any = coff_object(
        0,
        &[
            (".rdata", RDATA, &42u32.to_le_bytes()),
            (".debug$S", DEBUG, &4u32.to_le_bytes()),
        ],
        &[("any_data", 1, false)],
    );
    // `pick` returns 5 on arm64 and x64, 9 on ARM64EC.
    let arm64 = [0x5280_00A0u32, 0xD65F_03C0].map(u32::to_le_bytes).concat();
    let arm64ec = [0x5280_0120u32, 0xD65F_03C0].map(u32::to_le_bytes).concat();
    let x64 = [0xB8, 5, 0, 0, 0, 0xC3];
    let pick =
        |machine, code: &[u8]| coff_object(machine, &[(".text", TEXT, code)], &[("pick", 1, true)]);
    let arm64x = [
        ("ec.obj", pick(0xA641, &arm64ec)),
        ("x64.obj", pick(0x8664, &x64)),
        ("a64.obj", pick(0xAA64, &arm64)),
        ("any.obj", any.clone()),
    ];
    std::fs::write(dir.join("arm64x.lib"), lib_archive(&arm64x, true)).unwrap();
    let plain = [("x64.obj", pick(0x8664, &x64)), ("any.obj", any)];
    std::fs::write(dir.join("x64.lib"), lib_archive(&plain, false)).unwrap();
    let host = if cfg!(target_arch = "aarch64") {
        "windows-arm64"
    } else {
        "windows-x64"
    };
    for (target, lib, code) in [
        ("windows-arm64", "arm64x.lib", &arm64[..]),
        ("windows-x64", "x64.lib", &x64[..]),
    ] {
        let exe = dir.join(format!("{target}.exe"));
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .args(["main.c", lib, "-o"])
                .arg(&exe)
                .current_dir(&dir),
            &format!("link for {target}"),
        );
        let image = std::fs::read(&exe).unwrap();
        let holds = |code: &[u8]| image.windows(code.len()).any(|w| w == code);
        assert!(
            holds(code) && !holds(&arm64ec),
            "{target}: another member's `pick`"
        );
        if cfg!(windows) && target == host {
            let status = Command::new(&exe).status().expect("run the image");
            assert_eq!(status.code(), Some(0), "{target}");
        }
    }
}

// Build-only (cross-compiles a Windows PE from any host). A
// NATIVE-subsystem driver runs no `_start` CRT stub, so the
// libc-`exit` runtime wrapper is not linked and the image
// imports nothing from msvcrt -- a user-mode `exit` is
// unsatisfiable in kernel mode. A console executable still
// imports it (the stub flushes stdio through libc `exit`).
#[test]
fn native_driver_omits_msvcrt_console_exe_keeps_it() {
    let dir = tempdir("driver-no-msvcrt");
    let mut driver_src = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    driver_src.push("demos");
    driver_src.push("wdm_driver");
    driver_src.push("wdm_driver.c");
    let console = write_source(&dir, "console.c", "int main(void) { return 0; }\n");
    for target in ["windows-x64", "windows-arm64"] {
        let sys = dir.join(format!("wdm-{target}.sys"));
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .arg("-O")
                .arg(&driver_src)
                .arg("-o")
                .arg(&sys)
                .current_dir(&dir),
            "build driver",
        );
        let names = pe_import_dll_names(&std::fs::read(&sys).expect("read .sys"));
        assert!(
            !names.iter().any(|n| n == "msvcrt.dll"),
            "{target}: native driver must not import msvcrt.dll; imports: {names:?}"
        );

        let exe = dir.join(format!("console-{target}.exe"));
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .arg(&console)
                .arg("-o")
                .arg(&exe)
                .current_dir(&dir),
            "build console exe",
        );
        let names = pe_import_dll_names(&std::fs::read(&exe).expect("read .exe"));
        assert!(
            names.iter().any(|n| n == "msvcrt.dll"),
            "{target}: console exe must import msvcrt.dll (libc exit for stdio flush); imports: {names:?}"
        );
    }
}

// `--freestanding` produces an image without the embedded startup
// runtime: the program's own `__c5_entry` is the image entry and none
// of the runtime's startup symbols (`__c5_exit` / `environ`) are
// linked. Cross-compiles to linux-x64 so the test runs on any host
// (it inspects the bytes, it does not exec).
#[test]
fn freestanding_flag_drops_startup_runtime() {
    let dir = tempdir("freestanding-drops-runtime");
    let src = write_source(&dir, "free.c", "int __c5_entry(void) { return 7; }\n");
    let out = dir.join("free");
    run(
        Command::new(badc())
            .arg("--freestanding")
            .arg("--target=linux-x64")
            .arg(&src)
            .arg("-o")
            .arg(&out)
            .current_dir(&dir),
        "freestanding build",
    );
    let bytes = std::fs::read(&out).expect("read freestanding image");
    for sym in ["__c5_exit", "environ", "__c5_getmainargs"] {
        assert!(
            !bytes.windows(sym.len()).any(|w| w == sym.as_bytes()),
            "freestanding image must not link the startup runtime symbol `{sym}`"
        );
    }
    // The ELF entry (e_entry at offset 24) must be non-zero: the writer
    // resolved it to the program's `__c5_entry`, not left it unset.
    let e_entry = u64::from_le_bytes(bytes[24..32].try_into().unwrap());
    assert!(e_entry != 0, "freestanding image entry must be set");
}

// `--freestanding` without a program-defined entry is reported up front
// rather than as a bare undefined-symbol relocation.
#[test]
fn freestanding_without_entry_is_an_error() {
    let dir = tempdir("freestanding-no-entry");
    let src = write_source(&dir, "noentry.c", "int helper(void) { return 1; }\n");
    let out = dir.join("x");
    let result = Command::new(badc())
        .arg("--freestanding")
        .arg("--target=linux-x64")
        .arg(&src)
        .arg("-o")
        .arg(&out)
        .current_dir(&dir)
        .output()
        .expect("run badc");
    assert!(
        !result.status.success(),
        "--freestanding without __c5_entry must fail"
    );
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("__c5_entry") && stderr.contains("freestanding"),
        "diagnostic must name the missing entry; got: {stderr:?}"
    );
}

/// A freestanding program with its own `_start`, which hands the initial
/// stack pointer to `start_c`; the exit status says whether `argc` was
/// found at the stack top, so an entry reached through a call frame
/// shows as a failure when the image runs.
fn freestanding_start_source() -> &'static str {
    "long sys_call3(long nr, long a, long b, long c);\n\
     #if defined(__x86_64__)\n\
     #define SYS_write 1\n\
     #define SYS_exit_group 231\n\
     __asm__(\".text\\n.globl _start\\n_start:\\n  xor %ebp, %ebp\\n  mov %rsp, %rdi\\n\\\n  and $-16, %rsp\\n  call start_c\\n  hlt\\n\"\n\
     \".globl sys_call3\\nsys_call3:\\n  mov %rdi, %rax\\n  mov %rsi, %rdi\\n\\\n  mov %rdx, %rsi\\n  mov %rcx, %rdx\\n  syscall\\n  ret\\n\");\n\
     #else\n\
     #define SYS_write 64\n\
     #define SYS_exit_group 94\n\
     __asm__(\".text\\n.globl _start\\n_start:\\n  mov x29, #0\\n  mov x0, sp\\n\\\n  bl start_c\\n  brk #0\\n\"\n\
     \".globl sys_call3\\nsys_call3:\\n  mov x8, x0\\n  mov x0, x1\\n  mov x1, x2\\n\\\n  mov x2, x3\\n  svc #0\\n  ret\\n\");\n\
     #endif\n\
     static const char msg[] = \"freestanding\\n\";\n\
     static const char *const lines[] = { msg };\n\
     void start_c(long *sp) {\n\
         sys_call3(SYS_write, 1, (long)lines[0], sizeof msg - 1);\n\
         sys_call3(SYS_exit_group, sp[0] == 1 ? 0 : 3, 0, 0);\n\
         for (;;) {}\n\
     }\n"
}

/// The `0x<addr> <name>` line of a link map for a global symbol.
fn map_address(map: &str, name: &str) -> u64 {
    for line in map.lines() {
        let mut f = line.split_whitespace();
        if let (Some(addr), Some(sym), None) = (f.next(), f.next(), f.next())
            && sym == name
            && let Some(hex) = addr.strip_prefix("0x")
        {
            return u64::from_str_radix(hex, 16).expect("map address");
        }
    }
    panic!("`{name}` is not in the link map:\n{map}");
}

// A freestanding Linux image is placed at its link address and enters at
// the program's own `_start`, with no interpreter and no dynamic section,
// so an initramfs can run it as `/init`. Cross-compiled for both Linux
// targets; the bytes are inspected here and the image runs on a matching
// host.
#[test]
fn freestanding_linux_image_is_a_static_executable() {
    const PT_DYNAMIC: u32 = 2;
    const PT_INTERP: u32 = 3;
    const PT_PHDR: u32 = 6;
    for target in ["linux-x64", "linux-aarch64"] {
        let dir = tempdir(&format!("freestanding-static-{target}"));
        let src = write_source(&dir, "start.c", freestanding_start_source());
        let out = dir.join("start");
        let map = dir.join("start.map");
        let link = run(
            Command::new(badc())
                .arg("-q")
                .arg("--freestanding")
                .arg("--entry=_start")
                .arg(format!("--target={target}"))
                .arg(format!("-Map={}", map.display()))
                .arg(&src)
                .arg("-o")
                .arg(&out)
                .current_dir(&dir),
            "freestanding link",
        );
        let stderr = String::from_utf8_lossy(&link.stderr);
        assert!(
            !stderr.contains("freestanding-import"),
            "{target}: nothing is bound, so no import warning is due; got: {stderr:?}"
        );
        let bytes = std::fs::read(&out).expect("read the image");
        let e_type = u16::from_le_bytes([bytes[16], bytes[17]]);
        assert_eq!(e_type, 2, "{target}: ET_EXEC");
        let segments = elf_segments(&bytes);
        for p_type in [PT_PHDR, PT_INTERP, PT_DYNAMIC] {
            assert!(
                !segments.iter().any(|&(t, _)| t == p_type),
                "{target}: program header {p_type} in {segments:?}"
            );
        }
        let names: Vec<String> = elf_sections(&bytes).into_iter().map(|s| s.0).collect();
        for name in [".interp", ".dynsym", ".dynamic", ".got", ".rela.dyn"] {
            assert!(
                !names.iter().any(|n| n == name),
                "{target}: {name} in {names:?}"
            );
        }
        let e_entry = u64::from_le_bytes(bytes[24..32].try_into().unwrap());
        let map_text = std::fs::read_to_string(&map).expect("read the map");
        assert_eq!(e_entry, map_address(&map_text, "_start"), "{target}: entry");
        if target == host_linux_target() {
            let run = Command::new(&out).output().expect("run the image");
            assert_eq!(
                run.status.code(),
                Some(0),
                "{target}: argc at the stack top"
            );
            assert_eq!(String::from_utf8_lossy(&run.stdout), "freestanding\n");
        }
    }
}

// A placed image takes the two-segment form ld and the script engine
// produce: `.text` and `.rodata` share the read-execute load, `.data`
// and `.bss` the read-write one, and the read-write load's address --
// not its file offset -- steps over a page, so the file holds no
// page-sized hole. Padding both boundaries to the file's next page cost
// the initramfs `/init` 136K on aarch64, where its content is 13K.
#[test]
fn a_placed_image_lays_out_two_loads_without_page_padding() {
    const PT_LOAD: u32 = 1;
    const PF_X: u32 = 1;
    const PF_W: u32 = 2;
    for (target, max_page) in [("linux-x64", 0x1000usize), ("linux-aarch64", 0x1_0000)] {
        let dir = tempdir(&format!("placed-layout-{target}"));
        let src = write_source(&dir, "start.c", freestanding_start_source());
        let out = dir.join("start");
        run(
            Command::new(badc())
                .arg("-q")
                .arg("--freestanding")
                .arg("--entry=_start")
                .arg(format!("--target={target}"))
                .arg(&src)
                .arg("-o")
                .arg(&out)
                .current_dir(&dir),
            "placed link",
        );
        let bytes = std::fs::read(&out).expect("read the image");
        let loads: Vec<(u32, u32, usize, usize)> = elf_segment_ranges(&bytes)
            .into_iter()
            .filter(|&(t, ..)| t == PT_LOAD)
            .collect();
        assert_eq!(
            loads.len(),
            2,
            "{target}: a read-execute and a read-write load, got {loads:?}"
        );
        for &(_, flags, ..) in &loads {
            assert!(
                (flags & (PF_W | PF_X)) != (PF_W | PF_X),
                "{target}: no load is both writable and executable, got {flags:#x}"
            );
        }
        let (rx, rw) = (loads[0], loads[1]);
        assert_eq!(rx.1 & PF_X, PF_X, "{target}: the first load is executable");
        assert_eq!(rw.1 & PF_W, PF_W, "{target}: the second load is writable");
        assert!(
            rw.2 < rx.2 + rx.3 + max_page,
            "{target}: the read-write load follows the read-execute one in the file, \
             not on its next page: {loads:?}"
        );
        // 8K covers the non-loaded tail: the file-tail rounding,
        // `.comment`, `.shstrtab` and the section headers.
        assert!(
            bytes.len() < rx.3 + rw.3 + 8 * 1024,
            "{target}: the file is {} bytes for {} bytes of loaded content",
            bytes.len(),
            rx.3 + rw.3
        );
    }
}

/// A freestanding x86-64 program over a switch dispatch, a computed-goto
/// table and indexed arrays, one of them defined by a second unit; the
/// exit status counts the wrong results.
const ABS_FORMS_MAIN: &str = r#"
long sys_call3(long nr, long a, long b, long c);
__asm__(".text
.globl _start
_start:
  xor %ebp, %ebp
  and $-16, %rsp
"
        "  call start_c
  hlt
"
        ".globl sys_call3
sys_call3:
  mov %rdi, %rax
  mov %rsi, %rdi
"
        "  mov %rdx, %rsi
  mov %rcx, %rdx
  syscall
  ret
");
extern const int squares[];
static long acc[8];
static unsigned char seen[8];
__attribute__((noinline)) static int pick(int x) {
    switch (x) {
    case 0: return 10; case 1: return 11; case 2: return 12; case 3: return 13;
    case 4: return 14; case 5: return 15; case 6: return 16; case 7: return 17;
    default: return -1;
    }
}
__attribute__((noinline)) static int hop(unsigned i) {
    static const void *const t[] = { &&a, &&b, &&c, &&d };
    goto *t[i & 3];
a: return 1;
b: return 2;
c: return 3;
d: return 4;
}
void start_c(void) {
    long bad = 0;
    for (int i = 0; i < 8; i++) {
        acc[i] = pick(i) + hop(i) + squares[i];
        seen[i] = 1;
    }
    for (int i = 0; i < 8; i++)
        if (!seen[i] || acc[i] != 10 + i + (i & 3) + 1 + i * i)
            bad++;
    sys_call3(231, bad, 0, 0);
    for (;;) {}
}
"#;

// `-fno-pic` and the kernel code model compile for a static link, so a
// switch table, a label table and an indexed object are addressed by their
// link-time address (`R_X86_64_32S`). A placed image, freestanding or a
// hosted `-no-pie` one, resolves the field and runs; a position-independent
// image has no load-time form for it, and the hosted link refuses it,
// while the default `-c` object of the same unit keeps linking there.
#[test]
fn static_link_objects_address_tables_absolutely() {
    const PT_INTERP: u32 = 3;
    let dir = tempdir("static-link-absolute");
    let main = write_source(&dir, "main.c", ABS_FORMS_MAIN);
    let sq = write_source(
        &dir,
        "sq.c",
        "const int squares[8] = {0, 1, 4, 9, 16, 25, 36, 49};
",
    );
    let compile = |flags: &[&str], src: &Path, obj: &Path| {
        run(
            Command::new(badc())
                .args(["-q", "--target=linux-x64", "-O", "-c"])
                .args(flags)
                .arg(src)
                .arg("-o")
                .arg(obj),
            "compile",
        );
    };
    for (tag, flag) in [("nopic", "-fno-pic"), ("kernel", "-mcmodel=kernel")] {
        let objs = [
            dir.join(format!("main-{tag}.o")),
            dir.join(format!("sq-{tag}.o")),
        ];
        compile(&[flag], &main, &objs[0]);
        compile(&[flag], &sq, &objs[1]);
        let exe = dir.join(format!("placed-{tag}"));
        run(
            Command::new(badc())
                .args([
                    "-q",
                    "--freestanding",
                    "--entry=_start",
                    "--target=linux-x64",
                ])
                .args(&objs)
                .arg("-o")
                .arg(&exe),
            "placed link",
        );
        if host_linux_target() == "linux-x64" {
            let out = Command::new(&exe).output().expect("run the image");
            assert_eq!(out.status.code(), Some(0), "{tag}: wrong results");
        }
    }

    let hosted = write_source(
        &dir,
        "hosted.c",
        "#include <stdio.h>
         static const char *const names[] = {\"zero\", \"one\", \"two\", \"three\"};
         static int hits[4];
         int main(int argc, char **argv) {
         	(void)argv;
         	hits[argc & 3]++;
         	puts(names[argc & 3]);
         	switch (argc) {
         	case 1: return hits[1] - 1; case 2: return 3; case 3: return 4; case 4: return 5;
         	case 5: return 6; case 6: return 7; case 7: return 8; case 8: return 9;
         	default: return 99;
         	}
         }
",
    );
    let link = |flags: &[&str], obj: &Path, exe: &Path| {
        Command::new(badc())
            .args(["-q", "--target=linux-x64"])
            .args(flags)
            .arg(obj)
            .arg("-o")
            .arg(exe)
            .output()
            .expect("run badc")
    };
    let nopic = dir.join("hosted-nopic.o");
    compile(&["-fno-pic"], &hosted, &nopic);
    let refused = link(&[], &nopic, &dir.join("hosted-nopic"));
    let stderr = String::from_utf8_lossy(&refused.stderr);
    assert!(
        !refused.status.success()
            && stderr.contains("R_X86_64_32S")
            && stderr.contains("position-independent executable"),
        "the hosted link must refuse the absolute field; got: {stderr:?}"
    );
    let placed = dir.join("hosted-nopic-placed");
    let linked = link(&["-no-pie"], &nopic, &placed);
    assert!(
        linked.status.success(),
        "a -no-pie link places the image, where the field resolves: {}",
        String::from_utf8_lossy(&linked.stderr)
    );
    let bytes = std::fs::read(&placed).expect("read the image");
    assert_eq!(u16::from_le_bytes([bytes[16], bytes[17]]), 2, "ET_EXEC");
    assert!(
        elf_segments(&bytes).iter().any(|&(t, _)| t == PT_INTERP),
        "the placed image keeps the loader tables"
    );
    if host_linux_target() == "linux-x64" {
        for (args, status, line) in [(&[][..], 0, "one\n"), (&["a", "b"][..], 4, "three\n")] {
            let out = Command::new(&placed).args(args).output().expect("run");
            assert_eq!(out.status.code(), Some(status), "-no-pie dispatch {args:?}");
            assert_eq!(String::from_utf8_lossy(&out.stdout), line, "{args:?}");
        }
    }
    let default = dir.join("hosted.o");
    compile(&[], &hosted, &default);
    let exe = dir.join("hosted");
    let linked = link(&[], &default, &exe);
    assert!(
        linked.status.success(),
        "the default object links hosted: {}",
        String::from_utf8_lossy(&linked.stderr)
    );
    if host_linux_target() == "linux-x64" {
        let out = Command::new(&exe).output().expect("run the image");
        assert_eq!(out.status.code(), Some(0), "the hosted dispatch");
    }
}

// A placed image resolves every address at link time, so the sources a
// placed link compiles take the code of a `-fno-pic -c` object: the one-step
// freestanding image is the image of that object, byte for byte, and not the
// image of the default `-c` object. A hosted `-no-pie` image built the same
// way runs.
#[test]
fn a_placed_link_compiles_its_sources_as_a_static_links_objects() {
    let dir = tempdir("placed-sources");
    let src = write_source(
        &dir,
        "u.c",
        "static const char *const names[] = {\"zero\", \"one\", \"two\", \"three\"};\n\
         static int hits[4];\n\
         __attribute__((noinline)) static int pick(int x) {\n\
           switch (x) {\n\
           case 0: return 10; case 1: return 11; case 2: return 12; case 3: return 13;\n\
           case 4: return 14; case 5: return 15; case 6: return 16; case 7: return 17;\n\
           default: return -1;\n\
           }\n\
         }\n\
         int start_c(int argc) { hits[argc & 3]++; return pick(argc) + names[argc & 3][0] + hits[1]; }\n",
    );
    let badc_run = |args: &[&str], out: &Path| {
        run(
            Command::new(badc()).arg("-q").args(args).arg("-o").arg(out),
            "badc",
        );
        std::fs::read(out).expect("read the output")
    };
    for target in ["--target=linux-x64", "--target=linux-aarch64"] {
        let placed = [target, "--freestanding", "--entry=start_c"];
        let one = badc_run(
            &[&placed[..], &["-O", src.to_str().unwrap()]].concat(),
            &dir.join("one"),
        );
        let obj = dir.join("u.o");
        let obj_path = obj.to_str().unwrap();
        badc_run(
            &[target, "-O", "-fno-pic", "-c", src.to_str().unwrap()],
            &obj,
        );
        let two = badc_run(&[&placed[..], &[obj_path]].concat(), &dir.join("two"));
        assert!(
            one == two,
            "{target}: the one-step image is the -fno-pic object's"
        );
        badc_run(&[target, "-O", "-c", src.to_str().unwrap()], &obj);
        let pic = badc_run(&[&placed[..], &[obj_path]].concat(), &dir.join("pic"));
        assert!(
            one != pic,
            "{target}: the default -c object is laid out for a PIE"
        );
    }
    if !host_linux_target().is_empty() {
        let main = write_source(
            &dir,
            "m.c",
            "int start_c(int argc);\nint main(int argc, char **argv) { (void)argv; return start_c(argc) - 'o' - 11 - 1; }\n",
        );
        let exe = dir.join("hosted");
        badc_run(
            &[
                "-O",
                "-no-pie",
                main.to_str().unwrap(),
                src.to_str().unwrap(),
            ],
            &exe,
        );
        let out = Command::new(&exe).output().expect("run the image");
        assert_eq!(out.status.code(), Some(0), "the -no-pie image computes 0");
    }
}

// gcc's spellings for the linker's own arguments reach the link: a map
// named through `-Wl,` is written, an operand split across `-Xlinker`
// groups binds, and an option the link does not implement is named.
#[test]
fn linker_arguments_pass_through_wl_and_xlinker() {
    let dir = tempdir("wl-args");
    let src = write_source(&dir, "m.c", "int main(void) { return 0; }\n");
    let map = dir.join("m.map");
    run(
        Command::new(badc())
            .args(["-q", "--target=linux-x64"])
            .arg(format!("-Wl,-Map,{}", map.display()))
            .args(["-Xlinker", "-z", "-Xlinker", "now", "-Wl,-O1,--as-needed"])
            .arg(&src)
            .arg("-o")
            .arg(dir.join("m")),
        "link",
    );
    let text = std::fs::read_to_string(&map).expect("the map is written");
    assert!(text.contains(".text"), "{text}");
    let out = Command::new(badc())
        .args(["-q", "--target=linux-x64", "-Wl,-rpath,/opt/lib"])
        .arg(&src)
        .arg("-o")
        .arg(dir.join("m"))
        .output()
        .expect("run badc");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && err.contains("unsupported linker option `-rpath`"),
        "{err}"
    );
}

// A script link writes `ET_EXEC`; `-pie` makes it the
// position-independent `ET_DYN` form.
#[test]
fn a_script_link_takes_the_executable_form_the_flags_pick() {
    let dir = tempdir("script-link-pie");
    let src = write_source(
        &dir,
        "m.c",
        "int counter = 3;\nint *p = &counter;\nint _start(void) { return *p; }\n",
    );
    let script = write_source(
        &dir,
        "t.lds",
        "ENTRY(_start) SECTIONS { . = 0x400000; .text : { *(.text*) } .data : { *(.data*) } }\n",
    );
    let obj = dir.join("m.o");
    run(
        Command::new(badc())
            .args(["-q", "--target=linux-x64", "-c"])
            .arg(&src)
            .arg("-o")
            .arg(&obj),
        "compile",
    );
    for (flag, e_type) in [(None, 2u16), (Some("-pie"), 3), (Some("-no-pie"), 2)] {
        let out = dir.join("out");
        run(
            Command::new(badc())
                .args(["-q", "--target=linux-x64"])
                .args(flag)
                .arg("-T")
                .arg(&script)
                .arg(&obj)
                .arg("-o")
                .arg(&out),
            "script link",
        );
        let bytes = std::fs::read(&out).expect("read the image");
        assert_eq!(
            u16::from_le_bytes([bytes[16], bytes[17]]),
            e_type,
            "{flag:?}"
        );
    }
}

/// `(p_type, p_flags, p_align)` of an ELF64 image's program headers.
fn elf_segment_aligns(bytes: &[u8]) -> Vec<(u32, u32, u64)> {
    let rd = |o: usize, n: usize| {
        let mut v = [0u8; 8];
        v[..n].copy_from_slice(&bytes[o..o + n]);
        u64::from_le_bytes(v)
    };
    let (phoff, phent, phnum) = (rd(0x20, 8) as usize, rd(0x36, 2) as usize, rd(0x38, 2));
    (0..phnum as usize)
        .map(|i| phoff + i * phent)
        .map(|ph| (rd(ph, 4) as u32, rd(ph + 4, 4) as u32, rd(ph + 48, 8)))
        .collect()
}

// The link without -T implements the link options another linker's users
// pass: a build-id note, DT_RELR packing, the page size, `-S`, an
// executable stack. The image runs where the host can run it, and two links
// of one input carry one build id.
#[test]
fn hosted_link_options_shape_the_image() {
    let dir = tempdir("hosted-link-options");
    let src = write_source(
        &dir,
        "m.c",
        "static int a = 1, b = 2, c = 3;\n\
         int *table[] = { &a, &b, &c, &a, &b };\n\
         int main(void) { return *table[0] + *table[1] + *table[2] + *table[4] - 8; }\n",
    );
    let opts = [
        "-g",
        "-Wl,--build-id",
        "-Wl,-z,pack-relative-relocs",
        "-Wl,-z,max-page-size=0x10000",
        "-Wl,-z,execstack",
        "-Wl,-S",
    ];
    for target in ["linux-x64", "linux-aarch64"] {
        let link = |name: &str| {
            let exe = dir.join(format!("{target}-{name}"));
            run(
                Command::new(badc())
                    .args(["-q", &format!("--target={target}")])
                    .args(opts)
                    .arg(&src)
                    .arg("-o")
                    .arg(&exe),
                "link",
            );
            std::fs::read(&exe).expect("read the image")
        };
        let bytes = link("a");
        assert_eq!(bytes, link("b"), "{target}: one input, one image");
        let sections = elf_sections(&bytes);
        let has = |name: &str, sh_type: u32| sections.iter().any(|s| s.0 == name && s.1 == sh_type);
        assert!(
            has(".note.gnu.build-id", 7) && has(".relr.dyn", 19),
            "{sections:?}"
        );
        assert!(
            !sections.iter().any(|s| s.0.starts_with(".debug")),
            "{target}: -S"
        );
        let segments = elf_segment_aligns(&bytes);
        assert!(segments.iter().any(|s| s.0 == 4), "{target}: PT_NOTE");
        assert!(
            segments.iter().any(|s| s.0 == 0x6474_e551 && s.1 & 1 != 0),
            "{target}: an executable PT_GNU_STACK"
        );
        assert!(
            segments.iter().filter(|s| s.0 == 1).all(|s| s.2 == 0x10000),
            "{target}: {segments:?}"
        );
        if target == host_linux_target() {
            let out = Command::new(dir.join(format!("{target}-a")))
                .output()
                .expect("run the image");
            assert_eq!(
                out.status.code(),
                Some(0),
                "{target}: the table reads 1 2 3 2"
            );
        }
    }
}

// A link option badc does not implement is refused by name, never taken
// and dropped: without -T the options only the script engine has, with -T
// the ones it lacks; an ELF option on another format; a `-z` keyword no
// badc link implements. What a link has by construction passes.
#[test]
fn link_options_badc_does_not_implement_are_refused_by_name() {
    let dir = tempdir("link-option-refusals");
    let src = write_source(&dir, "m.c", "int main(void) { return 0; }\n");
    let obj = dir.join("m.o");
    run(
        Command::new(badc())
            .args(["-q", "--target=linux-x64", "-c"])
            .arg(&src)
            .arg("-o")
            .arg(&obj),
        "compile",
    );
    let script = write_source(
        &dir,
        "t.lds",
        "ENTRY(main) SECTIONS { . = 0x400000; .text : { *(.text*) } .data : { *(.data*) } }\n",
    );
    let link = |target: &str, script_link: bool, opts: &[&str]| {
        let mut cmd = Command::new(badc());
        cmd.args(["-q", &format!("--target={target}")]).args(opts);
        if script_link {
            cmd.arg("-T").arg(&script).arg(&obj);
        } else {
            cmd.arg(&src);
        }
        cmd.arg("-o")
            .arg(dir.join("out"))
            .output()
            .expect("run badc")
    };
    let hosted: &[(&[&str], &str)] = &[
        (&["-Wl,-z,norelro"], "`-z norelro`"),
        (&["-Wl,-z,lazy"], "`-z lazy`"),
        (&["-Wl,-z,muldefs"], "`-z muldefs`"),
        (&["-Wl,-z,undefs"], "`-z undefs`"),
        (&["-Wl,-z,separate-code"], "`-z separate-code`"),
        (&["-Wl,-z,nodelete"], "`-z nodelete`"),
        (&["-Wl,--orphan-handling=warn"], "`--orphan-handling`"),
        (
            &["-Wl,--fix-cortex-a53-843419"],
            "`--fix-cortex-a53-843419`",
        ),
    ];
    for (opts, name) in hosted {
        let out = link("linux-x64", false, opts);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success()
                && err.contains(&format!("{name} is not supported by a link without -T")),
            "{opts:?}: {err}"
        );
    }
    let scripted: &[(&[&str], &str)] = &[
        (&["-Wl,-z,relro"], "`-z relro`"),
        (&["-Wl,-z,undefs"], "`-z undefs`"),
        (&["--export-all"], "`--export-all / --export-data`"),
        (&["-lm"], "`-l`"),
        (
            &["-Wl,--fix-cortex-a53-843419"],
            "`--fix-cortex-a53-843419`",
        ),
    ];
    for (opts, name) in scripted {
        let out = link("linux-x64", true, opts);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains(&format!("{name} is not supported by a -T link")),
            "{opts:?}: {err}"
        );
    }
    let out = link("macos-aarch64", false, &["-Wl,--build-id"]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(err.contains("it shapes an ELF image"), "{err}");
    for opts in [
        &["-Wl,-z,relro,-z,now,-z,text,-z,notext,-z,noexecstack"][..],
        &["-Wl,-Bsymbolic,--no-warn-rwx-segments,--fatal-warnings,--no-undefined"],
        &["-Wl,-X,--discard-none,--warn-execstack,--no-warn-execstack"],
    ] {
        let out = link("linux-x64", false, opts);
        assert!(
            out.status.success(),
            "{opts:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }
    for (opts, exec_stack) in [
        (&["-Wl,-z,norelro,-z,now,-z,execstack"][..], true),
        (&["-Wl,-z,text"], false),
    ] {
        let out = link("linux-x64", true, opts);
        assert!(
            out.status.success(),
            "{opts:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let bytes = std::fs::read(dir.join("out")).expect("read the image");
        let stack = elf_segment_aligns(&bytes)
            .into_iter()
            .find(|s| s.0 == 0x6474_e551);
        assert_eq!(stack.map(|s| s.1 & 1 != 0), Some(exec_stack), "{opts:?}");
    }
}

// `--no-undefined` (`-z defs`) holds a shared library to the definitions
// its link can see, as an executable always is; `-z undefs` lifts it. A
// -T link reports a dynamic relocation into read-only memory under `-z
// text`, and an executable stack under `-z execstack`.
#[test]
fn undefined_references_and_text_relocations_follow_the_z_keywords() {
    let dir = tempdir("z-defs-text");
    let lib = write_source(
        &dir,
        "u.c",
        "int ext(void);\nint f(void) { return ext(); }\n",
    );
    let shared = |opts: &[&str]| {
        Command::new(badc())
            .args(["-q", "--target=linux-x64", "-shared"])
            .args(opts)
            .arg(&lib)
            .arg("-o")
            .arg(dir.join("libu.so"))
            .output()
            .expect("run badc")
    };
    for opts in [&["-Wl,--no-undefined"][..], &["-Wl,-z,defs"]] {
        let out = shared(opts);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains("undefined reference to `ext`"),
            "{err}"
        );
    }
    for opts in [&[][..], &["-Wl,-z,defs,-z,undefs"]] {
        assert!(shared(opts).status.success(), "{opts:?}");
    }
    let asm = write_source(
        &dir,
        "t.s",
        ".globl _start\n_start:\n\tmovabs $v, %rax\n\tret\n.data\nv:\n\t.quad 0\n",
    );
    let script = write_source(
        &dir,
        "t.lds",
        "ENTRY(_start) SECTIONS { . = 0x400000; .text : { *(.text*) } .data : { *(.data*) } }\n",
    );
    let obj = dir.join("t.o");
    run(
        Command::new(badc())
            .args(["-q", "--target=linux-x64", "-c"])
            .arg(&asm)
            .arg("-o")
            .arg(&obj),
        "assemble",
    );
    let script_link = |opts: &[&str]| {
        Command::new(badc())
            .args(["-q", "--target=linux-x64", "-pie"])
            .args(opts)
            .arg("-T")
            .arg(&script)
            .arg(&obj)
            .arg("-o")
            .arg(dir.join("t"))
            .output()
            .expect("run badc")
    };
    assert!(script_link(&[]).status.success(), "DT_TEXTREL by default");
    let out = script_link(&["-Wl,-z,text"]);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && err.contains("read-only segment has dynamic relocations"),
        "{err}"
    );
}

/// The executable-stack rule in each link: an input whose `.note.GNU-stack` is
/// executable makes the stack executable and is named in a warning; `-z
/// noexecstack` overrides it, `-z execstack` forces the stack (the last of
/// the two holds), `--no-warn-execstack` withholds the warning and
/// `--warn-execstack` extends it to `-z execstack`.
#[test]
fn an_executable_stack_note_follows_gnu_lds_rule_in_every_link() {
    let dir = tempdir("execstack-rule");
    let compile = |name: &str, body: &str| {
        let src = write_source(&dir, name, body);
        let obj = dir.join(name.replace(".c", ".o"));
        run(
            Command::new(badc())
                .args(["-q", "--target=linux-x64", "-c"])
                .arg(&src)
                .arg("-o")
                .arg(&obj),
            "compile",
        );
        obj
    };
    let m = compile("m.c", "int f(void);\nint main(void) { return f() - 1; }\n");
    let x = compile(
        "x.c",
        "__asm__(\".section .note.GNU-stack,\\\"x\\\",@progbits\\n.text\");\n\
         int f(void) { return 1; }\n",
    );
    let p = compile("p.c", "int f(void) { return 1; }\n");
    let script = write_source(
        &dir,
        "t.lds",
        "ENTRY(main) SECTIONS { . = 0x400000; .text : { *(.text*) } .data : { *(.data*) } }\n",
    );
    let image = dir.join("out");
    // One link of `objs` under `ld_opts` (spelled as GNU ld takes them).
    let link = |kind: &str, objs: &[&PathBuf], ld_opts: &[&str]| {
        let mut cmd = Command::new(badc());
        if kind == "--ld" {
            cmd.args(["--ld", "-m", "elf_x86_64", "-e", "main"])
                .args(ld_opts);
        } else {
            cmd.arg("--target=linux-x64");
            if !ld_opts.is_empty() {
                cmd.arg(format!("-Wl,{}", ld_opts.join(",")));
            }
            if kind == "-T" {
                cmd.arg("-T").arg(&script);
            }
        }
        let _ = std::fs::remove_file(&image);
        let out = cmd
            .args(objs)
            .arg("-o")
            .arg(&image)
            .output()
            .expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(out.status.success(), "{kind} {ld_opts:?}: {err}");
        let flags = gnu_stack_flags(&std::fs::read(&image).expect("read the image"));
        (flags.expect("PT_GNU_STACK") & 1 != 0, err)
    };
    let by_input = "x.o: requires executable stack";
    let by_option = "enabling an executable stack because of -z execstack";
    for kind in ["hosted", "-T", "--ld"] {
        for (objs, ld_opts, rwx, warning) in [
            (&[&m, &p][..], &[][..], false, None),
            (&[&m, &x], &[], true, Some(by_input)),
            (&[&m, &x], &["-z", "noexecstack"], false, None),
            (&[&m, &x], &["--no-warn-execstack"], true, None),
            (&[&m, &p], &["-z", "execstack"], true, None),
            (
                &[&m, &p],
                &["-z", "execstack", "--warn-execstack"],
                true,
                Some(by_option),
            ),
            (
                &[&m, &x],
                &["-z", "noexecstack", "-z", "execstack"],
                true,
                None,
            ),
        ] {
            let (stack_x, err) = link(kind, objs, ld_opts);
            assert_eq!(stack_x, rwx, "{kind} {ld_opts:?}: {err}");
            match warning {
                Some(w) => assert!(err.contains(w), "{kind} {ld_opts:?}: {err}"),
                None => assert!(
                    !err.contains("executable stack"),
                    "{kind} {ld_opts:?}: {err}"
                ),
            }
        }
    }
}

/// The descriptor of an ELF64 image's build-id note.
fn build_id_desc(bytes: &[u8]) -> Option<Vec<u8>> {
    let note = elf_section_spans(bytes)
        .into_iter()
        .find(|s| s.0 == ".note.gnu.build-id")?;
    let off = note.3;
    let len = u32::from_le_bytes(bytes[off + 4..off + 8].try_into().unwrap()) as usize;
    Some(bytes[off + 16..off + 16 + len].to_vec())
}

/// `--build-id` writes GNU ld's 20-byte SHA-1 bare and as `sha1`, the
/// same for lld's `tree`, and lld's 8-byte XXH3 for `fast`, in the link
/// without -T, the -T link and the `--ld` persona. The same link writes
/// the same id, and `tree` writes `sha1`'s image.
#[test]
fn build_id_styles_take_their_lengths_in_every_link() {
    let dir = tempdir("build-id-styles");
    let src = write_source(&dir, "m.c", "int main(void) { return 0; }\n");
    let obj = dir.join("m.o");
    run(
        Command::new(badc())
            .args(["-q", "--target=linux-x64", "-c"])
            .arg(&src)
            .arg("-o")
            .arg(&obj),
        "compile",
    );
    let script = write_source(
        &dir,
        "t.lds",
        "ENTRY(main) SECTIONS { . = 0x400000; .text : { *(.text*) } .data : { *(.data*) } }\n",
    );
    let link = |kind: &str, opt: &str, out: &str| -> Vec<u8> {
        let mut cmd = Command::new(badc());
        if kind == "--ld" {
            cmd.args(["--ld", "-m", "elf_x86_64", "-e", "main", opt]);
        } else {
            cmd.args(["-q", "--target=linux-x64"])
                .arg(format!("-Wl,{opt}"));
            if kind == "-T" {
                cmd.arg("-T").arg(&script);
            }
        }
        let image = dir.join(out);
        run(
            cmd.arg(&obj).arg("-o").arg(&image),
            &format!("{kind} {opt}"),
        );
        std::fs::read(&image).expect("read the image")
    };
    for kind in ["hosted", "-T", "--ld"] {
        for (opt, len) in [
            ("--build-id", 20),
            ("--build-id=sha1", 20),
            ("--build-id=tree", 20),
            ("--build-id=fast", 8),
        ] {
            let one = link(kind, opt, "one");
            assert_eq!(
                one,
                link(kind, opt, "two"),
                "{kind} {opt}: an identical link"
            );
            let desc = build_id_desc(&one).unwrap_or_else(|| panic!("{kind} {opt}: no note"));
            assert_eq!(desc.len(), len, "{kind} {opt}");
            assert!(desc.iter().any(|&b| b != 0), "{kind} {opt}: an id");
        }
        let tree = link(kind, "--build-id=tree", "tree");
        assert_eq!(
            tree,
            link(kind, "--build-id=sha1", "sha1"),
            "{kind}: tree is sha1"
        );
        let none = link(kind, "--build-id=none", "none");
        assert!(build_id_desc(&none).is_none(), "{kind}: no note");
    }
    let out = Command::new(badc())
        .args(["-q", "--target=linux-x64", "-Wl,--build-id=md5"])
        .arg(&obj)
        .arg("-o")
        .arg(dir.join("md5"))
        .output()
        .expect("run badc");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && err.contains("(sha1, tree, fast, none)"),
        "{err}"
    );
}

/// A link's warnings follow `-w`, which withholds them, and not `-q`, which
/// quiets the `info:` lines only; `--fatal-warnings` makes one fail the
/// link. The same holds for the link without -T and the -T link.
#[test]
fn a_links_warnings_follow_dash_w_and_not_dash_q() {
    let dir = tempdir("link-warnings-quiet");
    let compile = |name: &str, body: &str| {
        let src = write_source(&dir, name, body);
        let obj = dir.join(name.replace(".c", ".o"));
        run(
            Command::new(badc())
                .args(["-q", "--target=linux-x64", "-c"])
                .arg(&src)
                .arg("-o")
                .arg(&obj),
            "compile",
        );
        obj
    };
    let m = compile("m.c", "int f(void);\nint main(void) { return f() - 1; }\n");
    let x = compile(
        "x.c",
        "__asm__(\".section .note.GNU-stack,\\\"x\\\",@progbits\\n.text\");\n\
         int f(void) { return 1; }\n",
    );
    let script = write_source(
        &dir,
        "t.lds",
        "ENTRY(main) SECTIONS { . = 0x400000; .text : { *(.text*) } .data : { *(.data*) } }\n",
    );
    for script_link in [false, true] {
        for (opts, warns, links) in [
            (&["-q"][..], true, true),
            (&["-w"], false, true),
            (&["-q", "-w"], false, true),
            (&["-q", "-Wl,--fatal-warnings"], true, false),
        ] {
            let mut cmd = Command::new(badc());
            cmd.arg("--target=linux-x64").args(opts);
            if script_link {
                cmd.arg("-T").arg(&script);
            }
            let out = cmd
                .args([&m, &x])
                .arg("-o")
                .arg(dir.join("out"))
                .output()
                .expect("run badc");
            let err = String::from_utf8_lossy(&out.stderr);
            let what = format!("-T {script_link} {opts:?}: {err}");
            assert_eq!(err.contains("requires executable stack"), warns, "{what}");
            assert_eq!(out.status.success(), links, "{what}");
        }
    }
}

/// One table answers the `-z` keywords for the `--ld` persona and for the
/// driver's -T link, so a keyword cannot be taken by one and refused by
/// the other; a refusal names the keyword. A relocatable link takes every
/// keyword.
#[test]
fn the_ld_persona_and_the_script_link_answer_every_z_keyword_alike() {
    let dir = tempdir("z-keywords-alike");
    let src = write_source(&dir, "m.c", "int main(void) { return 0; }\n");
    let obj = dir.join("m.o");
    run(
        Command::new(badc())
            .args(["-q", "--target=linux-x64", "-c"])
            .arg(&src)
            .arg("-o")
            .arg(&obj),
        "compile",
    );
    let script = write_source(
        &dir,
        "t.lds",
        "ENTRY(main) SECTIONS { . = 0x400000; .text : { *(.text*) } .data : { *(.data*) } }\n",
    );
    let refused = ["relro", "undefs", "separate-code"];
    for kw in [
        "execstack",
        "noexecstack",
        "relro",
        "norelro",
        "now",
        "lazy",
        "text",
        "notext",
        "defs",
        "undefs",
        "muldefs",
        "pack-relative-relocs",
        "nopack-relative-relocs",
        "separate-code",
        "noseparate-code",
        "max-page-size=0x1000",
        "common-page-size=0x1000",
        "nodefaultlib",
        "nodelete",
        "nodlopen",
        "nodump",
        "origin",
        "global",
        "initfirst",
        "interpose",
        "loadfltr",
    ] {
        let persona = Command::new(badc())
            .args(["--ld", "-m", "elf_x86_64", "-T"])
            .arg(&script)
            .arg(&obj)
            .args(["-z", kw, "-o"])
            .arg(dir.join("persona"))
            .output()
            .expect("run badc --ld");
        let driver = Command::new(badc())
            .args(["-q", "--target=linux-x64", &format!("-Wl,-z,{kw}"), "-T"])
            .arg(&script)
            .arg(&obj)
            .arg("-o")
            .arg(dir.join("driver"))
            .output()
            .expect("run badc");
        let named = format!("-z {}", kw.split('=').next().unwrap_or(kw));
        for (front, out) in [("--ld", &persona), ("-T", &driver)] {
            let err = String::from_utf8_lossy(&out.stderr);
            let taken = !refused.contains(&kw);
            assert_eq!(out.status.success(), taken, "{front} -z {kw}: {err}");
            assert!(taken || err.contains(&named), "{front} -z {kw}: {err}");
        }
        let relocatable = Command::new(badc())
            .args(["--ld", "-r", "-z", kw])
            .arg(&obj)
            .arg("-o")
            .arg(dir.join("r.o"))
            .output()
            .expect("run badc --ld -r");
        assert!(
            relocatable.status.success(),
            "-r -z {kw}: {}",
            String::from_utf8_lossy(&relocatable.stderr)
        );
    }
}

/// The `--ld` persona's options besides `-z`, each implemented or refused
/// by name: `--no-dynamic-linker` withdraws an interpreter
/// asked for before it, `-Bsymbolic-functions` records no `DT_SYMBOLIC`,
/// `-x` drops every local symbol of the inputs where `-X` drops only the
/// temporaries, `--as-needed` withholds the dependency record of a library
/// nothing binds to (a script's `AS_NEEDED` span leaves it as it found
/// it), and `--add-needed` and an x86-64 `--fix-cortex-a53-843419` are
/// refused.
#[test]
fn the_ld_personas_other_options_take_effect_or_are_refused() {
    let dir = tempdir("ld-persona-options");
    let src = write_source(
        &dir,
        "m.c",
        "static int helper(int x) { return x + 1; }\nint main(void) { return helper(-1); }\n",
    );
    let m = dir.join("m.o");
    run(
        Command::new(badc())
            .args(["-q", "--target=linux-x64", "-c"])
            .arg(&src)
            .arg("-o")
            .arg(&m),
        "compile",
    );
    for lib in ["u", "w"] {
        let src = write_source(
            &dir,
            &format!("{lib}.c"),
            "int unused(void) { return 1; }\n",
        );
        run(
            Command::new(badc())
                .args(["-q", "--target=linux-x64", "-shared"])
                .arg(&src)
                .arg("-o")
                .arg(dir.join(format!("lib{lib}.so"))),
            "build a shared library",
        );
    }
    let span = write_source(&dir, "span.ld", "INPUT ( AS_NEEDED ( libu.so ) )\n");
    let image = dir.join("out");
    let ld = |args: &[&str]| {
        let _ = std::fs::remove_file(&image);
        Command::new(badc())
            .args(["--ld", "-m", "elf_x86_64", "-e", "main", "-L"])
            .arg(&dir)
            .args(args)
            .arg(&m)
            .arg("-o")
            .arg(&image)
            .output()
            .expect("run badc --ld")
    };
    let linked = |args: &[&str]| {
        let out = ld(args);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{args:?}: {err}");
        std::fs::read(&image).expect("read the image")
    };
    let interp = "/lib64/ld-linux-x86-64.so.2";
    let has_interp = |b: &[u8]| elf_segments(b).iter().any(|s| s.0 == 3);
    assert!(!has_interp(&linked(&[
        "-pie",
        "--dynamic-linker",
        interp,
        "--no-dynamic-linker"
    ])));
    assert!(has_interp(&linked(&[
        "-pie",
        "--no-dynamic-linker",
        "--dynamic-linker",
        interp
    ])));
    let symbolic = |b: &[u8]| elf_dynamic_tags(b).0.iter().any(|t| t.0 == 16);
    assert!(symbolic(&linked(&["-shared", "-Bsymbolic"])));
    assert!(!symbolic(&linked(&["-shared", "-Bsymbolic-functions"])));
    let locals = |b: &[u8]| {
        let names: Vec<String> = elf_symbols(b).into_iter().map(|s| s.0).collect();
        (
            names.iter().any(|n| n == "helper"),
            names.iter().any(|n| n.ends_with("m.c")),
        )
    };
    assert_eq!(
        locals(&linked(&[])),
        (true, true),
        "the default keeps locals"
    );
    assert_eq!(
        locals(&linked(&["-X"])),
        (true, true),
        "-X keeps the named ones"
    );
    assert_eq!(locals(&linked(&["-x"])), (false, false), "-x keeps none");
    let span_arg = span.to_string_lossy().into_owned();
    for (args, want) in [
        (&["-pie", "-lw"][..], true),
        (&["-pie", "--as-needed", "-lw"], false),
        (&["-pie", "--as-needed", "--no-as-needed", "-lw"], true),
        (&["-pie", "--as-needed", &span_arg, "-lw"], false),
        (&["-pie", &span_arg, "-lw"], true),
    ] {
        let needed = elf_needed(&linked(args));
        assert_eq!(needed.iter().any(|n| n == "libw.so"), want, "{args:?}");
        assert!(
            !needed.iter().any(|n| n == "libu.so"),
            "{args:?}: nothing binds to libu"
        );
    }
    linked(&["--no-add-needed"]);
    for (args, name) in [
        (&["--add-needed"][..], "--add-needed"),
        (&["--fix-cortex-a53-843419"], "--fix-cortex-a53-843419"),
    ] {
        let out = ld(args);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains(name),
            "{args:?}: {err}"
        );
    }
    let out = Command::new(badc())
        .args(["--ld", "-r", "--fix-cortex-a53-843419"])
        .arg(&m)
        .arg("-o")
        .arg(dir.join("r.o"))
        .output()
        .expect("run badc --ld -r");
    assert!(out.status.success(), "a relocatable link takes it");
}

/// Both front ends of the script engine report a segment the image loads
/// readable, writable and executable, naming the output;
/// `--no-warn-rwx-segments` withholds the warning.
#[test]
fn an_rwx_segment_is_reported_unless_the_warning_is_withdrawn() {
    let dir = tempdir("rwx-segment");
    let src = write_source(
        &dir,
        "m.c",
        "int g = 1;\nint main(void) { return g - 1; }\n",
    );
    let obj = dir.join("m.o");
    run(
        Command::new(badc())
            .args(["-q", "--target=linux-x64", "-c"])
            .arg(&src)
            .arg("-o")
            .arg(&obj),
        "compile",
    );
    let script = write_source(
        &dir,
        "t.lds",
        "ENTRY(main) SECTIONS { . = 0x400000; .text : { *(.text*) } .data : { *(.data*) } }\n",
    );
    let out = dir.join("rwx.out");
    let warning = "rwx.out has a LOAD segment with RWX permissions";
    for (persona, withdraw) in [(true, false), (true, true), (false, false), (false, true)] {
        let mut cmd = Command::new(badc());
        if persona {
            cmd.args(["--ld", "-m", "elf_x86_64"]);
            if withdraw {
                cmd.arg("--no-warn-rwx-segments");
            }
        } else {
            cmd.args(["-q", "--target=linux-x64"]);
            if withdraw {
                cmd.arg("-Wl,--no-warn-rwx-segments");
            }
        }
        let res = cmd
            .arg("-T")
            .arg(&script)
            .arg(&obj)
            .arg("-o")
            .arg(&out)
            .output()
            .expect("run badc");
        let err = String::from_utf8_lossy(&res.stderr);
        assert!(res.status.success(), "{err}");
        assert_eq!(
            err.contains(warning),
            !withdraw,
            "persona={persona} withdraw={withdraw}: {err}"
        );
    }
}

/// The link without -T keeps every local symbol of its inputs, which is
/// what `--discard-none` asks for; `-X` drops the assembler temporaries
/// (`.L*`) among them. The last of the two holds.
#[test]
fn a_hosted_link_drops_the_assembler_temporaries_under_dash_x() {
    let dir = tempdir("discard-temporaries");
    let asm = write_source(
        &dir,
        "t.s",
        ".text\n.globl f\nf:\n\tret\n\
         .section .rodata.str1.1,\"aMS\",@progbits,1\n.Lstr:\n\t.asciz \"hi\"\n\
         .data\n.globl ptr\nptr:\n\t.quad .Lstr\n",
    );
    let main = write_source(
        &dir,
        "m.c",
        "void f(void);\nint main(void) { f(); return 0; }\n",
    );
    let exe = dir.join("out");
    for (opts, kept) in [
        (&[][..], true),
        (&["-Wl,--discard-none"], true),
        (&["-Wl,-X"], false),
        (&["-Wl,-X,--discard-none"], true),
        (&["-Wl,--discard-none,-X"], false),
    ] {
        run(
            Command::new(badc())
                .args(["-q", "--target=linux-x64"])
                .args(opts)
                .arg(&main)
                .arg(&asm)
                .arg("-o")
                .arg(&exe),
            "link",
        );
        let symbols = elf_symbols(&std::fs::read(&exe).expect("read the image"));
        assert_eq!(symbols.iter().any(|s| s.0 == ".Lstr"), kept, "{opts:?}");
        assert!(symbols.iter().any(|s| s.0 == "ptr"), "{opts:?}: ptr stays");
    }
}

/// The `--target` name of this host when it is a Linux one.
fn host_linux_target() -> &'static str {
    match (cfg!(target_os = "linux"), cfg!(target_arch = "x86_64")) {
        (true, true) => "linux-x64",
        (true, false) => "linux-aarch64",
        _ => "",
    }
}

// A freestanding image that binds a shared-library symbol keeps the
// loader tables, still at its link address, and the driver says so:
// the warning names the symbol and the library, `-Werror=` raises it and
// `-Wno-` silences it.
#[test]
fn freestanding_import_is_reported() {
    const PT_INTERP: u32 = 3;
    let dir = tempdir("freestanding-import");
    let lib_src = write_source(&dir, "lib.c", "int bound_fn(void) { return 3; }\n");
    run(
        Command::new(badc())
            .args(["--target=linux-x64", "--shared", "-o"])
            .arg(dir.join("libbound.so"))
            .arg(&lib_src)
            .current_dir(&dir),
        "build the shared library",
    );
    let src = write_source(
        &dir,
        "bound.c",
        "int bound_fn(void);\n\
         __asm__(\".text\\n.globl _start\\n_start:\\n  call start_c\\n  hlt\\n\");\n\
         void start_c(void) { bound_fn(); for (;;) {} }\n",
    );
    let out = dir.join("bound");
    let link = |flag: Option<&str>| {
        let mut c = Command::new(badc());
        c.args([
            "-q",
            "--freestanding",
            "--entry=_start",
            "--target=linux-x64",
            "-L.",
            "-lbound",
        ]);
        if let Some(flag) = flag {
            c.arg(flag);
        }
        c.arg(&src).arg("-o").arg(&out).current_dir(&dir);
        c.output().expect("run badc")
    };
    let warned = link(None);
    let stderr = String::from_utf8_lossy(&warned.stderr);
    assert!(warned.status.success(), "the link must succeed: {stderr:?}");
    assert!(
        stderr.contains("warning:")
            && stderr.contains("`bound_fn`")
            && stderr.contains("libbound.so")
            && stderr.contains("[B7010] [-Wfreestanding-import]"),
        "the warning names the symbol and the library; got: {stderr:?}"
    );
    let bytes = std::fs::read(&out).expect("read the image");
    assert_eq!(u16::from_le_bytes([bytes[16], bytes[17]]), 2, "ET_EXEC");
    assert!(
        elf_segments(&bytes).iter().any(|&(t, _)| t == PT_INTERP),
        "a bound import keeps the interpreter"
    );
    let raised = link(Some("-Werror=freestanding-import"));
    assert!(!raised.status.success(), "-Werror= makes the warning fatal");
    let silenced = link(Some("-Wno-freestanding-import"));
    let stderr = String::from_utf8_lossy(&silenced.stderr);
    assert!(
        silenced.status.success() && !stderr.contains("freestanding-import"),
        "-Wno- silences the warning; got: {stderr:?}"
    );
}

// A program that defines `__c5_entry` WITHOUT `--freestanding` keeps
// the startup runtime, so its definition collides with the runtime's
// `__c5_entry`. This must be a duplicate-symbol error, not a silent
// switch to a freestanding image: defining a function with that name
// by accident should not change the output kind.
#[test]
fn defining_c5_entry_without_flag_is_not_implicitly_freestanding() {
    let dir = tempdir("c5entry-no-flag");
    let src = write_source(&dir, "free.c", "int __c5_entry(void) { return 7; }\n");
    let out = dir.join("x");
    let result = Command::new(badc())
        .arg("--target=linux-x64")
        .arg(&src)
        .arg("-o")
        .arg(&out)
        .current_dir(&dir)
        .output()
        .expect("run badc");
    assert!(
        !result.status.success(),
        "defining __c5_entry without --freestanding must not silently build freestanding"
    );
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("multiple definition") && stderr.contains("__c5_entry"),
        "expected a duplicate-symbol error for __c5_entry; got: {stderr:?}"
    );
}

#[test]
fn link_defined_symbol_wins_over_auto_included_binding() {
    // C89 6.3.2.2 link semantics: an undeclared call binds to
    // whatever the link defines. When a sibling TU defines a name
    // that also exists as a bundled-header libc binding (getpid),
    // the auto-include retry must not override the user's
    // definition with the library import.
    let dir = tempdir("auto-include-preference");
    write_source(
        &dir,
        "caller.c",
        "int main(void) { return getpid() == 999 ? 0 : 1; }\n",
    );
    write_source(&dir, "impl.c", "int getpid(void) { return 999; }\n");
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("caller.c"))
            .arg(dir.join("impl.c"))
            .current_dir(&dir),
        "link with a user getpid",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(
        out.status.code(),
        Some(0),
        "the user's getpid must win: stderr={:?}",
        String::from_utf8_lossy(&out.stderr)
    );
    // The auto-include still serves calls nothing in the link
    // defines: an undeclared printf in a multi-TU build works.
    write_source(
        &dir,
        "p1.c",
        "int main(void) { printf(\"hi\\n\"); return 0; }\n",
    );
    write_source(&dir, "p2.c", "int unrelated(void) { return 0; }\n");
    let exe2 = dir.join("prog2");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe2)
            .arg(dir.join("p1.c"))
            .arg(dir.join("p2.c"))
            .current_dir(&dir),
        "link with auto-included printf",
    );
    let out = Command::new(&exe2).output().expect("run prog2");
    assert_eq!(out.status.code(), Some(0), "auto-included printf runs");
    // The Windows CRT translates `\n` to `\r\n` on stdout; strip CR so
    // the comparison holds on every host.
    assert_eq!(
        String::from_utf8_lossy(&out.stdout).replace('\r', ""),
        "hi\n"
    );
}

#[test]
fn the_rebinding_compile_keeps_the_auto_included_declaration() {
    // The caller takes <time.h>'s `double difftime(time_t, time_t)` with no
    // header included. Another input defines difftime, so the caller is
    // compiled again without the library binding; that compile includes
    // <time.h> as the first did, the call reads a double, and the unit's
    // diagnostics are reported once.
    let dir = tempdir("auto-include-rebind-declaration");
    write_source(
        &dir,
        "caller.c",
        "int main(void) { int unused; return difftime(7, 2) == 2.5 ? 0 : 1; }\n",
    );
    write_source(
        &dir,
        "impl.c",
        "#include <time.h>\ndouble difftime(time_t a, time_t b) { return (double)(a - b) / 2; }\n",
    );
    let exe = dir.join("prog");
    let out = run(
        Command::new(badc())
            .args(["-Wall", "-o"])
            .arg(&exe)
            .arg(dir.join("caller.c"))
            .arg(dir.join("impl.c"))
            .current_dir(&dir),
        "link with a user difftime",
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("rebinding the call in"), "{stderr}");
    assert_eq!(
        stderr.matches("unused variable `unused`").count(),
        1,
        "{stderr}"
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(
        out.status.code(),
        Some(0),
        "the call reads difftime's double"
    );
}

/// A definition in the link takes precedence over the library binding an
/// included header gives the name, as each platform's linker binds it. On
/// Mach-O the binding names the host symbol `_strtod`, the symbol the
/// definition `strtod` is.
#[test]
fn a_definition_in_the_link_wins_over_an_included_binding() {
    let dir = tempdir("definition-over-binding");
    write_source(
        &dir,
        "use.c",
        "#include <stdlib.h>\n\
         int main(void) { double d = strtod(\"1.5\", 0); return d == 2.5 ? 0 : 1; }\n",
    );
    write_source(
        &dir,
        "def.c",
        "double strtod(const char *s, char **e) { (void)s; (void)e; return 2.5; }\n",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .args(["-q", "-o"])
            .arg(&exe)
            .arg(dir.join("use.c"))
            .arg(dir.join("def.c"))
            .current_dir(&dir),
        "link a program defining strtod",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(
        out.status.code(),
        Some(0),
        "the call reaches the definition"
    );
}

/// `--dump-ssa` describes the compile whose code reaches the image: a unit
/// compiled again to rebind a call to the link's definition dumps once,
/// from that compile.
#[test]
fn dump_ssa_describes_the_rebound_compile_once() {
    let dir = tempdir("dump-ssa-rebind");
    write_source(
        &dir,
        "caller.c",
        "int main(void) { return (int)difftime(5, 2); }\n",
    );
    write_source(
        &dir,
        "impl.c",
        "#include <time.h>\ndouble difftime(time_t a, time_t b) { return (double)(a - b); }\n",
    );
    let exe = dir.join("prog");
    let out = run(
        Command::new(badc())
            .args(["--dump-ssa", "-o"])
            .arg(&exe)
            .arg(dir.join("caller.c"))
            .arg(dir.join("impl.c"))
            .current_dir(&dir),
        "link with a user difftime",
    );
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(stderr.contains("rebinding the call in"), "{stderr}");
    assert_eq!(stderr.matches("; name=main\n").count(), 1, "{stderr}");
    assert_eq!(stderr.matches("; name=difftime\n").count(), 1, "{stderr}");
}

// A program calling the GCC aarch64 outline-atomics helpers, one per op
// family plus a 1-byte and a matching/non-matching compare-exchange.
// Used only by the two tests below; gate the const to their combined cfg so
// targets that compile neither (e.g. windows-x64) do not see it as dead code.
#[cfg(any(target_os = "linux", target_arch = "aarch64"))]
const OUTLINE_ATOMICS_SRC: &str = "\
typedef unsigned char u8; typedef unsigned int u32; typedef unsigned long long u64;\n\
extern u64 __aarch64_ldadd8_acq_rel(u64, u64*);\n\
extern u64 __aarch64_swp8_acq_rel(u64, u64*);\n\
extern u32 __aarch64_ldclr4_acq_rel(u32, u32*);\n\
extern u32 __aarch64_ldset4_acq_rel(u32, u32*);\n\
extern u32 __aarch64_ldeor4_acq_rel(u32, u32*);\n\
extern u32 __aarch64_swp4_acq_rel(u32, u32*);\n\
extern u32 __aarch64_cas4_acq_rel(u32, u32, u32*);\n\
extern u8  __aarch64_cas1_acq_rel(u8, u8, u8*);\n\
int main(void){\n\
    u64 a=0x1000000064ULL; if(__aarch64_ldadd8_acq_rel(7,&a)!=0x1000000064ULL||a!=0x100000006bULL) return 1;\n\
    u32 c=0xF0; if(__aarch64_ldclr4_acq_rel(0x30,&c)!=0xF0||c!=0xC0) return 2;\n\
    u32 s=0x01; if(__aarch64_ldset4_acq_rel(0x30,&s)!=0x01||s!=0x31) return 3;\n\
    u32 e=0xFF; if(__aarch64_ldeor4_acq_rel(0x0F,&e)!=0xFF||e!=0xF0) return 4;\n\
    u32 w=5;    if(__aarch64_swp4_acq_rel(9,&w)!=5||w!=9) return 5;\n\
    u32 k=5;    if(__aarch64_cas4_acq_rel(5,42,&k)!=5||k!=42) return 6;\n\
    u32 j=5;    if(__aarch64_cas4_acq_rel(9,42,&j)!=5||j!=5) return 7;\n\
    u8 b=3;     if(__aarch64_cas1_acq_rel(3,7,&b)!=3||b!=7) return 8;\n\
    u64 x=0x2000000000ULL;\n\
    if(__aarch64_swp8_acq_rel(0x3000000000ULL,&x)!=0x2000000000ULL||x!=0x3000000000ULL) return 9;\n\
    return 0;\n\
}\n";

// The aarch64 outline-atomics helpers are supplied on demand by the embedded
// compiler-rt object, so a program that calls them cross-links for
// linux-aarch64 with no external libgcc. badc reports an undefined reference
// otherwise, so a clean link is proof the helpers resolved.
#[cfg(target_os = "linux")]
#[test]
fn outline_atomics_resolve_on_demand() {
    let dir = tempdir("outline-atomics-link");
    let src = write_source(&dir, "m.c", OUTLINE_ATOMICS_SRC);
    let exe = dir.join("m");
    run(
        Command::new(badc())
            .arg("--target=linux-aarch64")
            .arg("-o")
            .arg(&exe)
            .arg(&src)
            .current_dir(&dir),
        "cross-link outline-atomics for linux-aarch64",
    );
    assert!(exe.exists(), "linked executable should exist");

    // A program that references none of the helpers must not pull the
    // compiler-rt object: its symbols stay out of the image.
    let plain = write_source(&dir, "p.c", "int main(void){return 0;}\n");
    let pexe = dir.join("p");
    run(
        Command::new(badc())
            .arg("--target=linux-aarch64")
            .arg("-o")
            .arg(&pexe)
            .arg(&plain)
            .current_dir(&dir),
        "cross-link plain program",
    );
    let bytes = std::fs::read(&pexe).expect("read plain exe");
    let needle = b"__aarch64_ldadd8_acq_rel";
    assert!(
        !bytes.windows(needle.len()).any(|w| w == needle),
        "plain program must not pull compiler-rt symbols"
    );
}

// On an aarch64 host the produced binary runs directly, checking the atomic
// semantics of every op family the helpers cover. The 8-byte cases carry a
// value in the upper half, so a helper built over a 4-byte operand fails.
#[cfg(target_arch = "aarch64")]
#[test]
fn outline_atomics_run_correct() {
    let dir = tempdir("outline-atomics-run");
    let src = write_source(&dir, "m.c", OUTLINE_ATOMICS_SRC);
    let exe = dir.join("m");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(&src)
            .current_dir(&dir),
        "link outline-atomics for host",
    );
    let out = Command::new(&exe).output().expect("run outline-atomics");
    assert_eq!(
        out.status.code(),
        Some(0),
        "outline-atomics semantics: stderr={:?}",
        String::from_utf8_lossy(&out.stderr)
    );
}

// A program calling the libgcc / compiler-rt __int128 division helpers
// through their prototypes, as a gcc or clang object does. The expected
// values are computed apart from badc's own division.
#[cfg(not(windows))]
const TI_DIVISION_SRC: &str = "\
typedef unsigned __int128 u128; typedef __int128 s128; typedef unsigned long long u64;\n\
extern u128 __udivti3(u128, u128);\n\
extern u128 __umodti3(u128, u128);\n\
extern s128 __divti3(s128, s128);\n\
extern s128 __modti3(s128, s128);\n\
extern u128 __udivmodti4(u128, u128, u128 *);\n\
extern s128 __divmodti4(s128, s128, s128 *);\n\
#define W(h, l) (((u128)(h) << 64) | (u64)(l))\n\
int main(void) {\n\
    u128 n = W(0x0123456789abcdefULL, 0xfedcba987654321fULL), d = W(3, 12345), r;\n\
    s128 sr;\n\
    if (__udivti3(n, d) != W(0, 0x006117228339449fULL)) return 1;\n\
    if (__umodti3(n, d) != W(0, 0xb4e81b4e81b61ab8ULL)) return 2;\n\
    if (__udivmodti4(n, 10, &r) != W(0x001d208a5a912e31ULL, 0x997c790f3f086b69ULL) || r != 5) return 3;\n\
    if ((u128)__divti3(-(s128)n, 7) != W(0xffd663cca3309970ULL, 0x00299c335ccf668eULL)) return 4;\n\
    if (__modti3(-(s128)n, 7) != -1) return 5;\n\
    if (__divmodti4(-(s128)n, -(s128)d, &sr) != 0x006117228339449fLL) return 6;\n\
    if ((u128)sr != W(0xffffffffffffffffULL, 0x4b17e4b17e49e548ULL)) return 7;\n\
    return 0;\n\
}\n";

// A program calling libgcc's __int128 shift, multiply, negate, compare and
// bit-count helpers through their prototypes, as a gcc object does. The
// expected values are computed apart from badc's own arithmetic.
#[cfg(not(windows))]
const TI_INTEGER_SRC: &str = "\
typedef unsigned __int128 u128; typedef __int128 s128; typedef unsigned long long u64;\n\
extern s128 __ashlti3(s128, int);\n\
extern s128 __ashrti3(s128, int);\n\
extern s128 __lshrti3(s128, int);\n\
extern s128 __multi3(s128, s128);\n\
extern s128 __negti2(s128);\n\
extern int __cmpti2(s128, s128);\n\
extern int __ucmpti2(u128, u128);\n\
extern int __clzti2(u128);\n\
extern int __ctzti2(u128);\n\
extern int __ffsti2(s128);\n\
extern int __popcountti2(u128);\n\
extern int __parityti2(u128);\n\
#define W(h, l) (((u128)(h) << 64) | (u64)(l))\n\
int main(void) {\n\
    u128 n = W(0x0123456789abcdefULL, 0xfedcba987654321fULL);\n\
    s128 m = -(s128)n;\n\
    if ((u128)__ashlti3((s128)n, 67) != W(0xf6e5d4c3b2a190f8ULL, 0)) return 1;\n\
    if ((u128)__ashlti3((s128)n, 0) != n) return 2;\n\
    if ((u128)__ashrti3(m, 5) != W(0xfff6e5d4c3b2a190ULL, 0x80091a2b3c4d5e6fULL)) return 3;\n\
    if (__ashrti3(m, 127) != -1) return 4;\n\
    if ((u128)__lshrti3(m, 77) != W(0, 0x0007f6e5d4c3b2a1ULL)) return 5;\n\
    if ((u128)__lshrti3(m, 64) != W(0, 0xfedcba9876543210ULL)) return 6;\n\
    if ((u128)__multi3((s128)n, (s128)W(0x0000000100000001ULL, 3))\n\
        != W(0x789abcee13579beeULL, 0xfc962fc962fc965dULL)) return 7;\n\
    if ((u128)__negti2((s128)n) != W(0xfedcba9876543210ULL, 0x0123456789abcde1ULL)) return 8;\n\
    if (__cmpti2(m, (s128)n) != 0 || __cmpti2(m, m) != 1 || __cmpti2((s128)n, m) != 2) return 9;\n\
    if (__ucmpti2((u128)m, n) != 2 || __ucmpti2(n, (u128)m) != 0) return 10;\n\
    if (__clzti2(n) != 7 || __clzti2(1) != 127 || __ctzti2(n) != 0) return 11;\n\
    if (__ctzti2(W(8, 0)) != 67 || __ffsti2(0) != 0 || __ffsti2((s128)W(8, 0)) != 68) return 12;\n\
    if (__popcountti2(n) != 68 || __parityti2(n) != 0 || __parityti2(W(1, 6)) != 1) return 13;\n\
    return 0;\n\
}\n";

// The embedded compiler-rt object supplies them on demand, with libgcc's
// results.
#[cfg(not(windows))]
#[test]
fn int128_integer_helpers_resolve_on_demand() {
    let dir = tempdir("ti-integer");
    let src = write_source(&dir, "m.c", TI_INTEGER_SRC);
    let exe = dir.join("m");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(&src)
            .current_dir(&dir),
        "link the __int128 integer helpers",
    );
    let out = Command::new(&exe)
        .output()
        .expect("run the __int128 integer helpers");
    assert_eq!(
        out.status.code(),
        Some(0),
        "an __int128 helper disagrees with libgcc: stderr={:?}",
        String::from_utf8_lossy(&out.stderr)
    );
}

// The embedded compiler-rt object supplies the __int128 division helpers a
// program references, with libgcc's results.
#[cfg(not(windows))]
#[test]
fn int128_division_helpers_resolve_on_demand() {
    let dir = tempdir("ti-division");
    let src = write_source(&dir, "m.c", TI_DIVISION_SRC);
    let exe = dir.join("m");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(&src)
            .current_dir(&dir),
        "link the __int128 division helpers",
    );
    let out = Command::new(&exe)
        .output()
        .expect("run the __int128 division helpers");
    assert_eq!(
        out.status.code(),
        Some(0),
        "__int128 division helpers: stderr={:?}",
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A program defining `gettimeofday` and calling `clock_gettime`, which one
/// on-demand source defines both of, keeps its own definition.
#[test]
fn a_programs_definition_takes_the_place_of_the_on_demand_sources() {
    let dir = tempdir("own-gettimeofday");
    let src = write_source(
        &dir,
        "own.c",
        "#include <stdio.h>\n#include <sys/time.h>\n#include <time.h>\n\
         int gettimeofday(struct timeval *restrict tv, void *restrict tz)\n\
         { (void)tz; tv->tv_sec = 1; tv->tv_usec = 0; return 0; }\n\
         int main(void) {\n\
         struct timespec ts; struct timeval tv;\n\
         if (clock_gettime(CLOCK_MONOTONIC, &ts) != 0) return 2;\n\
         gettimeofday(&tv, 0);\n\
         printf(\"own gettimeofday: %ld\\n\", (long)tv.tv_sec);\n\
         return 0; }\n",
    );
    for target in ["windows-x64", "windows-arm64"] {
        let exe = dir.join(format!("own-{target}.exe"));
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .arg("-o")
                .arg(&exe)
                .arg(&src)
                .current_dir(&dir),
            "link the program",
        );
        let host = cfg!(windows) && (target == "windows-x64") == cfg!(target_arch = "x86_64");
        if host {
            let out = Command::new(&exe).output().expect("run the program");
            assert_eq!(out.status.code(), Some(0), "{target}");
            // A text stream ends a line with CR LF on Windows.
            assert_eq!(
                String::from_utf8_lossy(&out.stdout),
                "own gettimeofday: 1\r\n"
            );
        }
    }
}

/// The on-demand C library compiles under none of the user units' `-I` paths
/// or `-D` macros, so a header shadowing a standard one or a keyword macro
/// leaves it alone.
#[test]
fn the_on_demand_library_ignores_the_user_units_paths_and_macros() {
    let dir = tempdir("on-demand-own-headers");
    std::fs::create_dir_all(dir.join("inc")).unwrap();
    for h in ["string.h", "stdlib.h", "dirent.h", "time.h"] {
        write_source(&dir.join("inc"), h, "#error user header reached\n");
    }
    write_source(
        &dir,
        "od.c",
        "int not_defined_anywhere(void);\n\
         int main(void) { return not_defined_anywhere(); }\n",
    );
    let targets = ["linux-x64", "macos-aarch64", "windows-x64", "windows-arm64"];
    for (target, opt) in targets
        .iter()
        .flat_map(|t| [(t, "-Iinc"), (t, "-Dunsigned=struct")])
    {
        let out = Command::new(badc())
            .args([&format!("--target={target}"), opt, "od.c", "-o", "od.exe"])
            .current_dir(&dir)
            .output()
            .expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(
            err.lines().collect::<Vec<_>>(),
            [
                "badc: error: undefined reference to `not_defined_anywhere` [B6010] [undefined-symbol]"
            ],
            "{target} {opt}"
        );
    }
}

// A program using the glibc entry points that live only in the static
// libc_nonshared.a: atexit, at_quick_exit, pthread_atfork. The atexit handler
// prints a marker so a run confirms it was registered and invoked.
const GLIBC_NONSHARED_SRC: &str = "\
#include <stdio.h>\n\
extern int atexit(void (*)(void));\n\
extern int at_quick_exit(void (*)(void));\n\
extern int pthread_atfork(void (*)(void), void (*)(void), void (*)(void));\n\
static void bye(void) { puts(\"ATEXIT_RAN\"); }\n\
static void nop(void) {}\n\
int main(void) {\n\
    pthread_atfork(nop, nop, nop);\n\
    at_quick_exit(nop);\n\
    atexit(bye);\n\
    puts(\"MAIN\");\n\
    return 0;\n\
}\n";

// badc supplies these from compiler-rt (wrapping the shared-library entry
// points), so a glibc program links against libc.so alone -- no host
// libc_nonshared.a. Cross-linking both arches exercises the resolution
// without needing to run, on any host: the wrappers come from the
// embedded sources and the `<stdio.h>` call from the header's binding,
// so no library of the host's takes part.
#[test]
fn glibc_nonshared_wrappers_resolve() {
    for (tag, target) in [
        ("x64", "--target=linux-x64"),
        ("arm", "--target=linux-aarch64"),
    ] {
        let dir = tempdir(&format!("glibc-nonshared-{tag}"));
        let src = write_source(&dir, "m.c", GLIBC_NONSHARED_SRC);
        let exe = dir.join("m");
        run(
            Command::new(badc())
                .arg(target)
                .arg("-o")
                .arg(&exe)
                .arg(&src)
                .current_dir(&dir),
            "cross-link glibc-nonshared wrappers",
        );
        assert!(exe.exists(), "{tag}: linked executable should exist");
    }
}

// On a Linux host the produced binary runs: the atexit handler must fire.
#[cfg(target_os = "linux")]
#[test]
fn glibc_nonshared_atexit_runs() {
    let dir = tempdir("glibc-nonshared-run");
    let src = write_source(&dir, "m.c", GLIBC_NONSHARED_SRC);
    let exe = dir.join("m");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(&src)
            .current_dir(&dir),
        "link glibc-nonshared wrappers for host",
    );
    let out = Command::new(&exe).output().expect("run glibc-nonshared");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert_eq!(out.status.code(), Some(0), "program exits cleanly");
    assert!(
        stdout.contains("MAIN") && stdout.contains("ATEXIT_RAN"),
        "atexit handler must run: stdout={stdout:?}"
    );
}

// `--dump-ssa` reports the compilation of the inputs and the runtime.
// The on-demand pool is compiled only when symbol selection stalls,
// which turns on the libraries the host has installed and on how much
// of the target's C library the link reads, so its members must not
// reach the dump: the same source would otherwise dump a different set
// of functions on each host. This source references the entry points
// the pool defines, so the pool is offered on any host and target.
#[test]
fn dump_ssa_names_the_same_functions_on_every_target() {
    let dir = tempdir("dump-ssa-pool");
    let src = write_source(&dir, "m.c", GLIBC_NONSHARED_SRC);
    let mut first: Option<Vec<String>> = None;
    for (tag, target) in [
        ("x64", "--target=linux-x64"),
        ("arm", "--target=linux-aarch64"),
    ] {
        let out = run(
            Command::new(badc())
                .arg(target)
                .arg("--dump-ssa")
                .arg("-o")
                .arg(dir.join(format!("m-{tag}")))
                .arg(&src)
                .current_dir(&dir),
            "dump SSA for a hosted link",
        );
        let names: Vec<String> = String::from_utf8_lossy(&out.stderr)
            .lines()
            .filter_map(|l| l.strip_prefix("; name=").map(str::to_string))
            .collect();
        assert!(
            names.iter().any(|n| n == "main"),
            "{tag}: the input's own functions are dumped: {names:?}"
        );
        for pool in [
            "atexit",
            "at_quick_exit",
            "pthread_atfork",
            "__stack_chk_fail_local",
        ] {
            assert!(
                !names.iter().any(|n| n == pool),
                "{tag}: on-demand pool member `{pool}` reached the dump: {names:?}"
            );
        }
        match &first {
            None => first = Some(names),
            Some(prev) => assert_eq!(
                prev, &names,
                "{tag}: the dump names the same functions for every target"
            ),
        }
    }
}

// C99 7.1.4p2: a program may declare a library function itself instead
// of including its header. The call then reaches the link as a plain
// external reference carrying no `#pragma binding`, and the C library
// the link resolves it against has to be the target's -- the same one
// on every host. `strdup` is bound by the bundled headers for every
// target below, `memmem` for neither Windows one (the bundled sources
// supply it there), so each link must produce an image; only one of
// the targets is ever the host's.
const HEADER_LESS_LIBC_SRC: &str = "\
extern void *memmem(const void *, unsigned long, const void *, unsigned long);\n\
extern char *strdup(const char *);\n\
int main(void) {\n\
    return memmem(\"abc\", 3, \"b\", 1) && strdup(\"abc\") ? 0 : 1;\n\
}\n";

/// Every target a hosted C program links for.
const HOSTED_TARGETS: [&str; 5] = [
    "linux-x64",
    "linux-aarch64",
    "macos-aarch64",
    "windows-x64",
    "windows-arm64",
];

#[test]
fn header_less_libc_names_resolve_for_every_target() {
    let dir = tempdir("header-less-libc");
    let src = write_source(&dir, "m.c", HEADER_LESS_LIBC_SRC);
    for target in HOSTED_TARGETS {
        let exe = dir.join(format!("m-{target}"));
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .arg("-o")
                .arg(&exe)
                .arg(&src)
                .current_dir(&dir),
            &format!("link header-less libc names for {target}"),
        );
        assert!(exe.exists(), "{target}: linked executable should exist");
    }
}

// What a PE link makes of such a reference. The name reaches
// msvcrt.dll -- the library every bundled Windows header binds a C
// library entry point through -- under the symbol that library
// exports: `puts` is spelled the same, `write` is `_write`. An import
// naming the portable spelling of a renamed entry point would fail to
// load rather than call.
#[test]
fn a_header_less_pe_reference_imports_the_c_library_spelling() {
    let dir = tempdir("header-less-pe-imports");
    let src = write_source(
        &dir,
        "m.c",
        "extern int puts(const char *);\n\
         extern int write(int, const void *, unsigned);\n\
         int main(void) { puts(\"hi\"); return write(1, \"x\", 1); }\n",
    );
    for target in ["windows-x64", "windows-arm64"] {
        let exe = dir.join(format!("m-{target}.exe"));
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .arg("-o")
                .arg(&exe)
                .arg(&src)
                .current_dir(&dir),
            &format!("link header-less libc names for {target}"),
        );
        let imports = pe_imports(&std::fs::read(&exe).expect("read the image"));
        for symbol in ["puts", "_write"] {
            assert!(
                imports
                    .iter()
                    .any(|(d, s)| d == "msvcrt.dll" && s == symbol),
                "{target}: `{symbol}` is not imported from msvcrt.dll: {imports:?}"
            );
        }
        assert!(
            !imports.iter().any(|(_, s)| s == "write"),
            "{target}: the portable spelling `write` reached the import table: {imports:?}"
        );
    }
}

// A name the bundled `<stdio.h>` declares for the Linux targets alone
// resolves against their C library from any host: `cuserid` is a glibc
// export that libSystem and msvcrt do not have.
#[test]
fn cuserid_resolves_for_the_linux_targets() {
    let dir = tempdir("cuserid-linux");
    let src = write_source(
        &dir,
        "m.c",
        "#include <stdio.h>\n\
         int main(void) { char who[L_cuserid]; return cuserid(who) == 0; }\n",
    );
    for target in ["linux-x64", "linux-aarch64"] {
        let exe = dir.join(format!("m-{target}"));
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .arg("-o")
                .arg(&exe)
                .arg(&src)
                .current_dir(&dir),
            &format!("link cuserid for {target}"),
        );
        assert!(exe.exists(), "{target}: linked executable should exist");
    }
}

// The other half of the same rule: a name no C library exports stays a
// link error. Resolving an undefined reference against the target's C
// library must not become a blanket admission of every undefined name.
#[test]
fn an_undeclared_non_libc_name_is_a_link_error_for_every_target() {
    let dir = tempdir("header-less-unknown");
    let src = write_source(
        &dir,
        "m.c",
        "extern int badc_no_such_libc_entry_point(void);\n\
         int main(void) { return badc_no_such_libc_entry_point(); }\n",
    );
    for target in HOSTED_TARGETS {
        let out = Command::new(badc())
            .arg(format!("--target={target}"))
            .arg("-o")
            .arg(dir.join(format!("m-{target}")))
            .arg(&src)
            .current_dir(&dir)
            .output()
            .expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(
            !out.status.success() && err.contains("badc_no_such_libc_entry_point"),
            "{target}: an unknown name must not resolve: status={} stderr={err}",
            out.status
        );
    }
}

// A hosted link must read no C library the command line did not name.
// The driver used to open the host's own `libc.so.6` / `libSystem.tbd`
// off the search path, so the image turned on which shared object the
// machine running the link happened to have -- and on anything ahead of
// it on that path. Both invocations below must write the same bytes.
#[test]
fn a_c_library_on_the_search_path_does_not_change_the_image() {
    let dir = tempdir("implicit-libc-path");
    let src = write_source(&dir, "m.c", HEADER_LESS_LIBC_SRC);
    let decoy = dir.join("decoy");
    std::fs::create_dir_all(&decoy).expect("create decoy dir");
    // The names the implicit read probed, in both target formats.
    for name in ["libc.so.6", "libc.so", "libSystem.tbd", "libSystem.B.dylib"] {
        std::fs::write(decoy.join(name), b"").expect("write decoy library");
    }
    let search = format!("-L{}", decoy.display());
    // Named targets rather than the host's: the implicit C library is
    // described by the target, so the image must be the same whichever
    // of them the host is.
    for target in HOSTED_TARGETS {
        let mut images: Vec<Vec<u8>> = Vec::new();
        for (tag, extra) in [("plain", None), ("decoy", Some(search.as_str()))] {
            let out_dir = dir.join(format!("{tag}-{target}"));
            std::fs::create_dir_all(&out_dir).expect("create output dir");
            let exe = out_dir.join("m");
            let mut cmd = Command::new(badc());
            cmd.arg(format!("--target={target}"))
                .args(extra)
                .arg("-o")
                .arg(&exe)
                .arg(&src);
            run(
                &mut cmd,
                &format!("{target}: link with the {tag} search path"),
            );
            images.push(std::fs::read(&exe).expect("read image"));
        }
        assert_eq!(
            images[0], images[1],
            "{target}: a C library on the search path must not change the image"
        );
    }
}

// A load through an extern data symbol must not fold against this unit's
// own const image. The address instruction badc emits for an extern
// object is an `ImmData` whose payload is a link-time placeholder, so a
// member read lands at the member's byte offset -- an offset that names
// an unrelated object here. `pad` is sized so the read at offset 64 falls
// inside it; folding returns pad's bytes and `g.tag` reads non-zero.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn extern_data_load_is_not_folded_against_local_const_image() {
    let dir = tempdir("extern-const-fold");
    write_source(
        &dir,
        "defs.c",
        "struct Big { unsigned char head[64]; long tag; };\n\
         struct Big g;\n",
    );
    write_source(
        &dir,
        "main.c",
        "static const unsigned char pad[4096] = { [0 ... 4095] = 0x41 };\n\
         struct Big { unsigned char head[64]; long tag; };\n\
         extern struct Big g;\n\
         int main(void) {\n\
         \tif (pad[0] != 0x41) return 2;\n\
         \treturn g.tag == 0 ? 0 : 1;\n\
         }\n",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-O")
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("defs.c"))
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "link extern-const-fold",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(
        out.status.code(),
        Some(0),
        "extern member read folded against local const data: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Section headers of an ELF64 image as `(name, sh_type, sh_flags)`.
fn elf_sections(bytes: &[u8]) -> Vec<(String, u32, u64)> {
    let rd16 = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize;
    let rd32 = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let rd64 = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let e_shoff = rd64(0x28) as usize;
    let e_shentsize = rd16(0x3a);
    let e_shnum = rd16(0x3c);
    let e_shstrndx = rd16(0x3e);
    let str_off = rd64(e_shoff + e_shstrndx * e_shentsize + 0x18) as usize;
    (0..e_shnum)
        .map(|i| {
            let sh = e_shoff + i * e_shentsize;
            let n = str_off + rd32(sh) as usize;
            let end = bytes[n..].iter().position(|&b| b == 0).unwrap() + n;
            (
                String::from_utf8_lossy(&bytes[n..end]).into_owned(),
                rd32(sh + 4),
                rd64(sh + 8),
            )
        })
        .collect()
}

/// `SHT_SYMTAB` entries of an ELF64 image as
/// `(name, st_value, st_size, st_shndx)`.
fn elf_symbols(bytes: &[u8]) -> Vec<(String, u64, u64, u16)> {
    (elf_symtab(bytes).0.into_iter())
        .map(|(name, _, value, size, shndx)| (name, value, size, shndx))
        .collect()
}

/// One `SHT_SYMTAB` entry: `(name, st_info, st_value, st_size, st_shndx)`.
type SymtabRow = (String, u8, u64, u64, u16);

/// `SHT_SYMTAB` entries of an ELF64 image and the table's `sh_info`.
fn elf_symtab(bytes: &[u8]) -> (Vec<SymtabRow>, u32) {
    elf_symbol_table(bytes, 2)
}

/// The entries of an ELF64 image's symbol table of type `sh_type`
/// (`SHT_SYMTAB` 2, `SHT_DYNSYM` 11) and the table's `sh_info`.
fn elf_symbol_table(bytes: &[u8], sh_type: u32) -> (Vec<SymtabRow>, u32) {
    let rd16 = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]);
    let rd32 = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let rd64 = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let e_shoff = rd64(0x28) as usize;
    let e_shentsize = rd16(0x3a) as usize;
    let e_shnum = rd16(0x3c) as usize;
    let sh = |i: usize| e_shoff + i * e_shentsize;
    let symtab = (0..e_shnum)
        .find(|&i| rd32(sh(i) + 4) == sh_type)
        .expect("no symbol table of the type");
    let str_off = rd64(sh(rd32(sh(symtab) + 40) as usize) + 24) as usize;
    let off = rd64(sh(symtab) + 24) as usize;
    let count = rd64(sh(symtab) + 32) as usize / 24;
    let rows = (0..count)
        .map(|i| {
            let e = off + i * 24;
            let n = str_off + rd32(e) as usize;
            let end = bytes[n..].iter().position(|&b| b == 0).unwrap() + n;
            (
                String::from_utf8_lossy(&bytes[n..end]).into_owned(),
                bytes[e + 4],
                rd64(e + 8),
                rd64(e + 16),
                rd16(e + 6),
            )
        })
        .collect();
    (rows, rd32(sh(symtab) + 44))
}

/// `<time.h>`'s data bindings import `tzname`, `timezone` and `daylight`
/// only into an image that names them, which reads the C library's own
/// objects.
#[test]
fn tzset_outputs_are_imported_only_where_named() {
    let dir = tempdir("tzset-outputs");
    write_source(
        &dir,
        "quiet.c",
        "#include <time.h>\nint main(void) { return 0; }\n",
    );
    write_source(
        &dir,
        "uses.c",
        "#include <stdio.h>\n#include <time.h>\n\
         int main(void) { tzset(); printf(\"%s %ld %d\\n\", tzname[0], timezone, daylight); \
         return 0; }\n",
    );
    let names = ["tzname", "timezone", "daylight"];
    for target in ["--target=linux-x64", "--target=linux-aarch64"] {
        for (src, named) in [("quiet.c", false), ("uses.c", true)] {
            let args = ["-q", target, src, "-o", "prog"];
            run(Command::new(badc()).args(args).current_dir(&dir), "link");
            let dynsym = elf_symbol_table(&std::fs::read(dir.join("prog")).unwrap(), 11).0;
            for name in names {
                let row = dynsym.iter().find(|r| r.0 == name);
                // An import, not a copy the image defines.
                assert_eq!(
                    row.map(|r| r.4),
                    named.then_some(0),
                    "{target} {src}: {name}"
                );
            }
        }
    }
    if cfg!(target_os = "linux") {
        run(
            Command::new(badc())
                .args(["-q", "uses.c", "-o", "uses"])
                .current_dir(&dir),
            "link",
        );
        let out = Command::new(dir.join("uses"))
            .env("TZ", "UTC")
            .output()
            .expect("run");
        assert_eq!(String::from_utf8_lossy(&out.stdout), "UTC 0 0\n");
    }
}

/// On macOS, assembly names a C symbol with Apple's leading underscore,
/// in an assembler source and in an `asm` statement alike.
#[cfg(target_os = "macos")]
#[test]
fn mach_o_assembly_reaches_c_names_through_the_underscore() {
    let dir = tempdir("mach-o-underscore");
    write_source(
        &dir,
        "ia.c",
        "int g(void) { return 3; }\nint h(void);\nint k(void);\n\
         int main(void) { return h() + k(); }\n__asm__(\".globl _h\\n_h:\\n b _g\\n\");\n",
    );
    write_source(&dir, "k.s", ".text\n.globl _k\n.p2align 2\n_k:\n b _g\n");
    let units = [dir.join("ia.c"), dir.join("k.s")];
    let units: Vec<&Path> = units.iter().map(|p| p.as_path()).collect();
    assert_eq!(link_units_and_run(&dir, "-O0", &units), Some(6));
}

/// An image with no import and no emitted relocation still lists its
/// definitions in `.symtab`.
#[test]
fn an_image_without_imports_lists_its_definitions() {
    let dir = tempdir("symtab-no-imports");
    write_source(&dir, "f.c", "int f(void) { return 1; }\n");
    write_source(
        &dir,
        "e.c",
        "int g = 3;\nvoid __c5_entry(void) { for (;;); }\n",
    );
    for target in ["--target=linux-x64", "--target=linux-aarch64"] {
        let shared = ["-q", target, "--shared", "f.c", "-o", "f.so"];
        run(
            Command::new(badc()).args(shared).current_dir(&dir),
            "shared",
        );
        let bare = ["-q", target, "--freestanding", "e.c", "-o", "e"];
        run(
            Command::new(badc()).args(bare).current_dir(&dir),
            "freestanding",
        );
        for (image, names) in [("f.so", &["f"][..]), ("e", &["g", "__c5_entry"][..])] {
            let rows = elf_symtab(&std::fs::read(dir.join(image)).expect("image")).0;
            for name in names {
                let row = rows.iter().find(|r| r.0 == *name);
                assert!(
                    row.is_some_and(|r| r.1 >> 4 == 1),
                    "{target} {image}: {name}"
                );
            }
        }
    }
}

/// A definition the assembler binds `STB_GNU_UNIQUE` keeps the binding in
/// the image's symbol tables, `.dynsym` included, and the image is marked
/// `ELFOSABI_GNU`, the OS ABI that defines the binding; through either link.
#[test]
fn a_unique_definition_keeps_its_binding_in_the_image() {
    const STB_GNU_UNIQUE: u8 = 10;
    let dir = tempdir("unique-binding");
    write_source(
        &dir,
        "uv.s",
        ".data\n.globl uv\n.type uv, @gnu_unique_object\n.size uv, 4\nuv: .long 7\n",
    );
    write_source(
        &dir,
        "m.c",
        "extern int uv;\nint main(void) { return uv - 7; }\n",
    );
    let badc_in = |args: &[&str], what: &str| {
        run(Command::new(badc()).args(args).current_dir(&dir), what);
    };
    badc_in(
        &["-q", "-c", "--target=linux-x64", "uv.s", "-o", "uv.o"],
        "assemble",
    );
    badc_in(
        &["-q", "--target=linux-x64", "m.c", "uv.o", "-o", "prog"],
        "link",
    );
    badc_in(
        &[
            "-q",
            "--target=linux-x64",
            "--shared",
            "uv.o",
            "-o",
            "lib.so",
        ],
        "shared",
    );
    badc_in(
        &["--ld", "-m", "elf_x86_64", "-shared", "uv.o", "-o", "ld.so"],
        "--ld",
    );
    badc_in(
        &["-q", "--target=linux-x64", "m.c", "-c", "-o", "m.o"],
        "compile",
    );
    for (image, dynamic) in [("prog", false), ("lib.so", true), ("ld.so", true)] {
        let bytes = std::fs::read(dir.join(image)).expect("image");
        assert_eq!(bytes[7], 3, "{image}: EI_OSABI");
        let mut tables = vec![("symtab", elf_symbol_table(&bytes, 2).0)];
        if dynamic {
            tables.push(("dynsym", elf_symbol_table(&bytes, 11).0));
        }
        for (table, rows) in tables {
            let uv = rows.iter().find(|r| r.0 == "uv").expect("uv");
            assert_eq!(uv.1 >> 4, STB_GNU_UNIQUE, "{image} {table}");
        }
    }
    badc_in(
        &[
            "-q",
            "--target=linux-x64",
            "--shared",
            "m.o",
            "-o",
            "plain.so",
        ],
        "plain",
    );
    let plain = std::fs::read(dir.join("plain.so")).expect("image");
    assert_eq!(
        plain[7], 0,
        "an image with no unique definition stays System V"
    );
}

/// Program headers of an ELF64 image as `(p_type, p_flags)`.
fn elf_segments(bytes: &[u8]) -> Vec<(u32, u32)> {
    let rd16 = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize;
    let rd32 = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let rd64 = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let e_phoff = rd64(0x20) as usize;
    let e_phentsize = rd16(0x36);
    let e_phnum = rd16(0x38);
    (0..e_phnum)
        .map(|i| {
            let ph = e_phoff + i * e_phentsize;
            (rd32(ph), rd32(ph + 4))
        })
        .collect()
}

/// The `.dynamic` entries of an ELF64 image as `(d_tag, d_val)`, and the
/// file offset of its `.dynstr`; empty and 0 when it has none.
fn elf_dynamic_tags(bytes: &[u8]) -> (Vec<(u64, u64)>, usize) {
    let rd16 = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize;
    let rd32 = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let rd64 = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let e_shoff = rd64(0x28) as usize;
    let (e_shentsize, e_shnum, e_shstrndx) = (rd16(0x3a), rd16(0x3c), rd16(0x3e));
    let sh = |i: usize| e_shoff + i * e_shentsize;
    let names_off = rd64(sh(e_shstrndx) + 0x18) as usize;
    let named = |want: &str| {
        (0..e_shnum).find(|&i| {
            let n = names_off + rd32(sh(i)) as usize;
            let end = bytes[n..].iter().position(|&b| b == 0).unwrap() + n;
            &bytes[n..end] == want.as_bytes()
        })
    };
    let (Some(dynamic), Some(dynstr)) = (named(".dynamic"), named(".dynstr")) else {
        return (Vec::new(), 0);
    };
    let (off, size) = (
        rd64(sh(dynamic) + 0x18) as usize,
        rd64(sh(dynamic) + 0x20) as usize,
    );
    let tags = (0..size / 16)
        .map(|i| (rd64(off + i * 16), rd64(off + i * 16 + 8)))
        .collect();
    (tags, rd64(sh(dynstr) + 0x18) as usize)
}

/// `-l:<file>` searches the library path for the file itself, with no `lib`
/// prefix and no suffix added: an archive of any name, and a versioned
/// shared object with no unversioned link. A file
/// on no search path is reported by the name given.
#[test]
fn a_colon_library_names_its_file() {
    let dir = tempdir("l-colon-file");
    std::fs::create_dir_all(dir.join("lib")).unwrap();
    write_source(&dir, "odd.c", "int odd(void) { return 7; }\n");
    write_source(&dir, "ver.c", "int ver(void) { return 3; }\n");
    write_source(
        &dir,
        "m.c",
        "int odd(void); int ver(void);\nint main(void) { return odd() - 7 + ver() - 3; }\n",
    );
    let badc_for = || {
        let mut c = Command::new(badc());
        c.arg("--target=linux-x64").current_dir(&dir);
        c
    };
    run(badc_for().args(["-c", "odd.c", "-o", "odd.o"]), "compile");
    run(
        Command::new(badc())
            .args(["--ar", "rcs", "lib/odd-name.a", "odd.o"])
            .current_dir(&dir),
        "archive",
    );
    run(
        badc_for().args(["-shared", "-fPIC", "ver.c", "-o", "lib/libver.so.1"]),
        "shared object",
    );
    run(
        badc_for().args(["m.c", "-Llib", "-l:odd-name.a", "-l:libver.so.1", "-o", "m"]),
        "link",
    );
    let image = std::fs::read(dir.join("m")).expect("read image");
    assert!(
        elf_needed(&image).contains(&"libver.so.1".to_string()),
        "{:?}",
        elf_needed(&image)
    );
    let out = badc_for()
        .args(["m.c", "-Llib", "-l:missing.a", "-o", "m"])
        .output()
        .expect("run badc");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success() && err.contains("cannot find `missing.a` on any search path"),
        "{err}"
    );
}

/// The `DT_NEEDED` library names of an ELF64 image, in tag order.
fn elf_needed(bytes: &[u8]) -> Vec<String> {
    let (tags, str_off) = elf_dynamic_tags(bytes);
    tags.into_iter()
        .filter(|&(tag, _)| tag == 1)
        .map(|(_, val)| {
            let n = str_off + val as usize;
            let end = bytes[n..].iter().position(|&b| b == 0).unwrap() + n;
            String::from_utf8_lossy(&bytes[n..end]).into_owned()
        })
        .collect()
}

/// Program headers of an ELF64 image as
/// `(p_type, p_flags, p_offset, p_filesz)`.
fn elf_segment_ranges(bytes: &[u8]) -> Vec<(u32, u32, usize, usize)> {
    let rd16 = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize;
    let rd32 = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let rd64 = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let e_phoff = rd64(0x20) as usize;
    let (e_phentsize, e_phnum) = (rd16(0x36), rd16(0x38));
    (0..e_phnum)
        .map(|i| {
            let ph = e_phoff + i * e_phentsize;
            (
                rd32(ph),
                rd32(ph + 4),
                rd64(ph + 0x08) as usize,
                rd64(ph + 0x20) as usize,
            )
        })
        .collect()
}

/// A `-c` object is laid out for a link that applies its relocations
/// after mapping, because this toolchain's own linker is the usual
/// consumer and every image it writes is `ET_DYN`. Only the `const`
/// object carrying the relocation reaches the relro region; the unit's
/// relocation-free `const` objects keep the read-only prefix.
///
/// Without that, a section being the atom of placement costs the whole
/// `.rodata` the prefix, and the demoted storage is only re-protected
/// once the loader has applied the fixups. `-fno-pic` states the
/// opposite -- a link that resolves the relocation statically -- and is
/// checked here too.
#[test]
fn compile_only_object_keeps_the_read_only_prefix_when_linked() {
    const PT_GNU_RELRO: u32 = 0x6474_E552;
    const PF_R: u32 = 4;
    let dir = tempdir("c-object-read-only-prefix");
    let src = write_source(
        &dir,
        "ro.c",
        "const char pure_tab[16] = \"PURETABPURETAB\";\n\
         static int probe(void) { return 1; }\n\
         struct ops { int (*p)(void); char tag[8]; };\n\
         const struct ops mixer = { probe, \"MIXTAG\" };\n\
         int main(void) { return mixer.p() + pure_tab[0] + mixer.tag[0]; }\n",
    );
    let holds = |img: &[u8], off: usize, len: usize, needle: &[u8]| {
        img[off..off + len]
            .windows(needle.len())
            .any(|w| w == needle)
    };
    for target in ["linux-x64", "linux-aarch64"] {
        // `-c` with no PIC flag, then linked: the shape every
        // make-driven build produces.
        let obj = dir.join(format!("ro-{target}.o"));
        let img = dir.join(format!("ro-{target}.bin"));
        run(
            Command::new(badc())
                .args(["-c", &format!("--target={target}")])
                .arg(&src)
                .arg("-o")
                .arg(&obj),
            "compile -c",
        );
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .arg(&obj)
                .arg("-o")
                .arg(&img),
            "link the object",
        );
        let bytes = std::fs::read(&img).expect("read image");
        let segs = elf_segment_ranges(&bytes);
        assert!(
            segs.iter()
                .any(|&(_, f, o, l)| f == PF_R && holds(&bytes, o, l, b"PURETAB")),
            "{target}: relocation-free const outside every read-only load"
        );
        let (_, _, roff, rlen) = *segs
            .iter()
            .find(|&&(t, ..)| t == PT_GNU_RELRO)
            .expect("PT_GNU_RELRO");
        assert!(
            holds(&bytes, roff, rlen, b"MIXTAG"),
            "{target}: relocated const outside PT_GNU_RELRO"
        );
        assert!(
            !holds(&bytes, roff, rlen, b"PURETAB"),
            "{target}: relocation-free const demoted into PT_GNU_RELRO"
        );

        // `-fno-pic` keeps the static-link assignment: both objects
        // in `.rodata`, so the link has the whole section to demote.
        let nobj = dir.join(format!("ro-nopic-{target}.o"));
        run(
            Command::new(badc())
                .args(["-c", "-fno-pic", &format!("--target={target}")])
                .arg(&src)
                .arg("-o")
                .arg(&nobj),
            "compile -c -fno-pic",
        );
        let nbytes = std::fs::read(&nobj).expect("read object");
        let names: Vec<String> = elf_sections(&nbytes).into_iter().map(|(n, ..)| n).collect();
        assert!(
            !names.iter().any(|n| n == ".data.rel.ro"),
            "{target}: -fno-pic must keep relocated const in .rodata"
        );
    }

    // The kernel code model names a static link at fixed addresses, so
    // it keeps the same assignment with no flag of its own.
    let kobj = dir.join("ro-kernel.o");
    run(
        Command::new(badc())
            .args(["-c", "-mcmodel=kernel", "--target=linux-x64"])
            .arg(&src)
            .arg("-o")
            .arg(&kobj),
        "compile -c -mcmodel=kernel",
    );
    let kbytes = std::fs::read(&kobj).expect("read object");
    let knames: Vec<String> = elf_sections(&kbytes).into_iter().map(|(n, ..)| n).collect();
    assert!(
        !knames.iter().any(|n| n == ".data.rel.ro"),
        "the kernel code model must keep relocated const in .rodata"
    );
    assert!(
        knames.iter().any(|n| n == ".rodata"),
        "kernel object .rodata"
    );
}

const SHF_WRITE: u64 = 0x1;
const SHF_ALLOC: u64 = 0x2;

/// A named section carries `SHF_WRITE` only when its members are
/// writable: an all-`const` section is read-only. A `const` and a
/// writable member in one section are a section type conflict.
#[test]
fn named_section_flags_follow_member_constness() {
    let dir = tempdir("named-section-const");
    let src = write_source(
        &dir,
        "s.c",
        "__attribute__((section(\".ro.tab\"))) const int ro_only[4] = {1,2,3,4};\n\
         __attribute__((section(\".rw.tab\"))) int rw_tab[4] = {1,2,3,4};\n\
         int main(void) { return ro_only[0] + rw_tab[0]; }\n",
    );
    let mixed = write_source(
        &dir,
        "m.c",
        "__attribute__((section(\".mixed\"))) const int mixed_c[2] = {1,2};\n\
         __attribute__((section(\".mixed\"))) int mixed_w[2] = {3,4};\n",
    );
    let refused = Command::new(badc())
        .args(["-c", "--target=linux-x64", "-o"])
        .arg(dir.join("m.o"))
        .arg(&mixed)
        .output()
        .expect("run badc");
    assert!(
        String::from_utf8_lossy(&refused.stderr).contains("section type conflict"),
        "{}",
        String::from_utf8_lossy(&refused.stderr)
    );
    let out = dir.join("s.o");
    run(
        Command::new(badc())
            .args(["-c", "--target=linux-x64", "-o"])
            .arg(&out)
            .arg(&src)
            .current_dir(&dir),
        "compile named sections",
    );
    let bytes = std::fs::read(&out).expect("read .o");
    let flags = |name: &str| -> u64 {
        elf_sections(&bytes)
            .into_iter()
            .find(|(n, ..)| n == name)
            .unwrap_or_else(|| panic!("section {name} missing"))
            .2
    };
    assert_eq!(
        flags(".ro.tab"),
        SHF_ALLOC,
        "all-const section is read-only"
    );
    assert_eq!(flags(".rw.tab"), SHF_ALLOC | SHF_WRITE);
}

/// `const`-qualified file-scope storage with no relocated slot lands
/// in a read-only `.rodata`, not in writable `.data`.
#[test]
fn const_globals_land_in_read_only_rodata() {
    let dir = tempdir("rodata-carve");
    let src = write_source(
        &dir,
        "r.c",
        "const int ctab[4] = {1,2,3,4};\n\
         int wtab[4] = {5,6,7,8};\n\
         int main(void) { return ctab[0] + wtab[0]; }\n",
    );
    let out = dir.join("r.o");
    run(
        Command::new(badc())
            .args(["-c", "--target=linux-x64", "-o"])
            .arg(&out)
            .arg(&src)
            .current_dir(&dir),
        "compile const globals",
    );
    let bytes = std::fs::read(&out).expect("read .o");
    let secs = elf_sections(&bytes);
    let ro = secs
        .iter()
        .find(|(n, ..)| n == ".rodata")
        .expect(".rodata section missing");
    assert_eq!(ro.2, SHF_ALLOC, ".rodata must not be writable");
    let data = secs
        .iter()
        .find(|(n, ..)| n == ".data")
        .expect(".data section missing");
    assert_eq!(data.2, SHF_ALLOC | SHF_WRITE);
}

/// A zero-length array (`T x[] = {}` and `T x[0]`, the GNU extension
/// C99 6.7.5.2 leaves out) reports `st_size` 0 and lies in the section
/// its type gives it, outside the object that follows it. Sizing it from
/// its element width instead gave it a range that ran into that object,
/// which the `.rodata` carve rejects as an overlap.
#[test]
fn zero_length_arrays_occupy_no_storage() {
    let dir = tempdir("zero-len-array");
    let src = write_source(
        &dir,
        "z.c",
        "const unsigned empty_pins[] = {};\n\
         const unsigned zerodim[0] = {};\n\
         const unsigned filled_pins[] = { 1, 2, 3, 4, 5, 6 };\n",
    );
    for target in ["linux-x64", "linux-aarch64"] {
        let out = dir.join(format!("z-{target}.o"));
        run(
            Command::new(badc())
                .args(["-c", &format!("--target={target}"), "-o"])
                .arg(&out)
                .arg(&src)
                .current_dir(&dir),
            "compile zero-length arrays",
        );
        let bytes = std::fs::read(&out).expect("read .o");
        let syms = elf_symbols(&bytes);
        let get = |n: &str| {
            syms.iter()
                .find(|(s, ..)| s == n)
                .unwrap_or_else(|| panic!("{n} missing from {target}"))
        };
        let filled = get("filled_pins");
        assert_eq!(filled.2, 24, "{target}: sized array keeps its size");
        let secs = elf_sections(&bytes);
        for n in ["empty_pins", "zerodim"] {
            let z = get(n);
            assert_eq!(z.2, 0, "{target}: {n} occupies no storage");
            assert_eq!(secs[z.3 as usize].0, ".rodata", "{target}: {n}");
            assert!(
                z.1 <= filled.1 || z.1 >= filled.1 + filled.2,
                "{target}: {n} lies inside the object after it",
            );
        }
        assert_eq!(
            secs[filled.3 as usize].0, ".rodata",
            "{target}: const arrays are carved into .rodata",
        );
    }
}

/// A block-scope `static T x[] = {};` is the same zero-length array as
/// the file-scope form and reserves storage the same way. Sizing it from
/// its element width instead left several of them sharing one start
/// offset while each claimed an element's span, which the `.rodata` carve
/// rejects as an overlap. Both element kinds go through the deferred-size
/// path: an aggregate element and a scalar one.
#[test]
fn zero_length_block_scope_statics_do_not_overlap() {
    let dir = tempdir("zero-len-block-static");
    let src = write_source(
        &dir,
        "z.c",
        "struct e { const char *a; const char *b; const char *c; };\n\
         extern void sink(const void *p, unsigned long n);\n\
         static void f(void) { static const struct e t[] = {}; sink(t, sizeof t); }\n\
         static void g(void) { static const struct e t[] = {}; sink(t, sizeof t); }\n\
         static void h(void) { static const int t[] = {}; sink(t, sizeof t); }\n\
         static void i(void) { static const int t[] = {}; sink(t, sizeof t); }\n\
         static const long pad[64] = { 1 };\n\
         int main(void) { f(); g(); h(); i(); sink(pad, sizeof pad); return 0; }\n",
    );
    for target in ["linux-x64", "linux-aarch64"] {
        let out = dir.join(format!("z-{target}.o"));
        run(
            Command::new(badc())
                .args(["-c", &format!("--target={target}"), "-o"])
                .arg(&out)
                .arg(&src)
                .current_dir(&dir),
            "compile zero-length block-scope statics",
        );
    }
}

/// The linked image keeps the read-only payload out of the writable
/// load: `.rodata` is `SHF_ALLOC` without `SHF_WRITE` and gets a
/// `PT_LOAD` whose `p_flags` is `PF_R` alone -- neither writable nor
/// executable.
#[test]
fn linked_image_maps_rodata_read_only() {
    let dir = tempdir("rodata-image");
    write_source(
        &dir,
        "a.c",
        "extern int helper(void);\n\
         const int tab[8] = {1,2,3,4,5,6,7,8};\n\
         int rw[4] = {9,9,9,9};\n\
         int main(void) { return tab[3] + rw[0] + helper(); }\n",
    );
    write_source(
        &dir,
        "b.c",
        "const char note[] = \"helper\";\n\
         int helper(void) { return (int)note[0]; }\n",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .args(["--target=linux-x64", "-o"])
            .arg(&exe)
            .arg(dir.join("a.c"))
            .arg(dir.join("b.c"))
            .current_dir(&dir),
        "link rodata image",
    );
    let bytes = std::fs::read(&exe).expect("read image");
    let ro = elf_sections(&bytes)
        .into_iter()
        .find(|(n, ..)| n == ".rodata")
        .expect(".rodata section missing from linked image");
    assert_eq!(ro.2, SHF_ALLOC, ".rodata must not be writable");
    // PT_LOAD = 1, PF_X = 1, PF_W = 2, PF_R = 4.
    let loads: Vec<u32> = elf_segments(&bytes)
        .into_iter()
        .filter(|&(t, _)| t == 1)
        .map(|(_, f)| f)
        .collect();
    assert!(
        loads.contains(&4),
        "expected a read-only PT_LOAD; got p_flags {loads:?}",
    );
}

/// A library the bundled headers declare reaches `DT_NEEDED` only when
/// a binding resolves through it, which is what `ld --as-needed` -- the
/// default on most distributions -- records. `math.h` and `dlfcn.h`
/// declare `libm.so.6` and `libdl.so.2`; a program that calls neither
/// names neither, and one that calls `atan2` names `libm.so.6` once.
#[test]
fn an_unbound_dylib_declaration_records_no_needed_entry() {
    for target in ["linux-x64", "linux-aarch64"] {
        let dir = tempdir(&format!("as-needed-{target}"));
        let link = |name: &str, body: &str| {
            let src = write_source(&dir, name, body);
            let exe = dir.join(name.trim_end_matches(".c"));
            run(
                Command::new(badc())
                    .arg(format!("--target={target}"))
                    .arg("-q")
                    .arg(&src)
                    .arg("-o")
                    .arg(&exe)
                    .current_dir(&dir),
                "as-needed link",
            );
            elf_needed(&std::fs::read(&exe).expect("read image"))
        };
        let unbound = link(
            "unbound.c",
            "#include <math.h>\n\
             #include <dlfcn.h>\n\
             int main(void) { return 0; }\n",
        );
        assert!(
            unbound.iter().any(|n| n == "libc.so.6"),
            "{target}: the startup runtime binds through libc, got {unbound:?}"
        );
        for lib in ["libm.so.6", "libdl.so.2"] {
            assert!(
                !unbound.iter().any(|n| n == lib),
                "{target}: nothing binds through {lib}, got {unbound:?}"
            );
        }
        let bound = link(
            "bound.c",
            "#include <math.h>\n\
             #include <dlfcn.h>\n\
             int main(int argc, char **argv) {\n\
                 (void)argv;\n\
                 return (int)atan2((double)argc, 3.0);\n\
             }\n",
        );
        assert_eq!(
            bound.iter().filter(|n| *n == "libm.so.6").count(),
            1,
            "{target}: `atan2` binds through libm.so.6 once, got {bound:?}"
        );
        assert!(
            !bound.iter().any(|n| n == "libdl.so.2"),
            "{target}: nothing binds through libdl.so.2, got {bound:?}"
        );
    }
}

/// A name spelled inside a file-scope `asm()` is not a use that keeps a
/// definition alive. The text reaches the object as written and the
/// assembler and linker resolve the names in it; `used` is what asks for a
/// definition to be emitted unreferenced. Rooting on the spelling turned an
/// included header's `static inline` into an out-of-line definition of the
/// unit, so a reference the program meant for another unit's definition
/// bound to it instead -- an export table generated as one `asm()` per
/// exported name then carried a local copy of every inline whose name it
/// spells.
#[test]
fn a_name_in_file_scope_asm_does_not_keep_a_static_definition() {
    let dir = tempdir("asm-name-root");
    let src = write_source(
        &dir,
        "t.c",
        "asm(\".section \\\"exports\\\",\\\"a\\\"\\n.long named- .\\n.previous\\n\");\n\
         static inline void named(void) { }\n\
         static inline void other(void) { }\n\
         __attribute__((used)) static void kept(void) { }\n\
         int main(void) { return 0; }\n",
    );
    let obj = dir.join("t.o");
    run(
        Command::new(badc())
            .args(["-c", "--target=linux-x64", "-q", "-o"])
            .arg(&obj)
            .arg(&src)
            .current_dir(&dir),
        "asm-name-root compile",
    );
    let syms = elf_symbols(&std::fs::read(&obj).expect("read object"));
    let defined = |n: &str| syms.iter().any(|(s, _, _, shndx)| s == n && *shndx != 0);
    assert!(
        !defined("named"),
        "a name only an asm template spells must not be defined, got {:?}",
        syms.iter().map(|s| &s.0).collect::<Vec<_>>()
    );
    assert!(
        !defined("other"),
        "an unreferenced static must not be defined"
    );
    assert!(defined("kept"), "`used` still asks for the definition");
}

/// A `#pragma dylib` in the unit's own source is a load-time
/// dependency and reaches `DT_NEEDED` with no symbol bound through it.
/// It is the only way a program names a library it reaches by runtime
/// lookup -- `dlsym`, or a framework whose initializer must run before
/// a name resolves -- so pruning it leaves the library unloaded and the
/// lookup failing at run time.
#[test]
fn a_source_declared_dylib_records_a_needed_entry() {
    for target in ["linux-x64", "linux-aarch64"] {
        let dir = tempdir(&format!("declared-dylib-{target}"));
        let src = write_source(
            &dir,
            "t.c",
            "#pragma dylib(libm, \"libm.so.6\")\n\
             int main(void) { return 0; }\n",
        );
        let exe = dir.join("t");
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .arg("-q")
                .arg(&src)
                .arg("-o")
                .arg(&exe)
                .current_dir(&dir),
            "declared-dylib link",
        );
        let needed = elf_needed(&std::fs::read(&exe).expect("read image"));
        assert!(
            needed.iter().any(|n| n == "libm.so.6"),
            "{target}: the source declared libm.so.6, got {needed:?}"
        );
    }
}

/// An assembler section flag letter the object writer cannot
/// reproduce is a diagnostic, not a silent drop that would emit a
/// section with the wrong permissions.
#[test]
fn unknown_asm_section_flag_is_diagnosed() {
    let dir = tempdir("asm-section-flag");
    let src = write_source(
        &dir,
        "t.c",
        "__asm__(\".pushsection .excl.tab,\\\"awe\\\",@progbits\\n\"\n\
         \"       .long 1\\n\"\n\
         \"       .popsection\\n\");\n\
         int main(void) { return 0; }\n",
    );
    let out = Command::new(badc())
        .args(["-c", "--target=linux-x64", "-o"])
        .arg(dir.join("t.o"))
        .arg(&src)
        .current_dir(&dir)
        .output()
        .expect("run badc");
    assert!(
        !out.status.success(),
        "expected the `e` flag to be rejected"
    );
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("flag `e`") && err.contains(".excl.tab"),
        "diagnostic should name the section and the flag: {err}",
    );
}

/// Two assembler statements that give one section different types are
/// refused as a changed section type, not as an internal error.
#[test]
fn a_section_type_changed_across_asm_statements_is_diagnosed() {
    let dir = tempdir("asm-section-type");
    let src = write_source(
        &dir,
        "t.c",
        "__asm__(\".section .x,\\\"a\\\",@progbits\\n.byte 1\\n.previous\");\n\
         __asm__(\".section .x,\\\"a\\\",@nobits\\n.zero 1\\n.previous\");\n\
         int main(void) { return 0; }\n",
    );
    let out = Command::new(badc())
        .args(["-c", "--target=linux-x64", "-o"])
        .arg(dir.join("t.o"))
        .arg(&src)
        .current_dir(&dir)
        .output()
        .expect("run badc");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!out.status.success(), "the second type must be refused");
    assert!(
        err.contains("changed section type for `.x`") && !err.contains("internal"),
        "{err}"
    );
}

/// An absolute 32-bit reference resolves to a fixed address, which a
/// position-independent image cannot promise. The `-c` object carries
/// the relocation (its shape is locked in the linker tests); linking it
/// into an executable names the constraint rather than reporting a
/// missing patcher.
#[test]
fn absolute_text_reloc_is_rejected_for_a_pie() {
    let dir = tempdir("abs-text-reloc-pie");
    let src = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("tests")
        .join("fixtures")
        .join("c")
        .join("file_scope_asm_sym_mem.c");
    run(
        Command::new(badc())
            .args(["-c", "--target=linux-x64", "-o"])
            .arg(dir.join("t.o"))
            .arg(&src)
            .current_dir(&dir),
        "compile to an object",
    );
    let out = Command::new(badc())
        .args(["--target=linux-x64", "-o"])
        .arg(dir.join("prog"))
        .arg(&src)
        .current_dir(&dir)
        .output()
        .expect("run badc");
    assert!(
        !out.status.success(),
        "expected the PIE link to be rejected"
    );
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("R_X86_64_32S")
            && err.contains("per_slot_base")
            && err.contains("position-independent"),
        "diagnostic should name the relocation, the symbol and the constraint: {err}",
    );
    // Same constraint, different output kind: the diagnostic says "shared
    // object" here, and the reason it gives is the reference's, not a
    // missing patcher's.
    let out = Command::new(badc())
        .args(["--target=linux-x64", "--shared", "-o"])
        .arg(dir.join("libt.so"))
        .arg(&src)
        .current_dir(&dir)
        .output()
        .expect("run badc");
    assert!(
        !out.status.success(),
        "expected the shared-object link to be rejected"
    );
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("R_X86_64_32S")
            && err.contains("shared object")
            && !err.contains("unsupported"),
        "diagnostic should name the relocation and the output kind: {err}",
    );
}

/// The same relocation where the output format admits it: PE rebases
/// every section through `.reloc`, so an assembler `movabsq $sym, %reg`
/// links. The field takes the symbol's preferred VA and the image
/// carries an `IMAGE_REL_BASED_DIR64` entry for it, which is what the
/// Windows loader applies after sliding the image.
#[test]
fn absolute_text_reloc_links_and_rebases_in_a_pe() {
    let dir = tempdir("abs-text-reloc-pe");
    let asm = write_source(
        &dir,
        "gd.s",
        "\t.text\n\
         \t.globl get_gdata\n\
         get_gdata:\n\
         \tmovabsq $gdata, %rax\n\
         \tmovl (%rax), %eax\n\
         \tret\n\
         \t.data\n\
         \t.globl gdata\n\
         gdata:\n\
         \t.long 42\n",
    );
    let main = write_source(
        &dir,
        "m.c",
        "int get_gdata(void);\nint main(void) { return get_gdata(); }\n",
    );
    for src in [&asm, &main] {
        run(
            Command::new(badc())
                .args(["-c", "--target=windows-x64", "-o"])
                .arg(dir.join(src.with_extension("o").file_name().unwrap()))
                .arg(src)
                .current_dir(&dir),
            "compile to an object",
        );
    }
    let exe = dir.join("prog.exe");
    run(
        Command::new(badc())
            .args(["--target=windows-x64", "-o"])
            .arg(&exe)
            .arg(dir.join("m.o"))
            .arg(dir.join("gd.o"))
            .current_dir(&dir),
        "link the PE",
    );
    let image = std::fs::read(&exe).expect("read the PE");
    let u16le = |o: usize| u16::from_le_bytes(image[o..o + 2].try_into().unwrap()) as usize;
    let u32le = |o: usize| u32::from_le_bytes(image[o..o + 4].try_into().unwrap());
    let pe = u32le(0x3c) as usize;
    let opt = pe + 24;
    let image_base = u64::from_le_bytes(image[opt + 24..opt + 32].try_into().unwrap());
    let sect = opt + u16le(pe + 20);
    // (name, rva, raw offset, raw size) per section header.
    let secs: Vec<(String, u32, usize, usize)> = (0..u16le(pe + 6))
        .map(|i| {
            let o = sect + i * 40;
            let end = image[o..o + 8].iter().position(|&b| b == 0).unwrap_or(8);
            let name = String::from_utf8_lossy(&image[o..o + end]).into_owned();
            (
                name,
                u32le(o + 12),
                u32le(o + 20) as usize,
                u32le(o + 16) as usize,
            )
        })
        .collect();
    let find = |n: &str| secs.iter().find(|s| s.0 == n).expect("section");
    let (_, text_rva, text_off, text_size) = *find(".text");
    let (_, data_rva, data_off, data_size) = *find(".data");
    // The `movabsq` immediate is the eight bytes after its two-byte
    // REX + opcode prefix; the object defines nothing else absolute.
    let body = &image[text_off..text_off + text_size];
    let site = body
        .windows(2)
        .position(|w| w == [0x48, 0xb8])
        .expect("movabsq in .text")
        + 2;
    let value = u64::from_le_bytes(body[site..site + 8].try_into().unwrap());
    // The field must name `gdata` itself: its preferred VA lands
    // inside `.data` and the word there is the initializer.
    let target = (value - image_base) as usize;
    assert!(
        target >= data_rva as usize && target + 4 <= data_rva as usize + data_size,
        "the field must hold a `.data` VA, got {value:#x}"
    );
    let at = data_off + target - data_rva as usize;
    assert_eq!(u32le(at), 42, "the field must reach `gdata`");
    let (_, reloc_rva, reloc_off, _) = *find(".reloc");
    let reloc_size = u32le(opt + 112 + 5 * 8 + 4) as usize;
    assert_ne!(
        reloc_size, 0,
        "the image must carry a base-relocation table"
    );
    assert_eq!(u32le(opt + 112 + 5 * 8), reloc_rva, "reloc directory rva");
    let want = text_rva + site as u32;
    let mut found = false;
    let mut off = 0usize;
    while off + 8 <= reloc_size {
        let page = u32le(reloc_off + off);
        let size = u32le(reloc_off + off + 4) as usize;
        assert!(size >= 8, "malformed .reloc block");
        for j in 0..(size - 8) / 2 {
            let e = u16le(reloc_off + off + 8 + j * 2) as u16;
            // Type 10 is IMAGE_REL_BASED_DIR64.
            found |= e >> 12 == 10 && page + (e & 0xfff) as u32 == want;
        }
        off += size;
    }
    assert!(found, "no DIR64 base relocation covering rva {want:#x}");
}

/// A PE image's `_load_config_used` -- the MSVC and WDK runtimes' load-config
/// structure, which names the control-flow-guard tables -- links with those
/// symbols 0 and no base relocation on them, as link.exe and lld-link define
/// them for an image without `/guard:cf`, and the load-config data directory
/// points at it with the size its first field states.
#[test]
fn a_load_config_structure_takes_the_guard_symbols_and_its_directory() {
    let dir = tempdir("a_load_config_structure_takes_the_guard_symbols_and_its_directory");
    write_source(
        &dir,
        "lc.c",
        "extern char __guard_fids_table[], __guard_fids_count[], __guard_flags[];\n\
         struct load_config { unsigned size, stamp; void *fids, *count, *flags; };\n\
         const struct load_config _load_config_used = {\n\
             sizeof(struct load_config), 0, __guard_fids_table, __guard_fids_count, __guard_flags};\n\
         int main(void) { return _load_config_used.size != sizeof(struct load_config); }\n",
    );
    for target in ["windows-x64", "windows-arm64"] {
        run(
            Command::new(badc())
                .args([&format!("--target={target}"), "lc.c", "-o", "lc.exe"])
                .current_dir(&dir),
            "link",
        );
        let image = std::fs::read(dir.join("lc.exe")).expect("read image");
        let u32le = |o: usize| u32::from_le_bytes(image[o..o + 4].try_into().unwrap());
        let opt = u32le(0x3c) as usize + 24;
        let (rva, size) = (u32le(opt + 192), u32le(opt + 196));
        assert_eq!(size, 32, "{target}: the directory's size");
        let at = pe_rva_offset(&image, rva).expect("the directory in a section");
        assert_eq!(u32le(at), 32, "{target}: the directory names the structure");
        let (_, _, dir64) = pe_layout(&image);
        for field in [8, 16, 24] {
            let value = u64::from_le_bytes(image[at + field..at + field + 8].try_into().unwrap());
            assert_eq!(value, 0, "{target}: field {field}");
            assert!(
                !dir64.contains(&(rva + field as u32)),
                "{target}: field {field} relocated"
            );
        }
    }
}

/// A library's `_load_config_used` joins a PE image though nothing names
/// it, as link.exe takes it: the kernel's loader seeds a driver's stack
/// cookie through the directory, and the WDK's `__security_init_cookie`
/// fails fast where it did not.
#[test]
fn a_librarys_load_config_structure_joins_the_image_unnamed() {
    let dir = tempdir("a_librarys_load_config_structure_joins_the_image_unnamed");
    write_source(
        &dir,
        "lc.c",
        "unsigned long long cookie = 0x2B992DDFA232;\n\
         struct load_config { unsigned size, stamp; void *pad[11]; unsigned long long *cookie; };\n\
         const struct load_config _load_config_used = {sizeof(struct load_config), 0, {0}, &cookie};\n",
    );
    write_source(&dir, "main.c", "int main(void) { return 0; }\n");
    for target in ["windows-x64", "windows-arm64"] {
        let t = format!("--target={target}");
        run(
            Command::new(badc())
                .args([&t, "-c", "lc.c", "-o", "lc.o"])
                .current_dir(&dir),
            "compile",
        );
        std::fs::remove_file(dir.join("liblc.a")).ok();
        run(
            Command::new(badc())
                .args(["--ar", "rcs", "liblc.a", "lc.o"])
                .current_dir(&dir),
            "archive",
        );
        run(
            Command::new(badc())
                .args([&t, "main.c", "liblc.a", "-o", "main.exe"])
                .current_dir(&dir),
            "link",
        );
        let image = std::fs::read(dir.join("main.exe")).expect("read image");
        let u32le = |o: usize| u32::from_le_bytes(image[o..o + 4].try_into().unwrap());
        let opt = u32le(0x3c) as usize + 24;
        let (rva, size) = (u32le(opt + 192), u32le(opt + 196));
        assert_eq!(size, 104, "{target}: the directory's size");
        let at = pe_rva_offset(&image, rva).expect("the directory in a section");
        assert_eq!(
            u32le(at),
            104,
            "{target}: the directory names the structure"
        );
    }
}

/// `--guard-cf` (link.exe's `/guard:cf`): a PE image claims Control Flow
/// Guard and lists, sorted, the functions an indirect call may enter -- each
/// one a reference other than a call names, and the entry point -- and not
/// one that is only called. With no library's load-config directory, the
/// runtime supplies one, whose guard fields hold the table's rebased address,
/// its count and the flags.
#[test]
fn a_guard_cf_image_lists_the_functions_an_indirect_call_may_enter() {
    let dir = tempdir("a_guard_cf_image_lists_the_functions_an_indirect_call_may_enter");
    write_source(
        &dir,
        "g.c",
        "int taken_in_data(int x) { return x * x; }\n\
         int taken_in_code(int x) { return -x; }\n\
         int only_called(int x) { return x + 1; }\n\
         int (*table[])(int) = { taken_in_data };\n\
         int (*pick(void))(int) { return taken_in_code; }\n\
         int main(int argc, char **argv) {\n\
             (void)argv;\n\
             return table[0](argc) + pick()(argc) + only_called(argc);\n\
         }\n",
    );
    for target in ["windows-x64", "windows-arm64"] {
        let t = format!("--target={target}");
        let args = [&t, "-Wl,--guard-cf", "-Wl,-Map=g.map", "g.c", "-o", "g.exe"];
        run(Command::new(badc()).args(args).current_dir(&dir), "link");
        let image = std::fs::read(dir.join("g.exe")).expect("read image");
        let map = std::fs::read_to_string(dir.join("g.map")).expect("read map");
        let addr = |name: &str| {
            let line = map
                .lines()
                .find(|l| l.split_whitespace().nth(1) == Some(name));
            let word = line.and_then(|l| l.split_whitespace().next()).expect(name);
            u64::from_str_radix(word.trim_start_matches("0x"), 16).expect(name)
        };
        let u16le = |o: usize| u16::from_le_bytes(image[o..o + 2].try_into().unwrap());
        let u32le = |o: usize| u32::from_le_bytes(image[o..o + 4].try_into().unwrap());
        let u64le = |o: usize| u64::from_le_bytes(image[o..o + 8].try_into().unwrap());
        let opt = u32le(0x3c) as usize + 24;
        assert_ne!(u16le(opt + 70) & 0x4000, 0, "{target}: GUARD_CF");
        let (base, _, dir64) = pe_layout(&image);
        let rva = u32le(opt + 192);
        let at = pe_rva_offset(&image, rva).expect("the directory in a section");
        assert_eq!(u32le(at), 0x140, "{target}: the directory's size");
        let (table, count, flags) = (u64le(at + 0x80), u64le(at + 0x88), u64le(at + 0x90));
        assert!(
            dir64.contains(&(rva + 0x80)),
            "{target}: table address rebased"
        );
        assert_eq!(flags, 0x500, "{target}: instrumented, table present");
        let start = pe_rva_offset(&image, (table - base) as u32).expect("the table");
        let entries: Vec<u64> = (0..count as usize)
            .map(|k| base + u64::from(u32le(start + 4 * k)))
            .collect();
        assert!(entries.windows(2).all(|w| w[0] < w[1]), "{target}: sorted");
        // The system's bitmap covers code in 16-byte blocks.
        assert!(entries.iter().all(|e| e % 16 == 0), "{target}: 16-aligned");
        let entry = base + u64::from(u32le(opt + 16));
        for (name, want) in [
            ("taken_in_data", true),
            ("taken_in_code", true),
            ("only_called", false),
            ("pick", false),
        ] {
            assert_eq!(entries.contains(&addr(name)), want, "{target}: {name}");
        }
        assert!(entries.contains(&entry), "{target}: the entry point");
    }
}

/// `--guard-cf` lists the call targets of a PE image only, and the loader
/// reads them through the load-config directory, so a link whose directory
/// does not name the guard table is refused.
#[test]
fn guard_cf_needs_a_pe_image_whose_load_config_names_the_table() {
    let dir = tempdir("guard_cf_needs_a_pe_image_whose_load_config_names_the_table");
    write_source(&dir, "main.c", "int main(void) { return 0; }\n");
    write_source(
        &dir,
        "lc.c",
        "struct load_config { unsigned size, stamp; void *pad[14]; };\n\
         const struct load_config _load_config_used = {sizeof(struct load_config)};\n\
         int main(void) { return 0; }\n",
    );
    for (target, src, want) in [
        ("linux-x64", "main.c", "PE image only"),
        ("windows-x64", "lc.c", "names `__guard_fids_table`"),
    ] {
        let t = format!("--target={target}");
        let out = Command::new(badc())
            .args([&t, "-Wl,--guard-cf", src, "-o", "a.out"])
            .current_dir(&dir)
            .output()
            .expect("badc");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && stderr.contains(want),
            "{target}: {stderr}"
        );
    }
}

/// A `--guard-cf` image loads in a process created under strict Control
/// Flow Guard, and the system's checks of calls into it hold for the
/// functions it hands out: a sort comparator, an imported function as one,
/// a thread's start, a `__try` filter and an exit handler. A comparator one
/// byte into a function stops the process with a fast fail; an image
/// linked without the option is refused.
#[cfg(windows)]
#[test]
fn a_guard_cf_image_runs_under_strict_control_flow_guard() {
    let dir = tempdir("a_guard_cf_image_runs_under_strict_control_flow_guard");
    write_source(
        &dir,
        "launch.c",
        "#include <windows.h>\n\
         #include <stdio.h>\n\
         int main(int argc, char **argv) {\n\
             DWORD64 policy[2] = {PROCESS_CREATION_MITIGATION_POLICY_CONTROL_FLOW_GUARD_ALWAYS_ON,\n\
                 PROCESS_CREATION_MITIGATION_POLICY2_STRICT_CONTROL_FLOW_GUARD_ALWAYS_ON};\n\
             SIZE_T size = 0;\n\
             InitializeProcThreadAttributeList(NULL, 1, 0, &size);\n\
             LPPROC_THREAD_ATTRIBUTE_LIST list = HeapAlloc(GetProcessHeap(), 0, size);\n\
             InitializeProcThreadAttributeList(list, 1, 0, &size);\n\
             UpdateProcThreadAttribute(list, 0, PROC_THREAD_ATTRIBUTE_MITIGATION_POLICY,\n\
                 policy, sizeof policy, NULL, NULL);\n\
             STARTUPINFOEXA si = {0};\n\
             si.StartupInfo.cb = sizeof si;\n\
             si.lpAttributeList = list;\n\
             PROCESS_INFORMATION pi;\n\
             char cmd[1024];\n\
             snprintf(cmd, sizeof cmd, \"%s %s\", argv[1], argc > 2 ? argv[2] : \"\");\n\
             if (!CreateProcessA(NULL, cmd, NULL, NULL, FALSE, EXTENDED_STARTUPINFO_PRESENT,\n\
                     NULL, NULL, &si.StartupInfo, &pi)) {\n\
                 printf(\"refused %lu\", GetLastError());\n\
                 return 0;\n\
             }\n\
             WaitForSingleObject(pi.hProcess, INFINITE);\n\
             DWORD code = 0;\n\
             GetExitCodeProcess(pi.hProcess, &code);\n\
             printf(\"exit %#lx\", code);\n\
             return 0;\n\
         }\n",
    );
    write_source(
        &dir,
        "guarded.c",
        "#include <windows.h>\n\
         #include <stdlib.h>\n\
         #include <string.h>\n\
         typedef int (*cmp_fn)(const void *, const void *);\n\
         static int ok;\n\
         static int by_value(const void *a, const void *b) {\n\
             return *(const int *)a - *(const int *)b;\n\
         }\n\
         static DWORD WINAPI worker(LPVOID p) { *(int *)p = 7; return 0; }\n\
         static void at_exit(void) { _exit(ok ? 42 : 1); }\n\
         static int filter(unsigned long code) {\n\
             return code == EXCEPTION_ACCESS_VIOLATION;\n\
         }\n\
         int main(int argc, char **argv) {\n\
             (void)argv;\n\
             int v[] = {3, 1, 2};\n\
             cmp_fn cmp = argc > 1 ? (cmp_fn)((char *)by_value + 1) : by_value;\n\
             qsort(v, 3, sizeof *v, cmp);\n\
             char words[3][8] = {\"pear\", \"fig\", \"apple\"};\n\
             qsort(words, 3, sizeof words[0], (cmp_fn)strcmp);\n\
             int seen = 0, caught = 0;\n\
             HANDLE t = CreateThread(NULL, 0, worker, &seen, 0, NULL);\n\
             WaitForSingleObject(t, INFINITE);\n\
             __try { *(volatile int *)0 = 1; }\n\
             __except (filter(GetExceptionCode())) { caught = 1; }\n\
             ok = v[0] == 1 && v[2] == 3 && !strcmp(words[0], \"apple\") && seen == 7 && caught;\n\
             atexit(at_exit);\n\
             return 0;\n\
         }\n",
    );
    run(
        Command::new(badc())
            .args(["launch.c", "-o", "launch.exe"])
            .current_dir(&dir),
        "launcher",
    );
    for (exe, flags) in [("guarded.exe", &["-Wl,--guard-cf"][..]), ("plain.exe", &[])] {
        run(
            Command::new(badc())
                .args(flags)
                .args(["guarded.c", "-o", exe])
                .current_dir(&dir),
            exe,
        );
    }
    for (exe, arg, want) in [
        ("guarded.exe", "", "exit 0x2a"),
        ("guarded.exe", "x", "exit 0xc0000409"),
        ("plain.exe", "", "refused 1657"),
    ] {
        let launcher = Command::new(dir.join("launch.exe"))
            .args([dir.join(exe).to_str().unwrap(), arg])
            .current_dir(&dir)
            .output()
            .expect("launch");
        assert_eq!(
            String::from_utf8_lossy(&launcher.stdout),
            want,
            "{exe} {arg}"
        );
    }
}

/// `-mguard=cf` checks the image's own indirect calls: each one -- register
/// and stack arguments, mixed floating-point ones, an aggregate returned in
/// memory, a variadic callee, one that leaves by `longjmp` -- reaches its
/// target through the check, and a pointer four bytes into a function stops
/// the process with a fast fail. Windows enforces the guard in a process
/// whose image claims it, so the image runs as it is.
#[cfg(windows)]
#[test]
fn an_mguard_cf_image_checks_its_own_indirect_calls() {
    let dir = tempdir("an_mguard_cf_image_checks_its_own_indirect_calls");
    write_source(
        &dir,
        "calls.c",
        "#include <setjmp.h>\n\
         #include <stdarg.h>\n\
         #include <stdio.h>\n\
         typedef struct { long long a, b, c, d; } big;\n\
         static int add2(int a, int b) { return a + b; }\n\
         static double fmix(double a, int b, float c, double d, double e) { return a + b + c + d + e; }\n\
         static int many(int a, int b, int c, int d, int e, int f, int g, int h, int i, int j) {\n\
             return a + b + c + d + e + f + g + h + i + j;\n\
         }\n\
         static big mkbig(long long x) { big r = {x, x + 1, x + 2, x + 3}; return r; }\n\
         static int sumv(int n, ...) {\n\
             va_list ap;\n\
             va_start(ap, n);\n\
             int s = 0;\n\
             while (n--) s += va_arg(ap, int);\n\
             va_end(ap);\n\
             return s;\n\
         }\n\
         static jmp_buf jb;\n\
         static void jump(int v) { longjmp(jb, v); }\n\
         int main(int argc, char **argv) {\n\
             (void)argv;\n\
             int (*volatile p2)(int, int) = add2;\n\
             double (*volatile pf)(double, int, float, double, double) = fmix;\n\
             int (*volatile pm)(int, int, int, int, int, int, int, int, int, int) = many;\n\
             big (*volatile pb)(long long) = mkbig;\n\
             int (*volatile pv)(int, ...) = sumv;\n\
             void (*volatile pj)(int) = jump;\n\
             if (argc > 1) p2 = (int (*)(int, int))((char *)add2 + 4);\n\
             int r = p2(1, 2);\n\
             double d = pf(1.5, 2, 3.0f, 4.0, 5.0);\n\
             int m = pm(1, 2, 3, 4, 5, 6, 7, 8, 9, 10);\n\
             big b = pb(10);\n\
             int v = pv(3, 1, 2, 3);\n\
             int j = setjmp(jb);\n\
             if (!j) pj(5);\n\
             printf(\"%d %g %d %lld %d %d\\n\", r, d, m, b.d, v, j);\n\
             return !(r == 3 && d == 15.5 && m == 55 && b.d == 13 && v == 6 && j == 5);\n\
         }\n",
    );
    for opt in ["-O0", "-O"] {
        run(
            Command::new(badc())
                .args([opt, "-mguard=cf", "calls.c", "-o", "calls.exe"])
                .current_dir(&dir),
            "link",
        );
        let out = Command::new(dir.join("calls.exe")).output().expect("run");
        assert!(out.status.success(), "{opt}: {:?}", out.status);
        let stdout = String::from_utf8_lossy(&out.stdout);
        assert_eq!(stdout.trim_end(), "3 15.5 55 13 6 5", "{opt}");
        let out = Command::new(dir.join("calls.exe"))
            .arg("x")
            .output()
            .expect("run");
        // STATUS_STACK_BUFFER_OVERRUN, the code `__fastfail` ends a process with.
        assert_eq!(
            out.status.code().map(|c| c as u32),
            Some(0xC000_0409),
            "{opt}"
        );
    }
}

/// `-mguard=cf` checks through the Windows loader's guard, takes the place
/// of `-mindirect-branch=` at an indirect call, and needs an image badc
/// links.
#[test]
fn mguard_cf_is_refused_where_it_cannot_check() {
    let dir = tempdir("mguard_cf_is_refused_where_it_cannot_check");
    write_source(&dir, "a.c", "int main(void) { return 0; }\n");
    for (args, want) in [
        (
            &["--target=linux-x64", "-mguard=cf"][..],
            "linux-x64 has none",
        ),
        (
            &[
                "--target=windows-x64",
                "-mguard=cf",
                "-mindirect-branch=thunk-extern",
            ][..],
            "both decide how an indirect call transfers",
        ),
        (
            &["--target=windows-x64", "-mguard=xfg"][..],
            "unsupported argument `xfg`",
        ),
    ] {
        let out = Command::new(badc())
            .args(args)
            .args(["-c", "a.c", "-o", "a.o"])
            .current_dir(&dir)
            .output()
            .expect("badc");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && stderr.contains(want),
            "{args:?}: {stderr}"
        );
    }
}

/// A PE image's preferred base, its sections as `(rva, file offset, raw
/// size)`, and the RVAs its `IMAGE_REL_BASED_DIR64` entries cover.
fn pe_layout(image: &[u8]) -> (u64, Vec<(u32, usize, usize)>, Vec<u32>) {
    let u16le = |o: usize| u16::from_le_bytes(image[o..o + 2].try_into().unwrap()) as usize;
    let u32le = |o: usize| u32::from_le_bytes(image[o..o + 4].try_into().unwrap());
    let pe = u32le(0x3c) as usize;
    let opt = pe + 24;
    let base = u64::from_le_bytes(image[opt + 24..opt + 32].try_into().unwrap());
    let table = opt + u16le(pe + 20);
    let secs: Vec<(u32, usize, usize)> = (0..u16le(pe + 6))
        .map(|i| table + i * 40)
        .map(|o| {
            (
                u32le(o + 12),
                u32le(o + 20) as usize,
                u32le(o + 16) as usize,
            )
        })
        .collect();
    let (reloc_rva, reloc_size) = (u32le(opt + 152), u32le(opt + 156) as usize);
    let mut dir64 = Vec::new();
    if let Some(&(rva, at, _)) = secs.iter().find(|s| s.0 == reloc_rva && reloc_size != 0) {
        let at = at + (reloc_rva - rva) as usize;
        let mut off = 0;
        while off + 8 <= reloc_size {
            let (page, size) = (u32le(at + off), u32le(at + off + 4) as usize);
            for j in 0..(size - 8) / 2 {
                let e = u16le(at + off + 8 + j * 2) as u32;
                if e >> 12 == 10 {
                    dir64.push(page + (e & 0xfff));
                }
            }
            off += size;
        }
    }
    (base, secs, dir64)
}

/// Each arm64 `.pdata` entry's start RVA and its packed word or unwind codes.
fn arm64_pdata(image: &[u8]) -> Vec<(u32, Result<u32, Vec<u8>>)> {
    let u32le = |o: usize| u32::from_le_bytes(image[o..o + 4].try_into().unwrap());
    let (_, secs, _) = pe_layout(image);
    let at = |rva: u32| {
        let &(s, off, _) = secs
            .iter()
            .find(|s| rva >= s.0 && ((rva - s.0) as usize) < s.2)
            .expect("rva in a section");
        off + (rva - s) as usize
    };
    let opt = u32le(0x3c) as usize + 24;
    let (dir, size) = (u32le(opt + 136), u32le(opt + 140));
    (0..size / 8)
        .map(|k| {
            let entry = at(dir) + k as usize * 8;
            let data = u32le(entry + 4);
            if data & 3 != 0 {
                return (u32le(entry), Ok(data));
            }
            let (x, header) = (at(data), u32le(at(data)));
            let words = (header >> 27) as usize;
            // The epilog scopes precede the codes unless the header holds
            // the one epilog (the E bit).
            let scopes = if header & 1 << 21 != 0 {
                0
            } else {
                (header >> 22) as usize & 31
            };
            let codes = x + 4 + 4 * scopes;
            (u32le(entry), Err(image[codes..codes + words * 4].to_vec()))
        })
        .collect()
}

/// Each badc function of a windows-arm64 image takes an `.xdata` record whose
/// codes describe its prologue up to where x29 is set (Microsoft, "ARM64
/// exception handling"), in each frame shape and with a variadic area; packed
/// frameless entries cover only code no frame is set in.
#[test]
fn each_arm64_function_takes_an_entry_describing_its_prologue() {
    let dir = tempdir("arm64-pdata");
    write_source(
        &dir,
        "u.c",
        "#include <stdarg.h>\n\
         int ext(int x) { return x; }\n\
         int small(int x) { return ext(x) + 1; }\n\
         int many(int a, int b, int c, int d)\n\
         { int e = ext(a), f = ext(b), g = ext(c), h = ext(d);\n\
           return ext(e + f) + ext(g + h) + a + b + c + d + e + f + g + h; }\n\
         int var(int n, ...)\n\
         { va_list ap; va_start(ap, n); int s = 0;\n\
           for (int i = 0; i < n; i++) s += va_arg(ap, int);\n\
           va_end(ap); return s; }\n\
         int main(void) { return small(1) + many(1, 2, 3, 4) + var(2, 3, 4) > 0 ? 0 : 1; }\n",
    );
    let exe = dir.join("u.exe");
    run(
        Command::new(badc())
            .args(["--target=windows-arm64", "u.c", "-o"])
            .arg(&exe)
            .current_dir(&dir),
        "link",
    );
    let image = std::fs::read(&exe).unwrap();
    let entries = arm64_pdata(&image);
    let (_, secs, _) = pe_layout(&image);
    let &(text_rva, text_off, text_len) = &secs[0];
    let word = |rva: u32| {
        let o = text_off + (rva - text_rva) as usize;
        u32::from_le_bytes(image[o..o + 4].try_into().unwrap())
    };
    // The entry covering `rva`: the last one starting at or before it.
    let covering = |rva: u32| entries.iter().rev().find(|e| e.0 <= rva).expect("covered");
    let mut shapes = [false; 3];
    for k in 0..text_len as u32 / 4 {
        let rva = text_rva + k * 4;
        let w = word(rva);
        // `add x29, sp, #imm`.
        if w & 0xFFC0_03FF != 0x9100_03FD {
            continue;
        }
        let (begin, data) = covering(rva);
        let Err(codes) = data else {
            panic!("x29 is set at {rva:#x} under the packed entry at {begin:#x}");
        };
        let first = word(*begin);
        if first == 0xA9BF_7BFD {
            assert_eq!(codes[..3], [0xE1, 0x81, 0xE4], "{begin:#x}");
            shapes[0] = true;
        } else if first & 0xFF80_03FF == 0xD100_03FF {
            let alloc = ((first >> 10) & 0xFFF) / 16;
            let end = codes.iter().position(|&c| c == 0xE4).unwrap();
            assert_eq!(codes[..2], [0xE1, 0x81], "{begin:#x}");
            assert!(
                codes[2..end - 1].iter().all(|&c| c == 0xE3),
                "{begin:#x}: {codes:02x?}"
            );
            assert_eq!(u32::from(codes[end - 1]), alloc, "{begin:#x}");
            shapes[1] = true;
        } else {
            let k = ((w >> 10) & 0xFFF) / 8;
            assert_eq!(codes[..3], [0xE2, k as u8, 0x40 | k as u8], "{begin:#x}");
            shapes[2] = true;
        }
    }
    assert_eq!(shapes, [true; 3], "every prologue shape is in the image");
}

/// `__ImageBase` is the image's own address, its DOS header, as link.exe
/// and lld-link define it: an address constant naming it holds the
/// preferred base plus its addend under a DIR64 entry, and an arm64
/// `adrp` / `add` pair names RVA 0 plus its addend.
#[test]
fn the_image_base_is_the_dos_headers_address_in_code_and_data() {
    let dir = tempdir("pe-image-base");
    const TAG: u64 = 0x6573_6162_6567_616d;
    let src = write_source(
        &dir,
        "ib.c",
        "extern char __ImageBase;\n\
         struct { unsigned long long tag; char *base, *third; } slots = {\n\
         0x657361626567616dULL, &__ImageBase, &__ImageBase + 2 };\n\
         _Thread_local char *second = &__ImageBase + 1;\n\
         int main(void) {\n\
         char *r = &__ImageBase;\n\
         return r[0] == 'M' && r[1] == 'Z' && slots.base == r && slots.third == r + 2\n\
         && second == r + 1 ? 0 : 1;\n\
         }\n",
    );
    const MARKER: u64 = 0x3631_6573_6162_6761;
    let asm = write_source(
        &dir,
        "a64.s",
        "\t.text\n\t.globl image_base_16\nimage_base_16:\n\
         \tadrp\tx0, __ImageBase+16\n\
         \tadd\tx0, x0, #:lo12:__ImageBase+16\n\
         \tret\n\
         \t.quad\t0x3631657361626761\n",
    );
    for target in ["windows-x64", "windows-arm64"] {
        let obj = dir.join(format!("ib-{target}.o"));
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .args(["-c", "-o"])
                .args([&obj, &src]),
            "compile the unit",
        );
        // The unit compiled in the link, its object, and on arm64 the unit
        // with an assembler `adrp` / `add` pair.
        let mut links = vec![vec![src.clone()], vec![obj]];
        if target == "windows-arm64" {
            links.push(vec![src.clone(), asm.clone()]);
        }
        for (k, inputs) in links.iter().enumerate() {
            let exe = dir.join(format!("ib-{target}-{k}.exe"));
            run(
                Command::new(badc())
                    .arg(format!("--target={target}"))
                    .arg("-o")
                    .arg(&exe)
                    .args(inputs),
                "link the image",
            );
            let image = std::fs::read(&exe).expect("read the PE");
            let (base, secs, dir64) = pe_layout(&image);
            let rva_of = |off: usize| {
                let &(rva, at, _) = secs
                    .iter()
                    .find(|s| (s.1..s.1 + s.2).contains(&off))
                    .expect("the offset is in a section");
                rva + (off - at) as u32
            };
            let word = |o: usize| u64::from_le_bytes(image[o..o + 8].try_into().unwrap());
            let at = image
                .windows(8)
                .position(|w| w == TAG.to_le_bytes())
                .expect("the tagged slots are in the image");
            assert_eq!(
                (word(at + 8), word(at + 16)),
                (base, base + 2),
                "{target} input {k}"
            );
            for slot in [at + 8, at + 16] {
                assert!(
                    dir64.contains(&rva_of(slot)),
                    "{target} input {k}: no DIR64 entry for the slot at rva {:#x}",
                    rva_of(slot)
                );
            }
            if inputs.len() == 1 {
                continue;
            }
            let words = words_before_marker(&image, MARKER, 3);
            let site = image
                .windows(8)
                .position(|w| w == MARKER.to_le_bytes())
                .unwrap()
                - 12;
            let (adrp, add) = (words[0], words[1]);
            let imm21 = (((adrp >> 5) & 0x7ffff) << 2) | ((adrp >> 29) & 3);
            let page = (i64::from(imm21) << 43) >> 31;
            let reached =
                (i64::from(rva_of(site)) & !0xfff) + page + i64::from((add >> 10) & 0xfff);
            assert_eq!(reached, 16, "adrp / add of `__ImageBase+16`");
        }
    }
    #[cfg(windows)]
    {
        let exe = dir.join("ib-host.exe");
        run(
            Command::new(badc()).arg("-o").arg(&exe).arg(&src),
            "link for the host",
        );
        let status = Command::new(&exe).status().expect("run the image");
        assert_eq!(
            status.code(),
            Some(0),
            "the program reads `MZ` at `__ImageBase`"
        );
    }
}

// Gated on Linux: the read-only data page only exists on the native ELF
// link path, and the test exec's the produced binary.
//
// A `&&label` dispatch table is filled by stores the declaration emits,
// so the storage is written during execution however it is qualified. Any
// `const` spelling that put it on a read-only page faults on the first
// store. Runs both optimization levels because placement is independent
// of the pipeline.
#[cfg(target_os = "linux")]
#[test]
fn const_label_address_table_storage_is_writable() {
    let dir = tempdir("const-label-table");
    let src = write_source(
        &dir,
        "t.c",
        "static int p(const unsigned char *c) {\n\
         static const void *const t[] = {&&A, &&B, &&H};\n\
         int a = 0, i = 0;\n\
         goto *t[c[i++]];\n\
         A: a += c[i++]; goto *t[c[i++]];\n\
         B: a += a; goto *t[c[i++]];\n\
         H: return a; }\n\
         static int q(const unsigned char *c) {\n\
         static void *const t[] = {&&A, &&B, &&H};\n\
         int a = 0, i = 0;\n\
         goto *t[c[i++]];\n\
         A: a += c[i++]; goto *t[c[i++]];\n\
         B: a += a; goto *t[c[i++]];\n\
         H: return a; }\n\
         static int r(const unsigned char *c) {\n\
         static const long t[] = {(long)&&A, (long)&&B, (long)&&H};\n\
         int a = 0, i = 0;\n\
         goto *(void *)t[c[i++]];\n\
         A: a += c[i++]; goto *(void *)t[c[i++]];\n\
         B: a += a; goto *(void *)t[c[i++]];\n\
         H: return a; }\n\
         int main(void) {\n\
         static const unsigned char g[] = {0, 5, 1, 2};\n\
         if (p(g) != 10) return 1;\n\
         if (p(g) != 10) return 2;\n\
         if (q(g) != 10) return 3;\n\
         if (r(g) != 10) return 4;\n\
         return 42; }\n",
    );
    for (opt, stem) in [(None, "prog"), (Some("-O"), "prog-opt")] {
        let exe = dir.join(stem);
        let mut cmd = Command::new(badc());
        cmd.arg("-o").arg(&exe);
        if let Some(o) = opt {
            cmd.arg(o);
        }
        run(cmd.arg(&src).current_dir(&dir), "build label table");
        let out = Command::new(&exe).output().expect("run prog");
        assert_eq!(
            out.status.code(),
            Some(42),
            "{stem}: label-address table storage must be writable (status {})",
            out.status
        );
    }
}

// A pc-relative record in a pushed data section whose addend puts the
// target below the symbol it is measured from (`(sym - 8)(%rip)`). The
// merged data-byte offset then falls outside the image, and `.rodata` /
// `.data` / `.bss` map to non-contiguous runtime regions, so the writer
// has to resolve the anchor and apply the difference to the address.
// The program reads back the committed disp32 fields.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn data_pcrel_target_below_its_anchor_symbol() {
    let dir = tempdir("data-pcrel-below-anchor");
    let src = write_source(
        &dir,
        "t.c",
        "long counter[2] = {42, 7};\n\
         extern const unsigned char tmpl;\n\
         __asm__(\".pushsection .rodata\\n\"\n\
         \t\".globl tmpl\\n\"\n\
         \t\"tmpl:\\n\"\n\
         \t\"leaq (counter - 8)(%rip), %rdx\\n\"\n\
         \t\"movq counter(%rip), %rax\\n\"\n\
         \t\".popsection\\n\");\n\
         static long disp32(const unsigned char *p) {\n\
         \tunsigned int v = (unsigned int)p[0] | ((unsigned int)p[1] << 8) |\n\
         \t\t((unsigned int)p[2] << 16) | ((unsigned int)p[3] << 24);\n\
         \treturn (long)(int)v; }\n\
         int main(void) {\n\
         \tconst unsigned char *t = &tmpl;\n\
         \tif ((const char *)(t + 7) + disp32(t + 3) != (const char *)counter - 8)\n\
         \t\treturn 1;\n\
         \tif ((const char *)(t + 14) + disp32(t + 10) != (const char *)counter)\n\
         \t\treturn 2;\n\
         \treturn 42; }\n",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(&src)
            .current_dir(&dir),
        "build data-pcrel below-anchor program",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(
        out.status.code(),
        Some(42),
        "committed disp32 does not reach the relocation target (status {})",
        out.status
    );
}

// A `dlopen`'d module resolves the host executable's symbols through
// its dynamic symbol table. Gated on POSIX (dlopen) and on a system C
// driver to build the module: the point is the cross-toolchain
// boundary an extension module actually crosses.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn dlopened_module_binds_host_data_and_bss_globals() {
    let cc = host_cc();
    let Some(cc) = cc else {
        eprintln!("skipping dlopened_module_binds_host_data_and_bss_globals: no system C driver");
        return;
    };
    let dir = tempdir("dlopen-host-globals");
    let host = write_source(
        &dir,
        "host.c",
        "#include <dlfcn.h>\n\
         #include <stdio.h>\n\
         int host_initialized = 7;\n\
         int host_zero;\n\
         char host_empty[] = \"\";\n\
         int host_fn(void) { return 11; }\n\
         int main(int argc, char **argv) {\n\
             void *h; int (*probe)(void);\n\
             host_zero = 3;\n\
             h = dlopen(argv[1], RTLD_NOW);\n\
             if (!h) { printf(\"dlopen: %s\\n\", dlerror()); return 1; }\n\
             probe = (int (*)(void))dlsym(h, \"probe\");\n\
             if (!probe) { printf(\"dlsym: %s\\n\", dlerror()); return 2; }\n\
             (void)argc; return probe(); }\n",
    );
    let module = write_source(
        &dir,
        "module.c",
        "extern int host_initialized;\n\
         extern int host_zero;\n\
         extern char host_empty[];\n\
         extern int host_fn(void);\n\
         int probe(void) {\n\
             return host_initialized + host_zero + host_empty[0] + host_fn(); }\n",
    );
    let exe = dir.join("host");
    run(
        Command::new(badc())
            // The data half of the export set is what a zero-init
            // global needs; the code half resolves `host_fn`.
            .arg("--export-all")
            .arg("--export-data")
            .arg("-o")
            .arg(&exe)
            .arg(&host)
            .current_dir(&dir),
        "link host executable",
    );
    let so = dir.join(if cfg!(target_os = "macos") {
        "module.dylib"
    } else {
        "module.so"
    });
    let mut build = Command::new(cc);
    build.arg("-shared").arg("-fPIC").arg("-o").arg(&so);
    if cfg!(target_os = "macos") {
        build.arg("-undefined").arg("dynamic_lookup");
    }
    run(build.arg(&module).current_dir(&dir), "build module");

    let out = Command::new(&exe)
        .arg(&so)
        .output()
        .expect("run host executable");
    assert_eq!(
        out.status.code(),
        Some(21),
        "the module must bind the host's .data, .bss and .text globals \
         (stdout {:?})",
        String::from_utf8_lossy(&out.stdout)
    );
}

// Arguments with 16-byte alignment cross between badc and the system C
// compiler in both directions, each side calling the other's functions
// through pointers: `__int128` after one, five and seven general-register
// arguments and read by `va_arg` after one and eight general slots, and a
// struct aligned to 16 only by its own attribute in registers and on the stack.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn align16_arguments_cross_the_system_compiler_boundary() {
    let cc = host_cc();
    let Some(cc) = cc else {
        eprintln!(
            "skipping align16_arguments_cross_the_system_compiler_boundary: no system C driver"
        );
        return;
    };
    let dir = tempdir("align16-interop");
    let common = "#include <stdarg.h>\n\
        typedef __int128 i128;\n\
        typedef long long ll;\n\
        static ll fold(i128 a) { return (ll)(a >> 64) * 1000 + (ll)a; }\n\
        static ll one(void *ctx, i128 a, ll c) { return fold(a) + c * 7 + (ctx != 0); }\n\
        static ll five(ll r0, ll r1, ll r2, ll r3, ll r4, i128 a, ll c)\n\
        { return fold(a) + c * 7 + r0 + r1 + r2 + r3 + r4; }\n\
        static ll seven(ll r0, ll r1, ll r2, ll r3, ll r4, ll r5, ll r6, i128 a, ll c)\n\
        { return fold(a) + c * 7 + r0 + r1 + r2 + r3 + r4 + r5 + r6; }\n\
        static ll va(int n, ...)\n\
        { va_list ap; ll s = 0; va_start(ap, n);\n\
          for (int i = 0; i < n; i++) s += va_arg(ap, ll);\n\
          i128 a = va_arg(ap, i128); ll c = va_arg(ap, ll); va_end(ap);\n\
          return s + fold(a) + c * 7; }\n\
        struct whole16 { ll lo; ll hi; } __attribute__((aligned(16)));\n\
        static ll wreg(ll x, struct whole16 s, ll c) { return s.hi * 1000 + s.lo + c * 7 + x; }\n\
        static ll wstack(ll r0, ll r1, ll r2, ll r3, ll r4, ll r5, ll r6, ll r7, ll x,\n\
          struct whole16 s, ll c)\n\
        { return s.hi * 1000 + s.lo + c * 7 + x + r0 + r1 + r2 + r3 + r4 + r5 + r6 + r7; }\n\
        struct fns { ll (*one)(void *, i128, ll);\n\
          ll (*five)(ll, ll, ll, ll, ll, i128, ll);\n\
          ll (*seven)(ll, ll, ll, ll, ll, ll, ll, i128, ll);\n\
          ll (*va)(int, ...);\n\
          ll (*wreg)(ll, struct whole16, ll);\n\
          ll (*wstack)(ll, ll, ll, ll, ll, ll, ll, ll, ll, struct whole16, ll); };\n\
        static int drive(const struct fns *f, int base)\n\
        { i128 a = ((i128)5 << 64) | 11;\n\
          if (f->one(&a, a, 3) != 5033) return base + 1;\n\
          if (f->five(1, 2, 3, 4, 5, a, 3) != 5047) return base + 2;\n\
          if (f->seven(1, 2, 3, 4, 5, 6, 7, a, 3) != 5060) return base + 3;\n\
          if (f->va(1, 2LL, a, 3LL) != 5034) return base + 4;\n\
          if (f->va(8, 1LL, 1LL, 1LL, 1LL, 1LL, 1LL, 1LL, 1LL, a, 3LL) != 5040) return base + 5;\n\
          struct whole16 w = { 11, 5 };\n\
          if (f->wreg(1, w, 3) != 5033) return base + 6;\n\
          if (f->wstack(1, 2, 3, 4, 5, 6, 7, 8, 1, w, 3) != 5069) return base + 7;\n\
          return 0; }\n";
    let module = write_source(
        &dir,
        "module.c",
        &format!(
            "{common}struct fns sys_fns = {{ one, five, seven, va, wreg, wstack }};\n\
             int sys_drive(const struct fns *f) {{ return drive(f, 10); }}\n"
        ),
    );
    let host = write_source(
        &dir,
        "host.c",
        &format!(
            "#include <dlfcn.h>\n{common}\
             int main(int argc, char **argv) {{\n\
               void *h = dlopen(argv[1], RTLD_NOW);\n\
               if (!h) return 1;\n\
               const struct fns *sys = dlsym(h, \"sys_fns\");\n\
               int (*sys_drive)(const struct fns *) =\n\
                 (int (*)(const struct fns *))dlsym(h, \"sys_drive\");\n\
               if (!sys || !sys_drive) return 2;\n\
               int r = drive(sys, 20);\n\
               if (r) return r;\n\
               struct fns mine = {{ one, five, seven, va, wreg, wstack }};\n\
               (void)argc;\n\
               return sys_drive(&mine); }}\n"
        ),
    );
    let so = dir.join(if cfg!(target_os = "macos") {
        "module.dylib"
    } else {
        "module.so"
    });
    run(
        Command::new(cc)
            .args(["-O2", "-shared", "-fPIC", "-o"])
            .arg(&so)
            .arg(&module)
            .current_dir(&dir),
        "build the system-compiled module",
    );
    for opt in ["-O0", "-O"] {
        let exe = dir.join(format!("host{opt}"));
        run(
            Command::new(badc())
                .arg(opt)
                .arg("-o")
                .arg(&exe)
                .arg(&host)
                .current_dir(&dir),
            "link the badc host",
        );
        let out = Command::new(&exe)
            .arg(&so)
            .output()
            .expect("run the badc host");
        // 11-17: the module's calls into badc; 21-27: badc's calls into the module.
        assert_eq!(
            out.status.code(),
            Some(0),
            "host{opt}: a 16-byte-aligned argument crossed the boundary misplaced \
             (stderr {:?})",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

// C99 6.5.9p6: a C-library function's address is one pointer from a data
// slot, a `_Thread_local` slot and code when the system linker links the
// object, as a fixed and as a position-independent executable. A weak
// declaration of a function a header declares is a weak reference, null
// where no library linked defines it.
#[cfg(target_os = "linux")]
#[test]
fn a_library_function_address_is_one_pointer_under_the_system_linker() {
    let Some(cc) = host_cc() else {
        eprintln!("skipping a_library_function_address_is_one_pointer: no system C compiler");
        return;
    };
    let dir = tempdir("lib-fn-address");
    let imp = "#include <string.h>\n\
               typedef size_t (*lenfn)(const char *);\n\
               static lenfn s = strlen;\n\
               static _Thread_local lenfn t = strlen;\n\
               int main(void) {\n\
                   lenfn d = strlen;\n\
                   return (s != d) + 2 * (t != d) + 4 * (s(\"ab\") != 2);\n\
               }\n";
    let weak = "#include <math.h>\n\
                extern double cbrt(double) __attribute__((weak));\n\
                int main(void) { return cbrt ? (int)cbrt(27.0) : 3; }\n";
    for (name, text, want) in [("imp", imp, 0), ("weak", weak, 3)] {
        let src = write_source(&dir, &format!("{name}.c"), text);
        let obj = dir.join(format!("{name}.o"));
        run(
            Command::new(badc())
                .args(["-c", "-o"])
                .arg(&obj)
                .arg(&src)
                .current_dir(&dir),
            "compile",
        );
        for pie in ["-no-pie", "-pie"] {
            let exe = dir.join(format!("{name}{pie}"));
            run(
                Command::new(&cc)
                    .arg(pie)
                    .arg("-o")
                    .arg(&exe)
                    .arg(&obj)
                    .current_dir(&dir),
                "system link",
            );
            let out = Command::new(&exe).output().expect("run");
            assert_eq!(out.status.code(), Some(want), "{name}{pie}");
        }
    }
}

// An aggregate with no member of storage crosses a call in nothing on System V
// x86-64 and AAPCS64 -- no register, no stack slot, no result register --
// between badc and the system C compiler, each calling the other's functions
// through pointers. The variadic call runs where the system compiler's
// `va_arg` of one was checked: x86-64 gcc, and clang.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn empty_records_cross_the_system_compiler_boundary() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping empty_records_cross_the_system_compiler_boundary: no system C compiler"
        );
        return;
    };
    let dir = tempdir("empty-record-interop");
    let common = "#include <stdarg.h>\n\
        struct E {};\n\
        struct Z { char a[0]; };\n\
        struct N { struct E x; struct E y[3]; };\n\
        static struct E mk(int y, int *out) { struct E e; *out = y; return e; }\n\
        static int first(struct E e, int y) { (void)e; return y; }\n\
        static int mid(int a, struct E e, int b, double d, struct Z z, int c)\n\
        { (void)e; (void)z; return a * 1000 + b * 100 + (int)d * 10 + c; }\n\
        static double fp(double x, struct E e, float y, struct N n, double w)\n\
        { (void)e; (void)n; return x + y + w; }\n\
        static int var(int n, ...)\n\
        { va_list ap; va_start(ap, n); int a = va_arg(ap, int);\n\
          struct E e = va_arg(ap, struct E); int b = va_arg(ap, int);\n\
          double d = va_arg(ap, double); va_end(ap); (void)e;\n\
          return n + a * 10 + b * 100 + (int)d * 1000; }\n\
        struct fns { struct E (*mk)(int, int *); int (*first)(struct E, int);\n\
          int (*mid)(int, struct E, int, double, struct Z, int);\n\
          double (*fp)(double, struct E, float, struct N, double); int (*var)(int, ...); };\n\
        static int drive(const struct fns *f, int base) {\n\
          struct E e; struct Z z; struct N n; int got = 0;\n\
          struct E r = f->mk(7, &got); (void)r;\n\
          if (got != 7) return base + 1;\n\
          if (f->first(e, 42) != 42) return base + 2;\n\
          if (f->mid(1, e, 2, 3.0, z, 4) != 1234) return base + 3;\n\
          if (f->fp(1.5, e, 2.25f, n, 4.0) != 7.75) return base + 4;\n\
        #if VAR_CHECK\n\
          if (f->var(1, 2, e, 3, 4.0) != 4321) return base + 5;\n\
        #endif\n\
          return 0; }\n";
    let var_check = format!(
        "-DVAR_CHECK={}",
        u8::from(cfg!(any(target_arch = "x86_64", target_os = "macos")))
    );
    let module = write_source(
        &dir,
        "module.c",
        &format!(
            "{common}struct fns sys_fns = {{ mk, first, mid, fp, var }};\n\
             int sys_drive(const struct fns *f) {{ return drive(f, 10); }}\n"
        ),
    );
    let host = write_source(
        &dir,
        "host.c",
        &format!(
            "#include <dlfcn.h>\n{common}\
             int main(int argc, char **argv) {{\n\
               void *h = dlopen(argv[1], RTLD_NOW);\n\
               if (!h) return 1;\n\
               const struct fns *sys = dlsym(h, \"sys_fns\");\n\
               int (*sys_drive)(const struct fns *) =\n\
                 (int (*)(const struct fns *))dlsym(h, \"sys_drive\");\n\
               if (!sys || !sys_drive) return 2;\n\
               int r = drive(sys, 20);\n\
               if (r) return r;\n\
               struct fns mine = {{ mk, first, mid, fp, var }};\n\
               (void)argc;\n\
               return sys_drive(&mine); }}\n"
        ),
    );
    let so = dir.join(if cfg!(target_os = "macos") {
        "module.dylib"
    } else {
        "module.so"
    });
    run(
        Command::new(&cc)
            .args(["-O2", "-shared", "-fPIC", &var_check, "-o"])
            .arg(&so)
            .arg(&module)
            .current_dir(&dir),
        "build the system-compiled module",
    );
    for opt in ["-O0", "-O"] {
        let exe = dir.join(format!("host{opt}"));
        run(
            Command::new(badc())
                .args([opt, &var_check, "-o"])
                .arg(&exe)
                .arg(&host)
                .current_dir(&dir),
            "link the badc host",
        );
        let out = Command::new(&exe)
            .arg(&so)
            .output()
            .expect("run the badc host");
        // 11-15: the module's calls into badc; 21-25: badc's calls into the module.
        assert_eq!(
            out.status.code(),
            Some(0),
            "host{opt}: an empty record crossed the boundary in a register or a slot \
             (stderr {:?})",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

// On System V x86-64 the bytes of an unnamed bit-field classify INTEGER, the
// class gcc-compiled code gives them: an eightbyte one holds alone, beside a
// `float` or inside an anonymous member, and a union's first one under a
// zero-width one, take a general register on both sides of a call between
// badc and a gcc system compiler, named or variadic.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn unnamed_bit_fields_cross_the_system_compiler_boundary() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping unnamed_bit_fields_cross_the_system_compiler_boundary: no system C compiler"
        );
        return;
    };
    if cc_is_clang(&cc) {
        eprintln!(
            "skipping unnamed_bit_fields_cross_the_system_compiler_boundary: the system compiler \
             is clang"
        );
        return;
    }
    let common = "#include <stdarg.h>\n\
        struct P { int :8; };\n\
        struct Q { double d; int :32; };\n\
        struct R { float f; int :16; float g; };\n\
        struct A { double d; struct { int :32; float f; }; };\n\
        union U { int :0; double d; };\n\
        static int takep(struct P p, int y) { (void)p; return y; }\n\
        static int takeq(struct Q q, int y) { return (int)q.d * 10 + y; }\n\
        static int taker(struct R r, int y) { return (int)(r.f + r.g) * 10 + y; }\n\
        static int takea(struct A a, int y) { return (int)(a.d + a.f) * 10 + y; }\n\
        static int takeu(union U u, double y) { return (int)(u.d * 10 + y * 2); }\n\
        static int var(int n, ...)\n\
        { va_list ap; va_start(ap, n); struct P p = va_arg(ap, struct P);\n\
          int a = va_arg(ap, int); struct R r = va_arg(ap, struct R);\n\
          int b = va_arg(ap, int); va_end(ap); (void)p;\n\
          return n + a * 10 + (int)(r.f + r.g) * 100 + b * 1000; }\n\
        struct fns { int (*takep)(struct P, int); int (*takeq)(struct Q, int);\n\
          int (*taker)(struct R, int); int (*takea)(struct A, int);\n\
          int (*takeu)(union U, double); int (*var)(int, ...); };\n\
        static int drive(const struct fns *f, int base) {\n\
          struct P p; struct Q q = { 4.0 }; struct R r = { 1.5f, 1.5f };\n\
          struct A a = { 1.0, 2.0f }; union U u = { 4.0 };\n\
          if (f->takep(p, 7) != 7) return base + 1;\n\
          if (f->takeq(q, 2) != 42) return base + 2;\n\
          if (f->taker(r, 3) != 33) return base + 3;\n\
          if (f->var(1, p, 2, r, 4) != 4321) return base + 4;\n\
          if (f->takea(a, 4) != 34) return base + 5;\n\
          if (f->takeu(u, 1.0) != 42) return base + 6;\n\
          return 0; }\n";
    drive_across_the_system_compiler(
        &cc,
        "anon-bitfield-interop",
        common,
        "takep, takeq, taker, takea, takeu, var",
    );
}

// gcc types a union's bit-field as the narrowest integer mode holding its
// width, and an aggregate whose union misaligns that mode goes to memory;
// past an array's first element it binds no alignment. Each shape crosses a
// call between badc and a gcc system compiler both ways, as an argument, a
// variadic one and a result.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn union_bit_field_modes_cross_the_system_compiler_boundary() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping union_bit_field_modes_cross_the_system_compiler_boundary: no system C compiler"
        );
        return;
    };
    if cc_is_clang(&cc) {
        eprintln!(
            "skipping union_bit_field_modes_cross_the_system_compiler_boundary: the system \
             compiler is clang"
        );
        return;
    }
    let common = "#include <stdarg.h>\n\
        struct Z { char c[5]; union { int :24; char x; } u; float f[2]; };\n\
        struct N { char c[5]; union __attribute__((packed)) { int x:24; char y; } u; float f[2]; };\n\
        struct __attribute__((packed)) M { char c; union { int x:24; char y; }; char d[3]; float f; };\n\
        struct R { union { int :24; char x; } u[2]; char c[2]; float f[2]; };\n\
        struct __attribute__((packed)) K { int x; char c; };\n\
        struct A { struct K a[2]; };\n\
        static int takez(struct Z s, int y) { return s.c[4] + s.u.x + (int)(s.f[0] + s.f[1]) * 100 + y * 1000; }\n\
        static int taken(struct N s, int y) { return s.c[4] + s.u.x + (int)(s.f[0] + s.f[1]) * 100 + y * 1000; }\n\
        static int takem(struct M s, int y) { return s.c + s.x + s.d[2] + (int)(s.f * 100) + y * 1000; }\n\
        static int taker(struct R s, int y)\n\
        { return s.u[0].x + s.u[1].x + s.c[1] + (int)(s.f[0] + s.f[1]) * 100 + y * 1000; }\n\
        static int takea(struct A s, int y) { return s.a[0].x + s.a[1].x + s.a[1].c + y * 1000; }\n\
        static struct Z makez(int v) { struct Z r = { { 0, 0, 0, 0, (char)v }, { .x = 2 }, { 1.5f, 2.5f } }; return r; }\n\
        static struct N maken(int v) { struct N r = { { 0, 0, 0, 0, (char)v }, { .x = 2 }, { 1.5f, 2.5f } }; return r; }\n\
        static struct M makem(int v)\n\
        { struct M r; r.c = (char)v; r.x = 2; r.d[0] = r.d[1] = 0; r.d[2] = 3; r.f = 1.25f; return r; }\n\
        static struct R maker(int v)\n\
        { struct R r = { { { .x = (char)v }, { .x = 2 } }, { 0, 3 }, { 1.5f, 2.5f } }; return r; }\n\
        static struct A makea(int v) { struct A r = { { { v, 0 }, { 20, 3 } } }; return r; }\n\
        static int var(int n, ...)\n\
        { va_list ap; va_start(ap, n); struct Z z = va_arg(ap, struct Z);\n\
          int p = va_arg(ap, int); struct A b = va_arg(ap, struct A);\n\
          int q = va_arg(ap, int); struct N m = va_arg(ap, struct N); va_end(ap);\n\
          return n + z.c[4] * 10 + z.u.x * 100 + p * 1000 + b.a[0].x * 10000 + q * 100000\n\
            + m.c[4] * 1000000; }\n\
        struct fns { int (*takez)(struct Z, int); int (*taken)(struct N, int);\n\
          int (*takem)(struct M, int); int (*taker)(struct R, int); int (*takea)(struct A, int);\n\
          struct Z (*makez)(int); struct N (*maken)(int); struct M (*makem)(int);\n\
          struct R (*maker)(int); struct A (*makea)(int); int (*var)(int, ...); };\n\
        static int drive(const struct fns *f, int base) {\n\
          struct Z z = f->makez(3); struct N n = f->maken(4); struct M m = f->makem(5);\n\
          struct R r = f->maker(6); struct A a = f->makea(7);\n\
          if (z.c[4] != 3 || z.u.x != 2 || z.f[1] != 2.5f) return base + 1;\n\
          if (n.c[4] != 4 || n.u.x != 2 || n.f[1] != 2.5f) return base + 2;\n\
          if (m.c != 5 || m.x != 2 || m.d[2] != 3 || m.f != 1.25f) return base + 3;\n\
          if (r.u[0].x != 6 || r.u[1].x != 2 || r.c[1] != 3 || r.f[1] != 2.5f) return base + 4;\n\
          if (a.a[0].x != 7 || a.a[1].x != 20 || a.a[1].c != 3) return base + 5;\n\
          if (f->takez(z, 1) != 1405) return base + 6;\n\
          if (f->taken(n, 1) != 1406) return base + 7;\n\
          if (f->takem(m, 1) != 1135) return base + 8;\n\
          if (f->taker(r, 1) != 1411) return base + 9;\n\
          if (f->takea(a, 1) != 1030) return base + 10;\n\
          if (f->var(1, z, 2, a, 3, n) != 4372231) return base + 11;\n\
          return 0; }\n";
    drive_across_the_system_compiler(
        &cc,
        "union-bitfield-mode-interop",
        common,
        "takez, taken, takem, taker, takea, makez, maken, makem, maker, makea, var",
    );
}

// Each argument class keeps its own registers across badc and the system C
// compiler, both calling the other's functions through pointers: a `double`
// after nine and after thirty-four `long long`s, a `long long` after nine
// `double`s, and a variadic function's named `double`.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn argument_classes_cross_the_system_compiler_boundary() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping argument_classes_cross_the_system_compiler_boundary: no system C compiler"
        );
        return;
    };
    let dir = tempdir("arg-class-interop");
    let wide_params: Vec<String> = (0..34).map(|i| format!("ll a{i}")).collect();
    let wide_args: Vec<String> = (0..34).map(|i| i.to_string()).collect();
    let common = format!(
        "#include <stdarg.h>\n\
         typedef long long ll;\n\
         static double take8(ll a0, ll a1, ll a2, ll a3, ll a4, ll a5, ll a6, ll a7, ll a8,\n\
           double d) {{ return d + a8; }}\n\
         static ll take9d(double d0, double d1, double d2, double d3, double d4, double d5,\n\
           double d6, double d7, double d8, ll x) {{ return x + (ll)d8; }}\n\
         static double take34({wide}, double d) {{ return d + a33; }}\n\
         static double vnamed(double first, int n, ...)\n\
         {{ va_list ap; double s = first * 100 + n; va_start(ap, n);\n\
           for (int i = 0; i < n; i++) s += va_arg(ap, double);\n\
           va_end(ap); return s; }}\n\
         struct fns {{ double (*take8)(ll, ll, ll, ll, ll, ll, ll, ll, ll, double);\n\
           ll (*take9d)(double, double, double, double, double, double, double, double, double, ll);\n\
           double (*take34)({wide_types}, double);\n\
           double (*vnamed)(double, int, ...); }};\n\
         static int drive(const struct fns *f, int base)\n\
         {{ if (f->take8(0, 1, 2, 3, 4, 5, 6, 7, 8, 3.5) != 11.5) return base + 1;\n\
           if (f->take9d(0.5, 1.5, 2.5, 3.5, 4.5, 5.5, 6.5, 7.5, 8.5, 42) != 50) return base + 2;\n\
           if (f->take34({args}, 1.5) != 34.5) return base + 3;\n\
           if (f->vnamed(2.0, 2, 3.0, 4.0) != 209.0) return base + 4;\n\
           return 0; }}\n",
        wide = wide_params.join(", "),
        wide_types = vec!["ll"; 34].join(", "),
        args = wide_args.join(", "),
    );
    let module = write_source(
        &dir,
        "module.c",
        &format!(
            "{common}struct fns sys_fns = {{ take8, take9d, take34, vnamed }};\n\
             int sys_drive(const struct fns *f) {{ return drive(f, 10); }}\n"
        ),
    );
    let host = write_source(
        &dir,
        "host.c",
        &format!(
            "#include <dlfcn.h>\n{common}\
             int main(int argc, char **argv) {{\n\
               void *h = dlopen(argv[1], RTLD_NOW);\n\
               if (!h) return 1;\n\
               const struct fns *sys = dlsym(h, \"sys_fns\");\n\
               int (*sys_drive)(const struct fns *) =\n\
                 (int (*)(const struct fns *))dlsym(h, \"sys_drive\");\n\
               if (!sys || !sys_drive) return 2;\n\
               int r = drive(sys, 20);\n\
               if (r) return r;\n\
               struct fns mine = {{ take8, take9d, take34, vnamed }};\n\
               (void)argc;\n\
               return sys_drive(&mine); }}\n"
        ),
    );
    let so = dir.join(if cfg!(target_os = "macos") {
        "module.dylib"
    } else {
        "module.so"
    });
    run(
        Command::new(cc)
            .args(["-O2", "-shared", "-fPIC", "-o"])
            .arg(&so)
            .arg(&module)
            .current_dir(&dir),
        "build the system-compiled module",
    );
    for opt in ["-O0", "-O"] {
        let exe = dir.join(format!("host{opt}"));
        run(
            Command::new(badc())
                .arg(opt)
                .arg("-o")
                .arg(&exe)
                .arg(&host)
                .current_dir(&dir),
            "link the badc host",
        );
        let out = Command::new(&exe)
            .arg(&so)
            .output()
            .expect("run the badc host");
        // 11-14: the module's calls into badc; 21-24: badc's calls into the module.
        assert_eq!(
            out.status.code(),
            Some(0),
            "host{opt}: an argument reached the wrong register (stderr {:?})",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

/// Build `common` into a module by the system C compiler and a host at -O0 and -O, each
/// calling the other's `fns` table: exit 11.. fails a module call, 21.. a host call.
#[cfg(any(target_os = "linux", target_os = "macos"))]
fn drive_across_the_system_compiler(cc: &std::ffi::OsStr, test: &str, common: &str, fns: &str) {
    let dir = tempdir(test);
    let module = write_source(
        &dir,
        "module.c",
        &format!(
            "{common}struct fns sys_fns = {{ {fns} }};\n\
             int sys_drive(const struct fns *f) {{ return drive(f, 10); }}\n"
        ),
    );
    let host = write_source(
        &dir,
        "host.c",
        &format!(
            "#include <dlfcn.h>\n{common}\
             int main(int argc, char **argv) {{\n\
               void *h = dlopen(argv[1], RTLD_NOW);\n\
               if (!h) return 1;\n\
               const struct fns *sys = dlsym(h, \"sys_fns\");\n\
               int (*sys_drive)(const struct fns *) =\n\
                 (int (*)(const struct fns *))dlsym(h, \"sys_drive\");\n\
               if (!sys || !sys_drive) return 2;\n\
               int r = drive(sys, 20);\n\
               if (r) return r;\n\
               struct fns mine = {{ {fns} }};\n\
               (void)argc;\n\
               return sys_drive(&mine); }}\n"
        ),
    );
    let so = dir.join(if cfg!(target_os = "macos") {
        "module.dylib"
    } else {
        "module.so"
    });
    run(
        Command::new(cc)
            .args(["-O2", "-shared", "-fPIC", "-o"])
            .arg(&so)
            .arg(&module)
            .current_dir(&dir),
        "build the system-compiled module",
    );
    for opt in ["-O0", "-O"] {
        let exe = dir.join(format!("host{opt}"));
        run(
            Command::new(badc())
                .arg(opt)
                .arg("-o")
                .arg(&exe)
                .arg(&host)
                .current_dir(&dir),
            "link the badc host",
        );
        let out = Command::new(&exe)
            .arg(&so)
            .output()
            .expect("run the badc host");
        assert_eq!(
            out.status.code(),
            Some(0),
            "{test} host{opt}: a call crossed the boundary misplaced (stderr {:?})",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

// A variadic aggregate over 16 bytes crosses the system compiler boundary both
// ways: AAPCS64 passes the address of a copy, System V AMD64 its bytes on the stack.
// Named by-value aggregates of variadic functions cross it in registers and on the stack.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn variadic_aggregates_cross_the_system_compiler_boundary() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping variadic_aggregates_cross_the_system_compiler_boundary: no system C compiler"
        );
        return;
    };
    let common = "#include <stdarg.h>\n\
        typedef long long ll;\n\
        typedef __int128 i128;\n\
        struct big { ll a, b, c; };\n\
        struct pair { ll lo, hi; };\n\
        struct hfa2 { double a, b; };\n\
        static ll big(int n, ...)\n\
        { va_list ap; ll s = 0; va_start(ap, n);\n\
          for (int i = 0; i < n; i++) s += va_arg(ap, ll);\n\
          struct big b = va_arg(ap, struct big); ll t = va_arg(ap, ll); va_end(ap);\n\
          return s + b.a * 100 + b.b * 10 + b.c + t * 1000; }\n\
        static ll named128(i128 a, ...)\n\
        { va_list ap; va_start(ap, a); ll c = va_arg(ap, ll); va_end(ap);\n\
          return (ll)(a >> 64) * 1000 + (ll)a + c * 7; }\n\
        static ll named_pair(ll x, struct pair p, ...)\n\
        { va_list ap; va_start(ap, p); ll c = va_arg(ap, ll); ll d = va_arg(ap, ll);\n\
          va_end(ap); return p.hi * 1000 + p.lo + c * 7 + d * 3 + x; }\n\
        static double named_hfa(struct hfa2 h, int n, ...)\n\
        { va_list ap; va_start(ap, n); double s = h.a * 100 + h.b * 10 + n;\n\
          for (int i = 0; i < n; i++) s += va_arg(ap, double);\n\
          va_end(ap); return s; }\n\
        static ll named_stack(ll r0, ll r1, ll r2, ll r3, ll r4, ll r5, ll r6, ll r7,\n\
          struct pair p, ...)\n\
        { va_list ap; va_start(ap, p); ll c = va_arg(ap, ll); va_end(ap);\n\
          return p.hi * 1000 + p.lo + c * 7 + r0 + r7; }\n\
        struct fns { ll (*big)(int, ...); ll (*named128)(i128, ...);\n\
          ll (*named_pair)(ll, struct pair, ...); double (*named_hfa)(struct hfa2, int, ...);\n\
          ll (*named_stack)(ll, ll, ll, ll, ll, ll, ll, ll, struct pair, ...); };\n\
        static int drive(const struct fns *f, int base)\n\
        { struct big b = { 1, 2, 3 };\n\
          i128 a = ((i128)5 << 64) | 11;\n\
          struct pair p = { 11, 5 };\n\
          struct hfa2 h = { 1.0, 2.0 };\n\
          if (f->big(0, b, 4LL) != 4123) return base + 1;\n\
          if (f->big(8, 1LL, 1LL, 1LL, 1LL, 1LL, 1LL, 1LL, 1LL, b, 4LL) != 4131) return base + 2;\n\
          if (f->named128(a, 3LL) != 5032) return base + 3;\n\
          if (f->named_pair(1, p, 3LL, 2LL) != 5039) return base + 4;\n\
          if (f->named_hfa(h, 2, 0.5, 0.25) != 122.75) return base + 5;\n\
          if (f->named_stack(1, 0, 0, 0, 0, 0, 0, 8, p, 3LL) != 5041) return base + 6;\n\
          return 0; }\n";
    drive_across_the_system_compiler(
        &cc,
        "va-agg-interop",
        common,
        "big, named128, named_pair, named_hfa, named_stack",
    );
}

// A packed aggregate passed through `...` crosses the system compiler
// boundary both ways. System V AMD64 3.2.3 sends an aggregate with an
// unaligned field to memory whatever its size; one of at most eight bytes
// rode in a general-purpose register at a variadic call, so the callee read
// the stack past it. AAPCS64 has no such class.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn variadic_packed_aggregates_cross_the_system_compiler_boundary() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping variadic_packed_aggregates_cross_the_system_compiler_boundary: \
             no system C compiler"
        );
        return;
    };
    let common = "#include <stdarg.h>\n\
        typedef long long ll;\n\
        struct in { unsigned short s; int i; } __attribute__((packed));\n\
        struct odd { char c; struct in n; };\n\
        struct pk { char c; int i; } __attribute__((packed));\n\
        struct pd { char c; double d; } __attribute__((packed));\n\
        static ll packed(int n, ...)\n\
        { va_list ap; va_start(ap, n);\n\
          struct odd o = va_arg(ap, struct odd); struct pk p = va_arg(ap, struct pk);\n\
          struct pd q = va_arg(ap, struct pd); ll t = va_arg(ap, ll); va_end(ap);\n\
          return o.c + o.n.s * 10 + o.n.i * 100 + p.c * 1000 + p.i * 10000\n\
            + (ll)(q.d * 4) * 100000 + q.c * 3 + t * 7 + n; }\n\
        static ll packed_after(ll r0, ll r1, ll r2, ll r3, ll r4, ...)\n\
        { va_list ap; va_start(ap, r4);\n\
          struct pk p = va_arg(ap, struct pk); ll t = va_arg(ap, ll);\n\
          struct odd o = va_arg(ap, struct odd); va_end(ap);\n\
          return p.c + p.i * 10 + t * 100 + o.c * 1000 + o.n.s * 10000 + o.n.i * 100000\n\
            + r0 + r4; }\n\
        struct fns { ll (*packed)(int, ...); ll (*packed_after)(ll, ll, ll, ll, ll, ...); };\n\
        static int drive(const struct fns *f, int base)\n\
        { struct odd o = { 1, { 2, 3 } }; struct pk p = { 4, 5 }; struct pd q = { 6, 1.5 };\n\
          if (f->packed(9, o, p, q, 8LL) != 654404) return base + 1;\n\
          if (f->packed_after(1, 0, 0, 0, 7, p, 6LL, o) != 321662) return base + 2;\n\
          return 0; }\n";
    drive_across_the_system_compiler(&cc, "va-packed-interop", common, "packed, packed_after");
}

// `va_arg` of an aggregate with floating-point members crosses the system
// compiler boundary both ways. AAPCS64 passes an HFA in the SIMD registers,
// one per element, and a Linux callee reads each element from its own
// 16-byte slot of the vector save area; System V AMD64 passes each eightbyte
// in a register of its class and reads it from that class's save area. Both
// use the stack once too few registers are left.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn variadic_fp_aggregates_cross_the_system_compiler_boundary() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping variadic_fp_aggregates_cross_the_system_compiler_boundary: no system C compiler"
        );
        return;
    };
    let common = "#include <stdarg.h>\n\
        struct d2 { double x, y; };\n\
        struct f3 { float a, b, c; };\n\
        struct ld1 { long double v; };\n\
        union u1 { double a; double b; };\n\
        struct lx { long long l; double d; };\n\
        struct xl { double d; long long l; };\n\
        static double d2s(int n, ...)\n\
        { va_list ap; double s = 0; va_start(ap, n);\n\
          for (int i = 0; i < n; i++) { struct d2 p = va_arg(ap, struct d2);\n\
            s = s * 100 + p.x * 10 + p.y; }\n\
          va_end(ap); return s; }\n\
        static double f3s(int n, ...)\n\
        { va_list ap; double s = 0; va_start(ap, n);\n\
          for (int i = 0; i < n; i++) { struct f3 q = va_arg(ap, struct f3);\n\
            s = s * 1000 + q.a * 100 + q.b * 10 + q.c; }\n\
          va_end(ap); return s; }\n\
        static long double lds(int n, ...)\n\
        { va_list ap; long double s = 0; va_start(ap, n);\n\
          for (int i = 0; i < n; i++) s = s * 10 + va_arg(ap, struct ld1).v;\n\
          va_end(ap); return s; }\n\
        static double mix(int n, ...)\n\
        { va_list ap; double s = 0; va_start(ap, n);\n\
          for (int i = 0; i < n; i++) { int k = va_arg(ap, int);\n\
            union u1 u = va_arg(ap, union u1); double d = va_arg(ap, double);\n\
            s = s * 1000 + k * 100 + u.b * 10 + d; }\n\
          va_end(ap); return s; }\n\
        static double lxs(int n, ...)\n\
        { va_list ap; double s = 0; va_start(ap, n);\n\
          for (int i = 0; i < n; i++) { struct lx p = va_arg(ap, struct lx);\n\
            struct xl q = va_arg(ap, struct xl); s = s * 10000 + p.l * 1000 + p.d * 100\n\
            + q.d * 10 + q.l; }\n\
          va_end(ap); return s; }\n\
        struct fns { double (*d2s)(int, ...); double (*f3s)(int, ...);\n\
          long double (*lds)(int, ...); double (*mix)(int, ...); double (*lxs)(int, ...); };\n\
        static int drive(const struct fns *f, int base)\n\
        { struct d2 a = { 1, 2 }, b = { 3, 4 }, c = { 5, 6 }, d = { 7, 8 }, e = { 9, 1 };\n\
          struct f3 g = { 1, 2, 3 }, h = { 4, 5, 6 }, k = { 7, 8, 9 };\n\
          struct ld1 l = { 2 }, m = { 3 };\n\
          union u1 u = { 4 };\n\
          struct lx p = { 1, 2 }, q = { 5, 6 };\n\
          struct xl r = { 3, 4 }, t = { 7, 8 };\n\
          if (f->d2s(2, a, b) != 1234) return base + 1;\n\
          if (f->d2s(5, a, b, c, d, e) != 1234567891) return base + 2;\n\
          if (f->f3s(3, g, h, k) != 123456789) return base + 3;\n\
          if (f->lds(2, l, m) != 23) return base + 4;\n\
          if (f->lds(9, l, l, l, l, l, l, l, l, m) != 222222223) return base + 5;\n\
          if (f->mix(2, 1, u, 0.5, 2, u, 0.25) != 140740.25) return base + 6;\n\
          if (f->lxs(2, p, r, q, t) != 12345678) return base + 7;\n\
          if (f->lxs(4, p, r, q, t, p, r, q, t) != 1234567812345678.0) return base + 8;\n\
          return 0; }\n";
    drive_across_the_system_compiler(&cc, "va-fp-agg-interop", common, "d2s, f3s, lds, mix, lxs");
}

/// A platform C compiler on Windows: a clang driver, or MSVC's `cl` with the
/// environment its `vcvarsall.bat` sets up.
#[cfg(windows)]
enum WindowsCc {
    Clang(std::ffi::OsString),
    /// A clang driver building for the host architecture's windows-gnu
    /// triple, whose C ABI mingw-w64's gcc shares.
    ClangGnu(std::ffi::OsString),
    Msvc {
        cl: PathBuf,
        env: Vec<(String, String)>,
    },
}

// `packed` among a member declaration's specifiers packs every declarator,
// a bit-field included, as the compiler on the other side lays them out.
const PACKED_MEMBERS_COMMON: &str = "typedef long long ll;\n\
    struct pm { char c; __attribute__((packed)) int a, b; char d; };\n\
    struct pb { char c; int x : 20; __attribute__((packed)) int y : 20; char d; };\n\
    static ll layout(void)\n\
    { return sizeof(struct pm) + 100 * (sizeof(struct pb) + 100 * (ll)__builtin_offsetof(struct pm, b)); }\n\
    static struct pm make_pm(int a, int b) { struct pm v = { 1, a, b, 2 }; return v; }\n\
    static int read_pb(const struct pb *p) { return p->c + p->x * 10 + p->y * 1000 + p->d * 7; }\n\
    static void set_pb(struct pb *p, int y) { p->y = y; }\n\
    struct fns { ll (*layout)(void); struct pm (*make_pm)(int, int);\n\
      int (*read_pb)(const struct pb *); void (*set_pb)(struct pb *, int); };\n\
    static int drive(const struct fns *f, int base)\n\
    { struct pm m = f->make_pm(-3, 0x10203040);\n\
      struct pb p = { 1, -5, 9, 3 };\n\
      if (f->layout() != layout()) return base + 1;\n\
      if (m.c != 1 || m.a != -3 || m.b != 0x10203040 || m.d != 2) return base + 2;\n\
      if (f->read_pb(&p) != 1 - 50 + 9000 + 21) return base + 3;\n\
      f->set_pb(&p, -77);\n\
      if (p.c != 1 || p.x != -5 || p.y != -77 || p.d != 3) return base + 4;\n\
      return 0; }\n";

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn packed_members_cross_the_system_compiler_boundary() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping packed_members_cross_the_system_compiler_boundary: no system C compiler"
        );
        return;
    };
    drive_across_the_system_compiler(
        &cc,
        "packed-members-interop",
        PACKED_MEMBERS_COMMON,
        "layout, make_pm, read_pb, set_pb",
    );
}

#[cfg(windows)]
#[test]
fn packed_members_cross_the_windows_compiler_boundary() {
    // MSVC has no GNU attributes, so only a clang build is a peer here.
    let Some(cc @ WindowsCc::Clang(_)) = windows_cc() else {
        eprintln!("skipping packed_members_cross_the_windows_compiler_boundary: no clang");
        return;
    };
    drive_across_the_windows_compiler(
        &cc,
        "win-packed-members-interop",
        PACKED_MEMBERS_COMMON,
        "layout, make_pm, read_pb, set_pb",
    );
}

// An attribute list after a bit-field's width applies to that bit-field, and
// an alignment request places a named or unnamed one, as the compiler on the
// other side lays them out. gcc computes in a wide bit-field's own width, so
// `w` is widened before the arithmetic.
const BITFIELD_ATTRS_COMMON: &str = "typedef long long ll;\n\
    struct ba { char c; int b : 4 __attribute__((aligned(8))), e : 4; char d; };\n\
    struct bu { char c; int : 4 __attribute__((aligned(8))); short s;\n\
      long long w : 40 __attribute__((aligned(16))); };\n\
    static ll layout(void)\n\
    { return sizeof(struct ba) + 100 * (sizeof(struct bu) + 100 * ((ll)__builtin_offsetof(struct ba, d)\n\
        + 100 * (ll)__builtin_offsetof(struct bu, s))); }\n\
    static struct ba make_ba(int b, int e) { struct ba v = { 1, b, e, 2 }; return v; }\n\
    static ll read_bu(const struct bu *p) { return p->c + p->s * 10 + (ll)p->w * 1000; }\n\
    static void set_bu(struct bu *p, ll w) { p->w = w; }\n\
    struct fns { ll (*layout)(void); struct ba (*make_ba)(int, int);\n\
      ll (*read_bu)(const struct bu *); void (*set_bu)(struct bu *, ll); };\n\
    static int drive(const struct fns *f, int base)\n\
    { struct ba m = f->make_ba(-3, 5);\n\
      struct bu p = { 1, -7, 0x123456789LL };\n\
      if (f->layout() != layout()) return base + 1;\n\
      if (m.c != 1 || m.b != -3 || m.e != 5 || m.d != 2) return base + 2;\n\
      if (f->read_bu(&p) != 1 - 70 + 0x123456789LL * 1000) return base + 3;\n\
      f->set_bu(&p, -0x7654321LL);\n\
      if (p.c != 1 || p.s != -7 || p.w != -0x7654321LL) return base + 4;\n\
      return 0; }\n";

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn bitfield_attributes_cross_the_system_compiler_boundary() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping bitfield_attributes_cross_the_system_compiler_boundary: no system C compiler"
        );
        return;
    };
    drive_across_the_system_compiler(
        &cc,
        "bitfield-attrs-interop",
        BITFIELD_ATTRS_COMMON,
        "layout, make_ba, read_bu, set_bu",
    );
}

// A zero-width unnamed bit-field moves the next member to its type's
// boundary and raises the aggregate's alignment where the ABI counts an
// unnamed bit-field (AAPCS64), not where it does not (System V x86_64, Apple
// arm64), `#pragma pack` and `aligned` included: the layout, a returned
// aggregate and an array's stride agree with the system compiler's.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn zero_width_bitfields_cross_the_system_compiler_boundary() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping zero_width_bitfields_cross_the_system_compiler_boundary: no system C \
             compiler"
        );
        return;
    };
    let common = "#include <stddef.h>\n\
        typedef long long ll;\n\
        struct z1 { char c; int : 0; char d; };\n\
        struct z2 { char c; long long : 0; char d; };\n\
        struct z3 { short s; int : 0; char d; };\n\
        union z4 { char c; int : 0; };\n\
        struct z5 { char c; int : 0 __attribute__((aligned(8))); char d; };\n\
        #pragma pack(push, 2)\n\
        struct z6 { char c; int : 0; char d; };\n\
        #pragma pack(pop)\n\
        struct w { char c; struct z1 a[2]; char e; };\n\
        static ll layout(void)\n\
        { ll s = sizeof(struct z1) | sizeof(struct z2) << 6 | sizeof(struct z3) << 12\n\
            | sizeof(union z4) << 18 | sizeof(struct z5) << 24 | (ll)sizeof(struct z6) << 30\n\
            | (ll)sizeof(struct w) << 36;\n\
          ll a = _Alignof(struct z1) | _Alignof(struct z2) << 5 | _Alignof(struct z3) << 10\n\
            | _Alignof(union z4) << 15 | _Alignof(struct z5) << 20 | _Alignof(struct z6) << 25;\n\
          ll o = offsetof(struct z1, d) | offsetof(struct z2, d) << 5 | offsetof(struct z5, d) << 10\n\
            | offsetof(struct z6, d) << 15 | offsetof(struct w, e) << 20;\n\
          return s ^ a << 13 ^ o << 29; }\n\
        static struct z2 make_z2(char c, char d) { struct z2 r = { c, d }; return r; }\n\
        static int read_w(const struct w *p) { return p->c + p->a[1].d * 10 + p->e * 100; }\n\
        struct fns { ll (*layout)(void); struct z2 (*make_z2)(char, char);\n\
          int (*read_w)(const struct w *); };\n\
        static int drive(const struct fns *f, int base)\n\
        { struct z2 m = f->make_z2(3, 4);\n\
          struct w v = { 1, { { 2, 3 }, { 4, 5 } }, 6 };\n\
          if (f->layout() != layout()) return base + 1;\n\
          if (m.c != 3 || m.d != 4) return base + 2;\n\
          if (f->read_w(&v) != 1 + 50 + 600) return base + 3;\n\
          return 0; }\n";
    drive_across_the_system_compiler(
        &cc,
        "zero-width-bitfield-interop",
        common,
        "layout, make_z2, read_w",
    );
}

/// The POSIX clocks fixture, built by the badc binary for the host and run
/// there at -O0 and -O. The binary prepends no headers, so the fixture's
/// `_POSIX_C_SOURCE` precedes its first include, as a program's does: on
/// Windows that declares the reentrant conversions it also checks.
#[test]
fn posix_clocks_run_through_the_driver() {
    let dir = tempdir("posix-clocks");
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/c/posix_clocks.c");
    for opt in ["-O0", "-O"] {
        let exe = dir.join(format!("clocks{opt}{}", std::env::consts::EXE_SUFFIX));
        run(
            Command::new(badc()).arg(opt).arg("-o").arg(&exe).arg(&src),
            "build posix_clocks.c",
        );
        let out = Command::new(&exe).output().expect("run posix_clocks");
        assert_eq!(out.status.code(), Some(0), "posix_clocks {opt}");
    }
}

// A packed bit-field starts at the next bit even where its bits reach a 9th
// or a 17th byte, under `packed` and `#pragma pack`: the layout, a returned
// aggregate and the fields read and written across the boundary agree with
// the system compiler's.
const PACKED_SPANS_COMMON: &str = "typedef long long ll;\n\
    typedef unsigned long long ull;\n\
    typedef unsigned __int128 u128;\n\
    struct __attribute__((packed)) s9 { unsigned char c : 1; ull f : 64; unsigned char d : 7; };\n\
    struct __attribute__((packed)) s20 { unsigned a : 31; ull f : 63; ull g : 64;\n\
      unsigned char d : 2; };\n\
    struct __attribute__((packed)) s17 { unsigned char c : 1; u128 f : 128; unsigned char d : 7; };\n\
    #pragma pack(push, 2)\n\
    struct q10 { unsigned char c : 1; ull f : 64; unsigned char d : 7; };\n\
    #pragma pack(pop)\n\
    static ll layout(void)\n\
    { return sizeof(struct s9) | sizeof(struct s20) << 8 | sizeof(struct s17) << 16\n\
        | (ll)sizeof(struct q10) << 24 | (ll)_Alignof(struct q10) << 32; }\n\
    static struct s9 make_s9(ull f, int d) { struct s9 r = { 1, f, d }; return r; }\n\
    static ull read_s20(const struct s20 *p) { return p->f ^ p->g ^ p->a ^ p->d; }\n\
    static void set_s17(struct s17 *p, const u128 *v) { p->f = *v; p->f += 1; }\n\
    static ull read_q10(const struct q10 *p) { return p->f + p->d; }\n\
    struct fns { ll (*layout)(void); struct s9 (*make_s9)(ull, int);\n\
      ull (*read_s20)(const struct s20 *); void (*set_s17)(struct s17 *, const u128 *);\n\
      ull (*read_q10)(const struct q10 *); };\n\
    static int drive(const struct fns *f, int base)\n\
    { struct s9 m = f->make_s9(0x8123456789abcdefULL, 0x55);\n\
      struct s20 t = { 0x7fffffff, 0x4000000000000001ULL, 0x8000000000000003ULL, 2 };\n\
      struct s17 w = { 1, 0, 0x2a };\n\
      struct q10 q = { 1, 0xfedcba9876543210ULL, 9 };\n\
      u128 v = (u128)0x0123456789abcdefULL << 64 | 0xfedcba9876543210ULL;\n\
      if (f->layout() != layout()) return base + 1;\n\
      if (m.c != 1 || m.f != 0x8123456789abcdefULL || m.d != 0x55) return base + 2;\n\
      if (f->read_s20(&t) != (0x4000000000000001ULL ^ 0x8000000000000003ULL ^ 0x7fffffff ^ 2))\n\
        return base + 3;\n\
      f->set_s17(&w, &v);\n\
      if (w.c != 1 || w.d != 0x2a || w.f != v + 1) return base + 4;\n\
      if (f->read_q10(&q) != 0xfedcba9876543210ULL + 9) return base + 5;\n\
      return 0; }\n";

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn packed_spanning_bitfields_cross_the_system_compiler_boundary() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping packed_spanning_bitfields_cross_the_system_compiler_boundary: no system C \
             compiler"
        );
        return;
    };
    drive_across_the_system_compiler(
        &cc,
        "packed-span-interop",
        PACKED_SPANS_COMMON,
        "layout, make_s9, read_s20, set_s17, read_q10",
    );
}

#[cfg(windows)]
#[test]
fn packed_spanning_bitfields_cross_the_windows_compiler_boundary() {
    // MSVC has no GNU attributes.
    let Some(cc @ WindowsCc::Clang(_)) = windows_cc() else {
        eprintln!(
            "skipping packed_spanning_bitfields_cross_the_windows_compiler_boundary: no clang"
        );
        return;
    };
    drive_across_the_windows_compiler(
        &cc,
        "win-packed-span-interop",
        PACKED_SPANS_COMMON,
        "layout, make_s9, read_s20, set_s17, read_q10",
    );
}

#[cfg(windows)]
#[test]
fn bitfield_attributes_cross_the_windows_compiler_boundary() {
    // MSVC has no GNU attributes.
    let Some(cc @ WindowsCc::Clang(_)) = windows_cc() else {
        eprintln!("skipping bitfield_attributes_cross_the_windows_compiler_boundary: no clang");
        return;
    };
    drive_across_the_windows_compiler(
        &cc,
        "win-bitfield-attrs-interop",
        BITFIELD_ATTRS_COMMON,
        "layout, make_ba, read_bu, set_bu",
    );
}

// A bit-field of a typedef that raises or lowers its type's alignment, in
// shapes gcc and clang agree on; Windows spells the raise for cl.exe too.
const TYPEDEF_BITFIELDS_BODY: &str = "struct ta { char c; a8 b : 30; char d; };\n\
    struct tl { char c; lo b : 10; char d; };\n\
    static ll layout(void)\n\
    { return sizeof(struct ta) + 100 * (sizeof(struct tl) + 100 * ((ll)offsetof(struct ta, d)\n\
        + 100 * (ll)offsetof(struct tl, d))); }\n\
    static struct ta make_ta(int b) { struct ta v = { 1, b, 2 }; return v; }\n\
    static int read_tl(const struct tl *p) { return p->c + p->b * 10 + p->d * 7; }\n\
    static void set_tl(struct tl *p, int b) { p->b = b; }\n\
    struct fns { ll (*layout)(void); struct ta (*make_ta)(int);\n\
      int (*read_tl)(const struct tl *); void (*set_tl)(struct tl *, int); };\n\
    static int drive(const struct fns *f, int base)\n\
    { struct ta m = f->make_ta(-0x1234567);\n\
      struct tl p = { 1, -5, 3 };\n\
      if (f->layout() != layout()) return base + 1;\n\
      if (m.c != 1 || m.b != -0x1234567 || m.d != 2) return base + 2;\n\
      if (f->read_tl(&p) != 1 - 50 + 21) return base + 3;\n\
      f->set_tl(&p, 0x123);\n\
      if (p.c != 1 || p.b != 0x123 || p.d != 3) return base + 4;\n\
      return 0; }\n";

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn typedef_aligned_bitfields_cross_the_system_compiler_boundary() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping typedef_aligned_bitfields_cross_the_system_compiler_boundary: no system C compiler"
        );
        return;
    };
    let common = format!(
        "#include <stddef.h>\ntypedef long long ll;\n\
         typedef int a8 __attribute__((aligned(8)));\n\
         typedef int lo __attribute__((aligned(1)));\n{TYPEDEF_BITFIELDS_BODY}"
    );
    drive_across_the_system_compiler(
        &cc,
        "typedef-bitfields-interop",
        &common,
        "layout, make_ta, read_tl, set_tl",
    );
}

#[cfg(windows)]
#[test]
fn typedef_aligned_bitfields_cross_the_windows_compiler_boundary() {
    let Some(cc) = windows_cc() else {
        eprintln!("skipping typedef_aligned_bitfields_cross_the_windows_compiler_boundary: no cc");
        return;
    };
    let common = format!(
        "#include <stddef.h>\ntypedef long long ll;\n\
         typedef __declspec(align(8)) int a8;\n\
         typedef __declspec(align(8)) short lo;\n{TYPEDEF_BITFIELDS_BODY}"
    );
    drive_across_the_windows_compiler(
        &cc,
        "win-typedef-bitfields-interop",
        &common,
        "layout, make_ta, read_tl, set_tl",
    );
}

// cl.exe pads a `#pragma pack` aggregate only to the pack value for a
// bit-field whose typedef aligns its type beyond it; clang pads further.
#[cfg(windows)]
const PACK_PADDED_COMMON: &str = "#include <stddef.h>\n\
    typedef long long ll;\n\
    typedef __declspec(align(8)) int a8;\n\
    #pragma pack(push, 1)\n\
    struct pp { char c; a8 b : 3; char d; };\n\
    #pragma pack(pop)\n\
    struct pw { char c; struct pp p; };\n\
    struct pa { struct pp e[2]; };\n\
    static ll layout(void)\n\
    { return sizeof(struct pp) + 100 * (sizeof(struct pa) + 100 * (ll)offsetof(struct pw, p)); }\n\
    static struct pp make_pp(int b) { struct pp v = { 1, b, 2 }; return v; }\n\
    static int read_pa(const struct pa *p) { return p->e[0].c + p->e[1].b * 10 + p->e[1].d * 7; }\n\
    static void set_pa(struct pa *p, int b) { p->e[1].b = b; }\n\
    struct fns { ll (*layout)(void); struct pp (*make_pp)(int);\n\
      int (*read_pa)(const struct pa *); void (*set_pa)(struct pa *, int); };\n\
    static int drive(const struct fns *f, int base)\n\
    { struct pp m = f->make_pp(-3);\n\
      struct pa a = { { { 1, 2, 3 }, { 4, -1, 5 } } };\n\
      if (f->layout() != layout()) return base + 1;\n\
      if (m.c != 1 || m.b != -3 || m.d != 2) return base + 2;\n\
      if (f->read_pa(&a) != 1 - 10 + 35) return base + 3;\n\
      f->set_pa(&a, 3);\n\
      if (a.e[0].b != 2 || a.e[1].b != 3 || a.e[1].d != 5) return base + 4;\n\
      return 0; }\n";

#[cfg(windows)]
#[test]
fn pack_padded_typedef_bitfields_cross_the_msvc_boundary() {
    let Some(cc) = msvc_cl() else {
        eprintln!("skipping pack_padded_typedef_bitfields_cross_the_msvc_boundary: no cl.exe");
        return;
    };
    drive_across_the_windows_compiler(
        &cc,
        "msvc-pack-padded-interop",
        PACK_PADDED_COMMON,
        "layout, make_pp, read_pa, set_pa",
    );
}

/// The platform C compiler on Windows: `$CC` when set, else clang on the path
/// or in LLVM's default install, provided it runs, else the `cl` of the newest
/// Visual Studio vswhere reports, for the host architecture.
#[cfg(windows)]
fn windows_cc() -> Option<WindowsCc> {
    let clang = [std::env::var_os("CC")]
        .into_iter()
        .flatten()
        .find(|cc| runs(cc.as_ref()))
        .or_else(windows_clang);
    clang.map(WindowsCc::Clang).or_else(msvc_cl)
}

#[cfg(windows)]
fn runs(cc: &std::ffi::OsStr) -> bool {
    Command::new(cc)
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
}

/// clang on the path or in LLVM's default install, provided it runs.
#[cfg(windows)]
fn windows_clang() -> Option<std::ffi::OsString> {
    ["clang", r"C:\Program Files\LLVM\bin\clang.exe"]
        .into_iter()
        .map(std::ffi::OsString::from)
        .find(|cc| runs(cc))
}

/// Whether `gcc` reaches a thread-local through libgcc's emulation
/// (`-femulated-tls`, the default of a mingw-w64 gcc built without native
/// TLS) rather than the TEB's TLS slots.
#[cfg(windows)]
fn gcc_emulates_tls(gcc: &Path, path: &std::ffi::OsStr, dir: &Path) -> bool {
    let src = write_source(
        dir,
        "tls-probe.c",
        "_Thread_local int t;\nint f(void) { return t; }\n",
    );
    let obj = dir.join("tls-probe.o");
    run(
        Command::new(gcc)
            .env("PATH", path)
            .args(["-c", "-o"])
            .arg(&obj)
            .arg(&src),
        "compile the thread-local probe",
    );
    let bytes = std::fs::read(&obj).expect("read the probe");
    bytes.windows(20).any(|w| w == b"__emutls_get_address")
}

/// mingw-w64 gcc for x86-64: on the path, else in an msys2 installation's
/// `mingw64` / `ucrt64` environment at a drive's root. Its `bin` directory
/// joins the path its tools run with, as msys2's shell sets. msys2 builds
/// no gcc targeting arm64.
#[cfg(windows)]
fn mingw_gcc() -> Option<(PathBuf, std::ffi::OsString)> {
    if !cfg!(target_arch = "x86_64") {
        return None;
    }
    let installed = ('C'..='Z').flat_map(|d| {
        ["mingw64", "ucrt64"].map(|env| PathBuf::from(format!(r"{d}:\msys64\{env}\bin\gcc.exe")))
    });
    let on_path = std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default())
        .map(|d| d.join("gcc.exe"))
        .collect::<Vec<_>>();
    on_path
        .into_iter()
        .chain(installed)
        .filter(|gcc| gcc.is_file())
        .find_map(|gcc| {
            let mut path = std::ffi::OsString::from(gcc.parent()?);
            path.push(";");
            path.push(std::env::var_os("PATH").unwrap_or_default());
            let out = Command::new(&gcc)
                .arg("-dumpmachine")
                .env("PATH", &path)
                .output()
                .ok()?;
            String::from_utf8_lossy(&out.stdout)
                .starts_with("x86_64-w64-mingw32")
                .then_some((gcc, path))
        })
}

/// MSVC's `cl` for the host architecture and the environment `vcvarsall.bat`
/// gives it, read back through `set` in UTF-16 (`cmd /u`).
#[cfg(windows)]
fn msvc_cl() -> Option<WindowsCc> {
    use std::os::windows::process::CommandExt;
    let vswhere = Path::new(&std::env::var_os("ProgramFiles(x86)")?)
        .join(r"Microsoft Visual Studio\Installer\vswhere.exe");
    let out = Command::new(vswhere)
        .args(["-latest", "-products", "*", "-find"])
        .arg(r"VC\Auxiliary\Build\vcvarsall.bat")
        .output()
        .ok()?;
    let vcvarsall = String::from_utf8(out.stdout)
        .ok()?
        .lines()
        .next()?
        .trim()
        .to_string();
    let arch = if cfg!(target_arch = "aarch64") {
        "arm64"
    } else {
        "x64"
    };
    let out = Command::new("cmd")
        .raw_arg(format!(
            "/d /u /s /c \"\"{vcvarsall}\" {arch} >nul && set\""
        ))
        .output()
        .ok()?;
    let wide: Vec<u16> = out
        .stdout
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u16::from_le_bytes(*b))
        .collect();
    let env: Vec<(String, String)> = String::from_utf16_lossy(&wide)
        .lines()
        .filter_map(|l| l.split_once('='))
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    let path = &env.iter().find(|(k, _)| k.eq_ignore_ascii_case("PATH"))?.1;
    let cl = std::env::split_paths(path)
        .map(|d| d.join("cl.exe"))
        .find(|p| p.is_file())?;
    Some(WindowsCc::Msvc { cl, env })
}

/// `module` built by the platform compiler into `module.dll` in `dir`, without
/// a C runtime.
#[cfg(windows)]
fn build_windows_module(cc: &WindowsCc, dir: &Path, module: &Path) -> PathBuf {
    let dll = dir.join("module.dll");
    let target = if cfg!(target_arch = "aarch64") {
        "--target=aarch64-pc-windows-msvc"
    } else {
        "--target=x86_64-pc-windows-msvc"
    };
    let mut build = match cc {
        WindowsCc::Clang(cc) => {
            let mut c = Command::new(cc);
            c.args([target, "-O2", "-shared", "-nostdlib", "-fuse-ld=lld"])
                .args(["-Wl,-noentry", "-o"])
                .arg(&dll)
                .arg(module);
            c
        }
        WindowsCc::ClangGnu(cc) => {
            // The windows-gnu object links through the same lld-link, without
            // a C runtime.
            let obj = dir.join("module.o");
            let gnu = target.replace("pc-windows-msvc", "w64-windows-gnu");
            run(
                Command::new(cc)
                    .args([gnu.as_str(), "-O2", "-c", "-o"])
                    .arg(&obj)
                    .arg(module)
                    .current_dir(dir),
                "compile the windows-gnu module",
            );
            let mut c = Command::new(cc);
            c.args([target, "-shared", "-nostdlib", "-fuse-ld=lld"])
                .args(["-Wl,-noentry", "-o"])
                .arg(&dll)
                .arg(&obj);
            c
        }
        WindowsCc::Msvc { cl, env } => {
            let mut c = Command::new(cl);
            c.envs(env.iter().map(|(k, v)| (k, v)))
                .args(["/nologo", "/O2", "/GS-", "/LD"])
                .arg(module)
                .arg(format!("/Fe{}", dll.display()))
                .args(["/link", "/NOENTRY", "/NODEFAULTLIB"]);
            c
        }
    };
    run(build.current_dir(dir), "build the platform-compiled module");
    dll
}

/// [`drive_across_the_system_compiler`] on Windows: the platform compiler links
/// the module as a DLL without a C runtime, which the badc host loads.
#[cfg(windows)]
fn drive_across_the_windows_compiler(cc: &WindowsCc, test: &str, common: &str, fns: &str) {
    let dir = tempdir(test);
    // The module links without the C runtime, which defines the `_fltused`
    // that floating-point code references.
    let module = write_source(
        &dir,
        "module.c",
        &format!(
            "int _fltused;\n{common}\
             __declspec(dllexport) struct fns sys_fns = {{ {fns} }};\n\
             __declspec(dllexport) int sys_drive(const struct fns *f) {{ return drive(f, 10); }}\n"
        ),
    );
    let host = write_source(
        &dir,
        "host.c",
        &format!(
            "#include <windows.h>\n{common}\
             int main(int argc, char **argv) {{\n\
               HMODULE h = LoadLibraryA(argv[1]);\n\
               if (!h) return 1;\n\
               const struct fns *sys = (const struct fns *)GetProcAddress(h, \"sys_fns\");\n\
               int (*sys_drive)(const struct fns *) =\n\
                 (int (*)(const struct fns *))GetProcAddress(h, \"sys_drive\");\n\
               if (!sys || !sys_drive) return 2;\n\
               int r = drive(sys, 20);\n\
               if (r) return r;\n\
               struct fns mine = {{ {fns} }};\n\
               (void)argc;\n\
               return sys_drive(&mine); }}\n"
        ),
    );
    let dll = build_windows_module(cc, &dir, &module);
    for opt in ["-O0", "-O"] {
        let exe = dir.join(format!("host{opt}.exe"));
        run(
            Command::new(badc())
                .arg(opt)
                .arg("-o")
                .arg(&exe)
                .arg(&host)
                .current_dir(&dir),
            "link the badc host",
        );
        let out = Command::new(&exe)
            .arg(&dll)
            .output()
            .expect("run the badc host");
        assert_eq!(
            out.status.code(),
            Some(0),
            "{test} host{opt}: a call crossed the boundary misplaced (stderr {:?})",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

// Win64 passes a variadic argument of other than 1, 2, 4 or 8 bytes by
// reference, and Windows arm64 a composite over 16 bytes; there a 16-byte one
// reached with x7 the last register left takes x7 and the first stack slot.
// Both ways across the platform compiler boundary, but for clang's arm64 caller
// of that split, which stores both halves on the stack and leaves x7 unset
// while its own callee reads x7.
#[cfg(windows)]
#[test]
fn variadic_aggregates_cross_the_windows_compiler_boundary() {
    let Some(cc) = windows_cc() else {
        eprintln!(
            "skipping variadic_aggregates_cross_the_windows_compiler_boundary: no platform C compiler"
        );
        return;
    };
    let common = "#include <stdarg.h>\n\
        typedef long long ll;\n\
        struct s16 { ll a, b; };\n\
        struct s24 { ll a, b, c; };\n\
        struct pair { int x, y; };\n\
        static ll take16(int n, ...)\n\
        { va_list ap; va_start(ap, n); struct s16 s = va_arg(ap, struct s16);\n\
          ll t = va_arg(ap, ll); va_end(ap); return s.a * 100 + s.b * 10 + t + n; }\n\
        static ll take24(int n, ...)\n\
        { va_list ap; va_start(ap, n); struct s24 s = va_arg(ap, struct s24);\n\
          ll t = va_arg(ap, ll); va_end(ap); return s.a * 1000 + s.b * 100 + s.c * 10 + t + n; }\n\
        static ll take8(int n, ...)\n\
        { va_list ap; va_start(ap, n); struct pair p = va_arg(ap, struct pair);\n\
          ll t = va_arg(ap, ll); va_end(ap); return p.x * 100 + p.y * 10 + t + n; }\n\
        static ll at7(ll a0, ll a1, ll a2, ll a3, ll a4, ll a5, ll a6, ...)\n\
        { va_list ap; va_start(ap, a6); struct s16 s = va_arg(ap, struct s16);\n\
          ll t = va_arg(ap, ll); va_end(ap); return s.a * 100 + s.b * 10 + t + a0 + a6; }\n\
        struct fns { ll (*take16)(int, ...); ll (*take24)(int, ...); ll (*take8)(int, ...);\n\
          ll (*at7)(ll, ll, ll, ll, ll, ll, ll, ...); };\n\
        static int drive(const struct fns *f, int base)\n\
        { struct s16 s = { 3, 4 };\n\
          struct s24 w = { 1, 2, 3 };\n\
          struct pair p = { 7, 8 };\n\
          if (f->take16(5, s, 6LL) != 351) return base + 1;\n\
          if (f->take24(5, w, 6LL) != 1241) return base + 2;\n\
          if (f->take8(5, p, 6LL) != 791) return base + 3;\n\
        #if !(defined(__aarch64__) && defined(__clang__))\n\
          if (f->at7(1, 0, 0, 0, 0, 0, 2, s, 6LL) != 349) return base + 4;\n\
        #endif\n\
          return 0; }\n";
    drive_across_the_windows_compiler(
        &cc,
        "win-va-agg-interop",
        common,
        "take16, take24, take8, at7",
    );
}

// The platform compiler lays bit-fields out by the MS rules: a unit of the
// declared type per bit-field, shared only while the type size stays the same,
// a width-zero bit-field counting only after another one, and `#pragma pack`
// lowering where a unit may start. Structs of that shape cross the boundary by
// value, as results and through pointers, both ways.
#[cfg(windows)]
#[test]
fn bitfield_structs_cross_the_windows_compiler_boundary() {
    let Some(cc) = windows_cc() else {
        eprintln!(
            "skipping bitfield_structs_cross_the_windows_compiler_boundary: no platform C compiler"
        );
        return;
    };
    let common = "typedef long long ll;\n\
        struct cb { char c; int b : 4; char d; };\n\
        struct zw { char a; int : 0; char b; };\n\
        struct mx { signed char a : 4; signed int b : 4; signed char c : 4; };\n\
        struct zb { signed char x : 3; int : 0; char y; };\n\
        #pragma pack(push, 1)\n\
        struct p1 { char c; int a : 15; short s; };\n\
        struct p2 { int a : 30; int b : 30; };\n\
        #pragma pack(pop)\n\
        static ll layout(void)\n\
        { return sizeof(struct cb) + 100 * (sizeof(struct zw) + 100 * (sizeof(struct mx)\n\
            + 100 * (sizeof(struct zb) + 100 * (sizeof(struct p1) + 100 * (ll)sizeof(struct p2))))); }\n\
        static struct cb make_cb(int b, char c, char d)\n\
        { struct cb v; v.c = c; v.b = b; v.d = d; return v; }\n\
        static int read_cb(struct cb v) { return v.c * 10000 + (v.b + 8) * 100 + v.d; }\n\
        static struct mx make_mx(int a, int b, int c)\n\
        { struct mx v; v.a = a; v.b = b; v.c = c; return v; }\n\
        static int read_mx(struct mx v) { return (v.a + 8) * 10000 + (v.b + 8) * 100 + v.c + 8; }\n\
        static void set_p1(struct p1 *p, int a, short s) { p->a = a; p->s = s; }\n\
        static ll read_p2(struct p2 v) { return (ll)v.a * 0x40000000 + v.b; }\n\
        static struct zw make_zw(char a, char b) { struct zw v; v.a = a; v.b = b; return v; }\n\
        static struct zb make_zb(int x, char y) { struct zb v; v.x = x; v.y = y; return v; }\n\
        struct fns { ll (*layout)(void); struct cb (*make_cb)(int, char, char);\n\
          int (*read_cb)(struct cb); struct mx (*make_mx)(int, int, int); int (*read_mx)(struct mx);\n\
          void (*set_p1)(struct p1 *, int, short); ll (*read_p2)(struct p2);\n\
          struct zw (*make_zw)(char, char); struct zb (*make_zb)(int, char); };\n\
        static int drive(const struct fns *f, int base)\n\
        { struct cb x = f->make_cb(-3, 'x', 'y'), y = { 'p', 5, 'q' };\n\
          struct mx m = f->make_mx(-4, 3, -2), n = { 1, -6, 7 };\n\
          struct p1 p = { 9, 0, 0 };\n\
          struct p2 q = { -2, 0x1abcdef };\n\
          struct zw z = f->make_zw('a', 'b');\n\
          struct zb w = f->make_zb(-3, 'k');\n\
          if (f->layout() != layout()) return base + 1;\n\
          if (x.c != 'x' || x.b != -3 || x.d != 'y') return base + 2;\n\
          if (f->read_cb(y) != 'p' * 10000 + 1300 + 'q') return base + 3;\n\
          if (m.a != -4 || m.b != 3 || m.c != -2) return base + 4;\n\
          if (f->read_mx(n) != 90215) return base + 5;\n\
          f->set_p1(&p, -1000, 1234);\n\
          if (p.c != 9 || p.a != -1000 || p.s != 1234) return base + 6;\n\
          if (f->read_p2(q) != -2 * 0x40000000LL + 0x1abcdef) return base + 7;\n\
          if (z.a != 'a' || z.b != 'b') return base + 8;\n\
          if (w.x != -3 || w.y != 'k') return base + 9;\n\
          return 0; }\n";
    drive_across_the_windows_compiler(
        &cc,
        "win-bitfield-interop",
        common,
        "layout, make_cb, read_cb, make_mx, read_mx, set_p1, read_p2, make_zw, make_zb",
    );
}

// An aggregate the convention passes by reference crosses the compiler
// boundary as the address of a copy the callee owns: a callee writing its
// parameter leaves the caller's object alone, and a callee of the other
// compiler finds the copy at its alignment, 16 under the Microsoft x64
// convention. AAPCS64 passes a composite over 16 bytes so, and Windows arm64
// a variadic one too; System V AMD64 copies the bytes onto the stack.
const BY_REFERENCE_COMMON: &str = "#include <stdarg.h>\n\
    #include <stdint.h>\n\
    typedef long long ll;\n\
    struct big { ll a, b, c; };\n\
    struct odd { char c[3]; };\n\
    struct s16 { ll a, b; };\n\
    struct hfa4 { double a, b, c, d; };\n\
    #if defined(_WIN64) && (defined(__x86_64__) || defined(_M_X64))\n\
    #define COPY_ALIGN 16\n\
    #else\n\
    #define COPY_ALIGN 8\n\
    #endif\n\
    static void keep(void *p) { (void)p; }\n\
    static void (*volatile sink)(void *) = keep;\n\
    static ll wbig(struct big s, ll t, int *off)\n\
    { ll r = s.a * 100 + s.b * 10 + s.c + t;\n\
      *off = (int)((uintptr_t)&s % COPY_ALIGN); s.a = s.b = s.c = -1; sink(&s); return r; }\n\
    static ll wodd(struct odd o, ll t)\n\
    { ll r = o.c[0] * 100 + o.c[1] * 10 + o.c[2] + t; o.c[0] = o.c[2] = -1; sink(&o); return r; }\n\
    static ll ws16(struct s16 s, ll t)\n\
    { ll r = s.a * 10 + s.b + t; s.a = s.b = -1; sink(&s); return r; }\n\
    static double whfa(struct hfa4 h, double t)\n\
    { double r = h.a * 1000 + h.b * 100 + h.c * 10 + h.d + t; h.a = h.d = -1; sink(&h); return r; }\n\
    static double vhfa(int n, ...)\n\
    { va_list ap; double s = 0; va_start(ap, n);\n\
      for (int i = 0; i < n; i++) { struct hfa4 h = va_arg(ap, struct hfa4);\n\
        s = s * 10000 + h.a * 1000 + h.b * 100 + h.c * 10 + h.d; }\n\
      va_end(ap); return s; }\n\
    static ll vodd(int n, ...)\n\
    { va_list ap; ll s = 0; va_start(ap, n);\n\
      for (int i = 0; i < n; i++) { struct odd o = va_arg(ap, struct odd);\n\
        s = s * 1000 + o.c[0] * 100 + o.c[1] * 10 + o.c[2]; }\n\
      va_end(ap); return s; }\n\
    struct fns { ll (*wbig)(struct big, ll, int *); ll (*wodd)(struct odd, ll);\n\
      ll (*ws16)(struct s16, ll); double (*whfa)(struct hfa4, double);\n\
      double (*vhfa)(int, ...); ll (*vodd)(int, ...); };\n\
    static int drive(const struct fns *f, int base)\n\
    { struct big b = { 1, 2, 3 };\n\
      struct odd o = { { 1, 2, 3 } };\n\
      struct s16 s = { 4, 5 };\n\
      struct hfa4 h = { 1, 2, 3, 4 };\n\
      int off = -1;\n\
      if (f->wbig(b, 4, &off) != 127) return base + 1;\n\
      if (b.a != 1 || b.b != 2 || b.c != 3) return base + 2;\n\
      if (base == 20 && off != 0) return base + 3;\n\
      if (f->wodd(o, 4) != 127 || o.c[0] != 1 || o.c[2] != 3) return base + 4;\n\
      if (f->ws16(s, 6) != 51 || s.a != 4 || s.b != 5) return base + 5;\n\
      if (f->whfa(h, 0.5) != 1234.5 || h.a != 1 || h.d != 4) return base + 6;\n\
      if (f->vhfa(2, h, h) != 12341234) return base + 7;\n\
      if (f->vodd(2, o, o) != 123123) return base + 8;\n\
      return 0; }\n";

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn by_reference_arguments_cross_the_system_compiler_boundary() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping by_reference_arguments_cross_the_system_compiler_boundary: no system C compiler"
        );
        return;
    };
    drive_across_the_system_compiler(
        &cc,
        "by-ref-interop",
        BY_REFERENCE_COMMON,
        "wbig, wodd, ws16, whfa, vhfa, vodd",
    );
}

#[cfg(windows)]
#[test]
fn by_reference_arguments_cross_the_windows_compiler_boundary() {
    let Some(cc) = windows_cc() else {
        eprintln!(
            "skipping by_reference_arguments_cross_the_windows_compiler_boundary: no platform C compiler"
        );
        return;
    };
    drive_across_the_windows_compiler(
        &cc,
        "win-by-ref-interop",
        BY_REFERENCE_COMMON,
        "wbig, wodd, ws16, whfa, vhfa, vodd",
    );
}

// The Microsoft x64 convention passes and returns an aggregate of 1, 2, 4 or 8
// bytes as an integer whatever its members, and Windows arm64 a homogeneous one
// in its vector registers, across the platform compiler boundary both ways.
#[cfg(windows)]
#[test]
fn small_fp_aggregates_cross_the_windows_compiler_boundary() {
    let Some(cc) = windows_cc() else {
        eprintln!(
            "skipping small_fp_aggregates_cross_the_windows_compiler_boundary: no platform C compiler"
        );
        return;
    };
    let common = "typedef long long ll;\n\
        struct f2 { float x, y; };\n\
        struct d1 { double d; };\n\
        struct f1 { float f; };\n\
        struct cf { char c; float f; };\n\
        static double take_f2(struct f2 s, double t) { return s.x * 10 + s.y + t; }\n\
        static double take_d1(ll n, struct d1 s) { return s.d * 10 + n; }\n\
        static double take_f1(struct f1 s, struct f2 u) { return s.f * 100 + u.x * 10 + u.y; }\n\
        static double take_cf(struct cf s, ll t) { return s.c * 10 + s.f + t; }\n\
        static struct f2 make_f2(float x, float y) { struct f2 r = { x, y }; return r; }\n\
        static struct d1 make_d1(double d) { struct d1 r = { d }; return r; }\n\
        struct fns { double (*take_f2)(struct f2, double); double (*take_d1)(ll, struct d1);\n\
          double (*take_f1)(struct f1, struct f2); double (*take_cf)(struct cf, ll);\n\
          struct f2 (*make_f2)(float, float); struct d1 (*make_d1)(double); };\n\
        static int drive(const struct fns *f, int base)\n\
        { struct f2 a = { 1, 2 }; struct d1 b = { 3 }; struct f1 c = { 4 };\n\
          struct cf d = { 5, 0.5f }; struct f2 e;\n\
          if (f->take_f2(a, 0.25) != 12.25) return base + 1;\n\
          if (f->take_d1(7, b) != 37) return base + 2;\n\
          if (f->take_f1(c, a) != 412) return base + 3;\n\
          if (f->take_cf(d, 3) != 53.5) return base + 4;\n\
          e = f->make_f2(6, 7);\n\
          if (e.x != 6 || e.y != 7) return base + 5;\n\
          if (f->make_d1(8).d != 8) return base + 6;\n\
          return 0; }\n";
    drive_across_the_windows_compiler(
        &cc,
        "win-small-fp-agg-interop",
        common,
        "take_f2, take_d1, take_f1, take_cf, make_f2, make_d1",
    );
}

// The platform compiler keeps an alignment a member or its type asks for under
// `#pragma pack`, which lowers only the natural alignment. Structs of that
// shape cross the boundary by value, as results and through a pointer.
#[cfg(windows)]
#[test]
fn aligned_members_cross_the_windows_compiler_boundary() {
    let Some(cc) = windows_cc() else {
        eprintln!(
            "skipping aligned_members_cross_the_windows_compiler_boundary: no platform C compiler"
        );
        return;
    };
    let common = "typedef long long ll;\n\
        typedef __declspec(align(8)) int i8;\n\
        #pragma pack(push, 1)\n\
        struct am { char c; __declspec(align(8)) int m; char d; };\n\
        struct at { char c; i8 m; short s; };\n\
        struct an { char c; struct { char a; __declspec(align(16)) int b; } n; char t; };\n\
        #pragma pack(pop)\n\
        static ll layout(void)\n\
        { return sizeof(struct am) + 100 * (sizeof(struct at) + 100 * (ll)sizeof(struct an)); }\n\
        static struct am make_am(int m, char c, char d)\n\
        { struct am v; v.c = c; v.m = m; v.d = d; return v; }\n\
        static int read_at(struct at v) { return v.c * 1000000 + v.m * 1000 + v.s; }\n\
        static void set_an(struct an *p, int b, char t) { p->n.b = b; p->t = t; }\n\
        struct fns { ll (*layout)(void); struct am (*make_am)(int, char, char);\n\
          int (*read_at)(struct at); void (*set_an)(struct an *, int, char); };\n\
        static int drive(const struct fns *f, int base)\n\
        { struct am a = f->make_am(123456, 'x', 'y');\n\
          struct at t = { 7, 654, 321 };\n\
          struct an n = { 1, { 2, 3 }, 4 };\n\
          if (f->layout() != layout()) return base + 1;\n\
          if (a.c != 'x' || a.m != 123456 || a.d != 'y') return base + 2;\n\
          if (f->read_at(t) != 7654321) return base + 3;\n\
          f->set_an(&n, 99, 5);\n\
          if (n.c != 1 || n.n.a != 2 || n.n.b != 99 || n.t != 5) return base + 4;\n\
          return 0; }\n";
    drive_across_the_windows_compiler(
        &cc,
        "win-aligned-interop",
        common,
        "layout, make_am, read_at, set_an",
    );
}

// mingw-w64's gcc and clang for the windows-gnu triples type an enum with no
// negative enumerator `unsigned int`, so a bit-field of one reads unsigned, in
// the MS record layout. Structs of enum bit-fields cross the boundary by value
// and as results, both ways, against clang for the windows-gnu triple; MSVC
// makes every enum `int` and is no peer here.
#[cfg(windows)]
#[test]
fn enum_bitfields_cross_the_windows_gnu_compiler_boundary() {
    let Some(WindowsCc::Clang(clang)) = windows_cc() else {
        eprintln!("skipping enum_bitfields_cross_the_windows_gnu_compiler_boundary: no clang");
        return;
    };
    let common = "typedef long long ll;\n\
        enum id { ID0, ID1, ID2, ID3 };\n\
        struct eb { enum id e : 2; enum id f : 3; int n; };\n\
        static ll layout(void)\n\
        { return sizeof(enum id) + 100 * (sizeof(struct eb) + 100 * (ll)((enum id)-1 < ID1)); }\n\
        static struct eb make_eb(int e, int f, int n)\n\
        { struct eb v; v.e = e; v.f = f; v.n = n; return v; }\n\
        static int read_eb(struct eb v) { return v.e * 100 + v.f * 10 + v.n; }\n\
        struct fns { ll (*layout)(void); struct eb (*make_eb)(int, int, int);\n\
          int (*read_eb)(struct eb); };\n\
        static int drive(const struct fns *f, int base)\n\
        { struct eb x = f->make_eb(ID3, ID3, 7), y = { ID2, ID3, 5 };\n\
          if (f->layout() != layout() || layout() != 804) return base + 1;\n\
          if (x.e != 3 || x.f != 3 || x.n != 7) return base + 2;\n\
          if (f->read_eb(y) != 235) return base + 3;\n\
          return 0; }\n";
    drive_across_the_windows_compiler(
        &WindowsCc::ClangGnu(clang),
        "win-gnu-enum-interop",
        common,
        "layout, make_eb, read_eb",
    );
}

// A variadic function returning an aggregate through the hidden result pointer
// takes that pointer in the first integer register and its named and variadic
// arguments in their own classes after it (System V AMD64 3.2.3 and 3.5.7), as
// a fixed one does; AAPCS64 returns the aggregate through x8. Both ways across
// the system compiler boundary.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn variadic_hidden_result_pointer_calls_cross_the_system_compiler_boundary() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping variadic_hidden_result_pointer_calls_cross_the_system_compiler_boundary: \
             no system C compiler"
        );
        return;
    };
    let common = "#include <stdarg.h>\n\
        typedef long long ll;\n\
        struct big { ll a, b, c; };\n\
        struct pair { ll lo, hi; };\n\
        struct dd { double x, y; };\n\
        static struct big vb(struct pair p, double d, int n, ...)\n\
        { va_list ap; va_start(ap, n); ll s = 0;\n\
          for (int i = 0; i < n; i++) s = s * 10 + va_arg(ap, ll);\n\
          struct dd q = va_arg(ap, struct dd); va_end(ap);\n\
          struct big r = { p.lo * 100 + p.hi, (ll)(d * 10) + s, (ll)(q.x * 10 + q.y) };\n\
          return r; }\n\
        static struct big vbig(struct big g, int n, ...)\n\
        { va_list ap; va_start(ap, n); struct big h = va_arg(ap, struct big); va_end(ap);\n\
          struct big r = { g.a * 10 + h.a, g.b * 10 + h.b, g.c * 10 + h.c + n };\n\
          return r; }\n\
        struct fns { struct big (*vb)(struct pair, double, int, ...);\n\
          struct big (*vbig)(struct big, int, ...); };\n\
        static int drive(const struct fns *f, int base)\n\
        { struct pair p = { 1, 2 }; struct dd q = { 3, 4 };\n\
          struct big g = { 1, 2, 3 }, h = { 4, 5, 6 };\n\
          struct big r = f->vb(p, 2.5, 2, 3LL, 4LL, q);\n\
          if (r.a != 102 || r.b != 59 || r.c != 34) return base + 1;\n\
          r = f->vbig(g, 7, h);\n\
          if (r.a != 14 || r.b != 25 || r.c != 43) return base + 2;\n\
          return 0; }\n";
    drive_across_the_system_compiler(&cc, "va-hidden-ret-interop", common, "vb, vbig");
}

// The Microsoft x64 convention passes a variadic function returning an
// aggregate through the hidden pointer that pointer in rcx and its named
// arguments by their own rules after it, a 16-byte one by reference, an 8-byte
// one as an integer and a double in both registers of its position. Both ways
// across the platform compiler boundary.
#[cfg(windows)]
#[test]
fn variadic_hidden_result_pointer_calls_cross_the_windows_compiler_boundary() {
    let Some(cc) = windows_cc() else {
        eprintln!(
            "skipping variadic_hidden_result_pointer_calls_cross_the_windows_compiler_boundary: \
             no platform C compiler"
        );
        return;
    };
    let common = "#include <stdarg.h>\n\
        typedef long long ll;\n\
        struct big { ll a, b, c; };\n\
        struct pair { ll lo, hi; };\n\
        struct w8 { int x, y; };\n\
        static struct big vpair(struct pair p, int n, ...)\n\
        { va_list ap; va_start(ap, n); ll v = va_arg(ap, ll); va_end(ap);\n\
          struct big r = { p.lo, p.hi, n + v }; return r; }\n\
        static struct big vw8(struct w8 s, int n, ...)\n\
        { va_list ap; va_start(ap, n); ll v = va_arg(ap, ll); va_end(ap);\n\
          struct big r = { s.x, s.y, n + v }; return r; }\n\
        static struct big vbig(struct big g, int n, ...)\n\
        { va_list ap; va_start(ap, n); struct big h = va_arg(ap, struct big); va_end(ap);\n\
          struct big r = { g.a * 10 + h.a, g.b * 10 + h.b, g.c * 10 + h.c + n };\n\
          return r; }\n\
        static struct big vdbl(double d, int n, ...)\n\
        { va_list ap; va_start(ap, n); double v = va_arg(ap, double); va_end(ap);\n\
          struct big r = { (ll)(d * 10), n, (ll)(v * 10) }; return r; }\n\
        struct fns { struct big (*vpair)(struct pair, int, ...);\n\
          struct big (*vw8)(struct w8, int, ...); struct big (*vbig)(struct big, int, ...);\n\
          struct big (*vdbl)(double, int, ...); };\n\
        static int drive(const struct fns *f, int base)\n\
        { struct pair p = { 11, 22 }; struct w8 w = { -7, 9 };\n\
          struct big g = { 1, 2, 3 }, h = { 4, 5, 6 };\n\
          struct big r = f->vpair(p, 3, 40LL);\n\
          if (r.a != 11 || r.b != 22 || r.c != 43) return base + 1;\n\
          r = f->vw8(w, 6, 60LL);\n\
          if (r.a != -7 || r.b != 9 || r.c != 66) return base + 2;\n\
          r = f->vbig(g, 7, h);\n\
          if (r.a != 14 || r.b != 25 || r.c != 43) return base + 3;\n\
          r = f->vdbl(2.5, 4, 3.5);\n\
          if (r.a != 25 || r.b != 4 || r.c != 35) return base + 4;\n\
          return 0; }\n";
    drive_across_the_windows_compiler(
        &cc,
        "win-va-hidden-ret-interop",
        common,
        "vpair, vw8, vbig, vdbl",
    );
}

// The Microsoft conventions pass a floating-point argument to a variadic or
// unprototyped callee where such a callee reads it, on x64 in both the xmm and
// the integer register of its position, on arm64 in the integer bank; a named
// `float` travels as its 32 bits, a variadic one as a `double`. Named and
// variadic doubles and floats, past the register positions and through a
// pointer without a prototype, both ways across the platform compiler boundary.
#[cfg(windows)]
#[test]
fn variadic_fp_arguments_cross_the_windows_compiler_boundary() {
    let Some(cc) = windows_cc() else {
        eprintln!(
            "skipping variadic_fp_arguments_cross_the_windows_compiler_boundary: \
             no platform C compiler"
        );
        return;
    };
    let common = "#include <stdarg.h>\n\
        static double vsum(double d, int n, ...)\n\
        { va_list ap; va_start(ap, n); double s = d;\n\
          for (int i = 0; i < n; i++) s = s * 10 + va_arg(ap, double);\n\
          va_end(ap); return s; }\n\
        static double mixed(int a, double b, double c, ...)\n\
        { va_list ap; va_start(ap, c); double d = va_arg(ap, double); int e = va_arg(ap, int);\n\
          double g = va_arg(ap, double); va_end(ap);\n\
          return a * 100000 + b * 10000 + c * 1000 + d * 100 + e * 10 + g; }\n\
        static double far(int a, int b, int c, int d, double e, ...)\n\
        { va_list ap; va_start(ap, e); double f = va_arg(ap, double); va_end(ap);\n\
          return a + b + c + d + e * 10 + f; }\n\
        static double two(double a, double b) { return a * 10 + b; }\n\
        static double vfsum(float f, int n, ...)\n\
        { va_list ap; va_start(ap, n); double s = f;\n\
          for (int i = 0; i < n; i++) s = s * 10 + va_arg(ap, double);\n\
          va_end(ap); return s; }\n\
        static double fmixed(int a, float b, double c, ...)\n\
        { va_list ap; va_start(ap, c); double d = va_arg(ap, double); int e = va_arg(ap, int);\n\
          double g = va_arg(ap, double); va_end(ap);\n\
          return a * 100000 + b * 10000 + c * 1000 + d * 100 + e * 10 + g; }\n\
        static double ffar(int a, int b, int c, int d, int e, int g, int h, int i, float j,\n\
          int k, ...)\n\
        { va_list ap; va_start(ap, k); double l = va_arg(ap, double); va_end(ap);\n\
          return a + b + c + d + e + g + h + i + j * 10 + k * 100 + l; }\n\
        struct fns { double (*vsum)(double, int, ...); double (*mixed)(int, double, double, ...);\n\
          double (*far)(int, int, int, int, double, ...); double (*two)();\n\
          double (*vfsum)(float, int, ...); double (*fmixed)(int, float, double, ...);\n\
          double (*ffar)(int, int, int, int, int, int, int, int, float, int, ...); };\n\
        static int drive(const struct fns *f, int base)\n\
        { float x = 2.5f;\n\
          if (f->vsum(1.5, 2, 2.5, 3.5) != 178.5) return base + 1;\n\
          if (f->vsum(1.5, 2, x, 3.5f) != 178.5) return base + 2;\n\
          if (f->mixed(1, 2.0, 3.0, 4.0, 5, 6.0) != 123456) return base + 3;\n\
          if (f->far(1, 2, 3, 4, 5.5, 0.25) != 65.25) return base + 4;\n\
          if (f->two(x, 3.5) != 28.5) return base + 5;\n\
          if (f->vfsum(1.5f, 1, 2.5) != 17.5) return base + 6;\n\
          if (f->vfsum(x, 2, x, 3.5f) != 278.5) return base + 7;\n\
          if (f->fmixed(1, 2.0f, 3.0, 4.0, 5, 6.0) != 123456) return base + 8;\n\
          if (f->ffar(1, 2, 3, 4, 5, 6, 7, 8, x, 9, 0.25) != 961.25) return base + 9;\n\
          return 0; }\n";
    drive_across_the_windows_compiler(
        &cc,
        "win-va-fp-interop",
        common,
        "vsum, mixed, far, two, vfsum, fmixed, ffar",
    );
}

// An import-address slot `__imp_X` no input defines asks for `X`, so the
// archive member defining it is pulled, as lld pulls it.
#[test]
fn an_import_slot_reference_pulls_the_archive_member_defining_its_name() {
    let dir = tempdir("pe-imp-archive");
    write_source(
        &dir,
        "user.c",
        "__declspec(dllimport) int f(int);\nint main(void) { return f(1); }\n",
    );
    write_source(&dir, "defs.c", "int f(int x) { return x + 1; }\n");
    for target in ["--target=windows-x64", "--target=windows-arm64"] {
        run(
            Command::new(badc())
                .args(["-q", target, "-c", "defs.c", "-o", "defs.o"])
                .current_dir(&dir),
            "compile the definition",
        );
        run(
            Command::new(badc())
                .args(["--ar", "-o", "libdefs.a", "defs.o"])
                .current_dir(&dir),
            "archive it",
        );
        let out = run(
            Command::new(badc())
                .args(["-q", target, "user.c", "libdefs.a", "-o", "user.exe"])
                .current_dir(&dir),
            "link against the archive",
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(stderr.contains("`__imp_f` in"), "{target}: {stderr}");
    }
}

// GNU ld takes a badc aarch64 -fPIC object into a shared library: a
// reference to an object the library does not define reads its GOT slot
// (AAELF64), which ld refuses as a page pair ("recompile with -fPIC").
#[cfg(all(target_os = "linux", target_arch = "aarch64"))]
#[test]
fn gnu_ld_links_a_badc_pic_object_into_a_shared_library() {
    let Some(cc) = host_cc() else {
        eprintln!("skipping gnu_ld_links_a_badc_pic_object_into_a_shared_library: no host cc");
        return;
    };
    let dir = tempdir("aarch64-pic-gnu-ld");
    write_source(
        &dir,
        "lib.c",
        "extern int ext;\nint g = 5;\nint get(void) { return ext + g; }\n",
    );
    write_source(
        &dir,
        "main.c",
        "int ext = 37;\nint get(void);\nint main(void) { return get() != 42; }\n",
    );
    run(
        Command::new(badc())
            .args(["-q", "-fPIC", "-c", "lib.c", "-o", "lib.o"])
            .current_dir(&dir),
        "compile the library unit",
    );
    run(
        Command::new(&cc)
            .args(["-shared", "-o", "libpic.so", "lib.o"])
            .current_dir(&dir),
        "link the shared library with GNU ld",
    );
    run(
        Command::new(&cc)
            .args(["-o", "main", "main.c", "-L.", "-lpic", "-Wl,-rpath,$ORIGIN"])
            .current_dir(&dir),
        "link the program",
    );
    let out = Command::new(dir.join("main")).output().expect("run");
    assert_eq!(out.status.code(), Some(0), "{out:?}");
}

// `-fPIE` code is for an executable: the unit's own data and thread-locals
// bind directly (local-exec TLS), another module's through the GOT
// (initial-exec TLS), and GNU ld links the object into a PIE.
#[cfg(target_os = "linux")]
#[test]
fn gnu_ld_links_a_badc_pie_object_with_executable_tls_models() {
    let Some(cc) = host_cc() else {
        eprintln!("skipping gnu_ld_links_a_badc_pie_object_with_executable_tls_models: no host cc");
        return;
    };
    let dir = tempdir("pie-gnu-ld");
    write_source(
        &dir,
        "unit.c",
        "extern int ext;\nextern __thread int etl;\nint g = 5;\n__thread int tl = 7;\n\
         int get(void) { return ext + g + tl++ + etl++; }\n",
    );
    write_source(
        &dir,
        "main.c",
        "int ext = 10;\n__thread int etl = 20;\nint get(void);\n\
         int main(void) { return get() != 42 || get() != 44; }\n",
    );
    run(
        Command::new(badc())
            .args(["-q", "-O", "-fPIE", "-c", "unit.c", "-o", "unit.o"])
            .current_dir(&dir),
        "compile the -fPIE unit",
    );
    run(
        Command::new(&cc)
            .args(["-pie", "-fPIE", "-o", "main", "main.c", "unit.o"])
            .current_dir(&dir),
        "link the PIE with GNU ld",
    );
    let out = Command::new(dir.join("main")).output().expect("run");
    assert_eq!(out.status.code(), Some(0), "{out:?}");
}

// An import-address slot whose name a header binds is resolved by the
// binding, so it does not call for the on-demand runtime sources: a link
// whose `-I` path shadows a header those sources include still succeeds.
#[test]
fn an_import_slot_of_a_bound_name_does_not_load_the_runtime_sources() {
    let dir = tempdir("pe-imp-bound");
    let shadow = dir.join("shadow");
    std::fs::create_dir_all(&shadow).unwrap();
    write_source(&shadow, "dirent.h", "#error shadowed\n");
    write_source(
        &dir,
        "user.c",
        "#include <windows.h>\n\
         __declspec(dllimport) DWORD WINAPI GetCurrentProcessId(void);\n\
         int main(void) { return GetCurrentProcessId() == 0; }\n",
    );
    for target in ["--target=windows-x64", "--target=windows-arm64"] {
        run(
            Command::new(badc())
                .args(["-q", target, "-I", "shadow", "user.c", "-o", "user.exe"])
                .current_dir(&dir),
            "link without the runtime sources",
        );
    }
}

// A dllimport function's address is the one its DLL exports and a dllimport
// object is the DLL's own, both read from the import-address slot, while a
// static initializer takes the image's thunk (the PE import convention). A
// slot whose name the image itself defines resolves to the definition, with
// the warning lld gives (LNK4217).
#[cfg(windows)]
#[test]
fn dllimport_references_read_the_import_address_slot() {
    let dir = tempdir("win-dllimport");
    let lib = write_source(
        &dir,
        "slotlib.c",
        "__declspec(dllexport) int lib_obj = 41;\n\
         __declspec(dllexport) int lib_add(int x) { return x + lib_obj; }\n",
    );
    let host = write_source(
        &dir,
        "host.c",
        "#include <windows.h>\n\
         #pragma dylib(slotlib, \"slotlib.dll\")\n\
         #pragma binding(slotlib::lib_add, \"lib_add\")\n\
         #pragma binding(slotlib::lib_obj, \"lib_obj\")\n\
         __declspec(dllimport) int lib_add(int);\n\
         __declspec(dllimport) extern int lib_obj;\n\
         __declspec(dllimport) DWORD WINAPI GetCurrentProcessId(void);\n\
         int (*thunk)(int) = lib_add;\n\
         int main(void)\n\
         { HMODULE h = GetModuleHandleA(\"slotlib.dll\");\n\
           HMODULE k = GetModuleHandleA(\"kernel32.dll\");\n\
           if (!h || !k) return 1;\n\
           if ((void *)lib_add != (void *)GetProcAddress(h, \"lib_add\")) return 2;\n\
           if (&lib_obj != (int *)GetProcAddress(h, \"lib_obj\")) return 3;\n\
           if ((void *)GetCurrentProcessId != (void *)GetProcAddress(k, \"GetCurrentProcessId\"))\n\
             return 4;\n\
           lib_obj = 1;\n\
           if (lib_add(2) != 3 || thunk(3) != 4 || (void *)thunk == (void *)lib_add) return 5;\n\
           return 0; }\n",
    );
    let user = write_source(
        &dir,
        "user.c",
        "__declspec(dllimport) int f(int);\n\
         __declspec(dllimport) extern int obj;\n\
         int main(void) { int (*p)(int) = f; return f(obj) + (p == 0); }\n",
    );
    let defs = write_source(
        &dir,
        "defs.c",
        "int obj = 5;\nint f(int x) { return x + 1; }\n",
    );
    run(
        Command::new(badc())
            .args(["-shared", "-o", "slotlib.dll"])
            .arg(&lib)
            .current_dir(&dir),
        "build the DLL",
    );
    for opt in ["-O0", "-O"] {
        let exe = dir.join(format!("host{opt}.exe"));
        run(
            Command::new(badc())
                .arg(opt)
                .arg("-o")
                .arg(&exe)
                .arg(&host)
                .current_dir(&dir),
            "link the host",
        );
        let out = Command::new(&exe)
            .current_dir(&dir)
            .output()
            .expect("run the host");
        assert_eq!(out.status.code(), Some(0), "host{opt}");
        let exe = dir.join(format!("local{opt}.exe"));
        let link = Command::new(badc())
            .arg(opt)
            .arg("-o")
            .arg(&exe)
            .args([&user, &defs])
            .current_dir(&dir)
            .output()
            .expect("link the local definitions");
        let stderr = String::from_utf8_lossy(&link.stderr);
        assert!(
            link.status.success()
                && stderr.contains("`__imp_f` in")
                && stderr.contains("[-Wlocal-import]"),
            "local{opt}: {stderr}"
        );
        let out = Command::new(&exe).output().expect("run");
        assert_eq!(out.status.code(), Some(6), "local{opt}");
    }
}

// What a COFF object from another Windows compiler holds when a badc `main`
// reaches into it and it calls back: functions, initialized and zero-filled
// data, a static, string literals, a function-pointer table in read-only data
// and one in data, a jump table, `double` constants, an address with an
// addend, a thread-local, a frame past a page (a stack probe; MSVC's `/GS`
// cookie), and, from GNU compilers, a constructor and a weak definition
// badc's strong one overrides. `main` exits with the number of the first
// check that fails.
#[cfg(windows)]
const COFF_PEER_SRC: &str = r#"
extern int badc_counter;
extern int badc_twice(int);
int peer_data = 7;
int peer_bss;
static int peer_static = 100;
const char *peer_greeting = "hello from peer";
static int peer_add(int a, int b) { return a + b; }
int peer_mul(int a, int b) { return a * b; }
int peer_sub(int a, int b) { return a - b; }
int (*const peer_ops[])(int, int) = { peer_add, peer_mul, peer_sub };
int (*peer_ops_rw[])(int, int) = { peer_sub, peer_add };
int peer_switch(int k)
{
    switch (k) {
    case 0: return 11; case 1: return 22; case 2: return 33; case 3: return 44;
    case 4: return 55; case 5: return 66; case 6: return 77; case 7: return 88;
    default: return -1;
    }
}
double peer_scale(double x) { return x * 1.5 + 0.25; }
const char *peer_string(void) { return "literal"; }
int *peer_static_addr(void) { return &peer_static; }
int peer_call_back(int x) { badc_counter += x; return badc_twice(x) + peer_static; }
struct peer_pair { int a; long long b; };
struct peer_pair peer_pairs[2] = { { 1, 2 }, { 3, 4 } };
int *peer_into = &peer_pairs[1].a;
long long peer_sum(int n)
{
    long long s = 0;
    for (int i = 0; i < n; i++)
        s += peer_pairs[i & 1].a + peer_pairs[i & 1].b;
    return s;
}
int *badc_ptr_from_peer(void) { return &badc_counter; }
int (*peer_badc_fn)(int) = badc_twice;
#if defined(NO_PEER_TLS)
#elif defined(_MSC_VER)
__declspec(thread) int peer_tls = 3;
#else
_Thread_local int peer_tls = 3;
#endif
#ifndef NO_PEER_TLS
int peer_tls_bump(void) { return ++peer_tls; }
#endif
int peer_big_frame(int k)
{
    volatile char buf[8192];
    for (int i = 0; i < k; i++)
        buf[i * 64] = (char)i;
    return buf[(k - 1) * 64] + buf[64];
}
#if defined(__MINGW32__) || defined(__clang__)
static int ctor_ran;
__attribute__((constructor)) static void peer_ctor(void) { ctor_ran = 1; }
int peer_ctor_ran(void) { return ctor_ran; }
#else
int peer_ctor_ran(void) { return 1; }
#endif
#ifdef __MINGW32__
__attribute__((weak)) int peer_overridden(void) { return 1; }
#else
int peer_overridden(void);
#endif
int peer_call_overridden(void) { return peer_overridden(); }
__declspec(selectany) int peer_shared = 5;
int *peer_shared_a(void) { return &peer_shared; }
"#;

// A second unit sharing COMDAT copies with the first: a `selectany` object
// both define, the string literal and `double` constants MSVC and clang
// pool, and gcc's `.refptr` slot of an extern object both read.
#[cfg(windows)]
const COFF_PEER2_SRC: &str = r#"
extern int badc_counter;
__declspec(selectany) int peer_shared = 5;
int *peer_shared_b(void) { return &peer_shared; }
const char *peer2_string(void) { return "literal"; }
double peer2_scale(double x) { return x * 1.5 + 0.25; }
int peer2_counter(void) { return badc_counter; }
"#;

#[cfg(windows)]
const COFF_MAIN_SRC: &str = r#"
#include <string.h>
int badc_counter = 1;
int badc_twice(int x) { return 2 * x; }
int peer_overridden(void) { return 2; }
extern int peer_data, peer_bss;
extern const char *peer_greeting;
extern int peer_mul(int, int), peer_sub(int, int);
extern int (*const peer_ops[])(int, int);
extern int (*peer_ops_rw[])(int, int);
extern int peer_switch(int);
extern double peer_scale(double);
extern const char *peer_string(void);
extern int *peer_static_addr(void);
extern int peer_call_back(int);
struct peer_pair { int a; long long b; };
extern struct peer_pair peer_pairs[2];
extern int *peer_into;
extern long long peer_sum(int);
extern int *badc_ptr_from_peer(void);
extern int (*peer_badc_fn)(int);
#ifndef NO_PEER_TLS
extern _Thread_local int peer_tls;
extern int peer_tls_bump(void);
#endif
extern int peer_big_frame(int);
extern int peer_ctor_ran(void);
extern int peer_call_overridden(void);
extern int *peer_shared_a(void), *peer_shared_b(void);
extern const char *peer2_string(void);
extern double peer2_scale(double);
extern int peer2_counter(void);
int main(void)
{
    if (peer_data != 7 || peer_bss != 0) return 1;
    if (strcmp(peer_greeting, "hello from peer")) return 2;
    if (peer_ops[0](2, 3) != 5 || peer_ops[1](2, 3) != 6 || peer_ops[2] != peer_sub) return 3;
    if (peer_ops_rw[0](5, 3) != 2 || peer_ops_rw[1](5, 3) != 8) return 4;
    for (int k = 0; k < 8; k++)
        if (peer_switch(k) != 11 * (k + 1)) return 5;
    if (peer_switch(9) != -1) return 6;
    if (peer_scale(2.0) != 3.25) return 7;
    if (strcmp(peer_string(), "literal")) return 8;
    if (*peer_static_addr() != 100) return 9;
    if (peer_call_back(5) != 110 || badc_counter != 6) return 10;
    if (peer_into != &peer_pairs[1].a || peer_sum(2) != 10 || peer_sum(64) != 320) return 11;
    if (badc_ptr_from_peer() != &badc_counter || peer_badc_fn != badc_twice) return 12;
    if (peer_badc_fn(4) != 8 || peer_mul(6, 7) != 42) return 13;
#ifndef NO_PEER_TLS
    if (peer_tls != 3 || peer_tls_bump() != 4 || peer_tls != 4) return 14;
#endif
    if (peer_big_frame(100) != 100) return 15;
    if (peer_ctor_ran() != 1) return 16;
    if (peer_call_overridden() != 2) return 17;
    if (peer_shared_a() != peer_shared_b() || *peer_shared_b() != 5) return 18;
    if (strcmp(peer2_string(), "literal") || peer2_scale(4.0) != 6.25) return 19;
    if (peer2_counter() != badc_counter) return 20;
    return 0;
}
"#;

/// A badc `main` links with the COFF objects of two units from each Windows
/// compiler the host has -- clang for the msvc and gnu triples, MSVC's `cl`,
/// mingw-w64 gcc -- at their unoptimized and optimized levels, given as
/// objects and as a static library of them in the compiler's own archive
/// format (lib.exe, llvm-lib, llvm-ar, GNU ar), and the program runs.
#[cfg(windows)]
#[test]
fn coff_objects_from_the_windows_compilers_link_with_a_badc_main() {
    let dir = tempdir("coff-interop");
    let units = [
        write_source(&dir, "peer.c", COFF_PEER_SRC),
        write_source(&dir, "peer2.c", COFF_PEER2_SRC),
    ];
    let main = write_source(&dir, "main.c", COFF_MAIN_SRC);
    let arch = if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else {
        "x86_64"
    };
    // Each build: its label, its two objects, the archive of them, and the
    // defines the badc main takes with them.
    let mut builds: Vec<(String, Vec<PathBuf>, PathBuf, Vec<&str>)> = Vec::new();
    let mut build = |label: String,
                     compile: &dyn Fn(&PathBuf, &PathBuf) -> Command,
                     archive: &dyn Fn(&PathBuf, &[PathBuf]) -> Command,
                     lib: &str,
                     defines: Vec<&'static str>| {
        let objs: Vec<PathBuf> = (units.iter().enumerate())
            .map(|(k, src)| {
                let obj = dir.join(format!("{label}-{k}.obj"));
                run(
                    compile(src, &obj).current_dir(&dir),
                    &format!("compile {} with {label}", src.display()),
                );
                obj
            })
            .collect();
        let lib = dir.join(format!("{label}.{lib}"));
        run(
            archive(&lib, &objs).current_dir(&dir),
            &format!("archive the {label} objects"),
        );
        builds.push((label, objs, lib, defines));
    };
    let mut found = Vec::new();
    if let Some(clang) = windows_clang() {
        let bin = Path::new(&clang)
            .parent()
            .map(Path::to_path_buf)
            .unwrap_or_default();
        for (triple, archiver) in [
            ("pc-windows-msvc", "llvm-lib"),
            ("w64-windows-gnu", "llvm-ar"),
        ] {
            for opt in ["-O0", "-O2"] {
                let compile = |src: &PathBuf, obj: &PathBuf| {
                    let mut c = Command::new(&clang);
                    c.args([&format!("--target={arch}-{triple}"), opt, "-c", "-o"])
                        .arg(obj)
                        .arg(src);
                    c
                };
                let archive = |lib: &PathBuf, objs: &[PathBuf]| {
                    let mut c = Command::new(bin.join(archiver));
                    if archiver == "llvm-lib" {
                        c.arg("/nologo").arg(format!("/out:{}", lib.display()));
                    } else {
                        c.arg("rcs").arg(lib);
                    }
                    c.args(objs);
                    c
                };
                build(
                    format!("clang-{triple}{opt}"),
                    &compile,
                    &archive,
                    "lib",
                    Vec::new(),
                );
            }
        }
        found.push("clang");
    }
    if let Some(WindowsCc::Msvc { cl, env }) = msvc_cl() {
        for opt in ["/Od", "/O2"] {
            let compile = |src: &PathBuf, obj: &PathBuf| {
                let mut c = Command::new(&cl);
                c.envs(env.iter().map(|(k, v)| (k, v)))
                    .args(["/nologo", "/c", opt])
                    .arg(format!("/Fo{}", obj.display()))
                    .arg(src);
                c
            };
            let archive = |lib: &PathBuf, objs: &[PathBuf]| {
                let mut c = Command::new(cl.with_file_name("lib.exe"));
                c.envs(env.iter().map(|(k, v)| (k, v)))
                    .arg("/nologo")
                    .arg(format!("/OUT:{}", lib.display()))
                    .args(objs);
                c
            };
            build(
                format!("cl{}", &opt[1..]),
                &compile,
                &archive,
                "lib",
                Vec::new(),
            );
        }
        found.push("cl");
    }
    if let Some((gcc, path)) = mingw_gcc() {
        // A gcc built without native TLS emulates a thread-local through
        // libgcc's `__emutls_get_address`, which no native-TLS code can
        // share a variable with; its peer then leaves the thread-local out.
        let emulated = gcc_emulates_tls(&gcc, &path, &dir);
        let defines = if emulated {
            vec!["-DNO_PEER_TLS"]
        } else {
            Vec::new()
        };
        if emulated {
            eprintln!(
                "coff interop: {} emulates thread-locals; no thread-local check",
                gcc.display()
            );
        }
        for opt in ["-O0", "-O2"] {
            let compile = |src: &PathBuf, obj: &PathBuf| {
                let mut c = Command::new(&gcc);
                c.env("PATH", &path)
                    .args([opt, "-c"])
                    .args(&defines)
                    .arg("-o")
                    .arg(obj)
                    .arg(src);
                c
            };
            let archive = |lib: &PathBuf, objs: &[PathBuf]| {
                let mut c = Command::new(gcc.with_file_name("ar.exe"));
                c.env("PATH", &path).arg("rcs").arg(lib).args(objs);
                c
            };
            build(
                format!("gcc{opt}"),
                &compile,
                &archive,
                "a",
                defines.clone(),
            );
        }
        found.push("gcc");
    }
    eprintln!("coff interop: compilers {found:?}");
    for (label, objs, lib, defines) in &builds {
        let inputs: [(&str, Vec<&PathBuf>); 2] =
            [("objects", objs.iter().collect()), ("archive", vec![lib])];
        for (form, inputs) in &inputs {
            for opt in ["-O0", "-O"] {
                let exe = dir.join(format!("{label}-{form}-badc{opt}.exe"));
                run(
                    Command::new(badc())
                        .arg(opt)
                        .arg("-o")
                        .arg(&exe)
                        .args(defines)
                        .arg(&main)
                        .args(inputs)
                        .current_dir(&dir),
                    &format!("link the badc main with the {label} {form}"),
                );
                let out = Command::new(&exe).output().expect("run the program");
                assert_eq!(
                    out.status.code(),
                    Some(0),
                    "{label} {form}, badc {opt}: a check failed"
                );
            }
        }
    }
}

// A COFF object reaching a DLL through `__declspec(dllimport)` and an import
// library, exporting a definition (`/EXPORT:` / `-export:`), and, from the
// compilers that take `#pragma comment`, naming a library to search
// (`/DEFAULTLIB:`) and a member to pull (`/INCLUDE:`).
#[cfg(windows)]
const COFF_IMPORTING_PEER_SRC: &str = r#"
__declspec(dllimport) int lib_add(int);
__declspec(dllimport) extern int lib_obj;
__declspec(dllexport) int peer_exported(int x) { return lib_add(x) + lib_obj; }
int extra_fn(void);
int peer_extra(void) { return extra_fn(); }
#ifdef _MSC_VER
#pragma comment(lib, "extra")
#pragma comment(linker, "/include:extra_forced")
#endif
"#;

/// A badc `main` links with each Windows compiler's object that imports from
/// a badc DLL through an import library, exports a function from the
/// executable, and names a library and a member through `.drectve`; the
/// program runs. The member `/INCLUDE:` names runs a constructor, so it is
/// pulled exactly when the directive is there; the MSVC `LIB` is set.
#[cfg(windows)]
#[test]
fn coff_directives_and_import_libraries_reach_their_targets() {
    let dir = tempdir("coff-imports");
    let arch = if cfg!(target_arch = "aarch64") {
        ("aarch64", "ARM64")
    } else {
        ("x86_64", "X64")
    };
    let dll_src = write_source(
        &dir,
        "implib.c",
        "__declspec(dllexport) int lib_obj = 41;\n\
         __declspec(dllexport) int lib_add(int x) { return x + 1; }\n",
    );
    run(
        Command::new(badc())
            .args(["-shared", "-o", "implib.dll"])
            .arg(&dll_src)
            .current_dir(&dir),
        "build the DLL",
    );
    let def = dir.join("implib.def");
    std::fs::write(
        &def,
        "LIBRARY implib.dll\nEXPORTS\n  lib_add\n  lib_obj DATA\n",
    )
    .unwrap();
    let libs = dir.join("libs");
    std::fs::create_dir_all(&libs).unwrap();
    let extra = [
        write_source(
            &dir,
            "extra1.c",
            "int extra_flag;\nint extra_fn(void) { return 7; }\n",
        ),
        write_source(
            &dir,
            "extra2.c",
            "extern int extra_flag;\nint extra_forced;\n\
             __attribute__((constructor)) static void extra_init(void) { extra_flag = 1; }\n",
        ),
    ];
    run(
        Command::new(badc())
            .args(["--ar", "-o"])
            .arg(libs.join("extra.lib"))
            .args(&extra)
            .current_dir(&dir),
        "archive the extra library",
    );
    let peer = write_source(&dir, "peer.c", COFF_IMPORTING_PEER_SRC);
    let main = write_source(
        &dir,
        "main.c",
        "#include <windows.h>\n\
         int peer_exported(int);\nint peer_extra(void);\nextern int extra_flag;\n\
         int main(void)\n\
         { if (peer_exported(1) != 43) return 1;\n\
           if (peer_extra() != 7) return 2;\n\
           if (extra_flag != FORCED) return 3;\n\
           FARPROC p = GetProcAddress(GetModuleHandleA(0), \"peer_exported\");\n\
           if ((void *)p != (void *)peer_exported) return 4;\n\
           return 0; }\n",
    );
    // The import library, from lib.exe or llvm-lib, and each compiler's
    // object with whether it names the extra library itself.
    let mut implib: Option<Command> = None;
    let mut objects: Vec<(String, PathBuf, bool)> = Vec::new();
    let mut lib_env = None;
    let target = format!("--target={}", arch.0);
    let clang = windows_clang();
    if let Some(clang) = &clang {
        for (triple, msc) in [("pc-windows-msvc", true), ("w64-windows-gnu", false)] {
            let obj = dir.join(format!("peer-{triple}.obj"));
            run(
                Command::new(clang)
                    .args([&format!("{target}-{triple}"), "-O2", "-c", "-o"])
                    .arg(&obj)
                    .arg(&peer)
                    .current_dir(&dir),
                &format!("compile the peer for {triple}"),
            );
            objects.push((format!("clang-{triple}"), obj, msc));
        }
        let mut c = Command::new(Path::new(clang).with_file_name("llvm-lib.exe"));
        c.arg("/nologo");
        implib = Some(c);
    }
    if let Some(WindowsCc::Msvc { cl, env }) = msvc_cl() {
        let obj = dir.join("peer-cl.obj");
        run(
            Command::new(&cl)
                .envs(env.iter().map(|(k, v)| (k, v)))
                .args(["/nologo", "/c", "/O2"])
                .arg(format!("/Fo{}", obj.display()))
                .arg(&peer)
                .current_dir(&dir),
            "compile the peer with cl",
        );
        objects.push(("cl".to_string(), obj, true));
        lib_env = env
            .iter()
            .find(|(k, _)| k.eq_ignore_ascii_case("LIB"))
            .cloned();
        let mut c = Command::new(cl.with_file_name("lib.exe"));
        c.envs(env.iter().map(|(k, v)| (k, v))).arg("/nologo");
        implib = Some(c);
    }
    if let Some((gcc, path)) = mingw_gcc() {
        let obj = dir.join("peer-gcc.obj");
        run(
            Command::new(&gcc)
                .env("PATH", &path)
                .args(["-O2", "-c", "-o"])
                .arg(&obj)
                .arg(&peer)
                .current_dir(&dir),
            "compile the peer with gcc",
        );
        objects.push(("gcc".to_string(), obj, false));
    }
    let Some(mut implib) = implib else {
        eprintln!("skipping coff_directives_and_import_libraries_reach_their_targets: no lib.exe");
        return;
    };
    run(
        implib
            .arg(format!("/def:{}", def.display()))
            .arg(format!("/machine:{}", arch.1))
            .arg(format!("/out:{}", dir.join("implib.lib").display()))
            .current_dir(&dir),
        "write the import library",
    );
    for (label, obj, msc) in &objects {
        for opt in ["-O0", "-O"] {
            let exe = dir.join(format!("{label}{opt}.exe"));
            let mut link = Command::new(badc());
            link.arg(opt)
                .arg(format!("-DFORCED={}", u8::from(*msc)))
                .arg("-o")
                .arg(&exe)
                .arg(&main)
                .arg(obj)
                .arg(dir.join("implib.lib"));
            if *msc {
                link.arg(format!("-L{}", libs.display()));
                link.envs(lib_env.iter().map(|(k, v)| (k, v)));
            } else {
                link.arg(libs.join("extra.lib"));
            }
            run(
                link.current_dir(&dir),
                &format!("link with the {label} object"),
            );
            let out = Command::new(&exe)
                .current_dir(&dir)
                .output()
                .expect("run the program");
            assert_eq!(
                out.status.code(),
                Some(0),
                "{label}, badc {opt}: a check failed"
            );
        }
    }
}

// A COFF function with a frame, which calls back into the badc unit, so a
// stack walk from the callback crosses it.
#[cfg(windows)]
const COFF_UNWIND_PEER_SRC: &str = r#"
int peer_walk(int (*cb)(void))
{
    volatile int pad[64];
    for (int i = 0; i < 64; i++)
        pad[i] = i;
    return cb() + pad[63] - 63;
}
"#;

/// The exception directory of an image holding a COFF object's functions
/// takes the object's own entries: `RtlLookupFunctionEntry` finds the entry
/// that begins at the foreign function, and `RtlVirtualUnwind` from a badc
/// callback steps through the foreign frame to `main`, whose own entry
/// begins at it.
#[cfg(windows)]
#[test]
fn a_stack_walk_crosses_a_coff_objects_frame() {
    let dir = tempdir("coff-unwind");
    let peer = write_source(&dir, "peer.c", COFF_UNWIND_PEER_SRC);
    let main = write_source(
        &dir,
        "main.c",
        "#pragma dylib(k32, \"kernel32.dll\")\n\
         #pragma binding(k32::RtlCaptureContext, \"RtlCaptureContext\")\n\
         #pragma binding(k32::RtlLookupFunctionEntry, \"RtlLookupFunctionEntry\")\n\
         #pragma binding(k32::RtlVirtualUnwind, \"RtlVirtualUnwind\")\n\
         void __stdcall RtlCaptureContext(void *);\n\
         unsigned *__stdcall RtlLookupFunctionEntry(unsigned long long, unsigned long long *,\n\
                                                    void *);\n\
         void *__stdcall RtlVirtualUnwind(unsigned long, unsigned long long, unsigned long long,\n\
                                          void *, void *, void **, unsigned long long *, void *);\n\
         int peer_walk(int (*)(void));\n\
         int main(void);\n\
         // CONTEXT's pc, and a frameless function's return: lr, or popped.\n\
         #if defined(__aarch64__)\n\
         #define PC 0x108\n\
         static unsigned long long leaf_return(char *c) { return *(unsigned long long *)(c + 0xF8); }\n\
         #else\n\
         #define PC 0xF8\n\
         static unsigned long long leaf_return(char *c)\n\
         { unsigned long long *sp = (unsigned long long *)(c + 0x98);\n\
           *sp += 8; return ((unsigned long long *)*sp)[-1]; }\n\
         #endif\n\
         // The start of the function `pc` lies in, by the exception directory.\n\
         static char *function_of(void *pc)\n\
         { unsigned long long base = 0;\n\
           unsigned *f = RtlLookupFunctionEntry((unsigned long long)pc, &base, 0);\n\
           return f ? (char *)base + f[0] : 0; }\n\
         // Unwind from here through the exception directory's entries.\n\
         static int callback(void)\n\
         { _Alignas(16) char ctx[2048] = {0};\n\
           RtlCaptureContext(ctx);\n\
           int peer = 0, top = 0;\n\
           for (int k = 0; k < 16 && !top; k++) {\n\
             unsigned long long pc = *(unsigned long long *)(ctx + PC), base = 0, frame;\n\
             if (!pc) break;\n\
             unsigned *f = RtlLookupFunctionEntry(pc, &base, 0);\n\
             char *fn = f ? (char *)base + f[0] : 0;\n\
             peer |= fn == (char *)peer_walk;\n\
             top |= fn == (char *)main;\n\
             void *data;\n\
             if (f) RtlVirtualUnwind(0, base, pc, f, ctx, &data, &frame, 0);\n\
             else *(unsigned long long *)(ctx + PC) = leaf_return(ctx);\n\
           }\n\
           return peer && top ? 0 : 10; }\n\
         int main(void)\n\
         { if (function_of((char *)peer_walk + 4) != (char *)peer_walk) return 1;\n\
           if (function_of((char *)main + 8) != (char *)main) return 2;\n\
           // Stored, the call is not in return position: no sibling call\n\
           // takes `main`'s frame off the stack the walk ends at.\n\
           volatile int r = peer_walk(callback);\n\
           return r; }\n",
    );
    let arch = if cfg!(target_arch = "aarch64") {
        "aarch64"
    } else {
        "x86_64"
    };
    let mut objects: Vec<(String, PathBuf)> = Vec::new();
    if let Some(clang) = windows_clang() {
        for triple in ["pc-windows-msvc", "w64-windows-gnu"] {
            let obj = dir.join(format!("peer-{triple}.obj"));
            run(
                Command::new(&clang)
                    .args([&format!("--target={arch}-{triple}"), "-O2", "-c", "-o"])
                    .arg(&obj)
                    .arg(&peer)
                    .current_dir(&dir),
                &format!("compile the peer for {triple}"),
            );
            objects.push((format!("clang-{triple}"), obj));
        }
    }
    if let Some(WindowsCc::Msvc { cl, env }) = msvc_cl() {
        for opt in ["/Od", "/O2"] {
            let obj = dir.join(format!("peer-cl{}.obj", &opt[1..]));
            run(
                Command::new(&cl)
                    .envs(env.iter().map(|(k, v)| (k, v)))
                    .args(["/nologo", "/c", opt])
                    .arg(format!("/Fo{}", obj.display()))
                    .arg(&peer)
                    .current_dir(&dir),
                "compile the peer with cl",
            );
            objects.push((format!("cl{}", &opt[1..]), obj));
        }
    }
    if let Some((gcc, path)) = mingw_gcc() {
        let obj = dir.join("peer-gcc.obj");
        run(
            Command::new(&gcc)
                .env("PATH", &path)
                .args(["-O2", "-c", "-o"])
                .arg(&obj)
                .arg(&peer)
                .current_dir(&dir),
            "compile the peer with gcc",
        );
        objects.push(("gcc".to_string(), obj));
    }
    for (label, obj) in &objects {
        for opt in ["-O0", "-O"] {
            let exe = dir.join(format!("{label}{opt}.exe"));
            run(
                Command::new(badc())
                    .arg(opt)
                    .arg("-o")
                    .arg(&exe)
                    .arg(&main)
                    .arg(obj)
                    .current_dir(&dir),
                &format!("link with the {label} object"),
            );
            let out = Command::new(&exe).output().expect("run the program");
            assert_eq!(out.status.code(), Some(0), "{label}, badc {opt}");
        }
    }
}

/// An object the linker reads but the link cannot take is refused by name:
/// another architecture's, and a COFF object outside a PE image.
#[test]
fn a_foreign_object_is_refused_by_what_it_is() {
    let dir = tempdir("foreign-object");
    let unit = write_source(&dir, "unit.c", "int f(void) { return 1; }\n");
    let main = write_source(
        &dir,
        "main.c",
        "int f(void);\nint main(void) { return f(); }\n",
    );
    run(
        Command::new(badc())
            .args(["-c", "--target=linux-aarch64"])
            .arg(&unit)
            .current_dir(&dir),
        "compile the arm64 unit",
    );
    // An x86-64 COFF header: no sections, no symbols.
    let coff = dir.join("empty.obj");
    let mut header = vec![0x64, 0x86];
    header.resize(20, 0);
    std::fs::write(&coff, header).expect("write the COFF object");
    for (obj, why) in [
        (
            dir.join("unit.o"),
            "is an arm64 object; the link targets x86_64",
        ),
        (coff, "is a COFF object, which links into a PE image only"),
    ] {
        let out = Command::new(badc())
            .args(["--target=linux-x64", "-o"])
            .arg(dir.join("prog"))
            .arg(&main)
            .arg(&obj)
            .current_dir(&dir)
            .output()
            .expect("run badc");
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success() && stderr.contains(why), "{stderr}");
    }
}

// A variadic function of a library the program binds by `#pragma binding`
// reads its arguments where a variadic callee of the program does: on arm64
// every one in the integer bank, a named `float` as its 32 bits, a named
// homogeneous aggregate as its bytes, past x7 on the stack.
#[cfg(windows)]
#[test]
fn variadic_imports_cross_the_windows_compiler_boundary() {
    let Some(cc) = windows_cc() else {
        eprintln!(
            "skipping variadic_imports_cross_the_windows_compiler_boundary: \
             no platform C compiler"
        );
        return;
    };
    let dir = tempdir("win-va-import-interop");
    let module = write_source(
        &dir,
        "module.c",
        "int _fltused;\n\
         #include <stdarg.h>\n\
         struct hf { float a, b; };\n\
         __declspec(dllexport) double vfsum(float f, int n, ...)\n\
         { va_list ap; va_start(ap, n); double s = f;\n\
           for (int i = 0; i < n; i++) s = s * 10 + va_arg(ap, double);\n\
           va_end(ap); return s; }\n\
         __declspec(dllexport) double vhfa(struct hf h, float g, int n, ...)\n\
         { va_list ap; va_start(ap, n); double t = va_arg(ap, double); va_end(ap);\n\
           return h.a * 10000 + h.b * 1000 + g * 100 + n * 10 + t; }\n\
         __declspec(dllexport) double vfar(int a, int b, int c, int d, int e, int f, int g,\n\
           int h, float x, int k, ...)\n\
         { va_list ap; va_start(ap, k); double l = va_arg(ap, double); va_end(ap);\n\
           return a + b + c + d + e + f + g + h + x * 10 + k * 100 + l; }\n",
    );
    let host = write_source(
        &dir,
        "host.c",
        "#pragma dylib(module, \"module.dll\")\n\
         #pragma binding(module::vfsum, \"vfsum\")\n\
         #pragma binding(module::vhfa, \"vhfa\")\n\
         #pragma binding(module::vfar, \"vfar\")\n\
         struct hf { float a, b; };\n\
         double vfsum(float f, int n, ...);\n\
         double vhfa(struct hf h, float g, int n, ...);\n\
         double vfar(int a, int b, int c, int d, int e, int f, int g, int h, float x, int k,\n\
           ...);\n\
         int main(void)\n\
         { float x = 2.5f; struct hf h = { 1.0f, 2.0f };\n\
           if (vfsum(1.5f, 1, 2.5) != 17.5) return 1;\n\
           if (vfsum(x, 2, x, 3.5f) != 278.5) return 2;\n\
           if (vhfa(h, x, 7, 0.5) != 12320.5) return 3;\n\
           if (vfar(1, 2, 3, 4, 5, 6, 7, 8, x, 9, 0.25) != 961.25) return 4;\n\
           return 0; }\n",
    );
    build_windows_module(&cc, &dir, &module);
    for opt in ["-O0", "-O"] {
        let exe = dir.join(format!("host{opt}.exe"));
        run(
            Command::new(badc())
                .arg(opt)
                .arg("-o")
                .arg(&exe)
                .arg(&host)
                .current_dir(&dir),
            "link the badc host",
        );
        let out = Command::new(&exe).output().expect("run the badc host");
        assert_eq!(
            out.status.code(),
            Some(0),
            "host{opt}: a call to a variadic import misplaced an argument (stderr {:?})",
            String::from_utf8_lossy(&out.stderr)
        );
    }
}

// A function returning an aggregate through the hidden result pointer takes that
// pointer in the first integer register and its other arguments in their own
// classes (System V AMD64 3.2.3), across the system compiler boundary both ways.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn hidden_result_pointer_calls_cross_the_system_compiler_boundary() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping hidden_result_pointer_calls_cross_the_system_compiler_boundary: no system C compiler"
        );
        return;
    };
    let common = "typedef long long ll;\n\
        struct big { ll a, b, c, d; };\n\
        struct pt { double x, y; };\n\
        struct pair { ll lo, hi; };\n\
        static struct big mix(double d, struct pt p, int i)\n\
        { struct big r = { (ll)(d * 10), (ll)(p.x * 10), (ll)(p.y * 10), i }; return r; }\n\
        static struct big floats(float f, double d, float g, struct pair q)\n\
        { struct big r = { (ll)(f * 4), (ll)(d * 4), (ll)(g * 4), q.hi * 1000 + q.lo };\n\
          return r; }\n\
        static struct big spill(double d0, double d1, double d2, double d3, double d4,\n\
          double d5, double d6, double d7, double d8, ll x, struct pt p)\n\
        { struct big r = { (ll)(d0 + d8), x, (ll)(p.x * 10), (ll)(p.y * 10) }; return r; }\n\
        struct fns { struct big (*mix)(double, struct pt, int);\n\
          struct big (*floats)(float, double, float, struct pair);\n\
          struct big (*spill)(double, double, double, double, double, double, double,\n\
            double, double, ll, struct pt); };\n\
        static int drive(const struct fns *f, int base)\n\
        { struct pt p = { 2.5, 3.5 };\n\
          struct pair q = { 7, 9 };\n\
          struct big r = f->mix(1.5, p, 42);\n\
          if (r.a != 15 || r.b != 25 || r.c != 35 || r.d != 42) return base + 1;\n\
          r = f->floats(0.25f, 2.5, 1.75f, q);\n\
          if (r.a != 1 || r.b != 10 || r.c != 7 || r.d != 9007) return base + 2;\n\
          r = f->spill(1, 2, 3, 4, 5, 6, 7, 8, 9, 11, p);\n\
          if (r.a != 10 || r.b != 11 || r.c != 25 || r.d != 35) return base + 3;\n\
          return 0; }\n";
    drive_across_the_system_compiler(&cc, "hidden-ptr-interop", common, "mix, floats, spill");
}

// Thread-local storage on both sides of the system compiler boundary: the
// module's (dynamic, reached through the loader) and the badc host's
// (static, at the offset the image states), each in the calling thread and
// from its initializers in a new one, and never the same object.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn thread_locals_cross_the_system_compiler_boundary() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping thread_locals_cross_the_system_compiler_boundary: no system C compiler"
        );
        return;
    };
    let common = "#include <pthread.h>\n\
        struct fns { int (*bump)(int); long long (*peek)(void); int *(*where)(void); };\n\
        static _Thread_local int counter = 5;\n\
        static _Thread_local long long wide = 3;\n\
        static _Thread_local char tail[40];\n\
        static int bump(int by) { counter += by; wide += by; tail[39] += (char)by; return counter; }\n\
        static long long peek(void) { return wide * 1000 + tail[39]; }\n\
        static int *where(void) { return &counter; }\n\
        static void *fresh(void *arg)\n\
        { const struct fns *f = arg;\n\
          return (void *)(long)(f->peek() == 3000 && f->bump(1) == 6 && f->peek() == 4001); }\n\
        static int drive(const struct fns *f, int base)\n\
        { if (f->bump(0) != 5) return base + 1;\n\
          if (f->bump(2) != 7 || f->peek() != 5002) return base + 2;\n\
          pthread_t t; void *ok = 0;\n\
          if (pthread_create(&t, 0, fresh, (void *)f) || pthread_join(t, &ok) || !ok) return base + 3;\n\
          if (f->bump(0) != 7) return base + 4;\n\
          if (f->where() == &counter) return base + 5;\n\
          return 0; }\n";
    drive_across_the_system_compiler(&cc, "tls-interop", common, "bump, peek, where");
}

// An object the system compiler built reads C library data directly -- the
// PC-relative loads of x86-64 `-fPIE` code, the absolute and page-relative
// forms of `-fno-pie` code -- where badc's own code reaches it through the
// GOT. The image holds a copy of each object, which the loader fills and
// binds the library's own references to; the same for a `-l` library's data.
#[cfg(target_os = "linux")]
#[test]
fn a_system_compiled_object_reads_library_data_directly() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping a_system_compiled_object_reads_library_data_directly: no system C compiler"
        );
        return;
    };
    let dir = tempdir("sys-copy");
    let reader = write_source(
        &dir,
        "reader.c",
        "#include <stdio.h>\n\
         #include <unistd.h>\n\
         int get_optind(void) { return optind; }\n\
         int *addr_optind(void) { return &optind; }\n\
         char *get_optarg(void) { return optarg; }\n\
         FILE *get_stdout(void) { return stdout; }\n\
         int say(const char *s) { return fputs(s, stderr) + fputs(s, stdout); }\n",
    );
    let main = write_source(
        &dir,
        "main.c",
        "#include <stdio.h>\n\
         #include <unistd.h>\n\
         int get_optind(void);\n\
         int *addr_optind(void);\n\
         char *get_optarg(void);\n\
         FILE *get_stdout(void);\n\
         int say(const char *s);\n\
         int main(int argc, char **argv) {\n\
           if (getopt(argc, argv, \"x:\") != 'x' || get_optind() != 3) return 1;\n\
           if (addr_optind() != &optind || get_optarg() != optarg) return 2;\n\
           if (get_stdout() != stdout || say(\"said\\n\") <= 0) return 3;\n\
           return 0;\n\
         }\n",
    );
    let obj = dir.join("reader.o");
    let exe = dir.join("prog");
    for (cflag, link) in [("-fPIE", &[][..]), ("-fno-pie", &["-no-pie"][..])] {
        run(
            Command::new(&cc)
                .args(["-O2", cflag, "-c"])
                .arg(&reader)
                .arg("-o")
                .arg(&obj),
            "build the system-compiled object",
        );
        run(
            Command::new(badc())
                .args(["-q", "-O"])
                .args(link)
                .arg(&main)
                .arg(&obj)
                .arg("-o")
                .arg(&exe),
            "link",
        );
        let out = Command::new(&exe).args(["-x", "v"]).output().expect("run");
        assert_eq!(
            out.status.code(),
            Some(0),
            "{cflag}: a library object read wrong"
        );
        assert_eq!(String::from_utf8_lossy(&out.stdout), "said\n", "{cflag}");
        assert_eq!(String::from_utf8_lossy(&out.stderr), "said\n", "{cflag}");
    }

    let lib = write_source(
        &dir,
        "cnt.c",
        "int lib_counter = 41;\nlong lib_table[3] = {1, 2, 3};\n",
    );
    run(
        Command::new(&cc)
            .args(["-O2", "-shared", "-fPIC", "-o"])
            .arg(dir.join("libcnt.so"))
            .arg(&lib),
        "build the shared library",
    );
    let user = write_source(
        &dir,
        "user.c",
        "extern int lib_counter;\nextern long lib_table[3];\n\
         int bump(void) { return ++lib_counter; }\nlong third(void) { return lib_table[2]; }\n",
    );
    let user_obj = dir.join("user.o");
    run(
        Command::new(&cc)
            .args(["-O2", "-c"])
            .arg(&user)
            .arg("-o")
            .arg(&user_obj),
        "build the reading object",
    );
    let lmain = write_source(
        &dir,
        "lmain.c",
        "extern int lib_counter;\nint bump(void);\nlong third(void);\n\
         int main(void) { return bump() == 42 && lib_counter == 42 && third() == 3 ? 0 : 1; }\n",
    );
    run(
        Command::new(badc())
            .arg("-q")
            .arg(&lmain)
            .arg(&user_obj)
            .arg(format!("-L{}", dir.display()))
            .arg("-lcnt")
            .arg("-o")
            .arg(&exe),
        "link against the library",
    );
    let out = Command::new(&exe)
        .env("LD_LIBRARY_PATH", &dir)
        .output()
        .expect("run");
    assert_eq!(out.status.code(), Some(0), "the library's data read wrong");
}

// A data initializer holding a C library data object's address -- in
// badc's own unit and in one the system compiler built -- holds the address
// of the object the program reads, not of a call stub, at -O0 as at -O.
#[cfg(target_os = "linux")]
#[test]
fn a_data_initializer_holds_a_library_objects_address() {
    let dir = tempdir("data-init-copy");
    let main = write_source(
        &dir,
        "main.c",
        "#include <unistd.h>\n\
         int *const optind_addr = &optind;\n\
         int *optind_slot = &optind;\n\
         extern int *const sys_optind_addr;\n\
         int sys_check(void);\n\
         int main(void) {\n\
           if (optind_addr != &optind || *optind_addr != 1) return 1;\n\
           if (optind_slot != &optind) return 2;\n\
           return sys_check();\n\
         }\n",
    );
    let sys = write_source(
        &dir,
        "sys.c",
        "#include <unistd.h>\n\
         int *const sys_optind_addr = &optind;\n\
         int sys_check(void) { return sys_optind_addr == &optind && *sys_optind_addr == 1 ? 0 : 3; }\n",
    );
    let exe = dir.join("prog");
    let obj = dir.join("sys.o");
    let sys_obj = if let Some(cc) = host_cc() {
        run(
            Command::new(&cc)
                .args(["-O2", "-c"])
                .arg(&sys)
                .arg("-o")
                .arg(&obj),
            "build the system-compiled object",
        );
        obj
    } else {
        sys
    };
    for opt in ["-O0", "-O"] {
        run(
            Command::new(badc())
                .args(["-q", opt])
                .arg(&main)
                .arg(&sys_obj)
                .arg("-o")
                .arg(&exe),
            "link",
        );
        let out = Command::new(&exe).output().expect("run");
        assert_eq!(
            out.status.code(),
            Some(0),
            "{opt}: a data slot missed the object"
        );
    }
}

// A data initializer holding a shared library function's address -- in
// badc's own unit and in one the system compiler built, in a position-
// independent image and a placed one -- equals the address the program's
// code takes and the one the library takes (C99 6.5.9p6).
#[cfg(target_os = "linux")]
#[test]
fn a_data_initializer_holds_a_library_functions_address() {
    let Some(cc) = host_cc() else {
        eprintln!("skipping a_data_initializer_holds_a_library_functions_address: no cc");
        return;
    };
    let dir = tempdir("data-init-fn");
    let lib = write_source(
        &dir,
        "fns.c",
        "int lib_fn(void) { return 7; }\n\
         int lib_check(int (*f)(void)) { return f == lib_fn; }\n",
    );
    run(
        Command::new(&cc)
            .args(["-O2", "-shared", "-fPIC", "-o"])
            .arg(dir.join("libfns.so"))
            .arg(&lib),
        "build the shared library",
    );
    let user = write_source(
        &dir,
        "user.c",
        "#include <stdio.h>\n\
         int lib_fn(void);\n\
         int lib_check(int (*f)(void));\n\
         int (*lf)(void) = lib_fn;\n\
         int (*const clf)(void) = lib_fn;\n\
         int (*pf)(const char *) = puts;\n\
         int main(void) {\n\
           int (*volatile q)(void) = lib_fn;\n\
           int (*volatile p)(const char *) = puts;\n\
           return (lf == q) | (clf == q) << 1 | lib_check(lf) << 2 | (pf == p) << 3 |\n\
                  (lf() == 7) << 4;\n\
         }\n",
    );
    let exe = dir.join("prog");
    let mut builds: Vec<(String, Vec<&str>, PathBuf)> = Vec::new();
    for opt in ["-O0", "-O"] {
        for link in [None, Some("-no-pie")] {
            let flags = [opt].into_iter().chain(link).collect();
            builds.push((format!("badc {opt} {link:?}"), flags, user.clone()));
        }
    }
    for (cflag, link) in [("-fPIE", None), ("-fno-pie", Some("-no-pie"))] {
        let obj = dir.join(format!("user{cflag}.o"));
        run(
            Command::new(&cc)
                .args(["-O2", cflag, "-c"])
                .arg(&user)
                .arg("-o")
                .arg(&obj),
            "build the system-compiled object",
        );
        builds.push((format!("cc {cflag}"), link.into_iter().collect(), obj));
    }
    for (what, flags, input) in builds {
        run(
            Command::new(badc())
                .arg("-q")
                .args(&flags)
                .arg(input)
                .arg(format!("-L{}", dir.display()))
                .args(["-lfns", "-o"])
                .arg(&exe),
            "link",
        );
        let out = Command::new(&exe)
            .env("LD_LIBRARY_PATH", &dir)
            .output()
            .expect("run");
        assert_eq!(out.status.code(), Some(31), "{what}: {out:?}");
    }
}

// `#pragma export` names a shared library's objects as it names its
// functions: an `int`, a pointer and a structure, each loaded by name in
// another image and written through, the library's own function reading the
// write back -- on every host, through its own loader.
#[test]
fn a_shared_library_exports_the_objects_pragma_export_names() {
    let dir = tempdir("export-objects");
    let lib = write_source(
        &dir,
        "lib.c",
        "struct S { int a, b; };\nint g = 1;\nint *pg = &g;\nstruct S s = { 3, 4 };\n\
         int get_g(void) { return g; }\n\
         #pragma export(g)\n#pragma export(pg)\n#pragma export(s)\n#pragma export(get_g)\n",
    );
    let (lib_name, load, find) = if cfg!(windows) {
        ("x.dll", "LoadLibraryA(argv[1])", "GetProcAddress")
    } else if cfg!(target_os = "macos") {
        ("libx.dylib", "dlopen(argv[1], RTLD_NOW)", "dlsym")
    } else {
        ("libx.so", "dlopen(argv[1], RTLD_NOW)", "dlsym")
    };
    let header = if cfg!(windows) {
        "windows.h"
    } else {
        "dlfcn.h"
    };
    let loader = write_source(
        &dir,
        "load.c",
        &format!(
            "#include <{header}>\nstruct S {{ int a, b; }};\n\
             int main(int argc, char **argv) {{\n\
               void *h = (void *){load};\n\
               if (!h) return 9;\n\
               int *g = (int *){find}(h, \"g\");\n\
               int **pg = (int **){find}(h, \"pg\");\n\
               struct S *s = (struct S *){find}(h, \"s\");\n\
               int (*get_g)(void) = (int (*)(void)){find}(h, \"get_g\");\n\
               if (!g || !pg || !s || !get_g) return 1;\n\
               *g = 6;\n\
               return **pg == 6 && s->b == 4 && get_g() == 6 ? 0 : 2;\n\
             }}\n"
        ),
    );
    let lib_path = dir.join(lib_name);
    run(
        Command::new(badc())
            .args(["-q", "-shared"])
            .arg(&lib)
            .arg("-o")
            .arg(&lib_path),
        "build the shared library",
    );
    let exe = dir.join(format!("load{}", std::env::consts::EXE_SUFFIX));
    run(
        Command::new(badc())
            .arg("-q")
            .arg(&loader)
            .arg("-o")
            .arg(&exe),
        "build the loader",
    );
    let out = Command::new(&exe).arg(&lib_path).output().expect("run");
    assert_eq!(out.status.code(), Some(0));
}

// A protected definition is exported and binds its own component's
// references (System V gABI, symbol visibility): an executable defining
// the same function and object leaves the library on its own, while it
// takes the library's references to the default-visibility pair. `.dynsym`
// states the visibility.
#[cfg(target_os = "linux")]
#[test]
fn a_protected_definition_is_exported_and_binds_its_library() {
    let dir = tempdir("protected");
    let defs = write_source(
        &dir,
        "defs.c",
        "#define P __attribute__((visibility(\"protected\")))\n\
         P int prot_fn(void) { return 1; }\nP int prot_obj = 1;\n\
         int dflt_fn(void) { return 1; }\nint dflt_obj = 1;\n\
         #pragma export(prot_fn)\n#pragma export(prot_obj)\n\
         #pragma export(dflt_fn)\n#pragma export(dflt_obj)\n",
    );
    let uses = write_source(
        &dir,
        "uses.c",
        "int prot_fn(void);\nextern int prot_obj;\nint dflt_fn(void);\nextern int dflt_obj;\n\
         int lib_reads(void) { return prot_fn() * 1000 + prot_obj * 100 + dflt_fn() * 10 + dflt_obj; }\n\
         #pragma export(lib_reads)\n",
    );
    let lib = dir.join("libprot.so");
    run(
        Command::new(badc())
            .args(["-q", "-shared"])
            .arg(&defs)
            .arg(&uses)
            .arg("-o")
            .arg(&lib),
        "build the shared library",
    );
    let main = write_source(
        &dir,
        "main.c",
        "int prot_fn(void) { return 2; }\nint prot_obj = 2;\n\
         int dflt_fn(void) { return 2; }\nint dflt_obj = 2;\n\
         #include <stdio.h>\nint lib_reads(void);\n\
         int main(void) { printf(\"%d\\n\", lib_reads()); return 0; }\n",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-q")
            .arg(&main)
            .arg(format!("-L{}", dir.display()))
            .args(["-lprot", "-o"])
            .arg(&exe),
        "link the executable",
    );
    let out = run(Command::new(&exe).env("LD_LIBRARY_PATH", &dir), "run");
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "1122");
    let bytes = std::fs::read(&lib).expect("read the library");
    let lib = badc::parse_shared_library(&bytes).expect("parse");
    for name in ["prot_fn", "prot_obj", "dflt_fn", "dflt_obj"] {
        assert!(lib.exports.contains(name), "{name} is exported");
    }
    assert_eq!(
        lib.protected_exports,
        ["prot_fn", "prot_obj"]
            .map(String::from)
            .into_iter()
            .collect()
    );
    // An object the system compiler built for a placed image reads the
    // object directly, which would take a copy of it; the link refuses it.
    let Some(cc) = host_cc() else {
        return;
    };
    let reader = write_source(
        &dir,
        "reader.c",
        "extern int prot_obj;\nint main(void) { return prot_obj; }\n",
    );
    let obj = dir.join("reader.o");
    run(
        Command::new(&cc)
            .args(["-fno-pie", "-O0", "-c"])
            .arg(&reader)
            .arg("-o")
            .arg(&obj),
        "build the placed-image object",
    );
    let out = Command::new(badc())
        .args(["-q", "-no-pie"])
        .arg(&obj)
        .arg(format!("-L{}", dir.display()))
        .args(["-lprot", "-o"])
        .arg(dir.join("reader"))
        .output()
        .expect("run badc");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        !out.status.success()
            && err.contains("copy relocation against non-copyable protected symbol `prot_obj`"),
        "{err}"
    );
}

// An object a library's `#pragma export` names is interposable (System V
// gABI): with the library built from a unit defining it and one reading
// it, an executable defining the same object takes the library's read,
// and one only declaring it reads the library's.
#[cfg(target_os = "linux")]
#[test]
fn an_exported_object_is_interposed_by_the_executables_definition() {
    let dir = tempdir("export-object-preempt");
    let defs = write_source(
        &dir,
        "defs.c",
        "int lib_obj = 1;\n#pragma export(lib_obj)\n",
    );
    let uses = write_source(
        &dir,
        "uses.c",
        "extern int lib_obj;\nint read_obj(void) { return lib_obj; }\n#pragma export(read_obj)\n",
    );
    run(
        Command::new(badc())
            .args(["-q", "-shared"])
            .arg(&defs)
            .arg(&uses)
            .arg("-o")
            .arg(dir.join("libobj.so")),
        "build the shared library",
    );
    for (name, main, want) in [
        (
            "defines",
            "int lib_obj = 2;\nint read_obj(void);\nint main(void) { return read_obj() * 10 + lib_obj; }\n",
            22,
        ),
        (
            "declares",
            "extern int lib_obj;\nint read_obj(void);\nint main(void) { return read_obj() * 10 + lib_obj; }\n",
            11,
        ),
    ] {
        let src = write_source(&dir, &format!("{name}.c"), main);
        let exe = dir.join(name);
        run(
            Command::new(badc())
                .arg("-q")
                .arg(&src)
                .arg(format!("-L{}", dir.display()))
                .args(["-lobj", "-o"])
                .arg(&exe),
            "link the executable",
        );
        let out = Command::new(&exe)
            .env("LD_LIBRARY_PATH", &dir)
            .output()
            .expect("run");
        assert_eq!(out.status.code(), Some(want), "{name}");
    }
}

// An executable exports its definition of a name a linked shared library
// references and does not define, so the loader binds the library's
// reference to it, with no option asking for the export: a callback the
// library calls and an object it reads.
#[cfg(target_os = "linux")]
#[test]
fn a_librarys_reference_binds_to_the_executables_definition() {
    let Some(cc) = host_cc() else {
        eprintln!("skipping a_librarys_reference_binds_to_the_executables_definition: no cc");
        return;
    };
    let dir = tempdir("ref-dynamic");
    let lib = write_source(
        &dir,
        "cb.c",
        "int callback(int);\nextern int host_value;\n\
         int run_callback(int x) { return callback(x) + host_value; }\n",
    );
    run(
        Command::new(&cc)
            .args(["-shared", "-fPIC", "-o"])
            .arg(dir.join("libcb.so"))
            .arg(&lib),
        "build the shared library",
    );
    let main = write_source(
        &dir,
        "main.c",
        "int host_value = 40;\nint callback(int x) { return x * 2; }\n\
         int run_callback(int);\nint main(void) { return run_callback(1); }\n",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-q")
            .arg(&main)
            .arg(format!("-L{}", dir.display()))
            .args(["-lcb", "-o"])
            .arg(&exe),
        "link the executable",
    );
    let out = Command::new(&exe)
        .env("LD_LIBRARY_PATH", &dir)
        .output()
        .expect("run");
    assert_eq!(
        out.status.code(),
        Some(42),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
}

// A shared library reaches the functions and objects it exports through its
// PLT and GOT, so the executable's definitions of those names preempt the
// library's own (System V gABI, symbol visibility): the library's calls,
// reads, addresses and pointer initializers reach the executable's.
// -Bsymbolic binds the library to its own definitions, -Bsymbolic-functions
// its functions. Where a system compiler is present, a -fPIC object in the
// library calls its own function through the PLT as well.
#[cfg(target_os = "linux")]
#[test]
fn an_executables_definitions_preempt_a_shared_librarys_own() {
    let dir = tempdir("preempt");
    let mut inputs = vec![
        write_source(
            &dir,
            "defs.c",
            "int lib_value(void) { return 1; }\nint lib_var = 1;\n",
        ),
        write_source(
            &dir,
            "uses.c",
            "int lib_value(void);\n\
             extern int lib_var;\n\
             int (*const lib_slot)(void) = lib_value;\n\
             int *const lib_var_slot = &lib_var;\n\
             int lib_results(int (*value)(void), int *var) {\n\
               return (lib_value() == 2) | (lib_slot() == 2) << 1 | (lib_value == value) << 2 |\n\
                      (lib_slot == value) << 3 | (lib_var == 2) << 4 | (*lib_var_slot == 2) << 5 |\n\
                      (&lib_var == var) << 6 | (lib_var_slot == var) << 7;\n\
             }\n",
        ),
    ];
    let own = host_cc().map(|cc| {
        let src = write_source(
            &dir,
            "own.c",
            "int lib_own(void) { return 1; }\nint lib_calls_own(void) { return lib_own(); }\n",
        );
        let obj = dir.join("own.o");
        run(
            Command::new(&cc)
                .args(["-O0", "-fPIC", "-c"])
                .arg(&src)
                .arg("-o")
                .arg(&obj),
            "build the -fPIC object",
        );
        inputs.push(obj);
    });
    let modes = [
        ("default", None, "255 2"),
        ("symbolic", Some("-Bsymbolic"), "0 1"),
        ("functions", Some("-Bsymbolic-functions"), "240 1"),
    ];
    for (name, flag, _) in modes {
        std::fs::create_dir_all(dir.join(name)).expect("mkdir");
        run(
            Command::new(badc())
                .args(["-q", "--shared", "--export-all", "--export-data"])
                .args(flag)
                .args(&inputs)
                .arg("-o")
                .arg(dir.join(name).join("libpreempt.so")),
            "build the shared library",
        );
    }
    let main = write_source(
        &dir,
        "main.c",
        "#include <stdio.h>\n\
         int lib_value(void) { return 2; }\n\
         int lib_var = 2;\n\
         int lib_own(void) { return 2; }\n\
         int lib_results(int (*value)(void), int *var);\n\
         int lib_calls_own(void) __attribute__((weak));\n\
         int main(void) {\n\
           printf(\"%d %d\\n\", lib_results(lib_value, &lib_var),\n\
                  lib_calls_own ? lib_calls_own() : -1);\n\
           return 0;\n\
         }\n",
    );
    // The executable exports its definitions of the names the library
    // defines with no option asking for it.
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-q")
            .arg(&main)
            .arg(format!("-L{}", dir.join("default").display()))
            .args(["-lpreempt", "-o"])
            .arg(&exe),
        "link the executable",
    );
    for (name, _, expected) in modes {
        let out = run(
            Command::new(&exe).env("LD_LIBRARY_PATH", dir.join(name)),
            "run",
        );
        let expected = match own {
            Some(()) => expected.to_string(),
            None => format!("{} -1", expected.split(' ').next().unwrap()),
        };
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).trim(),
            expected,
            "{name}"
        );
    }
}

// One unit's references to its own exported definitions are preemptible
// too: a shared library's sources compile as `-fPIC` ones, so the link,
// not the compiler, decides -- the answers GNU ld gives gcc's library
// under each mode. The `static` function stays direct.
#[cfg(target_os = "linux")]
#[test]
fn a_shared_librarys_references_within_one_unit_are_preemptible() {
    let dir = tempdir("preempt-one-unit");
    let lib = write_source(
        &dir,
        "lib.c",
        "int g = 1;\nint *pg = &g;\nint get_g(void) { return g; }\nint f(void) { return 1; }\n\
         int (*pf)(void) = f;\n\
         int call_f(void) { return f() * 10 + pf() + (pf == f) * 100 + (*pg) * 1000; }\n\
         static int s(void) { return 3; }\nint call_s(void) { return s(); }\n",
    );
    let main = write_source(
        &dir,
        "main.c",
        "#include <stdio.h>\nint g = 5;\nint f(void) { return 7; }\n\
         int get_g(void);\nint call_f(void);\nint call_s(void);\n\
         int main(void) { printf(\"%d %d %d\\n\", get_g(), call_f(), call_s()); return 0; }\n",
    );
    for (flag, want) in [
        (None, "5 5177 3"),
        (Some("-Bsymbolic"), "1 1111 3"),
        (Some("-Bsymbolic-functions"), "5 5111 3"),
    ] {
        let sub = dir.join(flag.unwrap_or("default").trim_start_matches('-'));
        std::fs::create_dir_all(&sub).expect("mkdir");
        run(
            Command::new(badc())
                .args(["-q", "-shared", "--export-all", "--export-data"])
                .args(flag)
                .arg(&lib)
                .arg("-o")
                .arg(sub.join("libone.so")),
            "build the shared library",
        );
        let exe = sub.join("prog");
        run(
            Command::new(badc())
                .arg("-q")
                .arg(&main)
                .arg(format!("-L{}", sub.display()))
                .args(["-lone", "-o"])
                .arg(&exe),
            "link the executable",
        );
        let out = run(Command::new(&exe).env("LD_LIBRARY_PATH", &sub), "run");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).trim(),
            want,
            "{flag:?}"
        );
    }
}

// A shared library the `-T` engine links leaves its exported definitions to
// the loader too, through the driver and the `--ld` persona alike: the
// executable's `g` and `f` preempt the library's reads, addresses, calls and
// pointer initializers, in a unit badc compiles and in a -fPIC one of the
// system compiler. -Bsymbolic binds the library to its own definitions,
// -Bsymbolic-functions its functions; the `static` function stays direct.
#[cfg(target_os = "linux")]
#[test]
fn a_script_linked_shared_librarys_references_are_preemptible() {
    let dir = tempdir("preempt-script");
    let lib = write_source(
        &dir,
        "lib.c",
        "int g = 1;\nint *pg = &g;\nint get_g(void) { return g; }\nint f(void) { return 1; }\n\
         int (*pf)(void) = f;\n\
         int call_f(void) { return f() * 10 + pf() + (pf == f) * 100 + (*pg) * 1000; }\n\
         static int s(void) { return 3; }\nint call_s(void) { return s(); }\n",
    );
    let main = write_source(
        &dir,
        "main.c",
        "#include <stdio.h>\nint g = 5;\nint f(void) { return 7; }\n\
         int get_g(void);\nint call_f(void);\nint call_s(void);\n\
         int main(void) { printf(\"%d %d %d\\n\", get_g(), call_f(), call_s()); return 0; }\n",
    );
    let script = write_source(
        &dir,
        "lib.lds",
        "SECTIONS {\n  . = SIZEOF_HEADERS;\n  .hash : { *(.hash) }\n  .gnu.hash : { *(.gnu.hash) }\n\
         .dynsym : { *(.dynsym) }\n  .dynstr : { *(.dynstr) }\n  .rela.dyn : { *(.rela.*) }\n\
         .plt : { *(.plt) }\n  .text : { *(.text*) }\n  .rodata : { *(.rodata*) }\n\
         .eh_frame : { *(.eh_frame) }\n  . = ALIGN(CONSTANT (MAXPAGESIZE));\n\
         .dynamic : { *(.dynamic) }\n  .got : { *(.got) }\n  .got.plt : { *(.got.plt) }\n\
         .data : { *(.data*) }\n  .bss : { *(.bss*) }\n}\n",
    );
    let mut objects = vec![dir.join("badc.o")];
    run(
        Command::new(badc())
            .args(["-q", "-fPIC", "-c"])
            .arg(&lib)
            .arg("-o")
            .arg(&objects[0]),
        "compile the library with badc",
    );
    if let Some(cc) = host_cc() {
        let obj = dir.join("cc.o");
        run(
            Command::new(&cc)
                .args(["-O1", "-fPIC", "-c"])
                .arg(&lib)
                .arg("-o")
                .arg(&obj),
            "compile the library with the system compiler",
        );
        objects.push(obj);
    }
    for obj in &objects {
        for (flag, want) in [
            (None, "5 5177 3"),
            (Some("-Bsymbolic"), "1 1111 3"),
            (Some("-Bsymbolic-functions"), "5 5111 3"),
        ] {
            for persona in [false, true] {
                let sub = dir.join(format!(
                    "{}-{}-{persona}",
                    obj.file_stem().unwrap().to_string_lossy(),
                    flag.unwrap_or("default").trim_start_matches('-')
                ));
                std::fs::create_dir_all(&sub).expect("mkdir");
                let mut link = Command::new(badc());
                if persona {
                    link.args(["--ld", "-shared"]).args(flag);
                } else {
                    link.args(["-q", "-shared"]).args(flag);
                }
                run(
                    link.arg("-T")
                        .arg(&script)
                        .arg(obj)
                        .arg("-o")
                        .arg(sub.join("libone.so")),
                    "link the shared library under -T",
                );
                let exe = sub.join("prog");
                run(
                    Command::new(badc())
                        .arg("-q")
                        .arg(&main)
                        .arg(format!("-L{}", sub.display()))
                        .args(["-lone", "-o"])
                        .arg(&exe),
                    "link the executable",
                );
                let out = run(Command::new(&exe).env("LD_LIBRARY_PATH", &sub), "run");
                assert_eq!(
                    String::from_utf8_lossy(&out.stdout).trim(),
                    want,
                    "{} {flag:?} persona={persona}",
                    obj.display()
                );
            }
        }
    }
}

// A shared library built for another machine than the link's is refused in
// GNU ld's words: "error adding symbols: file in wrong format". The link's
// machine is the emulation's, or without -m the first object's.
#[test]
fn the_ld_persona_refuses_a_library_built_for_another_machine() {
    let dir = tempdir("lib-machine");
    let lib = write_source(&dir, "lib.s", ".globl f\n.type f,@function\nf: ret\n");
    let main = write_source(&dir, "main.s", ".globl _start\n_start: call f\n");
    let (lib_o, lib_so, main_o) = (dir.join("lib.o"), dir.join("lib64.so"), dir.join("main.o"));
    run(
        Command::new(badc())
            .args(["-q", "-c", "--target=linux-x64"])
            .arg(&lib)
            .arg("-o")
            .arg(&lib_o),
        "assemble the x86-64 library",
    );
    run(
        Command::new(badc())
            .args(["--ld", "-m", "elf_x86_64", "-shared"])
            .arg(&lib_o)
            .arg("-o")
            .arg(&lib_so),
        "link the x86-64 library",
    );
    run(
        Command::new(badc())
            .args(["-q", "-c", "--target=linux-x64", "-m32"])
            .arg(&main)
            .arg("-o")
            .arg(&main_o),
        "assemble the i386 program",
    );
    for emulation in [&["-m", "elf_i386"][..], &[]] {
        let out = Command::new(badc())
            .arg("--ld")
            .args(emulation)
            .arg("-pie")
            .arg(&main_o)
            .arg(&lib_so)
            .arg("-o")
            .arg(dir.join("prog"))
            .output()
            .expect("run badc --ld");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{emulation:?}: linked");
        assert!(
            err.contains("lib64.so: error adding symbols: file in wrong format"),
            "{emulation:?}: {err}"
        );
    }
}

// `-m elf32_x86_64` names x32, x86-64 at ELFCLASS32: an ELF64 input is of the
// wrong class for it, and a relocatable link, which writes ELFCLASS64, does
// not take it.
#[test]
fn the_ld_persona_holds_an_x32_link_to_its_class() {
    let dir = tempdir("x32-class");
    write_source(&dir, "a.s", ".globl _start\n_start: ret\n");
    run(
        Command::new(badc())
            .args(["-q", "-c", "--target=linux-x64", "a.s", "-o", "a.o"])
            .current_dir(&dir),
        "assemble x86-64",
    );
    for (extra, want) in [
        (
            &[][..],
            "a.o: ELF class is incompatible with the requested emulation",
        ),
        (&["-r"][..], "a relocatable link writes ELFCLASS64 only"),
    ] {
        let out = Command::new(badc())
            .args(["--ld", "-m", "elf32_x86_64"])
            .args(extra)
            .args(["a.o", "-o", "out"])
            .current_dir(&dir)
            .output()
            .expect("run badc --ld");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            !out.status.success() && err.contains(want),
            "{extra:?}: {err}"
        );
    }
}

// The -l search skips a library built for another machine than the link's,
// in GNU ld's words "skipping incompatible <path> when searching for -l<name>",
// and searches on: to the archive in the same directory, then to the next
// directory. An archive is judged by its first object.
#[test]
fn the_ld_persona_searches_past_an_incompatible_library() {
    let dir = tempdir("lib-search");
    write_source(&dir, "lib.s", ".globl f\n.type f,@function\nf: ret\n");
    write_source(&dir, "main.s", ".globl _start\n_start: call f\n");
    for sub in ["d64", "d32", "mix"] {
        std::fs::create_dir_all(dir.join(sub)).expect("mkdir");
    }
    let tool = |args: &[&str], what: &str| {
        run(Command::new(badc()).args(args).current_dir(&dir), what);
    };
    tool(
        &["-q", "-c", "--target=linux-x64", "lib.s", "-o", "f64.o"],
        "assemble x86-64",
    );
    tool(
        &[
            "-q",
            "-c",
            "--target=linux-x64",
            "-m32",
            "lib.s",
            "-o",
            "f32.o",
        ],
        "assemble i386",
    );
    tool(
        &[
            "-q",
            "-c",
            "--target=linux-x64",
            "-m32",
            "main.s",
            "-o",
            "m.o",
        ],
        "assemble the program",
    );
    for (em, obj, out) in [
        ("elf_x86_64", "f64.o", "d64/libx.so"),
        ("elf_i386", "f32.o", "d32/libx.so"),
        ("elf_x86_64", "f64.o", "mix/libz.so"),
    ] {
        tool(
            &["--ld", "-m", em, "-shared", obj, "-o", out],
            "link a library",
        );
    }
    let archive = |obj: &str, out: &str| tool(&["-q", "--ar", "-o", out, obj], "archive");
    archive("f64.o", "d64/liby.a");
    archive("f32.o", "d32/liby.a");
    archive("f32.o", "mix/libz.a");
    for (dirs, lib, skipped) in [
        (&["-Ld64", "-Ld32"][..], "-lx", "d64/libx.so"),
        (&["-Ld64", "-Ld32"], "-ly", "d64/liby.a"),
        (&["-Lmix"], "-lz", "mix/libz.so"),
    ] {
        let out = Command::new(badc())
            .args(["--ld", "-m", "elf_i386", "m.o"])
            .args(dirs)
            .args([lib, "-o", "prog"])
            .current_dir(&dir)
            .output()
            .expect("run badc --ld");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{lib}: {err}");
        let want = format!("skipping incompatible {skipped} when searching for {lib}");
        assert!(err.contains(&want), "{lib}: {err}");
    }
}

/// `(type, symbol)` of every dynamic relocation of an ELF32 image, sorted.
#[cfg(target_os = "linux")]
fn elf32_dynamic_relocs(path: &Path) -> Vec<(u32, String)> {
    let b = std::fs::read(path).expect("read image");
    let u16_at = |at: usize| u16::from_le_bytes([b[at], b[at + 1]]) as usize;
    let u32_at = |at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap()) as usize;
    let (shoff, shnum) = (u32_at(32), u16_at(48));
    // (type, flags, offset, size, link) of section `i`.
    let sh = |i: usize| {
        let at = shoff + i * 40;
        (
            u32_at(at + 4),
            u32_at(at + 8),
            u32_at(at + 16),
            u32_at(at + 20),
            u32_at(at + 24),
        )
    };
    let mut out = Vec::new();
    for i in 0..shnum {
        let (kind, flags, off, size, link) = sh(i);
        if kind != 9 || flags & 2 == 0 {
            continue;
        }
        let (_, _, sym_off, _, str_link) = sh(link);
        let str_off = sh(str_link).2;
        for e in (off..off + size).step_by(8) {
            let info = u32_at(e + 4);
            let name_at = str_off + u32_at(sym_off + (info >> 8) * 16);
            let end = b[name_at..].iter().position(|&c| c == 0).unwrap();
            let name = String::from_utf8_lossy(&b[name_at..name_at + end]).into_owned();
            out.push(((info & 0xff) as u32, name));
        }
    }
    out.sort();
    out
}

// An i386 library and the executables calling it, linked by the GNU ld
// persona with and without a script, bind as follows: the library
// reaches its own default-visibility definitions through the PLT, the GOT
// and relocations naming them unless -Bsymbolic or -Bsymbolic-functions
// binds them in place, and a PIE and a position-dependent executable
// import through lazy PLT entries, the latter reading the library's object
// through a copy. Each image's dynamic relocations are the set GNU ld 2.46.1
// writes, type for type (R_386_32 1, COPY 5, GLOB_DAT 6, JUMP_SLOT 7,
// RELATIVE 8; bfd 2.42 writes no JUMP_SLOT for the library's `f`); where an
// i386 loader is installed, each executable prints what the bindings give.
#[cfg(target_os = "linux")]
#[test]
fn an_i386_shared_library_and_its_executables_bind_as_gnu_ld_binds_them() {
    let Some(cc) = host_cc() else {
        eprintln!("skipping: no system C compiler");
        return;
    };
    let dir = tempdir("i386-shared");
    let lib = write_source(
        &dir,
        "lib.c",
        "int g = 1;\nint *pg = &g;\nint get_g(void) { return g; }\nint f(void) { return 1; }\n\
         int (*pf)(void) = f;\n\
         int call_f(void) { return f() * 10 + pf() + (pf == f) * 100 + (*pg) * 1000; }\n\
         static int s(void) { return 3; }\nint call_s(void) { return s(); }\nint lib_data = 9;\n",
    );
    let main = write_source(
        &dir,
        "main.c",
        "int g = 5;\nint f(void) { return 7; }\nint get_g(void);\nint call_f(void);\n\
         int call_s(void);\nextern int lib_data;\nint *pd = &lib_data;\n\
         static int sys3(int n, int a, int b, int c) {\n  int r;\n\
           __asm__ volatile(\"int $0x80\" : \"=a\"(r) : \"a\"(n), \"b\"(a), \"c\"(b), \"d\"(c) \
             : \"memory\");\n  return r;\n}\n\
         static void put(int v) {\n  char b[16];\n  int i = 15;\n  b[i] = ' ';\n\
           do { b[--i] = '0' + v % 10; v /= 10; } while (v);\n\
           sys3(4, 1, (int)(b + i), 16 - i);\n}\n\
         void _start(void) {\n  put(get_g()); put(call_f()); put(call_s()); put(*pd); put(lib_data);\n\
           sys3(1, 0, 0, 0);\n}\n",
    );
    let cflags = [
        "-m32",
        "-O1",
        "-ffreestanding",
        "-fno-stack-protector",
        "-fno-asynchronous-unwind-tables",
        "-c",
    ];
    let compile = |src: &Path, pic: &str, obj: &str| {
        Command::new(&cc)
            .args(cflags)
            .arg(pic)
            .arg(src)
            .arg("-o")
            .arg(dir.join(obj))
            .status()
            .is_ok_and(|s| s.success())
    };
    if !compile(&lib, "-fPIC", "lib.o") {
        eprintln!("skipping: the system C compiler does not compile for i386");
        return;
    }
    assert!(compile(&main, "-fPIE", "pie.o") && compile(&main, "-fno-pie", "pdep.o"));
    let script = write_source(
        &dir,
        "lib.lds",
        "SECTIONS {\n  . = SIZEOF_HEADERS;\n  .hash : { *(.hash) }\n  .gnu.hash : { *(.gnu.hash) }\n\
         .dynsym : { *(.dynsym) }\n  .dynstr : { *(.dynstr) }\n  .rel.dyn : { *(.rel.*) }\n\
         .plt : { *(.plt) }\n  .text : { *(.text*) }\n  .rodata : { *(.rodata*) }\n\
         . = ALIGN(CONSTANT (MAXPAGESIZE));\n  .dynamic : { *(.dynamic) }\n\
         .got : { *(.got) }\n  .got.plt : { *(.got.plt) }\n  .data : { *(.data*) }\n\
         .bss : { *(.bss*) }\n}\n",
    );
    let loader = ["/lib/ld-linux.so.2", "/usr/lib32/ld-linux.so.2"]
        .into_iter()
        .find(|p| Path::new(p).exists());
    if loader.is_none() {
        eprintln!("no i386 loader: the executables are linked, not run");
    }
    let relocs = |set: &[(u32, &str)]| -> Vec<(u32, String)> {
        set.iter().map(|&(t, n)| (t, n.to_string())).collect()
    };
    for (flag, want) in [
        (None, "5 5177 3 9 9"),
        (Some("-Bsymbolic"), "1 1111 3 9 9"),
        (Some("-Bsymbolic-functions"), "5 5111 3 9 9"),
    ] {
        for with_script in [false, true] {
            let sub = dir.join(format!(
                "{}-{with_script}",
                flag.unwrap_or("default").trim_start_matches('-')
            ));
            std::fs::create_dir_all(&sub).expect("mkdir");
            let mut link = Command::new(badc());
            link.args(["--ld", "-m", "elf_i386", "-shared", "-soname", "libone.so"])
                .args(flag);
            if with_script {
                link.arg("-T").arg(&script);
            }
            run(
                link.arg(dir.join("lib.o"))
                    .arg("-o")
                    .arg(sub.join("libone.so")),
                "link the library",
            );
            let lib_relocs: &[(u32, &str)] = match flag {
                None => &[
                    (1, "f"),
                    (1, "g"),
                    (6, "f"),
                    (6, "g"),
                    (6, "pf"),
                    (6, "pg"),
                    (7, "f"),
                ],
                Some("-Bsymbolic") => &[(8, ""), (8, "")],
                _ => &[(1, "g"), (6, "g"), (6, "pf"), (6, "pg"), (8, "")],
            };
            assert_eq!(
                elf32_dynamic_relocs(&sub.join("libone.so")),
                relocs(lib_relocs),
                "{flag:?} script={with_script}"
            );
            for (kind, obj) in [("-pie", "pie.o"), ("-no-pie", "pdep.o")] {
                let exe = sub.join(format!("prog{kind}"));
                let args = |c: &mut Command| {
                    c.args([
                        "-m",
                        "elf_i386",
                        kind,
                        "-dynamic-linker",
                        "/lib/ld-linux.so.2",
                    ])
                    .arg(dir.join(obj))
                    .arg(sub.join("libone.so"));
                };
                let mut link = Command::new(badc());
                link.arg("--ld");
                args(&mut link);
                run(link.arg("-o").arg(&exe), "link the executable");
                let mut want_relocs = if kind == "-pie" {
                    vec![(1, "lib_data"), (6, "lib_data")]
                } else {
                    vec![(5, "lib_data")]
                };
                want_relocs.extend([(7, "call_f"), (7, "call_s"), (7, "get_g")]);
                assert_eq!(
                    elf32_dynamic_relocs(&exe),
                    relocs(&want_relocs),
                    "{flag:?} {kind}"
                );
                if let Some(loader) = loader {
                    let out = run(
                        Command::new(loader)
                            .arg("--library-path")
                            .arg(&sub)
                            .arg(&exe),
                        "run the executable",
                    );
                    assert_eq!(
                        String::from_utf8_lossy(&out.stdout).trim(),
                        want,
                        "{flag:?} script={with_script} {kind}"
                    );
                }
            }
        }
    }
}

// A PC-relative word naming a library's function holds the address the
// library takes for it, in a PIE's data, a position-dependent executable's
// and a shared object's, each linked by the GNU ld persona: an x86-64 PIE
// makes the function's PLT entry its address, an i386 PIE and a shared
// object leave the word to a relocation naming the function. The shared
// object's word joins the PIE only: on x86-64 a position-dependent
// executable's PLT entry lies out of its reach. Each target runs where the
// system compiler builds for it and its loader is installed.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn a_pc_relative_word_naming_a_library_function_equals_the_librarys_address() {
    let Some(cc) = host_cc() else {
        eprintln!("skipping: no system C compiler");
        return;
    };
    let dir = tempdir("pc-word");
    let lib = write_source(
        &dir,
        "lib.c",
        "void f(void) {}\nvoid *lib_f(void) { return (void *)f; }\n",
    );
    let user = write_source(
        &dir,
        "use.c",
        "__asm__(\".data\\n.globl pc_f\\npc_f: .long f - .\\n.text\\n\");\nextern int pc_f;\n\
         void *use_f(void) { return (char *)&pc_f + pc_f; }\n",
    );
    let main = write_source(
        &dir,
        "main.c",
        "void *lib_f(void);\n__attribute__((weak)) void *use_f(void);\n\
         __asm__(\".data\\n.globl pc_m\\npc_m: .long f - .\\n.text\\n\");\nextern int pc_m;\n\
         static void sys(long n, long a, long b, long c) {\n\
         #ifdef __x86_64__\n\
           __asm__ volatile(\"syscall\" : \"+a\"(n) : \"D\"(a), \"S\"(b), \"d\"(c) \
             : \"rcx\", \"r11\", \"memory\");\n\
         #else\n\
           __asm__ volatile(\"int $0x80\" : \"+a\"(n) : \"b\"(a), \"c\"(b), \"d\"(c) : \"memory\");\n\
         #endif\n\
         }\n\
         __attribute__((force_align_arg_pointer)) void _start(void) {\n\
           char b[3] = {'0' + ((char *)&pc_m + pc_m == lib_f()), '-', '\\n'};\n\
           if (use_f)\n    b[1] = '0' + (use_f() == lib_f());\n\
           int ia32 = sizeof(long) == 4;\n\
           sys(ia32 ? 4 : 1, 1, (long)b, 3);\n\
           sys(ia32 ? 1 : 60, 0, 0, 0);\n\
         }\n",
    );
    for (m, emulation, loaders) in [
        ("-m64", "elf_x86_64", &["/lib64/ld-linux-x86-64.so.2"][..]),
        (
            "-m32",
            "elf_i386",
            &["/lib/ld-linux.so.2", "/usr/lib32/ld-linux.so.2"][..],
        ),
    ] {
        let sub = dir.join(emulation);
        std::fs::create_dir_all(&sub).expect("mkdir");
        let compile = |src: &Path, pic: &str, obj: &str| {
            Command::new(&cc)
                .args([m, "-O1", "-ffreestanding", "-fno-stack-protector"])
                .args(["-fno-asynchronous-unwind-tables", pic, "-c"])
                .arg(src)
                .arg("-o")
                .arg(sub.join(obj))
                .status()
                .is_ok_and(|s| s.success())
        };
        if !compile(&lib, "-fPIC", "lib.o") {
            eprintln!("skipping {emulation}: the system C compiler does not build for it");
            continue;
        }
        assert!(compile(&user, "-fPIC", "use.o"));
        assert!(compile(&main, "-fPIE", "pie.o") && compile(&main, "-fno-pie", "pdep.o"));
        let ld = |args: &[&str], what: &str| {
            run(
                Command::new(badc())
                    .args(["--ld", "-m", emulation])
                    .args(args)
                    .current_dir(&sub),
                what,
            )
        };
        ld(
            &["-shared", "-soname", "libfn.so", "lib.o", "-o", "libfn.so"],
            "link the library",
        );
        let libs = ["libuse.so", "libfn.so"];
        ld(
            &[
                "-shared",
                "-soname",
                "libuse.so",
                "use.o",
                "libfn.so",
                "-o",
                libs[0],
            ],
            "link the library's user",
        );
        let loader = loaders.iter().find(|p| Path::new(p).exists());
        for (kind, obj, libs, want) in [
            ("-pie", "pie.o", &libs[..], "11\n"),
            ("-no-pie", "pdep.o", &libs[1..], "1-\n"),
        ] {
            let exe = format!("prog{kind}");
            let interp = loaders[0];
            let args = [kind, "-dynamic-linker", interp, obj];
            ld(
                &[&args[..], libs, &["-o", &exe]].concat(),
                "link the executable",
            );
            let Some(loader) = loader else {
                eprintln!("no {emulation} loader: the executables are linked, not run");
                continue;
            };
            let out = run(
                Command::new(loader)
                    .arg("--library-path")
                    .arg(&sub)
                    .arg(sub.join(&exe)),
                "run the executable",
            );
            assert_eq!(
                String::from_utf8_lossy(&out.stdout),
                want,
                "{emulation} {kind}"
            );
        }
    }
}

// A shared object's `-init` function runs before its `.init_array`, from
// the DT_INIT the GNU ld persona records, as the gABI orders them.
#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
#[test]
fn a_shared_objects_init_function_runs_before_its_init_array() {
    let Some(cc) = host_cc() else {
        eprintln!("skipping: no system C compiler");
        return;
    };
    let dir = tempdir("dt-init");
    let lib = write_source(
        &dir,
        "lib.c",
        "int seq;\nvoid lib_init(void) { seq = seq * 10 + 1; }\n\
         static void arr(void) { seq = seq * 10 + 2; }\n\
         __attribute__((section(\".init_array\"), used)) static void (*p)(void) = arr;\n\
         int lib_seq(void) { return seq; }\n",
    );
    let main = write_source(
        &dir,
        "main.c",
        "int lib_seq(void);\n\
         #ifdef __x86_64__\n\
         #define SYS_WRITE 1\n#define SYS_EXIT 60\n\
         #else\n\
         #define SYS_WRITE 64\n#define SYS_EXIT 93\n\
         #endif\n\
         static void sys(long n, long a, long b, long c) {\n\
         #ifdef __x86_64__\n\
           __asm__ volatile(\"syscall\" : \"+a\"(n) : \"D\"(a), \"S\"(b), \"d\"(c) \
             : \"rcx\", \"r11\", \"memory\");\n\
         #else\n\
           register long x8 __asm__(\"x8\") = n, x0 __asm__(\"x0\") = a;\n\
           register long x1 __asm__(\"x1\") = b, x2 __asm__(\"x2\") = c;\n\
           __asm__ volatile(\"svc 0\" : \"+r\"(x0) : \"r\"(x8), \"r\"(x1), \"r\"(x2) : \"memory\");\n\
         #endif\n\
         }\n\
         #ifdef __x86_64__\n\
         __attribute__((force_align_arg_pointer))\n\
         #endif\n\
         void _start(void) {\n\
           int v = lib_seq();\n\
           char b[3] = {'0' + v / 10 % 10, '0' + v % 10, '\\n'};\n\
           sys(SYS_WRITE, 1, (long)b, 3);\n\
           sys(SYS_EXIT, 0, 0, 0);\n\
         }\n",
    );
    let (emulation, loader) = if cfg!(target_arch = "x86_64") {
        ("elf_x86_64", "/lib64/ld-linux-x86-64.so.2")
    } else {
        ("aarch64linux", "/lib/ld-linux-aarch64.so.1")
    };
    let flags = ["-O1", "-ffreestanding", "-fno-stack-protector"];
    for (src, pic, obj) in [(&lib, "-fPIC", "lib.o"), (&main, "-fPIE", "main.o")] {
        run(
            Command::new(&cc)
                .args(flags)
                .args(["-fno-asynchronous-unwind-tables", pic, "-c"])
                .arg(src)
                .arg("-o")
                .arg(dir.join(obj)),
            "compile",
        );
    }
    let ld = |args: &[&str], what: &str| {
        run(
            Command::new(badc())
                .args(["--ld", "-m", emulation])
                .args(args)
                .current_dir(&dir),
            what,
        )
    };
    ld(
        &[
            "-shared",
            "-soname",
            "libini.so",
            "-init",
            "lib_init",
            "lib.o",
            "-o",
            "libini.so",
        ],
        "link the library",
    );
    ld(
        &[
            "-pie",
            "-dynamic-linker",
            loader,
            "main.o",
            "libini.so",
            "-o",
            "prog",
        ],
        "link the executable",
    );
    if !Path::new(loader).exists() {
        eprintln!("no {loader}: the executable is linked, not run");
        return;
    }
    let out = run(
        Command::new(loader)
            .arg("--library-path")
            .arg(&dir)
            .arg(dir.join("prog")),
        "run the executable",
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout), "12\n");
}

// `--ar` archives i386 and x86-64 objects alike, its symbol index naming
// each member's global and weak definitions and absolute symbols at the
// member's header, as GNU ar indexes them; where GNU ld is installed it
// pulls the member a program calls into.
#[test]
fn an_archive_of_either_elf_class_indexes_its_members_at_their_headers() {
    let dir = tempdir("ar-index");
    write_source(
        &dir,
        "lib.s",
        ".text\n.globl g_func\n.type g_func,@function\ng_func: ret\n.weak w_func\n\
         .type w_func,@function\nw_func: ret\nl_func: ret\n.data\n.globl d_obj\n\
         .type d_obj,@object\nd_obj: .long 1\n.globl a_sym\n.set a_sym, 0x1234\n\
         .long undef_ref\n",
    );
    write_source(
        &dir,
        "main.s",
        ".globl _start, undef_ref\n_start: call g_func\nundef_ref: ret\n",
    );
    let gnu_ld = Command::new("ld")
        .arg("-V")
        .output()
        .is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("elf_i386"));
    for (m, emulation) in [("-m64", "elf_x86_64"), ("-m32", "elf_i386")] {
        let tool = |args: &[&str], what: &str| {
            run(Command::new(badc()).args(args).current_dir(&dir), what);
        };
        let (obj, lib, prog) = (
            format!("lib{m}.o"),
            format!("lib{m}.a"),
            format!("main{m}.o"),
        );
        for (src, out) in [("lib.s", &obj), ("main.s", &prog)] {
            tool(
                &["-q", "-c", "--target=linux-x64", m, src, "-o", out],
                "assemble",
            );
        }
        tool(&["-q", "--ar", "-o", &lib, &obj], "archive the object");
        let blob = std::fs::read(dir.join(&lib)).expect("read the archive");
        assert_eq!(&blob[8..10], b"/ ", "{m}: the index leads");
        let be = |at: usize| u32::from_be_bytes(blob[at..at + 4].try_into().unwrap()) as usize;
        let count = be(68);
        let names: Vec<&[u8]> = blob[72 + 4 * count..]
            .split(|&b| b == 0)
            .take(count)
            .collect();
        assert_eq!(
            names,
            [&b"g_func"[..], b"w_func", b"d_obj", b"a_sym"],
            "{m}"
        );
        for k in 0..count {
            let at = be(72 + 4 * k);
            assert_eq!(
                &blob[at..at + obj.len() + 1],
                format!("{obj}/").as_bytes(),
                "{m}"
            );
        }
        if gnu_ld {
            run(
                Command::new("ld")
                    .args(["-m", emulation, &prog, &lib, "-o", &format!("prog{m}")])
                    .current_dir(&dir),
                "link the archive with GNU ld",
            );
        }
    }
}

// A library or input the GNU ld persona cannot find is reported in GNU
// ld's words, each one before the link stops, as is a `-T` script it
// cannot open, through the persona and through the driver's script link.
#[test]
fn a_missing_library_input_or_script_is_reported_in_gnu_lds_words() {
    let dir = tempdir("missing-input");
    write_source(&dir, "m.s", ".globl _start\n_start: ret\n");
    write_source(&dir, "s.ld", "SECTIONS { .text : { *(.text) } }\n");
    let badc_in = |args: &[&str]| {
        let out = Command::new(badc())
            .args(args)
            .current_dir(&dir)
            .output()
            .expect("run badc");
        (
            out.status.success(),
            String::from_utf8_lossy(&out.stderr).into_owned(),
        )
    };
    let (ok, _) = badc_in(&["-q", "-c", "--target=linux-x64", "m.s", "-o", "m.o"]);
    assert!(ok, "assemble");
    let (ok, err) = badc_in(&[
        "--ld",
        "m.o",
        "-lnosuch",
        "nosuch.o",
        "-lnosuch3",
        "-o",
        "out",
    ]);
    let lines: Vec<&str> = err.lines().collect();
    assert!(!ok);
    assert_eq!(
        lines,
        [
            "badc-ld: error: cannot find -lnosuch: No such file or directory",
            "badc-ld: error: cannot find nosuch.o: No such file or directory",
            "badc-ld: error: cannot find -lnosuch3: No such file or directory",
        ]
    );
    for (args, want) in [
        (
            &["--ld", "-T", "nosuch.ld", "m.o", "-o", "out"][..],
            "cannot open linker script file nosuch.ld: No such file or directory",
        ),
        (
            &["--target=linux-x64", "-T", "nosuch.ld", "m.o", "-o", "out"],
            "cannot open linker script file nosuch.ld: No such file or directory",
        ),
        (
            &[
                "--target=linux-x64",
                "-T",
                "s.ld",
                "m.o",
                "nosuch.o",
                "-o",
                "out",
            ],
            "cannot find nosuch.o: No such file or directory",
        ),
    ] {
        let (ok, err) = badc_in(args);
        assert!(!ok && err.contains(want), "{args:?}: {err}");
    }
}

// An executable linked against a library that does not define a weak
// function it calls reaches it through a PLT entry the loader binds, so a
// library of that name found at run time that defines it serves the call;
// a call guarded by the function's address, loaded through the GOT, skips
// it where no library defines it.
#[cfg(all(
    target_os = "linux",
    any(target_arch = "x86_64", target_arch = "aarch64")
))]
#[test]
fn a_weak_function_an_executable_calls_binds_to_the_library_found_at_run_time() {
    let Some(cc) = host_cc() else {
        eprintln!("skipping: no system C compiler");
        return;
    };
    let dir = tempdir("weak-call");
    let sys = "#ifdef __x86_64__\n\
         #define SYS_WRITE 1\n#define SYS_EXIT 60\n\
         #else\n\
         #define SYS_WRITE 64\n#define SYS_EXIT 93\n\
         #endif\n\
         static void sys(long n, long a, long b, long c) {\n\
         #ifdef __x86_64__\n\
           __asm__ volatile(\"syscall\" : \"+a\"(n) : \"D\"(a), \"S\"(b), \"d\"(c) \
             : \"rcx\", \"r11\", \"memory\");\n\
         #else\n\
           register long x8 __asm__(\"x8\") = n, x0 __asm__(\"x0\") = a;\n\
           register long x1 __asm__(\"x1\") = b, x2 __asm__(\"x2\") = c;\n\
           __asm__ volatile(\"svc 0\" : \"+r\"(x0) : \"r\"(x8), \"r\"(x1), \"r\"(x2) : \"memory\");\n\
         #endif\n\
         }\n\
         int lf(void);\n__attribute__((weak)) int wf(void);\n\
         #ifdef __x86_64__\n\
         __attribute__((force_align_arg_pointer))\n\
         #endif\n\
         void _start(void) {\n";
    let tail = "  char b[3] = {'0' + v / 10 % 10, '0' + v % 10, '\\n'};\n\
         sys(SYS_WRITE, 1, (long)b, 3);\n  sys(SYS_EXIT, 0, 0, 0);\n}\n";
    write_source(&dir, "none.c", "int lf(void) { return 1; }\n");
    write_source(
        &dir,
        "def.c",
        "int lf(void) { return 1; }\nint wf(void) { return 7; }\n",
    );
    write_source(
        &dir,
        "call.c",
        &format!("{sys}  int v = lf() * 10 + wf();\n{tail}"),
    );
    write_source(
        &dir,
        "guard.c",
        &format!("{sys}  int v = wf ? wf() : 9;\n{tail}"),
    );
    let (emulation, loader) = if cfg!(target_arch = "x86_64") {
        ("elf_x86_64", "/lib64/ld-linux-x86-64.so.2")
    } else {
        ("aarch64linux", "/lib/ld-linux-aarch64.so.1")
    };
    for (src, pic, obj) in [
        ("none.c", "-fPIC", "none.o"),
        ("def.c", "-fPIC", "def.o"),
        ("call.c", "-fPIE", "call-pie.o"),
        ("call.c", "-fno-pie", "call-pdep.o"),
        ("guard.c", "-fPIE", "guard-pie.o"),
    ] {
        run(
            Command::new(&cc)
                .args(["-O1", "-ffreestanding", "-fno-stack-protector"])
                .args(["-fno-asynchronous-unwind-tables", pic, "-c", src, "-o", obj])
                .current_dir(&dir),
            "compile",
        );
    }
    let ld = |args: &[&str], what: &str| {
        run(
            Command::new(badc())
                .args(["--ld", "-m", emulation])
                .args(args)
                .current_dir(&dir),
            what,
        )
    };
    for (obj, sub) in [("none.o", "none"), ("def.o", "def")] {
        std::fs::create_dir_all(dir.join(sub)).expect("mkdir");
        let out = format!("{sub}/libone.so");
        ld(
            &["-shared", "-soname", "libone.so", obj, "-o", &out],
            "link a library",
        );
    }
    for (obj, kind) in [
        ("call-pie.o", "-pie"),
        ("call-pdep.o", "-no-pie"),
        ("guard-pie.o", "-pie"),
    ] {
        let exe = obj.replace(".o", "");
        ld(
            &[
                kind,
                "-dynamic-linker",
                loader,
                obj,
                "none/libone.so",
                "-o",
                &exe,
            ],
            "link the executable",
        );
    }
    if !Path::new(loader).exists() {
        eprintln!("no {loader}: the executables are linked, not run");
        return;
    }
    for (exe, libs, want) in [
        ("call-pie", "def", "17\n"),
        ("call-pdep", "def", "17\n"),
        ("guard-pie", "none", "09\n"),
        ("guard-pie", "def", "07\n"),
    ] {
        let out = run(
            Command::new(loader)
                .arg("--library-path")
                .arg(dir.join(libs))
                .arg(dir.join(exe)),
            "run the executable",
        );
        assert_eq!(
            String::from_utf8_lossy(&out.stdout),
            want,
            "{exe} with {libs}"
        );
    }
}

// A dynamic relocation into read-only memory draws GNU ld's warnings for
// the input sections it writes into and the DT_TEXTREL the image takes;
// `-z text` makes it an error, `-z notext` and `-z textoff` silence it,
// and a later `--warn-textrel` restores the warning.
#[test]
fn a_text_relocation_warns_unless_z_text_or_z_notext_says_otherwise() {
    let dir = tempdir("textrel");
    write_source(
        &dir,
        "a.s",
        ".globl _start\n_start: ret\nhere: .quad here\n",
    );
    write_source(
        &dir,
        "g.s",
        ".globl _start, g\n_start: ret\ng: ret\n.quad g\n",
    );
    for (src, obj) in [("a.s", "a.o"), ("g.s", "g.o")] {
        run(
            Command::new(badc())
                .args(["-q", "-c", "--target=linux-x64", src, "-o", obj])
                .current_dir(&dir),
            "assemble",
        );
    }
    let link = |args: &[&str]| {
        let out = Command::new(badc())
            .args(["--ld", "-e", "_start"])
            .args(args)
            .args(["-o", "out"])
            .current_dir(&dir)
            .output()
            .expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        (out.status.success(), err)
    };
    let local = "a.o: relocation in read-only section `.text'";
    let named = "g.o: relocation against `g' in read-only section `.text'";
    for (args, site, image) in [
        (&["-pie", "a.o"][..], local, "a PIE"),
        (
            &["-z", "notext", "--warn-textrel", "-pie", "a.o"],
            local,
            "a PIE",
        ),
        (&["-shared", "g.o"], named, "a shared object"),
    ] {
        let (ok, err) = link(args);
        assert!(ok, "{args:?}: {err}");
        assert!(
            err.contains(&format!("warning: {site} [B6007]")),
            "{args:?}: {err}"
        );
        let summary = format!("warning: creating DT_TEXTREL in {image} [B6007]");
        assert!(err.contains(&summary), "{args:?}: {err}");
    }
    for z in ["notext", "textoff"] {
        let (ok, err) = link(&["-z", z, "-pie", "a.o"]);
        assert!(ok && !err.contains("B6007"), "{z}: {err}");
    }
    let (ok, err) = link(&["-z", "text", "-pie", "a.o"]);
    assert!(!ok, "{err}");
    let lines: Vec<&str> = err.lines().collect();
    assert_eq!(
        lines,
        [
            format!("badc-ld: error: {local}"),
            String::from("read-only segment has dynamic relocations [B6012] [relocation]"),
        ]
    );
}

// The GNU ld persona reads an entry no symbol names as an address in C's
// bases, runs the `-dT` / `--default-script` script where no `-T` names
// one, and searches the -L directories for the file `-l:<file>` names.
#[test]
fn the_ld_persona_takes_a_numeric_entry_a_default_script_and_a_named_library_file() {
    let dir = tempdir("ld-options");
    write_source(&dir, "m.s", ".globl _start\n_start: call f\n ret\n");
    write_source(&dir, "f.s", ".globl f\n.type f,@function\nf: ret\n");
    write_source(
        &dir,
        "d.ld",
        "SECTIONS { . = 0x500000; .text : { *(.text) } }\n",
    );
    write_source(
        &dir,
        "t.ld",
        "SECTIONS { . = 0x600000; .text : { *(.text) } }\n",
    );
    std::fs::create_dir_all(dir.join("lib")).expect("mkdir");
    let badc_in = |args: &[&str]| {
        let out = Command::new(badc())
            .args(args)
            .current_dir(&dir)
            .output()
            .expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        (out.status.success(), err)
    };
    for args in [
        &["-q", "-c", "--target=linux-x64", "m.s", "-o", "m.o"][..],
        &["-q", "-c", "--target=linux-x64", "f.s", "-o", "f.o"],
        &[
            "--ld",
            "-shared",
            "-soname",
            "libx.so",
            "f.o",
            "-o",
            "lib/libx.so",
        ],
        &["-q", "--ar", "-o", "lib/libx.a", "f.o"],
    ] {
        let (ok, err) = badc_in(args);
        assert!(ok, "{args:?}: {err}");
    }
    let entry = || {
        let b = std::fs::read(dir.join("out")).expect("read the image");
        u64::from_le_bytes(b[24..32].try_into().unwrap())
    };
    let ld = |args: &[&str]| badc_in(&[&["--ld"][..], args, &["-o", "out"]].concat());
    for (args, want) in [
        (&["-e", "0x1234", "m.o", "f.o"][..], 0x1234),
        (&["-e", "4096", "m.o", "f.o"], 4096),
        (&["-e", "010", "m.o", "f.o"], 8),
        (&["-dT", "d.ld", "m.o", "f.o"], 0x500000),
        (&["--default-script=d.ld", "m.o", "f.o"], 0x500000),
        (&["-dT", "d.ld", "-T", "t.ld", "m.o", "f.o"], 0x600000),
    ] {
        let (ok, err) = ld(args);
        assert!(ok && err.is_empty(), "{args:?}: {err}");
        assert_eq!(entry(), want, "{args:?}");
    }
    let (ok, err) = ld(&["-e", "0x12g", "m.o", "f.o"]);
    assert!(ok, "{err}");
    let want = format!(
        "cannot find entry symbol 0x12g; defaulting to {:016x}",
        entry()
    );
    assert!(err.contains(&want), "{err}");
    for lib in ["-l:libx.so", "-l:libx.a"] {
        let (ok, err) = ld(&["-pie", "m.o", "-Llib", lib]);
        assert!(ok, "{lib}: {err}");
        let image = std::fs::read(dir.join("out")).expect("read the image");
        let needed = image.windows(8).any(|w| w == b"libx.so\0");
        assert_eq!(needed, lib.ends_with(".so"), "{lib}: DT_NEEDED");
    }
    let (ok, err) = ld(&["m.o", "-Llib", "-l:nosuch.a"]);
    assert!(
        !ok && err.contains("cannot find -l:nosuch.a: No such file or directory"),
        "{err}"
    );
}

/// The `PT_INTERP` path of an ELF image, if it has one.
fn elf_interp(image: &[u8]) -> Option<String> {
    let wide = image[4] == 2;
    let n = |at: usize, len: usize| {
        (0..len).fold(0u64, |v, i| v | (image[at + i] as u64) << (8 * i)) as usize
    };
    let (phoff, phentsize, phnum) = if wide {
        (n(0x20, 8), n(0x36, 2), n(0x38, 2))
    } else {
        (n(0x1c, 4), n(0x2a, 2), n(0x2c, 2))
    };
    (0..phnum).find_map(|k| {
        let ph = phoff + k * phentsize;
        let (off, size) = if wide {
            (n(ph + 8, 8), n(ph + 32, 8))
        } else {
            (n(ph + 4, 4), n(ph + 16, 4))
        };
        (n(ph, 4) == 3).then(|| {
            String::from_utf8_lossy(&image[off..off + size])
                .trim_end_matches('\0')
                .to_string()
        })
    })
}

// A dynamic executable the GNU ld persona links names GNU ld's built-in
// interpreter for its machine unless the command line names one or
// `--no-dynamic-linker` declines it; a static one names none.
#[test]
fn the_ld_persona_names_gnu_lds_default_interpreter_in_a_dynamic_executable() {
    let dir = tempdir("default-interp");
    write_source(&dir, "x.s", ".globl _start, f\n_start: ret\nf: ret\n");
    write_source(&dir, "a.s", ".globl _start, f\n_start: ret\nf: ret\n");
    let badc_in = |args: &[&str]| {
        let out = Command::new(badc())
            .args(args)
            .current_dir(&dir)
            .output()
            .expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(out.status.success(), "{args:?}: {err}");
    };
    badc_in(&["-q", "-c", "--target=linux-x64", "x.s", "-o", "x.o"]);
    badc_in(&[
        "-q",
        "-c",
        "--target=linux-x64",
        "-m32",
        "x.s",
        "-o",
        "x32.o",
    ]);
    badc_in(&["-q", "-c", "--target=linux-aarch64", "a.s", "-o", "a.o"]);
    badc_in(&[
        "--ld", "-shared", "-soname", "libx.so", "x.o", "-o", "libx.so",
    ]);
    for (args, want) in [
        (&["-pie", "x.o"][..], Some("/lib/ld64.so.1")),
        (
            &["-m", "elf_i386", "-pie", "x32.o"],
            Some("/usr/lib/libc.so.1"),
        ),
        (&["-pie", "a.o"], Some("/lib/ld-linux-aarch64.so.1")),
        (&["-no-pie", "x.o", "libx.so"], Some("/lib/ld64.so.1")),
        (&["-no-pie", "x.o"], None),
        (&["-pie", "--no-dynamic-linker", "x.o"], None),
        (
            &[
                "-pie",
                "--no-dynamic-linker",
                "-dynamic-linker",
                "/x/ld.so",
                "x.o",
            ],
            Some("/x/ld.so"),
        ),
        (&["-shared", "x.o"], None),
    ] {
        badc_in(&[&["--ld", "-e", "_start"][..], args, &["-o", "out"]].concat());
        let image = std::fs::read(dir.join("out")).expect("read the image");
        assert_eq!(elf_interp(&image).as_deref(), want, "{args:?}");
    }
}

// An i386 PIE's PC-relative word naming an undefined weak function takes
// a relocation against the name, so it holds the distance to the function
// a library found at run time defines. The executable runs where an i386
// loader is installed.
#[cfg(target_os = "linux")]
#[test]
fn an_i386_pies_pc_relative_word_reaches_the_weak_function_found_at_run_time() {
    let Some(cc) = host_cc() else {
        eprintln!("skipping: no system C compiler");
        return;
    };
    let dir = tempdir("i386-weak-pc");
    write_source(&dir, "none.c", "int lf(void) { return 1; }\n");
    write_source(
        &dir,
        "def.c",
        "int lf(void) { return 1; }\nint wf(void) { return 7; }\n",
    );
    write_source(
        &dir,
        "main.c",
        "extern int w;\n\
         __asm__(\".data\\n.globl w\\n.weak wf\\nw: .long wf - .\\n.text\\n\");\n\
         static int sys3(int n, int a, int b, int c) {\n  int r;\n\
           __asm__ volatile(\"int $0x80\" : \"=a\"(r) : \"a\"(n), \"b\"(a), \"c\"(b), \"d\"(c) \
             : \"memory\");\n  return r;\n}\n\
         void _start(void) {\n\
           int (*p)(void) = (int (*)(void))((char *)&w + w);\n\
           char b[2] = {'0' + (p ? p() : 0), '\\n'};\n\
           sys3(4, 1, (int)b, 2);\n  sys3(1, 0, 0, 0);\n}\n",
    );
    let cflags = ["-m32", "-O1", "-ffreestanding", "-fno-stack-protector"];
    for (src, pic, obj) in [
        ("none.c", "-fPIC", "none.o"),
        ("def.c", "-fPIC", "def.o"),
        ("main.c", "-fPIE", "main.o"),
    ] {
        let built = Command::new(&cc)
            .args(cflags)
            .args(["-fno-asynchronous-unwind-tables", pic, "-c", src, "-o", obj])
            .current_dir(&dir)
            .status()
            .is_ok_and(|s| s.success());
        if !built {
            eprintln!("skipping: the system C compiler does not build for i386");
            return;
        }
    }
    let ld = |args: &[&str]| {
        run(
            Command::new(badc())
                .args(["--ld", "-m", "elf_i386"])
                .args(args)
                .current_dir(&dir),
            "link",
        )
    };
    for (obj, sub) in [("none.o", "none"), ("def.o", "def")] {
        std::fs::create_dir_all(dir.join(sub)).expect("mkdir");
        ld(&[
            "-shared",
            "-soname",
            "libone.so",
            obj,
            "-o",
            &format!("{sub}/libone.so"),
        ]);
    }
    let interp = "/lib/ld-linux.so.2";
    ld(&[
        "-pie",
        "-dynamic-linker",
        interp,
        "main.o",
        "none/libone.so",
        "-o",
        "prog",
    ]);
    let Some(loader) = [interp, "/usr/lib32/ld-linux.so.2"]
        .into_iter()
        .find(|p| Path::new(p).exists())
    else {
        eprintln!("no i386 loader: the executable is linked, not run");
        return;
    };
    let out = run(
        Command::new(loader)
            .arg("--library-path")
            .arg(dir.join("def"))
            .arg(dir.join("prog")),
        "run the executable",
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout), "7\n");
}

// An object the system compiler built references its thread-locals by
// local-exec relocations alone, with no note of badc's: a static, a global
// a badc unit reads, and a zero-filled one past a shorter `.tdata` at its own
// alignment. Each resolves in the calling thread and from the initializers
// in a new one, in a position-independent image and a placed one.
#[cfg(target_os = "linux")]
#[test]
fn a_system_compiled_object_reaches_its_thread_locals() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping a_system_compiled_object_reaches_its_thread_locals: no system C compiler"
        );
        return;
    };
    let dir = tempdir("sys-tls");
    let lib = write_source(
        &dir,
        "lib.c",
        "#include <stdint.h>\n\
         static _Thread_local int tl = 5;\n\
         _Thread_local long long shared_tl = 40;\n\
         static _Thread_local struct { char c; long long v; } __attribute__((aligned(32))) wide;\n\
         int lib_bump(int a) { tl += a; wide.v += a; return tl; }\n\
         int lib_check(void) { return ((uintptr_t)&wide & 31) != 0; }\n",
    );
    let main = write_source(
        &dir,
        "main.c",
        "#include <pthread.h>\n\
         extern _Thread_local long long shared_tl;\n\
         int lib_bump(int a);\n\
         int lib_check(void);\n\
         static _Thread_local int mine = 100;\n\
         static void *worker(void *arg) {\n\
           (void)arg;\n\
           return (void *)(long)(lib_bump(1) == 6 && shared_tl == 40 && mine == 100 && !lib_check());\n\
         }\n\
         int main(int argc, char **argv) {\n\
           (void)argv;\n\
           if (lib_bump(argc) != 6) return 1;\n\
           shared_tl += 2;\n\
           mine += 1;\n\
           pthread_t t;\n\
           void *ok = 0;\n\
           if (pthread_create(&t, 0, worker, 0) || pthread_join(t, &ok) || !ok) return 2;\n\
           if (shared_tl != 42 || mine != 101 || lib_check()) return 3;\n\
           return 0;\n\
         }\n",
    );
    let obj = dir.join("lib.o");
    run(
        Command::new(&cc)
            .args(["-O2", "-c"])
            .arg(&lib)
            .arg("-o")
            .arg(&obj),
        "build the system-compiled object",
    );
    for flags in [&["-O"][..], &["-O", "-no-pie"][..]] {
        let exe = dir.join("prog");
        run(
            Command::new(badc())
                .arg("-q")
                .args(flags)
                .arg(&main)
                .arg(&obj)
                .arg("-o")
                .arg(&exe),
            "link",
        );
        let out = Command::new(&exe).output().expect("run");
        assert_eq!(
            out.status.code(),
            Some(0),
            "{flags:?}: a thread-local reached the wrong storage"
        );
    }
}

// A system-compiled object in each thread-local model -- initial-exec, and
// the general- and local-dynamic sequences of both dialects -- reaches a badc
// unit's thread-local, another object's and its own statics, in the calling
// thread and a new one, PIE and -no-pie, its debug locations linked too. A
// dialect the compiler lacks is skipped.
#[cfg(target_os = "linux")]
#[test]
fn a_system_compiled_object_reaches_thread_locals_in_every_model() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping a_system_compiled_object_reaches_thread_locals_in_every_model: no system C compiler"
        );
        return;
    };
    let dir = tempdir("sys-tls-models");
    let lib = write_source(
        &dir,
        "lib.c",
        "extern _Thread_local int host_tl;\n\
         extern _Thread_local long long peer_tl;\n\
         static _Thread_local int mine = 3;\n\
         static _Thread_local char big[5000];\n\
         int *host_addr(void) { return &host_tl; }\n\
         int host_get(void) { return host_tl; }\n\
         long long *peer_addr(void) { return &peer_tl; }\n\
         long long peer_get(void) { return peer_tl; }\n\
         int bump(int k) { mine += k; big[4999] += (char)k; return mine + big[4999]; }\n",
    );
    let peer = write_source(&dir, "peer.c", "_Thread_local long long peer_tl = 40;\n");
    let main = write_source(
        &dir,
        "main.c",
        "#include <pthread.h>\n\
         _Thread_local int host_tl = 7;\n\
         extern _Thread_local long long peer_tl;\n\
         int *host_addr(void);\n\
         int host_get(void);\n\
         long long *peer_addr(void);\n\
         long long peer_get(void);\n\
         int bump(int k);\n\
         static int check(void) {\n\
           return host_addr() != &host_tl || host_get() != host_tl\n\
             || peer_addr() != &peer_tl || peer_get() != peer_tl;\n\
         }\n\
         static void *worker(void *arg) {\n\
           (void)arg;\n\
           return (void *)(long)(check() || host_get() != 7 || peer_get() != 40 || bump(1) != 5);\n\
         }\n\
         int main(void) {\n\
           host_tl = 11;\n\
           peer_tl = 42;\n\
           if (check() || bump(2) != 7) return 1;\n\
           pthread_t t;\n\
           void *bad = (void *)1;\n\
           if (pthread_create(&t, 0, worker, 0) || pthread_join(t, &bad) || bad) return 2;\n\
           return check() || host_get() != 11 || bump(0) != 7 ? 3 : 0;\n\
         }\n",
    );
    let peer_obj = dir.join("peer.o");
    run(
        Command::new(&cc)
            .args(["-O2", "-c"])
            .arg(&peer)
            .arg("-o")
            .arg(&peer_obj),
        "build the defining object",
    );
    let (dynamic, descriptor) = if cfg!(target_arch = "aarch64") {
        ("-mtls-dialect=trad", "-mtls-dialect=desc")
    } else {
        ("-mtls-dialect=gnu", "-mtls-dialect=gnu2")
    };
    let models: &[&[&str]] = &[
        &["-O2", "-g", "-fPIE"],
        &["-O0", "-fno-pie"],
        &["-O2", "-fPIC", "-ftls-model=initial-exec"],
        &["-O2", "-fPIC", dynamic],
        &["-O0", "-fPIC", dynamic, "-fno-plt"],
        &["-O2", "-fPIC", descriptor],
    ];
    let obj = dir.join("lib.o");
    for model in models {
        let built = Command::new(&cc)
            .args(*model)
            .arg("-c")
            .arg(&lib)
            .arg("-o")
            .arg(&obj)
            .output()
            .expect("run the system compiler");
        if !built.status.success() {
            eprintln!(
                "skipping {model:?}: {}",
                String::from_utf8_lossy(&built.stderr)
            );
            continue;
        }
        for form in [&[][..], &["-no-pie"][..]] {
            let exe = dir.join("prog");
            let out = run(
                Command::new(badc())
                    .env("BADC_LINK_STATS", "1")
                    .args(["-q", "-O", "-g"])
                    .args(form)
                    .arg(&main)
                    .arg(&obj)
                    .arg(&peer_obj)
                    .arg("-o")
                    .arg(&exe),
                "link",
            );
            let stats = String::from_utf8_lossy(&out.stderr);
            assert!(!stats.contains(" rtlib="), "{model:?}: {stats}");
            let ran = Command::new(&exe).output().expect("run");
            assert_eq!(
                ran.status.code(),
                Some(0),
                "{model:?} {form:?}: a thread-local reached the wrong storage"
            );
        }
    }
}

// A shared library's thread-locals, read from a badc unit and from a
// system-compiled object in the initial-exec model and in the general-dynamic
// and descriptor ones the link rewrites to it, in the calling thread and a
// new one, PIE and -no-pie: the loader places the library's block and fills
// the GOT slot each access reads with the variable's offset from the thread
// pointer, so every reader reaches the thread's own copy, initialized from
// the library's template. A dialect the compiler lacks is skipped.
#[cfg(target_os = "linux")]
#[test]
fn a_shared_library_thread_local_is_read_through_the_got() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping a_shared_library_thread_local_is_read_through_the_got: no system C compiler"
        );
        return;
    };
    let dir = tempdir("lib-tls");
    let lib = write_source(
        &dir,
        "tl.c",
        "_Thread_local int lib_tl = 5;\n\
         _Thread_local long long lib_wide[4] = {1, 2, 3, 4};\n\
         _Thread_local char lib_zero[100];\n\
         int *lib_addr(void) { return &lib_tl; }\n\
         long long *lib_wide_addr(void) { return lib_wide; }\n",
    );
    run(
        Command::new(&cc)
            .args(["-O2", "-shared", "-fPIC", "-o"])
            .arg(dir.join("libtl.so"))
            .arg(&lib),
        "build the shared library",
    );
    let reader = write_source(
        &dir,
        "reader.c",
        "extern _Thread_local int lib_tl;\n\
         extern _Thread_local long long lib_wide[4];\n\
         int *sys_addr(void) { return &lib_tl; }\n\
         long long sys_wide(int i) { return lib_wide[i]; }\n",
    );
    let main = write_source(
        &dir,
        "main.c",
        "#include <pthread.h>\n\
         extern _Thread_local int lib_tl;\n\
         extern _Thread_local long long lib_wide[4];\n\
         extern _Thread_local char lib_zero[100];\n\
         int *lib_addr(void);\n\
         long long *lib_wide_addr(void);\n\
         int *sys_addr(void);\n\
         long long sys_wide(int i);\n\
         static int check(int tl, long long wide) {\n\
           return &lib_tl != lib_addr() || sys_addr() != lib_addr() || lib_tl != tl\n\
             || lib_wide != lib_wide_addr() || sys_wide(3) != wide || lib_wide[3] != wide\n\
             || lib_zero[99] != 0;\n\
         }\n\
         static void *worker(void *arg) {\n\
           (void)arg;\n\
           if (check(5, 4) || lib_wide[2] != 3) return (void *)1;\n\
           lib_tl = 9;\n\
           return (void *)(long)check(9, 4);\n\
         }\n\
         int main(void) {\n\
           if (check(5, 4)) return 1;\n\
           lib_tl = 6;\n\
           lib_wide[3] = 40;\n\
           pthread_t t;\n\
           void *bad = (void *)1;\n\
           if (pthread_create(&t, 0, worker, 0) || pthread_join(t, &bad) || bad) return 2;\n\
           return check(6, 40) ? 3 : 0;\n\
         }\n",
    );
    let (dynamic, descriptor) = if cfg!(target_arch = "aarch64") {
        ("-mtls-dialect=trad", "-mtls-dialect=desc")
    } else {
        ("-mtls-dialect=gnu", "-mtls-dialect=gnu2")
    };
    let models: &[&[&str]] = &[
        &["-O2", "-fPIE"],
        &["-O2", "-fPIC", dynamic],
        &["-O0", "-fPIC", dynamic, "-fno-plt"],
        &["-O2", "-fPIC", descriptor],
    ];
    let reader_obj = dir.join("reader.o");
    for model in models {
        let built = Command::new(&cc)
            .args(*model)
            .arg("-c")
            .arg(&reader)
            .arg("-o")
            .arg(&reader_obj)
            .output()
            .expect("run the system compiler");
        if !built.status.success() {
            eprintln!(
                "skipping {model:?}: {}",
                String::from_utf8_lossy(&built.stderr)
            );
            continue;
        }
        for form in [&[][..], &["-no-pie"][..]] {
            let exe = dir.join("prog");
            run(
                Command::new(badc())
                    .args(["-q", "-O"])
                    .args(form)
                    .arg(&main)
                    .arg(&reader_obj)
                    .arg(format!("-L{}", dir.display()))
                    .arg("-ltl")
                    .arg("-o")
                    .arg(&exe),
                "link against the library",
            );
            let out = Command::new(&exe)
                .env("LD_LIBRARY_PATH", &dir)
                .output()
                .expect("run");
            assert_eq!(
                out.status.code(),
                Some(0),
                "{model:?} {form:?}: a library thread-local read wrong"
            );
        }
    }
}

/// gcc `-fno-plt` code reaches every external function through its GOT
/// slot (GOTPCRELX, x86-64 psABI B.2). The link reads an import's slot,
/// which the loader fills through `R_X86_64_GLOB_DAT`; relaxes a call, a
/// jump and a load of a function it defines to their direct forms; and
/// gives a comparison with such a function's address a slot of its own.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn fno_plt_objects_reach_functions_through_the_got() {
    let Some(cc) = host_cc() else {
        eprintln!("skipping fno_plt_objects_reach_functions_through_the_got: no system C compiler");
        return;
    };
    let dir = tempdir("fno-plt");
    let lib = write_source(
        &dir,
        "lib.c",
        "int twice(int x) { return 2 * x; }\n\
         int (*get_twice(void))(int) { return twice; }\n",
    );
    let main = write_source(
        &dir,
        "main.c",
        "#include <stdio.h>\n\
         extern int twice(int);\n\
         extern int (*get_twice(void))(int);\n\
         extern void maybe(void) __attribute__((weak));\n\
         int tail(int x) { return twice(x); }\n\
         int main(void) {\n\
           puts(\"through the GOT\");\n\
           if (maybe) maybe();\n\
           return tail(20) + twice(1) == 42 && get_twice() == twice ? 0 : 1;\n\
         }\n",
    );
    let mut objs = Vec::new();
    for src in [&lib, &main] {
        let obj = src.with_extension("o");
        run(
            Command::new(&cc)
                .args(["-O2", "-fPIE", "-fno-plt", "-U_FORTIFY_SOURCE", "-c"])
                .arg(src)
                .arg("-o")
                .arg(&obj),
            "compile with -fno-plt",
        );
        objs.push(obj);
    }
    for form in [&[][..], &["-no-pie"][..]] {
        let exe = dir.join("prog");
        run(
            Command::new(badc())
                .arg("-q")
                .args(form)
                .args(&objs)
                .arg("-o")
                .arg(&exe),
            "link the -fno-plt objects",
        );
        let ran = Command::new(&exe).output().expect("run");
        assert_eq!(
            (ran.status.code(), String::from_utf8_lossy(&ran.stdout)),
            (Some(0), "through the GOT\n".into()),
            "{form:?}"
        );
        let image = std::fs::read(&exe).expect("read the image");
        let slot = glob_dat_slot(&image, "puts").expect("a GLOB_DAT against puts");
        assert!(
            rip_indirect_call_targets(&image).contains(&slot),
            "{form:?}: no `call *disp32(%rip)` reads puts' slot at {slot:#x}"
        );
    }
}

/// gcc's medium and large PIC code models take the GOT base from the
/// program counter (R_X86_64_GOTPC32 / GOTPC64) and reach symbols from it
/// (psABI 4.4.1): GOTOFF64 for storage the image holds -- the medium
/// model's `.lbss` array among it -- GOT64 for a slot, PLTOFF64 for a
/// call entry. Each resolves against the GOT the writer places, in a
/// PIE, a fixed executable and a shared library, and a weak function
/// nothing defines is address 0 behind its guard.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn medium_and_large_pic_objects_address_from_the_got_base() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping medium_and_large_pic_objects_address_from_the_got_base: no system C compiler"
        );
        return;
    };
    let dir = tempdir("pic-code-models");
    let lib = write_source(
        &dir,
        "lib.c",
        "#include <stdio.h>\n\
         #include <string.h>\n\
         extern char **environ;\n\
         static char big[100000];\n\
         char gbig[70000] = {5};\n\
         static const char msg[] = \"from the GOT base\";\n\
         int counter = 40;\n\
         static int bump(int x) { return x + 1; }\n\
         int twice(int x) { return 2 * x; }\n\
         int (*get_twice(void))(int) { return twice; }\n\
         int run(void) {\n\
           int (*p)(const char *) = puts;\n\
           size_t (*len)(const char *) = strlen;\n\
           big[99999] = 7;\n\
           gbig[69999] = 3;\n\
           p(msg);\n\
           printf(\"%d\\n\", counter);\n\
           return bump(counter) + twice(big[99999]) + gbig[0] + gbig[69999]\n\
             + (environ != 0) + (int)len(msg);\n\
         }\n",
    );
    let main = write_source(
        &dir,
        "main.c",
        "int run(void);\n\
         int (*get_twice(void))(int);\n\
         int twice(int);\n\
         extern void maybe(void) __attribute__((weak));\n\
         int main(void) {\n\
           if (maybe) maybe();\n\
           return run() == 41 + 14 + 5 + 3 + 1 + 17 && get_twice() == twice ? 0 : 1;\n\
         }\n",
    );
    let expect = (Some(0), "from the GOT base\n40\n".to_string());
    let ran = |exe: &Path| {
        let out = Command::new(exe)
            .env("LD_LIBRARY_PATH", &dir)
            .output()
            .expect("run");
        (
            out.status.code(),
            String::from_utf8_lossy(&out.stdout).into_owned(),
        )
    };
    for model in ["-mcmodel=medium", "-mcmodel=large"] {
        for opt in ["-O0", "-O2"] {
            let mut objs = Vec::new();
            for (src, pic) in [(&lib, "-fPIC"), (&main, "-fPIE")] {
                let obj = src.with_extension("o");
                run(
                    Command::new(&cc)
                        .args([opt, pic, model, "-U_FORTIFY_SOURCE", "-c"])
                        .arg(src)
                        .arg("-o")
                        .arg(&obj),
                    "compile",
                );
                objs.push(obj);
            }
            for form in [&[][..], &["-no-pie"], &["-Wl,--emit-relocs"]] {
                let exe = dir.join("prog");
                run(
                    Command::new(badc())
                        .arg("-q")
                        .args(form)
                        .args(&objs)
                        .arg("-o")
                        .arg(&exe),
                    "link",
                );
                assert_eq!(ran(&exe), expect, "{model} {opt} {form:?}");
                if !form.contains(&"-Wl,--emit-relocs") {
                    continue;
                }
                // Each record re-emitted against the GOT base names it and
                // reproduces its field: `GOT + A - P`.
                let image = std::fs::read(&exe).expect("read the image");
                let got = elf_section_spans(&image)
                    .into_iter()
                    .find(|h| h.0 == ".got")
                    .map(|h| h.2);
                let pc = [(26, 4), (29, 8)];
                let records: Vec<_> = pc
                    .iter()
                    .flat_map(|&(rtype, width)| {
                        emitted_text_relocs(&image, rtype)
                            .into_iter()
                            .map(move |r| (r, width))
                    })
                    .collect();
                assert!(!records.is_empty(), "{model} {opt}: no GOTPC record");
                for ((at, sym, addend), width) in records {
                    assert_eq!(Some(sym), got, "{model} {opt}: GOTPC at {at:#x}");
                    let want = sym.wrapping_add_signed(addend).wrapping_sub(at);
                    assert_eq!(
                        text_field(&image, at, width),
                        Some(want & (u64::MAX >> (64 - 8 * width))),
                        "{model} {opt}: GOTPC at {at:#x}"
                    );
                }
            }
            let so = dir.join("libpic.so");
            run(
                Command::new(badc())
                    .args(["-q", "-shared", "--export-all", "--export-data"])
                    .arg(&objs[0])
                    .arg("-o")
                    .arg(&so),
                "link the shared library",
            );
            let exe = dir.join("prog-so");
            run(
                Command::new(badc())
                    .arg("-q")
                    .arg(&objs[1])
                    .arg("-L")
                    .arg(&dir)
                    .args(["-lpic", "-o"])
                    .arg(&exe),
                "link against the shared library",
            );
            assert_eq!(ran(&exe), expect, "{model} {opt} shared");
        }
    }
}

/// A linked image's `.symtab` lists every symbol its units define with the
/// binding, type and size the input gave it, each unit's locals under its
/// `STT_FILE` entry ahead of the globals `sh_info` points at, whether the
/// link compiles the unit or reads its object. Both Linux targets link on
/// every host; the image runs on a matching one.
#[test]
fn a_linked_image_lists_every_definition_in_its_symbol_table() {
    let dir = tempdir("image-symtab");
    let src = write_source(
        &dir,
        "defs.c",
        "int gdata = 5;\nstatic int sdata = 6;\nint gbss;\nstatic int sbss;\n\
         const int grodata = 7;\n__thread int gtls = 8;\nstatic __thread int stls;\n\
         int f(void) { return gdata + sdata + gbss + sbss + grodata + gtls + stls; }\n\
         static int sfun(void) { return 1; }\n\
         __attribute__((weak)) int wfun(void) { return 2; }\n\
         int main(void) { return f() + sfun() + wfun() == 29 ? 0 : 1; }\n",
    );
    for target in ["linux-x64", "linux-aarch64"] {
        let flag = format!("--target={target}");
        let obj = dir.join(format!("defs-{target}.o"));
        run(
            Command::new(badc())
                .args(["-q", "-c", &flag])
                .arg(&src)
                .arg("-o")
                .arg(&obj),
            "compile the unit",
        );
        for (input, form) in [
            (src.as_path(), "from-source"),
            (obj.as_path(), "from-object"),
        ] {
            let exe = dir.join(format!("{form}-{target}"));
            run(
                Command::new(badc())
                    .args(["-q", &flag])
                    .arg(input)
                    .arg("-o")
                    .arg(&exe),
                "link",
            );
            if target == host_linux_target() {
                assert_eq!(Command::new(&exe).status().expect("run").code(), Some(0));
            }
            let image = std::fs::read(&exe).expect("read the image");
            let sections = elf_section_spans(&image);
            let (rows, first_global) = elf_symtab(&image);
            let locals = rows.iter().take_while(|r| r.1 >> 4 == 0).count();
            assert_eq!(first_global as usize, locals, "{exe:?}: sh_info");
            assert!(
                rows[locals..].iter().all(|r| r.1 >> 4 != 0),
                "{exe:?}: a local follows a global"
            );
            let defs = rows.iter().position(|r| r.0 == "defs.c" && r.1 == 4);
            let defs = defs.unwrap_or_else(|| panic!("{exe:?}: no STT_FILE defs.c: {rows:?}"));
            // (name, binding, type, section, the `int` it holds)
            for (name, binding, kind, section, value) in [
                ("sfun", 0, 2, ".text", None),
                ("sdata", 0, 1, ".data", Some(6)),
                ("sbss", 0, 1, ".bss", None),
                ("stls", 0, 6, ".tbss", None),
                ("f", 1, 2, ".text", None),
                ("main", 1, 2, ".text", None),
                ("wfun", 2, 2, ".text", None),
                ("gdata", 1, 1, ".data", Some(5)),
                ("grodata", 1, 1, ".rodata", Some(7)),
                ("gbss", 1, 1, ".bss", None),
                ("gtls", 1, 6, ".tdata", Some(8)),
            ] {
                let at = rows.iter().position(|r| r.0 == name);
                let at = at.unwrap_or_else(|| panic!("{exe:?}: no `{name}`: {rows:?}"));
                let (_, info, addr, size, shndx) = &rows[at];
                assert_eq!(
                    (info >> 4, info & 0xf),
                    (binding, kind),
                    "{exe:?}: `{name}`"
                );
                assert!(
                    binding != 0 || at > defs,
                    "{exe:?}: `{name}` ahead of its file"
                );
                let sec = &sections[*shndx as usize];
                assert_eq!(sec.0, section, "{exe:?}: `{name}`'s section");
                assert!(
                    *size > 0 && (kind == 2 || *size == 4),
                    "{exe:?}: `{name}` size {size}"
                );
                if let Some(want) = value {
                    // A thread-local's value is its offset in the TLS segment.
                    let base = if kind == 6 { 0 } else { sec.2 };
                    let at = sec.3 + (addr - base) as usize;
                    let held = i32::from_le_bytes(image[at..at + 4].try_into().unwrap());
                    assert_eq!(held, want, "{exe:?}: `{name}`'s bytes");
                }
            }
        }
    }
}

/// A thread-local whose image is all zeros takes the `.tbss` zero fill
/// wherever it is declared: zero-initialized, ahead of an initialized one in
/// its unit, or beside another unit's initialized one, linked from sources
/// and from objects. Only the initialized `one` reaches
/// `.tdata`, the file leaves the megabyte out, and every access, a
/// cross-unit one included, finds its object. Both Linux targets link on
/// every host; the image runs on a matching one.
#[test]
fn all_zero_thread_locals_take_the_zero_fill() {
    let dir = tempdir("tls-zero-fill");
    let touch = "big[0] = 7; big[(1 << 20) - 1] = 5;";
    let zero = write_source(
        &dir,
        "zero.c",
        &format!(
            "_Thread_local char big[1 << 20] = {{0}};\n\
             int main(void) {{ {touch} return big[0] + big[(1 << 20) - 1] == 12 ? 0 : 1; }}\n"
        ),
    );
    let order = write_source(
        &dir,
        "order.c",
        &format!(
            "_Thread_local char big[1 << 20];\n_Thread_local int one = 1;\n\
             int main(void) {{ {touch} return one == 1 && big[0] == 7 ? 0 : 1; }}\n"
        ),
    );
    let a = write_source(
        &dir,
        "a.c",
        &format!(
            "_Thread_local char big[1 << 20];\nint get(void);\n\
             int main(void) {{ {touch} return get() == 6 && big[0] == 7 ? 0 : 1; }}\n"
        ),
    );
    let b = write_source(
        &dir,
        "b.c",
        "extern _Thread_local char big[];\n_Thread_local int one = 1;\n\
         int get(void) { return one + big[(1 << 20) - 1]; }\n",
    );
    for target in ["linux-x64", "linux-aarch64"] {
        let flag = format!("--target={target}");
        let mut objs = Vec::new();
        for src in [&a, &b] {
            let obj = src.with_extension(format!("{target}.o"));
            run(
                Command::new(badc())
                    .args(["-q", "-c", &flag])
                    .arg(src)
                    .arg("-o")
                    .arg(&obj),
                "compile a unit",
            );
            objs.push(obj);
        }
        let links: [(&str, Vec<&Path>); 4] = [
            ("zero", vec![&zero]),
            ("order", vec![&order]),
            ("units", vec![&a, &b]),
            ("objects", objs.iter().map(|o| o.as_path()).collect()),
        ];
        for (name, inputs) in links {
            let exe = dir.join(format!("{name}-{target}"));
            run(
                Command::new(badc())
                    .args(["-q", &flag])
                    .args(&inputs)
                    .arg("-o")
                    .arg(&exe),
                "link",
            );
            if target == host_linux_target() {
                assert_eq!(
                    Command::new(&exe).status().expect("run").code(),
                    Some(0),
                    "{target} {name}"
                );
            }
            let image = std::fs::read(&exe).expect("read the image");
            assert!(
                image.len() < 1 << 19,
                "{target} {name}: a {}-byte image",
                image.len()
            );
            let sections = elf_section_spans(&image);
            let size_of = |want: &str| sections.iter().find(|h| h.0 == want).map_or(0, |h| h.4);
            assert!(
                size_of(".tdata") < 64,
                "{target} {name}: .tdata {}",
                size_of(".tdata")
            );
            assert!(
                size_of(".tbss") >= 1 << 20,
                "{target} {name}: .tbss {}",
                size_of(".tbss")
            );
            let (rows, _) = elf_symtab(&image);
            for (sym, section) in [("big", ".tbss"), ("one", ".tdata")] {
                let Some(row) = rows.iter().find(|r| r.0 == sym) else {
                    assert_eq!((name, sym), ("zero", "one"), "{target} {name}: no `{sym}`");
                    continue;
                };
                assert_eq!(
                    sections[row.4 as usize].0, section,
                    "{target} {name}: `{sym}`"
                );
            }
        }
    }
}

/// A directory holding `uw.o`, a clang-built `frames(char *out)` that walks
/// the stack with the system unwinder and lists each frame's function, and
/// the SDK's root for `-L<sdk>/usr/lib -lSystem`; `None` without a C
/// compiler or an SDK.
#[cfg(target_os = "macos")]
fn system_unwinder_fixture(test: &str) -> Option<(TempDir, std::ffi::OsString, String)> {
    let Some(cc) = host_cc() else {
        eprintln!("skipping {test}: no system C compiler");
        return None;
    };
    let sdk = Command::new("xcrun").arg("--show-sdk-path").output();
    let Some(sdk) = sdk.ok().filter(|o| o.status.success()) else {
        eprintln!("skipping {test}: no SDK");
        return None;
    };
    let sdk = String::from_utf8_lossy(&sdk.stdout).trim().to_string();
    let dir = tempdir(test);
    write_source(
        &dir,
        "uw.c",
        "#include <dlfcn.h>\n#include <string.h>\n#include <unwind.h>\n\
         static _Unwind_Reason_Code step(struct _Unwind_Context *c, void *out) {\n\
           Dl_info info;\n\
           if (dladdr((void *)_Unwind_GetIP(c), &info) && info.dli_sname) {\n\
             strcat((char *)out, info.dli_sname);\n\
             strcat((char *)out, \" \");\n\
           }\n\
           return _URC_NO_REASON;\n\
         }\n\
         __attribute__((noinline)) int frames(char *out) {\n\
           _Unwind_Backtrace(step, out);\n\
           return (int)strlen(out);\n\
         }\n",
    );
    run(
        Command::new(&cc)
            .args(["-O1", "-c", "uw.c", "-o", "uw.o"])
            .current_dir(&dir),
        "compile the unwinding unit",
    );
    Some((dir, cc, sdk))
}

/// The system unwinder walks a badc image from a clang-built function
/// through the badc functions that called it to `main`. It reads
/// `__unwind_info`, which an input's `__compact_unwind` and the lowering's
/// own frames fill; `backtrace(3)` follows frame pointers instead.
#[cfg(target_os = "macos")]
#[test]
fn the_system_unwinder_walks_a_badc_image_to_main() {
    let test = "the_system_unwinder_walks_a_badc_image_to_main";
    let Some((dir, _, sdk)) = system_unwinder_fixture(test) else {
        return;
    };
    write_source(
        &dir,
        "mw.c",
        "#include <stdio.h>\nint frames(char *out);\n\
         int inner(char *out) { return frames(out) + 1; }\n\
         int main(void) { char out[512] = \"\"; inner(out); puts(out); return 0; }\n",
    );
    run(
        Command::new(badc())
            .args(["-q", "mw.c", "uw.o"])
            .arg(format!("-L{sdk}/usr/lib"))
            .args(["-lSystem", "-o", "mw"])
            .current_dir(&dir),
        "link the image",
    );
    let out = run(&mut Command::new(dir.join("mw")), "run the image");
    let walked = String::from_utf8_lossy(&out.stdout);
    assert!(walked.contains("frames inner main"), "walked: {walked:?}");
}

/// A function whose saves no compact encoding states -- x19 away from
/// the slot a frame encoding names -- unwinds through the FDE its
/// assembler wrote, which the image's `__eh_frame` keeps and its
/// `__unwind_info` entry names.
#[cfg(target_os = "macos")]
#[test]
fn the_system_unwinder_reads_an_input_fde() {
    let test = "the_system_unwinder_reads_an_input_fde";
    let Some((dir, cc, sdk)) = system_unwinder_fixture(test) else {
        return;
    };
    write_source(
        &dir,
        "odd.s",
        "\t.text\n\t.globl _odd\n\t.p2align 2\n_odd:\n\t.cfi_startproc\n\
         \tsub sp, sp, #48\n\t.cfi_def_cfa_offset 48\n\
         \tstp x29, x30, [sp, #32]\n\tstr x19, [sp, #8]\n\tadd x29, sp, #32\n\
         \t.cfi_def_cfa w29, 16\n\t.cfi_offset w30, -8\n\t.cfi_offset w29, -16\n\
         \t.cfi_offset w19, -40\n\
         \tmov x19, x0\n\tbl _frames\n\tmov x0, x19\n\
         \tldr x19, [sp, #8]\n\tldp x29, x30, [sp, #32]\n\tadd sp, sp, #48\n\tret\n\
         \t.cfi_endproc\n",
    );
    write_source(
        &dir,
        "om.c",
        "#include <stdio.h>\nchar *odd(char *out);\n\
         int main(void) { char out[512] = \"\"; puts(odd(out)); return 0; }\n",
    );
    run(
        Command::new(&cc)
            .args(["-c", "odd.s", "-o", "odd.o"])
            .current_dir(&dir),
        "assemble the FDE-described function",
    );
    run(
        Command::new(badc())
            .args(["-q", "om.c", "odd.o", "uw.o"])
            .arg(format!("-L{sdk}/usr/lib"))
            .args(["-lSystem", "-o", "om"])
            .current_dir(&dir),
        "link the image",
    );
    let out = run(&mut Command::new(dir.join("om")), "run the image");
    let walked = String::from_utf8_lossy(&out.stdout);
    assert!(walked.contains("frames odd main"), "walked: {walked:?}");
}

/// libunwind steps from a badc function through badc callers to an
/// assembly function that loaded x19-x28 and d8-d15, and reads there the
/// values it loaded: each badc frame between restores the callee-saved
/// registers it saved -- in a folded frame and at the bottom of a large
/// one -- from the FDE badc writes for it.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn libunwind_restores_the_callee_saved_registers_of_badc_frames() {
    let test = "libunwind_restores_the_callee_saved_registers_of_badc_frames";
    let sdk = Command::new("xcrun").arg("--show-sdk-path").output();
    let Some(sdk) = sdk.ok().filter(|o| o.status.success()) else {
        eprintln!("skipping {test}: no SDK");
        return;
    };
    let sdk = String::from_utf8_lossy(&sdk.stdout).trim().to_string();
    let dir = tempdir(test);
    write_source(
        &dir,
        "restore.c",
        r#"#include <stdint.h>
#include <stdio.h>
typedef struct { uint64_t data[67]; } unw_context_t;
typedef struct { uint64_t data[79]; } unw_cursor_t;
int unw_getcontext(unw_context_t *);
int unw_init_local(unw_cursor_t *, unw_context_t *);
int unw_step(unw_cursor_t *);
int unw_get_reg(unw_cursor_t *, int, uintptr_t *);
int unw_get_fpreg(unw_cursor_t *, int, double *);
long chain(long);
long seed(long);
extern char seed_return[];
__asm__(".text\n.p2align 2\n.globl _seed\n_seed:\n"
        "stp x29, x30, [sp, #-160]!\nmov x29, sp\n"
        "stp x19, x20, [sp, #16]\nstp x21, x22, [sp, #32]\nstp x23, x24, [sp, #48]\n"
        "stp x25, x26, [sp, #64]\nstp x27, x28, [sp, #80]\nstp d8, d9, [sp, #96]\n"
        "stp d10, d11, [sp, #112]\nstp d12, d13, [sp, #128]\nstp d14, d15, [sp, #144]\n"
        "mov x19, #0x1900\nmov x20, #0x2000\nmov x21, #0x2100\nmov x22, #0x2200\n"
        "mov x23, #0x2300\nmov x24, #0x2400\nmov x25, #0x2500\nmov x26, #0x2600\n"
        "mov x27, #0x2700\nmov x28, #0x2800\nfmov d8, #8.0\nfmov d9, #9.0\n"
        "fmov d10, #10.0\nfmov d11, #11.0\nfmov d12, #12.0\nfmov d13, #13.0\n"
        "fmov d14, #14.0\nfmov d15, #15.0\nbl _chain\n"
        ".globl _seed_return\n_seed_return:\n"
        "ldp x19, x20, [sp, #16]\nldp x21, x22, [sp, #32]\nldp x23, x24, [sp, #48]\n"
        "ldp x25, x26, [sp, #64]\nldp x27, x28, [sp, #80]\nldp d8, d9, [sp, #96]\n"
        "ldp d10, d11, [sp, #112]\nldp d12, d13, [sp, #128]\nldp d14, d15, [sp, #144]\n"
        "ldp x29, x30, [sp], #160\nret\n");
volatile long sink;
__attribute__((noinline)) long walk(long x) {
    unw_context_t c;
    unw_cursor_t cur;
    long keep[4] = {x * 3, x * 5, x ^ 9, x + 11};
    unw_getcontext(&c);
    unw_init_local(&cur, &c);
    int frames = 0, bad = 0;
    for (uintptr_t ip = 0; ip != (uintptr_t)seed_return; frames++) {
        /* 0 past the last frame with unwind information. */
        if (frames == 8 || unw_step(&cur) < 0)
            return printf("no seed frame after %d steps\n", frames), 1000;
        unw_get_reg(&cur, -1, &ip);
    }
    for (int r = 19; r <= 28; r++) {
        uintptr_t v = 0;
        unw_get_reg(&cur, r, &v);
        if (v != (uintptr_t)(r == 19 ? 0x1900 : (r - 20) * 0x100 + 0x2000))
            bad++, printf("x%d = %#lx\n", r, (unsigned long)v);
    }
    for (int d = 8; d <= 15; d++) {
        double v = 0;
        unw_get_fpreg(&cur, 64 + d, &v);
        if (v != d)
            bad++, printf("d%d = %g\n", d, v);
    }
    sink = keep[0] + keep[1] + keep[2] + keep[3];
    return bad;
}
__attribute__((noinline)) double mid(long x) {
    double a = x * 1.5, b = x * 2.5, c = x * 0.25;
    long p = x * 3, q = x * 5, r = x ^ 7, s = x + 13;
    long w = walk(x + 1);
    return a + b + c + (double)(p + q + r + s) + (double)w * 1e6;
}
__attribute__((noinline)) long chain(long x) {
    double m = mid(x * 11);
    return (long)(m / 1e6);
}
int main(void) {
    long bad = seed(3);
    puts(bad ? "FAIL" : "ok");
    return bad != 0;
}
"#,
    );
    for opt in ["-O0", "-O"] {
        run(
            Command::new(badc())
                .args(["-q", opt, "restore.c"])
                .arg(format!("-L{sdk}/usr/lib"))
                .args(["-lSystem", "-o", "restore"])
                .current_dir(&dir),
            "link the image",
        );
        let out = Command::new(dir.join("restore"))
            .output()
            .expect("run the image");
        let text = String::from_utf8_lossy(&out.stdout);
        assert!(out.status.success(), "{opt}: {text}");
    }
}

/// A C reference to an Objective-C class through an asm label links
/// against the SDK's libobjc: TAPI lists the class under `objc-classes`,
/// and the image exports `_OBJC_CLASS_$_` and `_OBJC_METACLASS_$_` names.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn an_objc_class_named_in_a_tbd_resolves_a_c_reference() {
    let test = "an_objc_class_named_in_a_tbd_resolves_a_c_reference";
    let sdk = Command::new("xcrun").arg("--show-sdk-path").output();
    let Some(sdk) = sdk.ok().filter(|o| o.status.success()) else {
        eprintln!("skipping {test}: no SDK");
        return;
    };
    let sdk = String::from_utf8_lossy(&sdk.stdout).trim().to_string();
    let dir = tempdir(test);
    write_source(
        &dir,
        "cls.c",
        r#"extern char cls __asm__("_OBJC_CLASS_$_NSObject");
extern char meta __asm__("_OBJC_METACLASS_$_NSObject");
void *objc_getClass(const char *);
void *object_getClass(void *);
int main(void) {
    void *c = objc_getClass("NSObject");
    return c == (void *)&cls && object_getClass(c) == (void *)&meta ? 0 : 1;
}
"#,
    );
    run(
        Command::new(badc())
            .args(["-q", "cls.c"])
            .arg(format!("-L{sdk}/usr/lib"))
            .args(["-lobjc", "-o", "cls"])
            .current_dir(&dir),
        "link the image",
    );
    let out = Command::new(dir.join("cls"))
        .output()
        .expect("run the image");
    assert!(out.status.success(), "{out:?}");
}

/// A C++ exception thrown in clang++-built code runs a cleanup and lands
/// in a catch-all of a badc-linked image: the personality routine and
/// the LSDA reach `__unwind_info`, the routine through its import's slot.
#[cfg(target_os = "macos")]
#[test]
fn a_cxx_exception_lands_in_a_badc_linked_image() {
    let test = "a_cxx_exception_lands_in_a_badc_linked_image";
    let cxx = std::env::var_os("CXX").unwrap_or_else(|| "c++".into());
    if !Command::new(&cxx)
        .arg("--version")
        .output()
        .is_ok_and(|o| o.status.success())
    {
        eprintln!("skipping {test}: no system C++ compiler");
        return;
    }
    let Some((dir, _, sdk)) = system_unwinder_fixture(test) else {
        return;
    };
    write_source(
        &dir,
        "eh.cpp",
        "#include <cstdio>\n\
         struct Guard { ~Guard() { std::puts(\"cleanup\"); } };\n\
         void thrower(int x) { if (x) throw 7; }\n\
         extern \"C\" int catches(int x) {\n\
           try { Guard g; thrower(x); } catch (...) { std::puts(\"caught\"); return 1; }\n\
           return 0;\n\
         }\n",
    );
    write_source(
        &dir,
        "em.c",
        "#include <stdio.h>\nint catches(int);\n\
         int main(void) { printf(\"%d\\n\", catches(1)); return 0; }\n",
    );
    run(
        Command::new(&cxx)
            .args(["-O1", "-c", "eh.cpp", "-o", "eh.o"])
            .current_dir(&dir),
        "compile the throwing unit",
    );
    run(
        Command::new(badc())
            .args(["-q", "em.c", "eh.o"])
            .arg(format!("-L{sdk}/usr/lib"))
            .args(["-lc++", "-lSystem", "-o", "em"])
            .current_dir(&dir),
        "link the image",
    );
    let out = run(&mut Command::new(dir.join("em")), "run the image");
    assert_eq!(String::from_utf8_lossy(&out.stdout), "cleanup\ncaught\n1\n");
}

/// Within a PE image a function import has one address, its thunk: a pointer a
/// static initializer holds equals the one code takes.
#[cfg(windows)]
#[test]
fn a_static_pointer_to_an_import_is_the_address_code_takes() {
    let dir = tempdir("pe-import-identity");
    write_source(
        &dir,
        "id.c",
        "#include <stdio.h>\n\
         #include <stdlib.h>\n\
         typedef int (*put_t)(const char *);\n\
         put_t fp = puts;\n\
         static put_t const table[] = { atoi, puts };\n\
         struct ops { int tag; put_t put; };\n\
         static const struct ops ops = { 7, puts };\n\
         static put_t const *second = &table[1];\n\
         int main(void) {\n\
           put_t volatile q = puts;\n\
           put_t volatile a = atoi;\n\
           return (fp == q) | (table[1] == q) << 1 | (table[0] == a) << 2 |\n\
                  (ops.put == q) << 3 | (*second == q) << 4;\n\
         }\n",
    );
    for opt in ["-O0", "-O"] {
        run(
            Command::new(badc())
                .args(["-q", opt, "id.c", "-o", "id.exe"])
                .current_dir(&dir),
            "build the image",
        );
        let out = Command::new(dir.join("id.exe"))
            .output()
            .expect("run the image");
        assert_eq!(out.status.code(), Some(31), "{opt}: {out:?}");
    }
}

/// A static initializer naming an imported object or function, writable or
/// `const`, with or without an offset, holds the address dyld binds: the
/// one code takes at run time (C99 6.5.9p6). Compiled by badc, and compiled
/// by the system compiler and linked by badc.
#[cfg(target_os = "macos")]
#[test]
fn a_static_pointer_to_an_import_holds_the_symbol() {
    let test = "a_static_pointer_to_an_import_holds_the_symbol";
    let Some(cc) = host_cc() else {
        eprintln!("skipping {test}: no system C compiler");
        return;
    };
    let sdk = Command::new("xcrun").arg("--show-sdk-path").output();
    let Some(sdk) = sdk.ok().filter(|o| o.status.success()) else {
        eprintln!("skipping {test}: no SDK");
        return;
    };
    let sdk = String::from_utf8_lossy(&sdk.stdout).trim().to_string();
    let dir = tempdir(test);
    write_source(
        &dir,
        "imp.c",
        "#include <stdio.h>\n\
         extern FILE *__stderrp;\n\
         extern const char *const sys_signame[];\n\
         FILE **p = &__stderrp;\n\
         int (*fp)(const char *) = puts;\n\
         int (*const cfp)(const char *) = puts;\n\
         const char *const *sp = &sys_signame[1];\n\
         int main(void) {\n\
           int (*volatile q)(const char *) = puts;\n\
           fprintf(*p, \"through the pointer %s\\n\", *sp);\n\
           return (p == &__stderrp) | (fp == q) << 1 | (cfp == q) << 2 |\n\
                  (sp == &sys_signame[1]) << 3;\n\
         }\n",
    );
    run(
        Command::new(&cc)
            .args(["-c", "imp.c", "-o", "imp_cc.o"])
            .current_dir(&dir),
        "compile with the system compiler",
    );
    for (inputs, image) in [
        (&["imp.c"][..], "imp_badc"),
        (&["imp_cc.o"][..], "imp_link"),
    ] {
        run(
            Command::new(badc())
                .arg("-q")
                .args(inputs)
                .arg(format!("-L{sdk}/usr/lib"))
                .args(["-lSystem", "-o", image])
                .current_dir(&dir),
            "link the image",
        );
        let out = Command::new(dir.join(image))
            .output()
            .expect("run the image");
        assert_eq!(out.status.code(), Some(15), "{image}: {out:?}");
        assert_eq!(
            String::from_utf8_lossy(&out.stderr),
            "through the pointer hup\n",
            "{image}"
        );
    }
}

/// The loader publishes its link map through the executable's `DT_DEBUG`,
/// so gdb lists the C library a badc executable runs with and, through
/// that library's thread debugging, reads its thread-locals.
#[cfg(target_os = "linux")]
#[test]
fn gdb_finds_the_c_library_and_the_thread_locals() {
    let dir = tempdir("gdb-link-map");
    let src = write_source(
        &dir,
        "t.c",
        "__thread int tv = 5;\nstatic __thread int stv;\n\
         int main(void) { stv = 3; return tv + stv - 8; }\n",
    );
    let exe = dir.join("t");
    run(
        Command::new(badc())
            .args(["-q", "-g"])
            .arg(&src)
            .arg("-o")
            .arg(&exe),
        "build the program",
    );
    // A container may refuse the personality call that turns address
    // randomization off; the run does not need it.
    let Ok(out) = Command::new("gdb")
        .args(["-nx", "-batch", "-ex", "set disable-randomization off"])
        .args(["-ex", "break 3", "-ex", "run"])
        .args(["-ex", "info sharedlibrary", "-ex", "print tv"])
        .arg(&exe)
        .output()
    else {
        eprintln!("skipping gdb_finds_the_c_library_and_the_thread_locals: no gdb");
        return;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let err = String::from_utf8_lossy(&out.stderr);
    if err.contains("ptrace:") {
        eprintln!("skipping gdb_finds_the_c_library_and_the_thread_locals: {err}");
        return;
    }
    assert!(
        text.contains("libc.so"),
        "no libc in the link map: {text}{err}"
    );
    assert!(text.contains("$1 = 5"), "{text}{err}");
}

/// gcc's DWARF 5 names each unit's files in `.debug_line_str`
/// (`DW_FORM_line_strp`), and at -O2 describes ranges and locations in
/// `.debug_rnglists` and `.debug_loclists`. The link carries every
/// `.debug_*` section, folds the string ones by content and rebases each
/// reference, so every unit's line table names its own sources beside a
/// badc unit's DWARF 4, and gdb reads the image.
#[cfg(target_os = "linux")]
#[test]
fn dwarf5_sections_survive_the_link() {
    let Some(cc) = host_cc() else {
        eprintln!("skipping dwarf5_sections_survive_the_link: no system C compiler");
        return;
    };
    let dir = tempdir("dwarf5-sections");
    let one = write_source(
        &dir,
        "one.c",
        "int counter = 41;\n\
         static int sum(const int *p, int n)\n\
         { int s = 0; for (int i = 0; i < n; i++) s += p[i] * i; return s; }\n\
         int one(int x) { int a[8]; for (int i = 0; i < 8; i++) a[i] = x + i;\n\
           return sum(a, x & 7); }\n",
    );
    let two = write_source(
        &dir,
        "two.c",
        "int one(int);\nint three(void);\nextern int counter;\n\
         int main(void) {\n\
           counter = one(counter) + three();\n\
           return counter > 0 ? 0 : 1;\n\
         }\n",
    );
    let three = write_source(&dir, "three.c", "int three(void) { return 3; }\n");
    let mut objs = Vec::new();
    for (src, opt) in [(&one, "-O2"), (&two, "-O0")] {
        let obj = src.with_extension("o");
        let built = Command::new(&cc)
            .args(["-g", "-gdwarf-5", opt, "-c"])
            .arg(src)
            .arg("-o")
            .arg(&obj)
            .output()
            .expect("run the system compiler");
        if !built.status.success() {
            eprintln!("skipping dwarf5_sections_survive_the_link: no -gdwarf-5");
            return;
        }
        objs.push(obj);
    }
    let badc_obj = dir.join("three.o");
    run(
        Command::new(badc())
            .args(["-q", "-g", "-c"])
            .arg(&three)
            .arg("-o")
            .arg(&badc_obj),
        "compile the badc unit",
    );
    objs.push(badc_obj);
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .args(["-q", "-g"])
            .args(&objs)
            .arg("-o")
            .arg(&exe),
        "link",
    );
    assert_eq!(Command::new(&exe).status().expect("run").code(), Some(0));
    let image = std::fs::read(&exe).expect("read the image");
    let names: Vec<String> = elf_section_spans(&image).into_iter().map(|h| h.0).collect();
    for want in [".debug_line_str", ".debug_rnglists", ".debug_loclists"] {
        assert!(names.iter().any(|n| n == want), "no {want} in {names:?}");
    }
    let files = dwarf5_line_file_names(&image);
    for want in ["one.c", "two.c"] {
        assert!(
            (files.iter()).any(|f| Path::new(f).file_name().is_some_and(|n| n == want)),
            "no line table names {want}: {files:?}"
        );
    }
    let Ok(out) = Command::new("gdb")
        .args(["-nx", "-batch", "-ex", "info line two.c:5"])
        .args(["-ex", "print 'one.c'::counter", "-ex", "info scope sum"])
        .arg(&exe)
        .output()
    else {
        return;
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(!err.contains("Dwarf Error"), "{err}");
    assert!(text.contains("two.c\" starts at address"), "{text}");
    assert!(text.contains("$1 = 41"), "{text}");
    assert!(text.contains("Symbol s is"), "{text}");
    // two.c only declares `counter`; gdb resolves the declaration through
    // the ELF symbol, in a session where no lookup has reached one.c's.
    let out = Command::new("gdb")
        .args(["-nx", "-batch", "-ex", "print 'two.c'::counter"])
        .arg(&exe)
        .output()
        .expect("run gdb");
    let text = String::from_utf8_lossy(&out.stdout);
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(text.contains("$1 = 41"), "{text}{err}");
}

/// The file names the DWARF 5 line tables in `.debug_line` give through
/// `.debug_line_str`, in order. Version 4 tables name theirs inline.
#[cfg(target_os = "linux")]
fn dwarf5_line_file_names(image: &[u8]) -> Vec<String> {
    let headers = elf_section_spans(image);
    let section = |name: &str| {
        let h = headers.iter().find(|h| h.0 == name)?;
        Some(&image[h.3..h.3 + h.4])
    };
    let (Some(line), Some(strs)) = (section(".debug_line"), section(".debug_line_str")) else {
        return Vec::new();
    };
    let cstr = |b: &[u8], at: usize| {
        let s = &b[at..];
        String::from_utf8_lossy(&s[..s.iter().position(|&c| c == 0).unwrap()]).into_owned()
    };
    let uleb = |b: &[u8], at: &mut usize| {
        let (mut v, mut shift) = (0u64, 0);
        loop {
            let byte = b[*at];
            *at += 1;
            v |= u64::from(byte & 0x7f) << shift;
            shift += 7;
            if byte & 0x80 == 0 {
                return v;
            }
        }
    };
    let mut names = Vec::new();
    let mut unit = 0;
    while unit + 4 <= line.len() {
        let len = u32::from_le_bytes(line[unit..unit + 4].try_into().unwrap()) as usize;
        let b = &line[unit + 4..unit + 4 + len];
        unit += 4 + len;
        if u16::from_le_bytes([b[0], b[1]]) != 5 {
            continue;
        }
        let mut at = 14 + b[13] as usize - 1;
        // Directories, then files: an entry format, a count, the entries.
        for table in 0..2 {
            let formats: Vec<(u64, u64)> = (0..b[at])
                .map({
                    at += 1;
                    |_| (uleb(b, &mut at), uleb(b, &mut at))
                })
                .collect();
            for _ in 0..uleb(b, &mut at) {
                for &(content, form) in &formats {
                    let path = match form {
                        0x1f | 0x0e => {
                            let off = u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
                            at += 4;
                            (form == 0x1f).then(|| cstr(strs, off as usize))
                        }
                        0x08 => {
                            let s = cstr(b, at);
                            at += s.len() + 1;
                            Some(s)
                        }
                        0x0f => {
                            uleb(b, &mut at);
                            None
                        }
                        0x0b | 0x05 | 0x06 | 0x07 | 0x1e => {
                            at += match form {
                                0x0b => 1,
                                0x05 => 2,
                                0x06 => 4,
                                0x07 => 8,
                                _ => 16,
                            };
                            None
                        }
                        other => panic!("line table entry form {other:#x}"),
                    };
                    if table == 1 && content == 1 {
                        names.extend(path);
                    }
                }
            }
        }
    }
    names
}

/// GNU ld reads an input object without a `.note.GNU-stack` as a request for
/// an executable stack. A badc object carries a non-executable one, so the
/// system linker gives the program a readable, writable stack and no warning.
#[cfg(target_os = "linux")]
#[test]
fn the_system_linker_gives_a_badc_object_a_non_executable_stack() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping the_system_linker_gives_a_badc_object_a_non_executable_stack: \
             no system C compiler"
        );
        return;
    };
    let dir = tempdir("gnu-stack");
    let src = write_source(&dir, "main.c", "int main(void) { return 7; }\n");
    let obj = dir.join("main.o");
    run(
        Command::new(badc()).arg("-c").arg(&src).arg("-o").arg(&obj),
        "compile main.c",
    );
    let exe = dir.join("prog");
    let out = run(
        Command::new(&cc).arg(&obj).arg("-o").arg(&exe),
        "link with the system compiler",
    );
    let warnings = String::from_utf8_lossy(&out.stderr);
    assert!(!warnings.contains("executable stack"), "{warnings}");
    let image = std::fs::read(&exe).expect("read the image");
    const PF_W: u32 = 2;
    const PF_R: u32 = 4;
    assert_eq!(gnu_stack_flags(&image), Some(PF_R | PF_W));
    let ran = Command::new(&exe).output().expect("run");
    assert_eq!(ran.status.code(), Some(7));
}

/// `p_flags` of an ELF64 image's `PT_GNU_STACK`.
fn gnu_stack_flags(image: &[u8]) -> Option<u32> {
    const PT_GNU_STACK: u32 = 0x6474_e551;
    let rd16 = |o: usize| u16::from_le_bytes([image[o], image[o + 1]]) as usize;
    let rd32 = |o: usize| u32::from_le_bytes(image[o..o + 4].try_into().unwrap());
    let phoff = u64::from_le_bytes(image[0x20..0x28].try_into().unwrap()) as usize;
    (0..rd16(0x38))
        .map(|i| phoff + i * rd16(0x36))
        .find(|&ph| rd32(ph) == PT_GNU_STACK)
        .map(|ph| rd32(ph + 4))
}

/// `r_offset` of the image's `R_X86_64_GLOB_DAT` against `name`.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn glob_dat_slot(image: &[u8], name: &str) -> Option<u64> {
    let rd32 = |o: usize| u32::from_le_bytes(image[o..o + 4].try_into().unwrap());
    let rd64 = |o: usize| u64::from_le_bytes(image[o..o + 8].try_into().unwrap());
    let headers = elf_section_spans(image);
    let (_, _, _, rela_off, rela_size, dynsym) = *headers.iter().find(|h| h.1 == 4)?;
    let (_, _, _, sym_off, _, dynstr) = headers[dynsym as usize];
    let str_off = headers[dynstr as usize].3;
    (rela_off..rela_off + rela_size).step_by(24).find_map(|r| {
        let info = rd64(r + 8);
        let st_name = rd32(sym_off + (info >> 32) as usize * 24) as usize;
        let at = str_off + st_name;
        let end = at + image[at..].iter().position(|&b| b == 0)?;
        (info & 0xffff_ffff == 6 && &image[at..end] == name.as_bytes()).then(|| rd64(r))
    })
}

/// Each `.rela.text` record of `rtype` in an `--emit-relocs` image as
/// `(r_offset, S, A)`, `S` the value of the symbol it names.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn emitted_text_relocs(image: &[u8], rtype: u32) -> Vec<(u64, u64, i64)> {
    let rd64 = |o: usize| u64::from_le_bytes(image[o..o + 8].try_into().unwrap());
    let headers = elf_section_spans(image);
    let Some(&(_, _, _, off, size, symtab)) = headers.iter().find(|h| h.0 == ".rela.text") else {
        return Vec::new();
    };
    let sym_off = headers[symtab as usize].3;
    (off..off + size)
        .step_by(24)
        .filter(|&r| rd64(r + 8) & 0xffff_ffff == rtype as u64)
        .map(|r| {
            let sym = (rd64(r + 8) >> 32) as usize;
            (rd64(r), rd64(sym_off + sym * 24 + 8), rd64(r + 16) as i64)
        })
        .collect()
}

/// The `width`-byte little-endian field at virtual address `at` in `.text`.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn text_field(image: &[u8], at: u64, width: usize) -> Option<u64> {
    let (_, _, addr, off, size, _) = elf_section_spans(image)
        .into_iter()
        .find(|h| h.0 == ".text")?;
    let i = off + usize::try_from(at.checked_sub(addr)?).ok()?;
    let bytes = image
        .get(i..i + width)
        .filter(|_| i + width <= off + size)?;
    let mut word = [0u8; 8];
    word[..width].copy_from_slice(bytes);
    Some(u64::from_le_bytes(word))
}

/// Where each `call *disp32(%rip)` in `.text` reads its target.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
fn rip_indirect_call_targets(image: &[u8]) -> Vec<u64> {
    let headers = elf_section_spans(image);
    let Some(&(_, _, addr, off, size, _)) = headers.iter().find(|h| h.0 == ".text") else {
        return Vec::new();
    };
    let text = &image[off..off + size];
    (0..text.len().saturating_sub(5))
        .filter(|&i| text[i] == 0xff && text[i + 1] == 0x15)
        .map(|i| {
            let disp = i32::from_le_bytes(text[i + 2..i + 6].try_into().unwrap());
            (addr + i as u64 + 6).wrapping_add_signed(disp as i64)
        })
        .collect()
}

/// Section headers of an ELF64 image as
/// `(name, sh_type, sh_addr, sh_offset, sh_size, sh_link)`.
fn elf_section_spans(bytes: &[u8]) -> Vec<(String, u32, u64, usize, usize, u32)> {
    let rd16 = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize;
    let rd32 = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let rd64 = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let (e_shoff, e_shentsize) = (rd64(0x28) as usize, rd16(0x3a));
    let str_off = rd64(e_shoff + rd16(0x3e) * e_shentsize + 0x18) as usize;
    (0..rd16(0x3c))
        .map(|i| {
            let sh = e_shoff + i * e_shentsize;
            let n = str_off + rd32(sh) as usize;
            let end = bytes[n..].iter().position(|&b| b == 0).unwrap() + n;
            (
                String::from_utf8_lossy(&bytes[n..end]).into_owned(),
                rd32(sh + 4),
                rd64(sh + 0x10),
                rd64(sh + 0x18) as usize,
                rd64(sh + 0x20) as usize,
                rd32(sh + 0x28),
            )
        })
        .collect()
}

// A `long double` crosses the system compiler boundary both ways as the
// platform passes it. System V AMD64 3.2.3 gives it and an aggregate of one,
// or of overlapping ones, the X87 + X87UP classes, in memory as an argument,
// fixed or variadic, and in st(0) as a return value; a larger aggregate, or
// one whose x87 eightbyte is shared, is MEMORY both ways. AAPCS64 passes and returns binary128 in a
// whole vector register, fixed or variadic, and an aggregate of up to four
// as an HFA. `pass1` returns its operand's bytes, so a value binary64
// cannot hold comes back exactly. Linux only: elsewhere `long double` is
// `double`.
#[cfg(target_os = "linux")]
#[test]
fn long_double_calls_cross_the_system_compiler_boundary() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping long_double_calls_cross_the_system_compiler_boundary: no system C compiler"
        );
        return;
    };
    let common = "#include <stdarg.h>\n\
        #include <stdio.h>\n\
        #include <stdlib.h>\n\
        #include <string.h>\n\
        typedef long double ld;\n\
        struct ld1 { ld x; };\n\
        struct ld2 { ld x, y; };\n\
        struct ld4 { ld a, b, c, d; };\n\
        struct ldi { ld x; int i; };\n\
        union ldu { ld x; double d; };\n\
        union ldu2 { ld a; ld b; };\n\
        struct lds { union { ld a; ld b; } u; };\n\
        union ldm { ld x; long long l; };\n\
        static ld ident(ld v) { return v; }\n\
        static ld mix(int a, ld b, double c, ld d, int e) { return a + b * 2 + c * 4 + d * 8 + e * 16; }\n\
        static ld past(double d0, double d1, double d2, double d3, double d4, double d5,\n\
          double d6, double d7, double d8, ld x, int i0, int i1, int i2, int i3, int i4,\n\
          int i5, int i6, ld y)\n\
        { return d0 + d8 + x * 10 + i0 + i6 * 100 + y * 1000 + d7 + i5; }\n\
        static struct ld1 mk1(ld v) { struct ld1 s = { v }; return s; }\n\
        static ld take1(struct ld1 s, int k) { return s.x * k; }\n\
        static struct ld1 pass1(struct ld1 s) { return s; }\n\
        static struct ld2 mk2(ld a, ld b) { struct ld2 s = { a, b }; return s; }\n\
        static struct ld4 flip4(struct ld4 s, ld k)\n\
        { struct ld4 r = { s.d * k, s.c, s.b, s.a }; return r; }\n\
        static struct ldi mki(struct ldi s, union ldu u) { s.x += u.x; s.i *= 2; return s; }\n\
        static union ldu mku(ld v) { union ldu u; u.x = v; return u; }\n\
        static union ldu2 mku2(ld v) { union ldu2 u; u.a = v; return u; }\n\
        static ld takeu2(union ldu2 u, int k) { return u.b * k; }\n\
        static union ldu2 passu2(union ldu2 u) { return u; }\n\
        static struct lds mks(ld v, int k) { struct lds s; s.u.a = v * k; return s; }\n\
        static union ldm addm(union ldm m, int k) { m.x += k; return m; }\n\
        static ld vsum(int n, ...)\n\
        { va_list ap; ld s = 0; va_start(ap, n);\n\
          for (int i = 0; i < n; i++) s += va_arg(ap, ld);\n\
          va_end(ap); return s; }\n\
        static ld vmix(int n, ld first, ...)\n\
        { va_list ap; ld s = first; va_start(ap, first);\n\
          for (int i = 0; i < n; i++) { s += va_arg(ap, int); s += va_arg(ap, ld);\n\
            s += va_arg(ap, double); }\n\
          va_end(ap); return s; }\n\
        struct fns { ld (*ident)(ld); ld (*mix)(int, ld, double, ld, int);\n\
          ld (*past)(double, double, double, double, double, double, double, double, double,\n\
            ld, int, int, int, int, int, int, int, ld);\n\
          struct ld1 (*mk1)(ld); ld (*take1)(struct ld1, int); struct ld1 (*pass1)(struct ld1);\n\
          struct ld2 (*mk2)(ld, ld); struct ld4 (*flip4)(struct ld4, ld);\n\
          struct ldi (*mki)(struct ldi, union ldu);\n\
          union ldu (*mku)(ld); ld (*vsum)(int, ...); ld (*vmix)(int, ld, ...);\n\
          union ldu2 (*mku2)(ld); ld (*takeu2)(union ldu2, int); union ldu2 (*passu2)(union ldu2);\n\
          struct lds (*mks)(ld, int); union ldm (*addm)(union ldm, int); };\n\
        static int drive(const struct fns *f, int base)\n\
        { struct ld1 s = { 1.25L };\n\
          struct ld1 fine = { 1.0L + 0x1p-60L };\n\
          char buf[32];\n\
          if (f->ident(2.5L) != 2.5L || f->ident(0.5) != 0.5L) return base + 1;\n\
          if (f->mix(1, 2.0L, 3.0, 4.0L, 5) != 129.0L) return base + 2;\n\
          if (f->past(1, 2, 3, 4, 5, 6, 7, 8, 9, 0.5L, 1, 0, 0, 0, 0, 2, 3, 0.25L) != 576.0L)\n\
            return base + 3;\n\
          if (f->mk1(6.5L).x != 6.5L) return base + 4;\n\
          if (f->take1(s, 4) != 5.0L) return base + 5;\n\
          if (f->pass1(fine).x != fine.x) return base + 6;\n\
          struct ld2 p = f->mk2(1.5L, -2.0L);\n\
          if (p.x != 1.5L || p.y != -2.0L) return base + 7;\n\
          struct ldi q = { 1.5L, 3 };\n\
          union ldu u = f->mku(0.25L);\n\
          q = f->mki(q, u);\n\
          if (q.x != 1.75L || q.i != 6) return base + 12;\n\
          struct ld4 in4 = { 1.0L, 2.0L, 3.0L, 4.0L };\n\
          struct ld4 r4 = f->flip4(in4, 0.5L);\n\
          if (r4.a != 2.0L || r4.b != 3.0L || r4.c != 2.0L || r4.d != 1.0L) return base + 14;\n\
          if (f->vsum(3, 1.0L, 2.0L, 0.5L) != 3.5L) return base + 8;\n\
          if (f->vsum(9, 1.0L, 1.0L, 1.0L, 1.0L, 1.0L, 1.0L, 1.0L, 1.0L, 1.0L) != 9.0L)\n\
            return base + 9;\n\
          if (f->vmix(2, 0.5L, 1, 2.0L, 3.0, 4, 5.0L, 6.0) != 21.5L) return base + 10;\n\
          snprintf(buf, sizeof buf, \"%.2Lf %d %.1Lf\", f->ident(2.5L), 7, 0.25L);\n\
          if (strcmp(buf, \"2.50 7 0.2\") != 0) return base + 11;\n\
          if (strtold(\"2.75\", 0) != 2.75L) return base + 13;\n\
          union ldu2 u2 = f->mku2(0.75L);\n\
          if (u2.b != 0.75L) return base + 15;\n\
          if (f->takeu2(u2, 4) != 3.0L) return base + 16;\n\
          union ldu2 w; w.a = fine.x;\n\
          if (f->passu2(w).b != fine.x) return base + 17;\n\
          if (f->mks(1.25L, 3).u.b != 3.75L) return base + 18;\n\
          union ldm m; m.x = 0.5L;\n\
          if (f->addm(m, 2).x != 2.5L) return base + 19;\n\
          return 0; }\n";
    drive_across_the_system_compiler(
        &cc,
        "long-double-interop",
        common,
        "ident, mix, past, mk1, take1, pass1, mk2, flip4, mki, mku, vsum, vmix, mku2, takeu2, \
         passu2, mks, addm",
    );
}

// Unions and structs of floating-point or short-vector members cross the
// system compiler boundary both ways as the platform passes them. AAPCS64
// gives a union as many homogeneous-aggregate elements as its largest member
// and a struct the sum of its members', so `union { double a, b; }` is one
// `double` and a union of two vectors one vector register, and padding makes
// no homogeneous aggregate; System V AMD64 classes the same shapes by
// eightbyte.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn homogeneous_aggregates_cross_the_system_compiler_boundary() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping homogeneous_aggregates_cross_the_system_compiler_boundary: no system C compiler"
        );
        return;
    };
    let common = "typedef float v4f __attribute__((vector_size(16)));\n\
        typedef int v4i __attribute__((vector_size(16)));\n\
        typedef float v2f __attribute__((vector_size(8)));\n\
        union u1 { double a; double b; };\n\
        union f2 { float f[2]; struct { float x, y; } p; };\n\
        union f3 { float f[3]; struct { float x, y; } p; };\n\
        union d3 { double d[3]; struct { double a, b; } s; };\n\
        union fd { float f; double d; };\n\
        struct nest { double x; union { double y; double z[1]; } u; double w; };\n\
        struct arr { union { float a; float b; } u[3]; };\n\
        struct pad { float a; float b __attribute__((aligned(8))); };\n\
        union vv { v4f v; v4f w; };\n\
        struct vs { v4f a; v4i b; };\n\
        struct v3 { v2f a, b, c; };\n\
        static double take_u1(union u1 u, double x) { return u.b * 10 + x; }\n\
        static double take_f2(union f2 u, float x) { return u.p.x * 100 + u.f[1] * 10 + x; }\n\
        static double take_f3(union f3 u, double x)\n\
        { return u.f[0] * 1000 + u.p.y * 100 + u.f[2] * 10 + x; }\n\
        static double take_d3(double w, union d3 u, double x)\n\
        { return w * 1000 + u.s.a * 100 + u.s.b * 10 + u.d[2] + x; }\n\
        static double take_fd(union fd u, double x) { return u.d * 10 + x; }\n\
        static double take_nest(struct nest s, double x)\n\
        { return s.x * 1000 + s.u.z[0] * 100 + s.w * 10 + x; }\n\
        static double take_arr(struct arr s, float x)\n\
        { return s.u[0].b * 100 + s.u[1].a * 10 + s.u[2].b + x; }\n\
        static double take_pad(struct pad s, double x) { return s.a * 10 + s.b + x; }\n\
        static double take_vv(union vv u, double x) { return u.w[0] * 100 + u.v[3] * 10 + x; }\n\
        static double take_vs(struct vs s, double x) { return s.a[3] * 100 + s.b[1] * 10 + x; }\n\
        static double take_v3(struct v3 s, double x) { return s.a[0] * 100 + s.b[1] * 10 + s.c[0] + x; }\n\
        static union vv make_vv(float a, float b) { union vv u; u.v = (v4f){ a, 0, 0, b }; return u; }\n\
        static struct vs make_vs(float a, int b) { struct vs s; s.a = (v4f){ a, 0, 0, a }; s.b = (v4i){ b, b, b, b };\n\
          return s; }\n\
        static struct v3 make_v3(float a, float b, float c)\n\
        { struct v3 s; s.a = (v2f){ a, 0 }; s.b = (v2f){ 0, b }; s.c = (v2f){ c, 0 }; return s; }\n\
        static union u1 make_u1(double v) { union u1 u; u.a = v; return u; }\n\
        static union f2 make_f2(float a, float b) { union f2 u; u.p.x = a; u.f[1] = b; return u; }\n\
        static union f3 make_f3(float a, float b, float c)\n\
        { union f3 u; u.f[0] = a; u.p.y = b; u.f[2] = c; return u; }\n\
        static union d3 make_d3(double a, double b, double c)\n\
        { union d3 u; u.s.a = a; u.s.b = b; u.d[2] = c; return u; }\n\
        static union fd make_fd(double v) { union fd u; u.d = v; return u; }\n\
        static struct nest make_nest(double a, double b, double c)\n\
        { struct nest s; s.x = a; s.u.y = b; s.w = c; return s; }\n\
        static struct arr make_arr(float a, float b, float c)\n\
        { struct arr s; s.u[0].a = a; s.u[1].b = b; s.u[2].a = c; return s; }\n\
        static struct pad make_pad(float a, float b) { struct pad s; s.a = a; s.b = b; return s; }\n\
        struct fns { double (*take_u1)(union u1, double); double (*take_f2)(union f2, float);\n\
          double (*take_f3)(union f3, double); double (*take_d3)(double, union d3, double);\n\
          double (*take_fd)(union fd, double); double (*take_nest)(struct nest, double);\n\
          double (*take_arr)(struct arr, float); double (*take_pad)(struct pad, double);\n\
          union u1 (*make_u1)(double); union f2 (*make_f2)(float, float);\n\
          union f3 (*make_f3)(float, float, float); union d3 (*make_d3)(double, double, double);\n\
          union fd (*make_fd)(double); struct nest (*make_nest)(double, double, double);\n\
          struct arr (*make_arr)(float, float, float); struct pad (*make_pad)(float, float);\n\
          double (*take_vv)(union vv, double); double (*take_vs)(struct vs, double);\n\
          double (*take_v3)(struct v3, double); union vv (*make_vv)(float, float);\n\
          struct vs (*make_vs)(float, int); struct v3 (*make_v3)(float, float, float); };\n\
        static int drive(const struct fns *f, int base)\n\
        { union u1 u1 = { 4.0 };\n\
          union f2 f2 = { { 1, 2 } };\n\
          union f3 f3 = { { 1, 2, 3 } };\n\
          union d3 d3 = { { 1, 2, 3 } };\n\
          union fd fd;\n\
          struct nest n = { 1, { 2 }, 3 };\n\
          struct arr a = { { { 1 }, { 2 }, { 3 } } };\n\
          struct pad p = { 1, 2 };\n\
          fd.d = 0.5;\n\
          if (f->take_u1(u1, 0.5) != 40.5) return base + 1;\n\
          if (f->take_f2(f2, 0.5f) != 120.5) return base + 2;\n\
          if (f->take_f3(f3, 0.5) != 1230.5) return base + 3;\n\
          if (f->take_d3(4, d3, 0.5) != 4123.5) return base + 4;\n\
          if (f->take_fd(fd, 0.25) != 5.25) return base + 5;\n\
          if (f->take_nest(n, 0.5) != 1230.5) return base + 6;\n\
          if (f->take_arr(a, 0.5f) != 123.5) return base + 7;\n\
          if (f->take_pad(p, 0.5) != 12.5) return base + 8;\n\
          if (f->make_u1(2.5).a != 2.5) return base + 9;\n\
          f2 = f->make_f2(1, 2);\n\
          if (f2.f[0] != 1 || f2.p.y != 2) return base + 10;\n\
          f3 = f->make_f3(1, 2, 3);\n\
          if (f3.p.x != 1 || f3.f[1] != 2 || f3.f[2] != 3) return base + 11;\n\
          d3 = f->make_d3(1, 2, 3);\n\
          if (d3.d[0] != 1 || d3.d[1] != 2 || d3.d[2] != 3) return base + 12;\n\
          if (f->make_fd(0.75).d != 0.75) return base + 13;\n\
          n = f->make_nest(1, 2, 3);\n\
          if (n.x != 1 || n.u.z[0] != 2 || n.w != 3) return base + 14;\n\
          a = f->make_arr(1, 2, 3);\n\
          if (a.u[0].b != 1 || a.u[1].a != 2 || a.u[2].b != 3) return base + 15;\n\
          p = f->make_pad(1, 2);\n\
          if (p.a != 1 || p.b != 2) return base + 16;\n\
          union vv vv; vv.v = (v4f){ 3, 0, 0, 4 };\n\
          struct vs vs; vs.a = (v4f){ 0, 0, 0, 3 }; vs.b = (v4i){ 4, 4, 4, 4 };\n\
          struct v3 v3; v3.a = (v2f){ 1, 0 }; v3.b = (v2f){ 0, 2 }; v3.c = (v2f){ 3, 0 };\n\
          if (f->take_vv(vv, 0.5) != 340.5) return base + 17;\n\
          if (f->take_vs(vs, 0.5) != 340.5) return base + 18;\n\
          if (f->take_v3(v3, 0.5) != 123.5) return base + 19;\n\
          vv = f->make_vv(1.5f, 2.5f);\n\
          if (vv.w[0] != 1.5f || vv.v[3] != 2.5f) return base + 20;\n\
          vs = f->make_vs(1.5f, 7);\n\
          if (vs.a[3] != 1.5f || vs.b[2] != 7) return base + 21;\n\
          v3 = f->make_v3(1, 2, 3);\n\
          if (v3.a[0] != 1 || v3.b[1] != 2 || v3.c[0] != 3) return base + 22;\n\
          return 0; }\n";
    drive_across_the_system_compiler(
        &cc,
        "hfa-union-interop",
        common,
        "take_u1, take_f2, take_f3, take_d3, take_fd, take_nest, take_arr, take_pad, \
         make_u1, make_f2, make_f3, make_d3, make_fd, make_nest, make_arr, make_pad, \
         take_vv, take_vs, take_v3, make_vv, make_vs, make_v3",
    );
}

// An eightbyte an unnamed bit-field covers is INTEGER (System V AMD64
// 3.2.3): `struct { int :32; int :32; double d; }` passes the
// first eightbyte in rdi, `d` in xmm0 and the next integer in rsi, and
// `struct { float a; int :8; float b; }` an INTEGER and an SSE eightbyte.
// clang gives an unnamed bit-field no class, a recorded divergence: against
// clang on x86_64 System V the integers after the aggregate arrive one
// register over, which the expected sums state, a clang callee reading them
// one register early and a badc callee one late. Every other pairing agrees.
const UNNAMED_BIT_FIELD_COMMON: &str = "typedef long long ll;\n\
    struct s1 { int :32; int :32; double d; };\n\
    struct s2 { float a; int :8; float b; };\n\
    #if defined(__x86_64__) && defined(__clang__) && !defined(_WIN32)\n\
    #define CLANG_X64 1\n\
    #else\n\
    #define CLANG_X64 0\n\
    #endif\n\
    static int clang_x64(void) { return CLANG_X64; }\n\
    static ll take1(struct s1 s, ll n1, ll n2, ll n3, ll n4, ll n5, ll n6)\n\
    { (void)n1; (void)n6; return (s.d == 1.5) * 100000 + n2 * 1000 + n3 * 100 + n4 * 10 + n5; }\n\
    static ll take2(struct s2 s, ll n1, ll n2, ll n3, ll n4, ll n5, ll n6)\n\
    { (void)n1; (void)n6;\n\
      return (s.a == 1.5f && s.b == 2.5f) * 100000 + n2 * 1000 + n3 * 100 + n4 * 10 + n5; }\n\
    struct fns { int (*clang_x64)(void); ll (*take1)(struct s1, ll, ll, ll, ll, ll, ll);\n\
      ll (*take2)(struct s2, ll, ll, ll, ll, ll, ll); };\n\
    static int drive(const struct fns *f, int base)\n\
    { struct s1 x = { .d = 1.5 }; struct s2 y = { .a = 1.5f, .b = 2.5f };\n\
      ll want = f->clang_x64() ? 1234 : CLANG_X64 ? 3456 : 2345;\n\
      ll floats = f->clang_x64() || CLANG_X64 ? 0 : 100000;\n\
      if (f->take1(x, 1, 2, 3, 4, 5, 6) != 100000 + want) return base + 1;\n\
      if (f->take2(y, 1, 2, 3, 4, 5, 6) != floats + want) return base + 2;\n\
      return 0; }\n";

#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn unnamed_bit_field_eightbytes_cross_the_system_compiler_boundary() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping unnamed_bit_field_eightbytes_cross_the_system_compiler_boundary: \
             no system C compiler"
        );
        return;
    };
    drive_across_the_system_compiler(
        &cc,
        "unnamed-bitfield-interop",
        UNNAMED_BIT_FIELD_COMMON,
        "clang_x64, take1, take2",
    );
}

#[cfg(windows)]
#[test]
fn unnamed_bit_field_eightbytes_cross_the_windows_compiler_boundary() {
    let Some(cc) = windows_cc() else {
        eprintln!(
            "skipping unnamed_bit_field_eightbytes_cross_the_windows_compiler_boundary: \
             no platform C compiler"
        );
        return;
    };
    drive_across_the_windows_compiler(
        &cc,
        "win-unnamed-bitfield-interop",
        UNNAMED_BIT_FIELD_COMMON,
        "clang_x64, take1, take2",
    );
}

// A floating-point vector of one element has no System V AMD64 class and
// passes in memory, bare or as a member, under badc and gcc. clang passes the
// `float` one in a general-purpose register and returns the bare `double` one
// in xmm0, a recorded divergence: against clang on x86_64 only the `double`
// vector's argument and struct cross. AAPCS64 passes the structs holding the
// `float` vector in general-purpose registers and the `double` vector in d0
// under either compiler; the bare `float` vector, which gcc and clang place
// apart there, crosses against gcc on x86_64 and against clang on AArch64,
// past the general registers and as a variadic argument too there. A clang
// beside a gcc system compiler is driven as well.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn single_fp_vectors_cross_the_system_compiler_boundary() {
    let ccs = host_cc_and_clang();
    if ccs.is_empty() {
        eprintln!(
            "skipping single_fp_vectors_cross_the_system_compiler_boundary: no system C compiler"
        );
        return;
    }
    let common = "#include <stdarg.h>\n\
        typedef long long ll;\n\
        typedef float v1f __attribute__((vector_size(4)));\n\
        typedef double v1d __attribute__((vector_size(8)));\n\
        struct d1 { v1d v; };\n\
        struct f1 { v1f v; };\n\
        struct ff { v1f v; float f; };\n\
        struct fd { v1f v; double d; };\n\
        #if defined(__x86_64__) && defined(__GNUC__) && !defined(__clang__)\n\
        #define GCC_X64 1\n\
        #else\n\
        #define GCC_X64 0\n\
        #endif\n\
        #if defined(__x86_64__) && defined(__clang__)\n\
        #define CLANG_X64 1\n\
        #else\n\
        #define CLANG_X64 0\n\
        #endif\n\
        #if defined(__aarch64__) && defined(__clang__)\n\
        #define CLANG_A64 1\n\
        #else\n\
        #define CLANG_A64 0\n\
        #endif\n\
        static int gcc_x64(void) { return GCC_X64; }\n\
        static int clang_x64(void) { return CLANG_X64; }\n\
        static int clang_a64(void) { return CLANG_A64; }\n\
        static ll take_d1(ll k, struct d1 s, double x, ll n)\n\
        { return k * 1000 + (ll)(s.v[0] * 100 + x * 10) + n; }\n\
        static ll take_v1d(ll k, v1d v, double x, ll n)\n\
        { return k * 1000 + (ll)(v[0] * 100 + x * 10) + n; }\n\
        static struct d1 make_d1(double x) { struct d1 r = { { x } }; return r; }\n\
        static ll take_f1(ll k, struct f1 s, double x, ll n)\n\
        { return k * 1000 + (ll)(s.v[0] * 100 + x * 10) + n; }\n\
        static ll take_ff(ll k, struct ff s, double x, ll n)\n\
        { return k * 10000 + (ll)(s.v[0] * 100 + s.f * 1000 + x * 10) + n; }\n\
        static ll take_fd(struct fd s, ll n) { return (ll)(s.v[0] * 100 + s.d * 10) + n; }\n\
        static struct f1 make_f1(float x) { struct f1 r = { { x } }; return r; }\n\
        static struct ff make_ff(float x, float y) { struct ff r = { { x }, y }; return r; }\n\
        static struct fd make_fd(float x, double y) { struct fd r = { { x }, y }; return r; }\n\
        static ll take_v1f(ll k, v1f v, double x, ll n)\n\
        { return k * 1000 + (ll)(v[0] * 100 + x * 10) + n; }\n\
        static v1f make_v1f(float x) { v1f r = { x }; return r; }\n\
        static v1d make_v1d(double x) { v1d r = { x }; return r; }\n\
        static ll take_sv(ll a0, ll a1, ll a2, ll a3, ll a4, ll a5, ll a6, ll a7, v1f v, int j,\n\
          v1f w, char c)\n\
        { return (ll)(v[0] * 100 + w[0] * 10) + j * 1000 + c + a0 + a7; }\n\
        static ll va_v1f(int n, ...)\n\
        { va_list ap; va_start(ap, n); v1f v = va_arg(ap, v1f); int j = va_arg(ap, int);\n\
          va_end(ap); return (ll)(v[0] * 100) + j * 10 + n; }\n\
        struct fns { int (*gcc_x64)(void); int (*clang_x64)(void); int (*clang_a64)(void);\n\
          ll (*take_d1)(ll, struct d1, double, ll); ll (*take_v1d)(ll, v1d, double, ll);\n\
          struct d1 (*make_d1)(double); ll (*take_f1)(ll, struct f1, double, ll);\n\
          ll (*take_ff)(ll, struct ff, double, ll); ll (*take_fd)(struct fd, ll);\n\
          struct f1 (*make_f1)(float); struct ff (*make_ff)(float, float);\n\
          struct fd (*make_fd)(float, double); ll (*take_v1f)(ll, v1f, double, ll);\n\
          v1f (*make_v1f)(float); v1d (*make_v1d)(double);\n\
          ll (*take_sv)(ll, ll, ll, ll, ll, ll, ll, ll, v1f, int, v1f, char);\n\
          ll (*va_v1f)(int, ...); };\n\
        static int drive(const struct fns *f, int base)\n\
        { int gcc = f->gcc_x64() || GCC_X64, clang = f->clang_x64() || CLANG_X64;\n\
          int a64 = f->clang_a64() || CLANG_A64;\n\
          struct d1 d = { { 1.5 } }; v1d vd = { 1.5 }; v1f vf = { 1.5f };\n\
          struct f1 s = { { 1.5f } }; struct ff t = { { 1.5f }, 3.0f };\n\
          struct fd u = { { 1.5f }, 4.5 }; struct ff rt; struct fd ru;\n\
          if (f->take_d1(9, d, 2.5, 7) != 9182) return base + 1;\n\
          if (f->take_v1d(9, vd, 2.5, 7) != 9182) return base + 2;\n\
          if (f->make_d1(2.5).v[0] != 2.5) return base + 3;\n\
          if (clang) return 0;\n\
          if (f->take_f1(9, s, 2.5, 7) != 9182) return base + 4;\n\
          if (f->take_ff(9, t, 2.5, 7) != 93182) return base + 5;\n\
          if (f->take_fd(u, 7) != 202) return base + 6;\n\
          if (f->make_f1(2.5f).v[0] != 2.5f) return base + 7;\n\
          rt = f->make_ff(2.5f, 3.5f);\n\
          if (rt.v[0] != 2.5f || rt.f != 3.5f) return base + 8;\n\
          ru = f->make_fd(2.5f, 4.5);\n\
          if (ru.v[0] != 2.5f || ru.d != 4.5) return base + 9;\n\
          if (!gcc && !a64) return 0;\n\
          if (f->take_v1f(9, vf, 2.5, 7) != 9182) return base + 10;\n\
          if (f->make_v1f(2.5f)[0] != 2.5f) return base + 11;\n\
          if (f->make_v1d(2.5)[0] != 2.5) return base + 12;\n\
          if (!a64) return 0;\n\
          if (f->take_sv(1, 0, 0, 0, 0, 0, 0, 2, vf, 3, vf, 4) != 3172) return base + 13;\n\
          if (f->va_v1f(5, vf, 6) != 215) return base + 14;\n\
          return 0; }\n";
    for (k, cc) in ccs.iter().enumerate() {
        drive_across_the_system_compiler(
            cc,
            ["single-fp-vector-interop", "single-fp-vector-interop-clang"][k],
            common,
            "gcc_x64, clang_x64, clang_a64, take_d1, take_v1d, make_d1, take_f1, take_ff, \
             take_fd, make_f1, make_ff, make_fd, take_v1f, make_v1f, make_v1d, take_sv, va_v1f",
        );
    }
}

// An integer vector narrower than 8 bytes crosses an AArch64 call in the
// clang-compiled layout, both ways: passed as a 32-bit integer and returned
// in v0, one element in the low bytes, several widened to equal lanes of d0. gcc
// returns it in w0 instead, a recorded divergence, so only a clang peer is
// driven.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn narrow_integer_vectors_cross_the_system_compiler_boundary() {
    let ccs = host_cc_and_clang();
    if ccs.is_empty() {
        eprintln!(
            "skipping narrow_integer_vectors_cross_the_system_compiler_boundary: no system C \
             compiler"
        );
        return;
    }
    let common = "typedef int v1i __attribute__((vector_size(4)));\n\
        typedef short v1s __attribute__((vector_size(2)));\n\
        typedef signed char v1c __attribute__((vector_size(1)));\n\
        typedef short v2s __attribute__((vector_size(4)));\n\
        typedef signed char v4c __attribute__((vector_size(4)));\n\
        typedef signed char v2c __attribute__((vector_size(2)));\n\
        #if defined(__aarch64__) && defined(__clang__)\n\
        #define CLANG_A64 1\n\
        #else\n\
        #define CLANG_A64 0\n\
        #endif\n\
        static int clang_a64(void) { return CLANG_A64; }\n\
        static v1i make_1i(int a) { v1i r = { a }; return r; }\n\
        static v1s make_1s(int a) { v1s r = { (short)a }; return r; }\n\
        static v1c make_1c(int a) { v1c r = { (signed char)a }; return r; }\n\
        static v2s make_2s(int a, int b) { v2s r = { (short)a, (short)b }; return r; }\n\
        static v4c make_4c(int a, int b, int c, int d)\n\
        { v4c r = { (signed char)a, (signed char)b, (signed char)c, (signed char)d }; return r; }\n\
        static v2c make_2c(int a, int b) { v2c r = { (signed char)a, (signed char)b }; return r; }\n\
        static int take_4c(int k, v4c v, int j) { return k * 100000 + v[0] * 1000 + v[3] * 10 + j; }\n\
        static int take_2s(v2s v, v1s w, v1c c) { return v[0] * 10000 + v[1] * 100 + w[0] * 10 + c[0]; }\n\
        struct fns { int (*clang_a64)(void); v1i (*make_1i)(int); v1s (*make_1s)(int);\n\
          v1c (*make_1c)(int); v2s (*make_2s)(int, int); v4c (*make_4c)(int, int, int, int);\n\
          v2c (*make_2c)(int, int); int (*take_4c)(int, v4c, int); int (*take_2s)(v2s, v1s, v1c); };\n\
        static int drive(const struct fns *f, int base)\n\
        { if (!f->clang_a64() && !CLANG_A64) return 0;\n\
          v2s s = f->make_2s(-2, 30000); v4c c = f->make_4c(1, -2, 3, 100);\n\
          v2c d = f->make_2c(-5, 7); v4c e = { 4, 5, 6, 7 };\n\
          v2s t = { 3, -4 }; v1s w = { 5 }; v1c x = { -6 };\n\
          if (f->make_1i(-7)[0] != -7) return base + 1;\n\
          if (f->make_1s(-300)[0] != -300) return base + 2;\n\
          if (f->make_1c(-9)[0] != -9) return base + 3;\n\
          if (s[0] != -2 || s[1] != 30000) return base + 4;\n\
          if (c[0] != 1 || c[1] != -2 || c[2] != 3 || c[3] != 100) return base + 5;\n\
          if (d[0] != -5 || d[1] != 7) return base + 6;\n\
          if (f->take_4c(2, e, 9) != 204079) return base + 7;\n\
          if (f->take_2s(t, w, x) != 29644) return base + 8;\n\
          return 0; }\n";
    for (k, cc) in ccs.iter().enumerate() {
        drive_across_the_system_compiler(
            cc,
            [
                "narrow-int-vector-interop",
                "narrow-int-vector-interop-clang",
            ][k],
            common,
            "clang_a64, make_1i, make_1s, make_1c, make_2s, make_4c, make_2c, take_4c, take_2s",
        );
    }
}

// Aggregates whose eightbytes merge several fields or none cross the system
// compiler boundary both ways. System V AMD64 3.2.3 gives an eightbyte no
// field overlaps no register, a union's 16-byte vector beside a double or
// another vector one whole xmm register, and a packed aggregate with a
// misaligned member memory; each call checks the argument after the
// aggregate as well.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn eightbyte_classes_cross_the_system_compiler_boundary() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping eightbyte_classes_cross_the_system_compiler_boundary: no system C compiler"
        );
        return;
    };
    let common = "typedef float v4f __attribute__((vector_size(16)));\n\
        struct __attribute__((aligned(16))) a1 { double d; };\n\
        struct __attribute__((aligned(16))) a2 { int a; };\n\
        union a3 { double d; __attribute__((aligned(16))) char c; };\n\
        union a4 { struct __attribute__((aligned(16))) { double d; } s; double e; };\n\
        union a5 { v4f v; double d; };\n\
        union a6 { v4f v; v4f w; };\n\
        struct __attribute__((packed)) a7 { char c; int x; };\n\
        #pragma pack(push, 1)\n\
        struct a8 { short a; int b; };\n\
        #pragma pack(pop)\n\
        static long take_a1(struct a1 t, long n, double x)\n\
        { return (long)(t.d * 100) + n * 10 + (long)x; }\n\
        static long take_a2(struct a2 t, long n, double x) { return t.a * 100 + n * 10 + (long)x; }\n\
        static long take_a3(union a3 t, long n, double x)\n\
        { return (long)(t.d * 100) + n * 10 + (long)x; }\n\
        static long take_a4(union a4 t, long n, double x)\n\
        { return (long)(t.e * 100) + n * 10 + (long)x; }\n\
        static long take_a5(union a5 t, long n, double x)\n\
        { return (long)(t.v[0] * 1000 + t.v[3] * 100) + n * 10 + (long)x; }\n\
        static long take_a6(long n, union a6 t, double x)\n\
        { return (long)(t.w[1] * 1000 + t.v[2] * 100) + n * 10 + (long)x; }\n\
        static long take_a7(struct a7 t, long n, double x) { return t.c * 100 + t.x * 10 + n + (long)x; }\n\
        static long take_a8(long n, struct a8 t, double x) { return t.a * 100 + t.b * 10 + n + (long)x; }\n\
        static struct a7 make_a7(char c, int x) { struct a7 r; r.c = c; r.x = x; return r; }\n\
        static struct a8 make_a8(short a, int b) { struct a8 r; r.a = a; r.b = b; return r; }\n\
        static struct a1 make_a1(double v) { struct a1 r = { v }; return r; }\n\
        static struct a2 make_a2(int v) { struct a2 r = { v }; return r; }\n\
        static union a3 make_a3(double v) { union a3 r; r.d = v; return r; }\n\
        static union a4 make_a4(double v) { union a4 r; r.s.d = v; return r; }\n\
        static union a5 make_a5(float a, float b) { union a5 r; r.v = (v4f){ a, 0, 0, b }; return r; }\n\
        static union a6 make_a6(float a, float b) { union a6 r; r.v = (v4f){ 0, a, b, 0 }; return r; }\n\
        struct fns {\n\
          long (*take_a1)(struct a1, long, double); long (*take_a2)(struct a2, long, double);\n\
          long (*take_a3)(union a3, long, double); long (*take_a4)(union a4, long, double);\n\
          long (*take_a5)(union a5, long, double); long (*take_a6)(long, union a6, double);\n\
          struct a1 (*make_a1)(double); struct a2 (*make_a2)(int); union a3 (*make_a3)(double);\n\
          union a4 (*make_a4)(double); union a5 (*make_a5)(float, float);\n\
          union a6 (*make_a6)(float, float);\n\
          long (*take_a7)(struct a7, long, double); long (*take_a8)(long, struct a8, double);\n\
          struct a7 (*make_a7)(char, int); struct a8 (*make_a8)(short, int); };\n\
        static int drive(const struct fns *f, int base)\n\
        { struct a1 t1 = { 3 };\n\
          struct a2 t2 = { 3 };\n\
          union a3 t3; union a4 t4; union a5 t5; union a6 t6;\n\
          t3.d = 3; t4.e = 3; t5.v = (v4f){ 3, 0, 0, 4 }; t6.v = (v4f){ 0, 3, 4, 0 };\n\
          if (f->take_a1(t1, 4, 5.5) != 345) return base + 1;\n\
          if (f->take_a2(t2, 4, 5.5) != 345) return base + 2;\n\
          if (f->take_a3(t3, 4, 5.5) != 345) return base + 3;\n\
          if (f->take_a4(t4, 4, 5.5) != 345) return base + 4;\n\
          if (f->take_a5(t5, 5, 6.5) != 3456) return base + 5;\n\
          if (f->take_a6(5, t6, 6.5) != 3456) return base + 6;\n\
          if (f->make_a1(2.5).d != 2.5) return base + 7;\n\
          if (f->make_a2(7).a != 7) return base + 8;\n\
          if (f->make_a3(2.5).d != 2.5) return base + 9;\n\
          if (f->make_a4(2.5).e != 2.5) return base + 10;\n\
          t5 = f->make_a5(1.5f, 2.5f);\n\
          if (t5.v[0] != 1.5f || t5.v[3] != 2.5f) return base + 11;\n\
          t6 = f->make_a6(1.5f, 2.5f);\n\
          if (t6.w[1] != 1.5f || t6.w[2] != 2.5f) return base + 12;\n\
          struct a7 t7; struct a8 t8;\n\
          t7.c = 3; t7.x = 4; t8.a = 3; t8.b = 4;\n\
          if (f->take_a7(t7, 5, 6.5) != 351) return base + 13;\n\
          if (f->take_a8(5, t8, 6.5) != 351) return base + 14;\n\
          t7 = f->make_a7(7, 70000);\n\
          if (t7.c != 7 || t7.x != 70000) return base + 15;\n\
          t8 = f->make_a8(8, 80000);\n\
          if (t8.a != 8 || t8.b != 80000) return base + 16;\n\
          return 0; }\n";
    drive_across_the_system_compiler(
        &cc,
        "eightbyte-interop",
        common,
        "take_a1, take_a2, take_a3, take_a4, take_a5, take_a6, \
         make_a1, make_a2, make_a3, make_a4, make_a5, make_a6, \
         take_a7, take_a8, make_a7, make_a8",
    );
}

// Arguments past the registers cross the system compiler boundary both ways at
// the offsets the platform puts them: Apple arm64 packs a named stack argument
// at its own size and alignment, a homogeneous floating-point aggregate too,
// while other composites take multiples of 8 and a variadic tail 8-byte slots
// from the next multiple of 8; AAPCS64 and System V AMD64 give every one 8. An
// old-style definition takes its arguments promoted, and a callee that inlines
// a multi-block function reads its own where they arrive. Each side checks the
// other's result against its own copy of the callee.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn stack_arguments_cross_the_system_compiler_boundary() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping stack_arguments_cross_the_system_compiler_boundary: no system C compiler"
        );
        return;
    };
    let common = "#include <stdarg.h>\n\
        typedef long L;\n\
        typedef double D;\n\
        struct c3 { char c[3]; };\n\
        struct c12 { char c[12]; };\n\
        struct f2 { float a, b; };\n\
        struct f3 { float a, b, c; };\n\
        struct d1 { double a; };\n\
        struct s2 { short a; };\n\
        static L scalars(L a0, L a1, L a2, L a3, L a4, L a5, L a6, L a7, char c, short s,\n\
          int i, char c2, L l, unsigned char uc, _Bool b, unsigned short us, float f)\n\
        { return a7 + c + s * 3 + i * 5 + c2 * 7 + l * 11 + uc * 13 + b * 17 + us * 19\n\
            + (L)(f * 2); }\n\
        static L agg3(L a0, L a1, L a2, L a3, L a4, L a5, L a6, L a7, struct c3 x, char y)\n\
        { return a0 + x.c[0] + x.c[1] * 3 + x.c[2] * 5 + y * 7; }\n\
        static L agg12(L a0, L a1, L a2, L a3, L a4, L a5, L a6, L a7, char y, struct c12 x,\n\
          char z)\n\
        { return a1 + y + x.c[0] * 3 + x.c[11] * 5 + z * 7; }\n\
        static L agg_s2(L a0, L a1, L a2, L a3, L a4, L a5, L a6, L a7, char y, struct s2 x,\n\
          char z)\n\
        { return a2 + y + x.a * 3 + z * 5; }\n\
        static D hfa(D d0, D d1, D d2, D d3, D d4, D d5, D d6, D d7, float f, struct f2 h,\n\
          float g, struct f3 t, struct d1 dd, float k)\n\
        { return d7 + f + h.a * 3 + h.b * 5 + g * 7 + t.a * 11 + t.c * 13 + dd.a * 17\n\
            + k * 19; }\n\
        static D fps(D d0, D d1, D d2, D d3, D d4, D d5, D d6, D d7, float f, D d, float g,\n\
          float h)\n\
        { return d0 + f + d * 3 + g * 5 + h * 7; }\n\
        static L mixed(L a0, L a1, L a2, L a3, L a4, L a5, L a6, L a7, D d0, D d1, D d2, D d3,\n\
          D d4, D d5, D d6, D d7, float f, char c, D d, short s, int i)\n\
        { return a3 + (L)(f * 2) + c * 3 + (L)(d * 5) + s * 7 + i * 11; }\n\
        static L vnamed(L a0, L a1, L a2, L a3, L a4, L a5, L a6, L a7, char c, short s,\n\
          int n, ...)\n\
        { va_list ap; L r = a4 + c + s * 3; va_start(ap, n);\n\
          for (int i = 0; i < n; i++) r += va_arg(ap, L) * (5 + i);\n\
          r += (L)(va_arg(ap, D) * 2); va_end(ap); return r; }\n\
        static L vint(L a0, L a1, L a2, L a3, L a4, L a5, L a6, L a7, int n, ...)\n\
        { va_list ap; L r = a1; va_start(ap, n);\n\
          for (int i = 0; i < n; i++) r += va_arg(ap, L) * (5 + i);\n\
          r += (L)(va_arg(ap, D) * 2); va_end(ap); return r; }\n\
        static L kr(a0, a1, a2, a3, a4, a5, a6, a7, d0, d1, d2, d3, d4, d5, d6, d7, c, s, f,\n\
          uc)\n\
          L a0, a1, a2, a3, a4, a5, a6, a7; D d0, d1, d2, d3, d4, d5, d6, d7; char c; short s;\n\
          float f; unsigned char uc;\n\
        { return a5 + (L)d6 + c + s * 3 + (L)(f * 4) + uc * 5; }\n\
        static int pick(int c, int x, int y) { if (c) return x * 3; return y - 1; }\n\
        static L inl(L a0, L a1, L a2, L a3, L a4, L a5, L a6, L a7, char c, short s, int i)\n\
        { return a6 + pick(c > 0, s, i) * 5 + c; }\n\
        struct fns {\n\
          L (*scalars)(L, L, L, L, L, L, L, L, char, short, int, char, L, unsigned char,\n\
            _Bool, unsigned short, float);\n\
          L (*agg3)(L, L, L, L, L, L, L, L, struct c3, char);\n\
          L (*agg12)(L, L, L, L, L, L, L, L, char, struct c12, char);\n\
          L (*agg_s2)(L, L, L, L, L, L, L, L, char, struct s2, char);\n\
          D (*hfa)(D, D, D, D, D, D, D, D, float, struct f2, float, struct f3, struct d1,\n\
            float);\n\
          D (*fps)(D, D, D, D, D, D, D, D, float, D, float, float);\n\
          L (*mixed)(L, L, L, L, L, L, L, L, D, D, D, D, D, D, D, D, float, char, D, short,\n\
            int);\n\
          L (*vnamed)(L, L, L, L, L, L, L, L, char, short, int, ...);\n\
          L (*kr)(L, L, L, L, L, L, L, L, D, D, D, D, D, D, D, D, int, int, D, int);\n\
          L (*inl)(L, L, L, L, L, L, L, L, char, short, int);\n\
          L (*vint)(L, L, L, L, L, L, L, L, int, ...); };\n\
        static int drive(const struct fns *f, int base)\n\
        { struct c3 x3 = { { 1, -2, 3 } };\n\
          struct c12 x12 = { { 4, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, -6 } };\n\
          struct s2 xs = { -300 };\n\
          struct f2 h = { 2.5f, -3.5f };\n\
          struct f3 t = { 4.5f, 0.5f, -5.5f };\n\
          struct d1 dd = { 6.25 };\n\
          if (f->scalars(0, 1, 2, 3, 4, 5, 6, 7, 'a', -300, 70000, -5, 1234567890123L, 200, 1,\n\
                60000, 1.5f)\n\
              != scalars(0, 1, 2, 3, 4, 5, 6, 7, 'a', -300, 70000, -5, 1234567890123L, 200, 1,\n\
                60000, 1.5f)) return base + 1;\n\
          if (f->agg3(8, 1, 2, 3, 4, 5, 6, 7, x3, 'y') != agg3(8, 1, 2, 3, 4, 5, 6, 7, x3, 'y'))\n\
            return base + 2;\n\
          if (f->agg12(0, 9, 2, 3, 4, 5, 6, 7, -7, x12, 'z')\n\
              != agg12(0, 9, 2, 3, 4, 5, 6, 7, -7, x12, 'z')) return base + 3;\n\
          if (f->agg_s2(0, 1, 10, 3, 4, 5, 6, 7, 'q', xs, -9)\n\
              != agg_s2(0, 1, 10, 3, 4, 5, 6, 7, 'q', xs, -9)) return base + 4;\n\
          if (f->hfa(0, 1, 2, 3, 4, 5, 6, 7.5, 0.75f, h, -1.25f, t, dd, 2.0f)\n\
              != hfa(0, 1, 2, 3, 4, 5, 6, 7.5, 0.75f, h, -1.25f, t, dd, 2.0f)) return base + 5;\n\
          if (f->fps(0.5, 1, 2, 3, 4, 5, 6, 7, 1.25f, -2.5, 3.75f, -4.5f)\n\
              != fps(0.5, 1, 2, 3, 4, 5, 6, 7, 1.25f, -2.5, 3.75f, -4.5f)) return base + 6;\n\
          if (f->mixed(0, 1, 2, 11, 4, 5, 6, 7, 0, 1, 2, 3, 4, 5, 6, 7, 2.5f, -3, 4.5, -700,\n\
                123456)\n\
              != mixed(0, 1, 2, 11, 4, 5, 6, 7, 0, 1, 2, 3, 4, 5, 6, 7, 2.5f, -3, 4.5, -700,\n\
                123456)) return base + 7;\n\
          if (f->vnamed(0, 1, 2, 3, 12, 5, 6, 7, 'c', -2, 2, 30L, 40L, 2.5)\n\
              != vnamed(0, 1, 2, 3, 12, 5, 6, 7, 'c', -2, 2, 30L, 40L, 2.5)) return base + 8;\n\
          if (f->kr(0L, 1L, 2L, 3L, 4L, 13L, 6L, 7L, 0., 1., 2., 3., 4., 5., 6.5, 7., 'k', -300,\n\
                2.25f, 250)\n\
              != kr(0L, 1L, 2L, 3L, 4L, 13L, 6L, 7L, 0., 1., 2., 3., 4., 5., 6.5, 7., 'k', -300,\n\
                2.25f, 250)) return base + 9;\n\
          if (f->inl(0, 1, 2, 3, 4, 5, 16, 7, 'x', -300, 70000)\n\
              != inl(0, 1, 2, 3, 4, 5, 16, 7, 'x', -300, 70000)) return base + 10;\n\
          if (f->vint(0, 9, 2, 3, 4, 5, 6, 7, 2, 30L, 40L, 2.5)\n\
              != vint(0, 9, 2, 3, 4, 5, 6, 7, 2, 30L, 40L, 2.5)) return base + 11;\n\
          return 0; }\n";
    drive_across_the_system_compiler(
        &cc,
        "stack-args-interop",
        common,
        "scalars, agg3, agg12, agg_s2, hfa, fps, mixed, vnamed, kr, inl, vint",
    );
}

// A parameter of 32 bits or less is read in the low word, across the system
// compiler boundary both ways: each side calls the other's callees through
// 64-bit parameter types, an upper half set, then through their own types
// with arguments its 64-bit arithmetic narrowed, a variadic `int` among them.
// An `int` a select or a branch tests is tested in its low word.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn low_word_arguments_cross_the_system_compiler_boundary() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping low_word_arguments_cross_the_system_compiler_boundary: no system C compiler"
        );
        return;
    };
    let common = "#include <stdarg.h>\n\
        typedef unsigned long long u64;\n\
        typedef long long s64;\n\
        static s64 widen_i(int x) { return x; }\n\
        static u64 widen_u(unsigned x) { return x; }\n\
        static u64 halve(unsigned x) { return (u64)x >> 1; }\n\
        static s64 sum(int a, int b) { return (s64)a + (s64)b; }\n\
        static s64 pick(const s64 *t, int i) { return t[i]; }\n\
        static s64 byte(signed char c) { return c; }\n\
        static u64 half(unsigned short h) { return h; }\n\
        static s64 choose(int c, s64 a, s64 b) { return c ? a : b; }\n\
        static s64 gate(int c) { if (c) return 7; return 9; }\n\
        static s64 vsum(int n, ...)\n\
        { va_list ap; s64 s = 0; va_start(ap, n);\n\
          for (int i = 0; i < n; i++) s += (s64)va_arg(ap, int) * (i + 1);\n\
          va_end(ap); return s; }\n\
        struct fns { s64 (*widen_i)(int); u64 (*widen_u)(unsigned); u64 (*halve)(unsigned);\n\
          s64 (*sum)(int, int); s64 (*pick)(const s64 *, int); s64 (*byte)(signed char);\n\
          u64 (*half)(unsigned short); s64 (*vsum)(int, ...); s64 (*choose)(int, s64, s64);\n\
          s64 (*gate)(int); };\n\
        typedef u64 (*wide1)(u64);\n\
        typedef s64 (*wide2)(u64, u64);\n\
        typedef s64 (*wide_pick)(const s64 *, u64);\n\
        typedef s64 (*wide_choose)(u64, s64, s64);\n\
        static const s64 table[8] = { 10, 11, 12, 13, 14, 15, 16, 17 };\n\
        static int drive(const struct fns *f, int base)\n\
        { volatile u64 vh = 0xdeadbeef00000004ULL, vn = 0x12345678fffffffcULL;\n\
          u64 h = vh, n = vn;\n\
          if ((s64)((wide1)f->widen_i)(n) != -4) return base + 1;\n\
          if (((wide1)f->widen_u)(h) != 4) return base + 2;\n\
          if (((wide1)f->halve)(h + 2) != 3) return base + 3;\n\
          if (((wide2)f->sum)(h, n) != 0) return base + 4;\n\
          if (((wide_pick)f->pick)(table + 4, n) != 10) return base + 5;\n\
          if ((s64)((wide1)f->byte)(0x12345678ffffff85ULL) != -123) return base + 6;\n\
          if (((wide1)f->half)(0xdeadbeef0000fffeULL) != 0xfffe) return base + 7;\n\
          if (f->widen_i((int)n + 1) != -3) return base + 8;\n\
          if (f->widen_u((unsigned)h | 1) != 5) return base + 9;\n\
          if (f->sum((int)h, (int)n - 1) != -1) return base + 10;\n\
          if (f->pick(table + 4, (int)h - 5) != 13) return base + 11;\n\
          if (f->byte((signed char)(h + 0x81)) != -123) return base + 12;\n\
          if (f->half((unsigned short)(n + 3)) != 0xffff) return base + 13;\n\
          if (f->vsum(3, (int)h, (int)n - 1, (signed char)(h + 0x81)) != -375) return base + 14;\n\
          if (f->vsum(9, (int)h, (int)n - 1, (int)h, (int)n - 1, (int)h, (int)n - 1, (int)h,\n\
                (int)n - 1, (signed char)(h + 0x81)) != -1143) return base + 15;\n\
          if (((wide_choose)f->choose)(h - 4, 1, 2) != 2) return base + 16;\n\
          if (((wide_choose)f->choose)(h, 1, 2) != 1) return base + 17;\n\
          if ((s64)((wide1)f->gate)(h - 4) != 9) return base + 18;\n\
          if ((s64)((wide1)f->gate)(h) != 7) return base + 19;\n\
          return 0; }\n";
    drive_across_the_system_compiler(
        &cc,
        "low-word-args-interop",
        common,
        "widen_i, widen_u, halve, sum, pick, byte, half, vsum, choose, gate",
    );
}

// An old-style definition receives its arguments promoted (C99 6.9.1p7, p10),
// across the system compiler boundary both ways: `float` as `double` and `char`
// as `int`, through the prototype of the promoted types (6.7.5.3p15), which a
// prior declaration may also name.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn old_style_definitions_cross_the_system_compiler_boundary() {
    let Some(cc) = host_cc() else {
        eprintln!(
            "skipping old_style_definitions_cross_the_system_compiler_boundary: no system C compiler"
        );
        return;
    };
    let common = "typedef double D;\n\
        static D scale(a, x, c) int a; float x; char c;\n\
        { return a + x * 2 + c; }\n\
        static D halve(D, int);\n\
        static D halve(x, c) float x; char c; { return x / 2 + c; }\n\
        struct fns { D (*scale)(int, D, int); D (*halve)(D, int); };\n\
        static int drive(const struct fns *f, int base)\n\
        { if (f->scale(1, 1.5f, 300) != 48.0) return base + 1;\n\
          if (scale(1, 1.5f, 300) != 48.0) return base + 2;\n\
          if (f->halve(5.0, 1) != 3.5) return base + 3;\n\
          if (halve(5.0, 1) != 3.5) return base + 4;\n\
          return 0; }\n";
    drive_across_the_system_compiler(&cc, "old-style-interop", common, "scale, halve");
}

// `-Map=FILE` / `-Map FILE` / `-M` produce a GNU-ld-style link map.
// Emitting a Linux ELF needs no matching host, so these run anywhere.
#[test]
fn map_file_reports_sections_and_archive_members() {
    let dir = tempdir("map-file");
    write_source(
        &dir,
        "main.c",
        "extern int helper(int);\nextern int archfn(int);\nint g_global = 42;\n\
         int main() { return helper(1) + archfn(2) + g_global; }\n",
    );
    write_source(
        &dir,
        "helper.c",
        "int h_data = 5;\nint helper(int x) { return x + h_data; }\n",
    );
    write_source(&dir, "archmem.c", "int archfn(int x) { return x * 2; }\n");
    run(
        Command::new(badc())
            .arg("--ar")
            .arg("--target=linux-x64")
            .arg("-o")
            .arg(dir.join("libarch.a"))
            .arg(dir.join("archmem.c"))
            .current_dir(&dir),
        "build archive",
    );
    let map_path = dir.join("prog.map");
    run(
        Command::new(badc())
            .arg("--target=linux-x64")
            .arg("-o")
            .arg(dir.join("prog"))
            .arg(dir.join("main.c"))
            .arg(dir.join("helper.c"))
            .arg(dir.join("libarch.a"))
            .arg(format!("-Map={}", map_path.display()))
            .arg("-q")
            .current_dir(&dir),
        "link with -Map=",
    );
    let map = std::fs::read_to_string(&map_path).expect("read map file");
    assert!(
        map.contains("Archive member included to satisfy reference by file (symbol)"),
        "archive table missing:\n{map}"
    );
    assert!(
        map.contains("libarch.a(archmem.c.o)") || map.contains("libarch.a(archmem.o)"),
        "archive member label missing:\n{map}"
    );
    assert!(map.contains("(archfn)"), "pulling symbol missing:\n{map}");
    assert!(map.contains("Memory Configuration"), "missing:\n{map}");
    assert!(
        map.contains("Linker script and memory map"),
        "missing:\n{map}"
    );
    for row in ["\n.text ", "\n.data "] {
        assert!(map.contains(row), "missing {row:?}:\n{map}");
    }
    for source in ["main.c", "helper.c"] {
        assert!(
            map.lines()
                .any(|l| l.starts_with(" .text") && l.ends_with(source)),
            "no .text contribution from {source}:\n{map}"
        );
    }
    assert!(
        map.contains("OUTPUT(prog elf64-x86-64)"),
        "OUTPUT line missing:\n{map}"
    );
    // The embedded runtime is named by a relative path.
    assert!(
        map.contains("\nLOAD runtime/runtime.c\n"),
        "runtime LOAD line missing:\n{map}"
    );

    // The two-arg `-Map FILE` form and `--print-map` (stdout) coexist.
    // `-M` is gcc's dependency-output flag, not the map.
    let map2 = dir.join("prog2.map");
    let out = run(
        Command::new(badc())
            .arg("--target=linux-x64")
            .arg("-o")
            .arg(dir.join("prog2"))
            .arg(dir.join("main.c"))
            .arg(dir.join("helper.c"))
            .arg(dir.join("libarch.a"))
            .arg("-Map")
            .arg(&map2)
            .arg("--print-map")
            .arg("-q")
            .current_dir(&dir),
        "link with -Map FILE and --print-map",
    );
    assert!(map2.is_file(), "-Map FILE (two-arg) must write the file");
    let stdout = String::from_utf8_lossy(&out.stdout);
    assert!(
        stdout.contains("Linker script and memory map"),
        "--print-map must print the map to stdout: {stdout:?}"
    );
}

#[test]
fn aarch64_low12_references_sharing_one_adrp_are_all_patched() {
    // The AArch64 ELF ABI relocates the page and in-page halves of an
    // address reference separately, and gcc/clang emit one `adrp`
    // serving several in-page references at -O2. Assembling and linking
    // the sequence through the driver must patch every in-page site.
    //
    // The instruction forms are GNU ld 2.46.1's for the same two sources.
    // Each field is checked against `gdata`'s own in-page offset, so a
    // site left unpatched fails whatever the data layout is.
    let dir = tempdir("a64-shared-adrp");
    // The image writer prepends its own entry stub, so the sequence is
    // located by the unrelocated trailer parked behind it.
    const MARKER: u64 = 0x6c6f_3132_6d61_726b;
    let refs = write_source(
        &dir,
        "ref.s",
        "\t.text\n\t.globl _start\n_start:\n\
         \tadrp\tx1, gdata\n\
         \tldr\tx2, [x1, #:lo12:gdata]\n\
         \tldr\tq3, [x1, #:lo12:gdata]\n\
         \tadd\tx4, x1, #:lo12:gdata\n\
         \tret\n\
         \t.quad\t0x6c6f31326d61726b\n",
    );
    let def = write_source(
        &dir,
        "def.s",
        "\t.data\n\t.balign 16\n\t.globl gdata\ngdata:\n\t.quad 0x1122334455667788\n\t.quad 0\n",
    );
    for src in [&refs, &def] {
        run(
            Command::new(badc())
                .arg("--target=linux-aarch64")
                .arg("-c")
                .arg(src)
                .current_dir(&dir),
            "assemble",
        );
    }
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("--target=linux-aarch64")
            .arg("--freestanding")
            .arg("--entry=_start")
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("ref.o"))
            .arg(dir.join("def.o"))
            .arg("-q")
            .current_dir(&dir),
        "link the shared-adrp objects",
    );
    let image = std::fs::read(&exe).expect("read the linked image");
    let words = words_before_marker(&image, MARKER, 5);
    // `add` carries the in-page offset unscaled, so it names what the two
    // loads must reach through their own scales. A site the linker leaves
    // unpatched keeps the assembler's zero field, so the assertion is that
    // all three agree on one non-zero offset.
    let off = words[3] >> 10 & 0xfff;
    assert_eq!(
        words[3] & !(0xfff << 10),
        0x9100_0024,
        "add x4, x1, #:lo12:gdata"
    );
    assert!(
        off != 0 && off.is_multiple_of(16),
        "`gdata` is `.balign 16` behind other data, so its in-page offset \
         is a non-zero multiple of 16; got {off:#x}"
    );
    assert_eq!(
        words[1],
        0xf940_0022 | (off / 8) << 10,
        "ldr x2, [x1, #{off}]"
    );
    assert_eq!(
        words[2],
        0x3dc0_0023 | (off / 16) << 10,
        "ldr q3, [x1, #{off}]"
    );
    assert_eq!(words[4], 0xd65f_03c0, "ret");
}

/// The `count` 4-byte words immediately preceding the sole occurrence
/// of `marker` in `image`.
fn words_before_marker(image: &[u8], marker: u64, count: usize) -> Vec<u32> {
    let pattern = marker.to_le_bytes();
    let hits: Vec<usize> = image
        .windows(8)
        .enumerate()
        .filter(|(_, w)| *w == pattern)
        .map(|(i, _)| i)
        .collect();
    assert_eq!(hits.len(), 1, "marker must occur once: {hits:?}");
    let start = hits[0] - count * 4;
    (0..count)
        .map(|i| u32::from_le_bytes(image[start + i * 4..start + i * 4 + 4].try_into().unwrap()))
        .collect()
}

#[test]
fn map_option_requires_a_link() {
    let dir = tempdir("map-requires-link");
    let src = write_source(&dir, "one.c", "int main() { return 0; }\n");
    let out = Command::new(badc())
        .arg("-c")
        .arg(&src)
        .arg("-Map=one.map")
        .current_dir(&dir)
        .output()
        .expect("run badc -c -Map");
    assert!(!out.status.success(), "-c with -Map must be rejected");
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("require a link"),
        "diagnostic must say the map needs a link: {stderr:?}"
    );
}

/// The archive reader's member names must agree with the platform
/// `ar`'s own view of the same file. Which variant that exercises
/// follows the host: `/usr/bin/ar` on macOS writes the BSD `#1/<len>`
/// inline-name form and a `__.SYMDEF` index, GNU `ar` on Linux writes
/// the `//` long-name table and a `/` index. The names straddle the
/// 16-byte header field so both the short and the spilled encoding
/// appear.
#[test]
fn platform_ar_member_names_match_ar_t() {
    let dir = tempdir("platform-ar");
    let names = [
        "a_very_long_member_name_over_sixteen.o",
        "short.o",
        "exactly_sixteen.o",
    ];
    // The members are built by the host C compiler, not by badc: macOS
    // `ar` drops a member whose container is not Mach-O, so only a
    // host-native object exercises the archiver at all. Only the names
    // and the verbatim bodies matter here.
    let mut objects: Vec<PathBuf> = Vec::new();
    for (i, name) in names.iter().enumerate() {
        let src = write_source(
            &dir,
            &format!("m{i}.c"),
            &format!("int m{i}(void) {{ return {i}; }}\n"),
        );
        let obj = dir.join(name);
        let built = Command::new("cc")
            .arg("-c")
            .arg(&src)
            .arg("-o")
            .arg(&obj)
            .current_dir(&dir)
            .output();
        match built {
            Ok(o) if o.status.success() => {}
            // No host C compiler; the byte-level encodings of both ar
            // variants are covered by the archive reader's own tests.
            _ => return,
        }
        objects.push(obj);
    }
    let lib = dir.join("libmix.a");
    let made = Command::new("ar")
        .arg("rcs")
        .arg(&lib)
        .args(&objects)
        .current_dir(&dir)
        .output();
    match made {
        Ok(o) if o.status.success() => {}
        _ => return, // no platform `ar` on this host
    }
    let listing = Command::new("ar")
        .arg("t")
        .arg(&lib)
        .current_dir(&dir)
        .output()
        .expect("run ar t");
    let expected: Vec<String> = String::from_utf8_lossy(&listing.stdout)
        .lines()
        .map(|l| l.trim().to_string())
        .filter(|l| !l.is_empty() && !l.starts_with("__.SYMDEF"))
        .collect();
    assert_eq!(expected.len(), names.len(), "ar t must list every member");

    let blob = std::fs::read(&lib).expect("read the archive");
    let members = badc::read_archive(&blob).expect("read the archive members");
    let got: Vec<String> = members.iter().map(|m| m.name.clone()).collect();
    assert_eq!(got, expected, "badc's member names must match `ar t`");
    for m in &members {
        let on_disk = std::fs::read(dir.join(&m.name)).expect("read the member's source object");
        assert_eq!(
            m.bytes, on_disk,
            "member `{}` body must be verbatim",
            m.name
        );
    }
}

/// A member the link pulls whose container it cannot read is named by its
/// resolved member name and by its own format, here a big-endian Mach-O
/// object, rather than by the raw header field.
#[test]
fn foreign_format_archive_member_is_diagnosed_by_name_and_format() {
    let dir = tempdir("foreign-member");
    let src = write_source(
        &dir,
        "main.c",
        "int unused(void);\nint main(void) { return unused(); }\n",
    );
    // MH_CIGAM_64 leads a 64-bit Mach-O object; the rest is padding,
    // since the input is rejected on the container alone.
    let mut macho = vec![0xCFu8, 0xFA, 0xED, 0xFE];
    macho.extend_from_slice(&[0u8; 28]);
    let lib = dir.join("libforeign.a");
    let blob = badc::write_archive(
        &[badc::ArchiveMember {
            name: "a_very_long_member_name_over_sixteen.o".into(),
            bytes: macho,
        }],
        &[(0, vec!["unused".into()])],
    );
    std::fs::write(&lib, &blob).expect("write the archive");

    for target in ["macos-aarch64", "linux-x64"] {
        let out = Command::new(badc())
            .arg(format!("--target={target}"))
            .args(["-o", "prog"])
            .arg(&src)
            .arg(&lib)
            .current_dir(&dir)
            .output()
            .expect("run badc");
        assert!(!out.status.success(), "a Mach-O member must be rejected");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.contains("a_very_long_member_name_over_sixteen.o") && err.contains("Mach-O"),
            "diagnostic must name the member and its format on {target}: {err}",
        );
        assert!(
            !err.contains("#1/"),
            "diagnostic must not surface a raw header field on {target}: {err}",
        );
    }
}

/// `-l<name>` looks for the shared spelling the target's container
/// format uses, and says so when nothing is found: `.so` for ELF,
/// `.dylib` for Mach-O, `.dll` for PE.
#[test]
fn library_search_spelling_follows_the_target_format() {
    let dir = tempdir("lib-spelling");
    let src = write_source(&dir, "main.c", "int main(void) { return 0; }\n");
    for (target, shared) in [
        ("linux-x64", "libnosuchlib.so"),
        ("macos-aarch64", "libnosuchlib.dylib"),
        ("windows-x64", "libnosuchlib.dll"),
    ] {
        let out = Command::new(badc())
            .arg(format!("--target={target}"))
            .args(["-o", "prog", "-lnosuchlib"])
            .arg(&src)
            .current_dir(&dir)
            .output()
            .expect("run badc");
        assert!(!out.status.success(), "the library does not exist");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.contains(shared) && err.contains("libnosuchlib.a"),
            "search must name the {target} spellings: {err}",
        );
    }
}

/// `-l` against a Mach-O dylib: the export trie resolves the
/// undefined reference, the dylib's install name becomes a load
/// command, and the binary runs. The dylib comes from the platform
/// toolchain; hosts without one skip.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn macos_dylib_resolves_an_undefined_reference() {
    let dir = tempdir("macos-dylib-link");
    write_source(&dir, "demo.c", "int forty_one(void) { return 41; }\n");
    write_source(
        &dir,
        "main.c",
        "extern int forty_one(void);\nint main(void) { return forty_one() + 1; }\n",
    );
    let dylib_path = dir.join("libdemo.dylib");
    let ok = Command::new("cc")
        .args([
            "-dynamiclib",
            "demo.c",
            "-o",
            "libdemo.dylib",
            "-install_name",
        ])
        .arg(&dylib_path)
        .current_dir(&dir)
        .output()
        .is_ok_and(|o| o.status.success());
    if !ok {
        return; // no platform toolchain on this host
    }
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .args(["-L.", "-ldemo"])
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "link against the dylib",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(out.status.code(), Some(42), "exit status mismatch");
}

/// A `.tbd` text stub stands in for a dylib the way the SDK's stubs
/// stand in for the shared cache: the stub is found ahead of any
/// archive, its exports resolve the reference, and the recorded
/// install name loads the real dylib from its own location.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn macos_tbd_stub_resolves_via_the_real_dylib_install_name() {
    let dir = tempdir("macos-tbd-link");
    let impl_dir = dir.join("impl");
    std::fs::create_dir_all(&impl_dir).expect("create impl dir");
    write_source(&impl_dir, "demo.c", "int forty_two(void) { return 42; }\n");
    write_source(
        &dir,
        "main.c",
        "extern int forty_two(void);\nint main(void) { return forty_two(); }\n",
    );
    let dylib_path = impl_dir.join("libdemo.dylib");
    let ok = Command::new("cc")
        .args([
            "-dynamiclib",
            "demo.c",
            "-o",
            "libdemo.dylib",
            "-install_name",
        ])
        .arg(&dylib_path)
        .current_dir(&impl_dir)
        .output()
        .is_ok_and(|o| o.status.success());
    if !ok {
        return; // no platform toolchain on this host
    }
    // The link directory holds only the stub; the dylib stays in
    // `impl/`, reachable through the stub's install-name.
    let tbd = format!(
        "--- !tapi-tbd\n\
         tbd-version:     4\n\
         targets:         [ arm64-macos ]\n\
         install-name:    '{}'\n\
         exports:\n  \
         - targets:         [ arm64-macos ]\n    \
         symbols:         [ _forty_two ]\n\
         ...\n",
        dylib_path.display()
    );
    std::fs::write(dir.join("libdemo.tbd"), tbd).expect("write the stub");
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .args(["-L.", "-ldemo"])
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "link against the tbd stub",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(out.status.code(), Some(42), "exit status mismatch");
}

/// A foreign archive member's libc references resolve through the
/// implicit libSystem the way a compiler driver's implicit `-lc` /
/// `-lSystem` resolves them, with no binding scaffolding in any input.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn macos_foreign_member_libc_references_resolve_implicitly() {
    let dir = tempdir("macos-foreign-libc");
    write_source(
        &dir,
        "lenof.c",
        "#include <string.h>\nint lenof(const char *s) { return (int)strlen(s); }\n",
    );
    write_source(
        &dir,
        "main.c",
        "extern int lenof(const char *);\nint main(void) { return lenof(\"forty-two!\"); }\n",
    );
    let ok = Command::new("cc")
        .args(["-c", "lenof.c", "-o", "lenof.o"])
        .current_dir(&dir)
        .output()
        .is_ok_and(|o| o.status.success());
    if !ok {
        return; // no platform toolchain on this host
    }
    run(
        Command::new("ar")
            .args(["rc", "libforeign.a", "lenof.o"])
            .current_dir(&dir),
        "archive the foreign member",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .args(["-L.", "-lforeign"])
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "link the foreign member against the implicit libSystem",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(out.status.code(), Some(10), "strlen result mismatch");
}

/// A Mach-O member is found through either archiver's index: ranlib lists
/// `__forty` for the C name `_forty`, badc's archiver `_forty`, as the
/// reader names it.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn macos_archive_index_finds_a_mach_o_member_in_either_spelling() {
    let dir = tempdir("macos-index-spelling");
    write_source(&dir, "forty.c", "int _forty(void) { return 40; }\n");
    write_source(
        &dir,
        "main.c",
        "int _forty(void);\nint main(void) { return _forty() + 2; }\n",
    );
    let ok = Command::new("cc")
        .args(["-c", "forty.c", "-o", "forty.o"])
        .current_dir(&dir)
        .output()
        .is_ok_and(|o| o.status.success());
    if !ok {
        return; // no platform toolchain on this host
    }
    run(
        Command::new("ar")
            .args(["rcs", "libranlib.a", "forty.o"])
            .current_dir(&dir),
        "the system archiver",
    );
    run(
        Command::new(badc())
            .args(["--ar", "-o", "libbadc.a", "forty.o"])
            .current_dir(&dir),
        "badc's archiver",
    );
    for lib in ["ranlib", "badc"] {
        let exe = dir.join(format!("prog_{lib}"));
        run(
            Command::new(badc())
                .arg("-o")
                .arg(&exe)
                .args(["main.c", "-L.", &format!("-l{lib}")])
                .current_dir(&dir),
            &format!("link against lib{lib}.a"),
        );
        let out = Command::new(&exe).output().expect("run prog");
        assert_eq!(out.status.code(), Some(42), "lib{lib}.a");
    }
}

/// A shared library in a container the linker cannot read is reported
/// as such. Without the check the bytes fall through to the linker-
/// script reader, which finds no GROUP / INPUT entries in them and
/// resolves the `-l` to nothing at all.
#[test]
fn foreign_format_shared_library_is_diagnosed() {
    let dir = tempdir("foreign-dylib");
    let src = write_source(&dir, "main.c", "int main(void) { return 0; }\n");
    let mut macho = vec![0xCFu8, 0xFA, 0xED, 0xFE];
    macho.extend_from_slice(&[0u8; 28]);
    std::fs::write(dir.join("libfake.dylib"), &macho).expect("write the dylib");
    let out = Command::new(badc())
        .args(["--target=macos-aarch64", "-o", "prog", "-L.", "-lfake"])
        .arg(&src)
        .current_dir(&dir)
        .output()
        .expect("run badc");
    assert!(!out.status.success(), "a Mach-O dylib must be rejected");
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(
        err.contains("libfake.dylib") && err.contains("Mach-O"),
        "diagnostic must name the file and its format: {err}",
    );
}

/// Append a member to a BSD-format archive: `#1/<len>` in the header
/// with the name NUL-padded at the head of the body, the size field
/// covering both. `/usr/bin/ar` pads the name to a multiple of eight.
fn push_bsd_ar_member(out: &mut Vec<u8>, name: &str, body: &[u8]) {
    let field = name.len().div_ceil(8) * 8;
    let size = field + body.len();
    let mut hdr = [b' '; 60];
    let name_field = format!("#1/{field}");
    hdr[..name_field.len()].copy_from_slice(name_field.as_bytes());
    for i in [16, 28, 34, 40] {
        hdr[i] = b'0';
    }
    let size_field = format!("{size}");
    hdr[48..48 + size_field.len()].copy_from_slice(size_field.as_bytes());
    hdr[58] = 0x60;
    hdr[59] = 0x0A;
    out.extend_from_slice(&hdr);
    out.extend_from_slice(name.as_bytes());
    out.extend(std::iter::repeat_n(0u8, field - name.len()));
    out.extend_from_slice(body);
    if !size.is_multiple_of(2) {
        out.push(b'\n');
    }
}

/// A BSD-format archive links like a GNU one: the archive variant is a
/// property of the producer, not of the target, so the reader has to
/// resolve `#1/<len>` names and skip the `__.SYMDEF` index whatever is
/// being linked. Members carry no symbol index here, which is legal --
/// the linker scans member symbol tables to decide inclusion.
#[test]
fn bsd_format_archive_links_on_the_host_target() {
    let dir = tempdir("bsd-archive-link");
    write_source(
        &dir,
        "util.c",
        "int doubled(int n) { return n + n; }\nint trebled(int n) { return n * 3; }\n",
    );
    write_source(&dir, "unused.c", "int unused_helper(void) { return 99; }\n");
    let main = write_source(
        &dir,
        "main.c",
        "extern int doubled(int);\nextern int trebled(int);\n\
         int main(void) { return doubled(7) + trebled(8); }\n",
    );
    let mut blob: Vec<u8> = b"!<arch>\n".to_vec();
    push_bsd_ar_member(&mut blob, "__.SYMDEF SORTED", &[0u8; 4]);
    for (src, member) in [
        ("util.c", "util_with_a_name_over_sixteen_bytes.o"),
        ("unused.c", "unused.o"),
    ] {
        let obj = dir.join(member);
        run(
            Command::new(badc())
                .args(["-c", "-q", "-o"])
                .arg(&obj)
                .arg(dir.join(src))
                .current_dir(&dir),
            "compile an archive member",
        );
        let bytes = std::fs::read(&obj).expect("read the member object");
        push_bsd_ar_member(&mut blob, member, &bytes);
    }
    let lib = dir.join("libbsd.a");
    std::fs::write(&lib, &blob).expect("write the archive");

    let members = badc::read_archive(&blob).expect("read the archive");
    let names: Vec<&str> = members.iter().map(|m| m.name.as_str()).collect();
    assert_eq!(names, ["util_with_a_name_over_sixteen_bytes.o", "unused.o"]);

    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .args(["-q", "-o"])
            .arg(&exe)
            .arg(&main)
            .arg("-L")
            .arg(&dir)
            .args(["-l", "bsd"])
            .current_dir(&dir),
        "link against a BSD-format archive",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(out.status.code(), Some(38), "14 + 24");
}

/// Feed a source on stdin and return the finished invocation.
fn run_with_stdin(cmd: &mut Command, src: &str, what: &str) -> std::process::Output {
    use std::io::Write;
    use std::process::Stdio;
    let mut child = cmd
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap_or_else(|e| panic!("{what}: spawn: {e}"));
    child
        .stdin
        .take()
        .expect("stdin")
        .write_all(src.as_bytes())
        .unwrap_or_else(|e| panic!("{what}: write: {e}"));
    let out = child
        .wait_with_output()
        .unwrap_or_else(|e| panic!("{what}: wait: {e}"));
    if !out.status.success() {
        panic!(
            "{what} failed: status={} stderr={:?}",
            out.status,
            String::from_utf8_lossy(&out.stderr)
        );
    }
    out
}

/// `-` names stdin for the object and archive modes as it does for the
/// link, so a generator's output can be piped straight into a build. The
/// object is named after the input, `-.o`; `--ar` takes the same name for
/// the member.
#[test]
fn stdin_source_compiles_to_an_object_and_into_an_archive() {
    let dir = tempdir("stdin-object");
    let src = "int from_stdin(void) { return 41; }\n";

    // `-c -` without `-o` writes `-.o` beside the other objects.
    run_with_stdin(
        Command::new(badc())
            .args(["-q", "-c", "-"])
            .current_dir(&dir),
        src,
        "compile stdin to a default-named object",
    );
    let dashed = dir.join("-.o");
    assert!(dashed.is_file(), "`-c -` must write `-.o`");
    assert!(
        badc::parse_native_elf(&std::fs::read(&dashed).expect("read -.o")).is_ok(),
        "`-.o` must be a readable relocatable object"
    );

    // `-o` names the object explicitly, and it links like any other.
    let obj = dir.join("stdin.o");
    run_with_stdin(
        Command::new(badc())
            .args(["-q", "-c", "-", "-o"])
            .arg(&obj)
            .current_dir(&dir),
        src,
        "compile stdin to a named object",
    );
    let main = write_source(
        &dir,
        "main.c",
        "extern int from_stdin(void);\nint main(void) { return from_stdin(); }\n",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .args(["-q", "-o"])
            .arg(&exe)
            .arg(&main)
            .arg(&obj)
            .current_dir(&dir),
        "link the object built from stdin",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(out.status.code(), Some(41), "the stdin unit's value");

    // `--ar -` bundles the same bytes under the same `-.o` member name.
    let lib = dir.join("libstdin.a");
    run_with_stdin(
        Command::new(badc())
            .args(["-q", "--ar", "-", "-o"])
            .arg(&lib)
            .current_dir(&dir),
        src,
        "archive a unit read from stdin",
    );
    let members =
        badc::read_archive(&std::fs::read(&lib).expect("read archive")).expect("read the archive");
    assert!(
        members.iter().any(|m| m.name == "-.o"),
        "member names: {:?}",
        members.iter().map(|m| &m.name).collect::<Vec<_>>()
    );
}

/// The link-time-table idiom: several units place data
/// under one C-identifier section name and walk it between
/// `__start_<name>` and `__stop_<name>`. Every unit's contribution has
/// to be contiguous and the bounds have to enclose exactly it.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn start_stop_bound_a_named_section_across_units() {
    let dir = tempdir("start-stop-table");
    write_source(
        &dir,
        "tab.h",
        "struct ent { long v; };\n\
         #define REG(n, val) static const struct ent e_##n \\\n\
           __attribute__((section(\"mytab\"), used, aligned(8))) = { val }\n\
         extern const struct ent __start_mytab[], __stop_mytab[];\n",
    );
    write_source(
        &dir,
        "a.c",
        "#include \"tab.h\"\nint pad_a[3] = { 1, 2, 3 };\nREG(alpha, 1);\nREG(beta, 2);\n",
    );
    write_source(
        &dir,
        "b.c",
        "#include \"tab.h\"\nconst char *rod_b = \"b\";\nREG(gamma, 4);\n",
    );
    write_source(
        &dir,
        "main.c",
        "#include \"tab.h\"\n\
         REG(delta, 8);\n\
         int main(void) {\n\
         \tif (__stop_mytab - __start_mytab != 4) return 1;\n\
         \tint sum = 0;\n\
         \tfor (const struct ent *p = __start_mytab; p < __stop_mytab; p++) sum += (int)p->v;\n\
         \treturn sum == 15 ? 0 : 2;\n\
         }\n",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("a.c"))
            .arg(dir.join("b.c"))
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "link a named-section table",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(
        out.status.code(),
        Some(0),
        "named-section bounds: stdout={:?} stderr={:?}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// Section-header names of an ELF64 image, in table order.
fn elf_section_names(bytes: &[u8]) -> Vec<String> {
    let u16at = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap()) as usize;
    let u32at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
    let u64at = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap()) as usize;
    let (shoff, shnum, shstrndx) = (u64at(40), u16at(60), u16at(62));
    assert!(shoff != 0 && shnum != 0, "image carries no section headers");
    let strtab = u64at(shoff + shstrndx * 64 + 24);
    (0..shnum)
        .map(|i| {
            let at = strtab + u32at(shoff + i * 64);
            let end = at + bytes[at..].iter().position(|&b| b == 0).unwrap_or(0);
            String::from_utf8_lossy(&bytes[at..end]).into_owned()
        })
        .collect()
}

/// The merged path gives a grouped named section its own ELF section
/// header, not just `__start_` / `__stop_` bounds over bytes folded
/// into the family blob. Read-only, writable and zero-initialized
/// placements each land in the family whose region holds them.
#[test]
fn named_sections_get_their_own_elf_section_header() {
    let dir = tempdir("named-section-header");
    write_source(
        &dir,
        "a.c",
        "static const long ro __attribute__((section(\"myro\"), used)) = 1;\n\
         static long rw __attribute__((section(\"myrw\"), used)) = 2;\n",
    );
    write_source(
        &dir,
        "main.c",
        "extern const long __start_myro[], __stop_myro[];\n\
         int main(void) { return __stop_myro - __start_myro == 1 ? 0 : 1; }\n",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("--target=linux-x64")
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("a.c"))
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "link named sections for ELF",
    );
    let bytes = std::fs::read(&exe).expect("read image");
    let names = elf_section_names(&bytes);
    for n in ["myro", "myrw"] {
        assert!(names.iter().any(|s| s == n), "`{n}` in {names:?}");
    }
    // A family header covers what was not grouped out; a family its named
    // sections fill takes none.
    for n in [".data", ".text"] {
        assert!(names.iter().any(|s| s == n), "`{n}` in {names:?}");
    }
    let empty = empty_alloc_sections(&bytes);
    assert!(empty.is_empty(), "empty sections {empty:?}");
}

/// Allocated sections an ELF64 image heads with a zero size.
fn empty_alloc_sections(bytes: &[u8]) -> Vec<String> {
    (elf_sections(bytes)
        .into_iter()
        .zip(elf_section_spans(bytes)))
    .filter(|(s, span)| s.2 & 2 != 0 && span.4 == 0)
    .map(|(s, _)| s.0)
    .collect()
}

/// A function framed the way another producer describes it, in the
/// table its `.cfi_sections` names, for each ELF target.
fn framed_asm(target: &str, name: &str, table: &str) -> String {
    let (kind, body) = if target.ends_with("x64") {
        (
            "@function",
            "\tpushq\t%rbp\n\t.cfi_def_cfa_offset 16\n\t.cfi_offset %rbp, -16\n\
             \tmovq\t%rsp, %rbp\n\t.cfi_def_cfa_register %rbp\n\tmovl\t$20, %eax\n\
             \tpopq\t%rbp\n\t.cfi_def_cfa %rsp, 8\n\tret\n",
        )
    } else {
        (
            "%function",
            "\tstp\tx29, x30, [sp, #-16]!\n\t.cfi_def_cfa_offset 16\n\
             \t.cfi_offset x29, -16\n\t.cfi_offset x30, -8\n\tmov\tx29, sp\n\
             \tmov\tw0, #20\n\tldp\tx29, x30, [sp], #16\n\t.cfi_restore x30\n\
             \t.cfi_restore x29\n\t.cfi_def_cfa_offset 0\n\tret\n",
        )
    };
    format!(
        "\t.text\n\t.globl {name}\n\t.type {name},{kind}\n{name}:\n\
         \t.cfi_sections {table}\n\t.cfi_startproc\n{body}\t.cfi_endproc\n\
         \t.size {name},.-{name}\n"
    )
}

/// `(CIE pointer, initial location)` of each FDE in a `.debug_frame`.
fn debug_frame_fdes(table: &[u8]) -> Vec<(usize, u64)> {
    let rd32 = |o: usize| u32::from_le_bytes(table[o..o + 4].try_into().unwrap());
    let mut fdes = Vec::new();
    let mut at = 0;
    while at + 8 <= table.len() {
        if rd32(at + 4) != u32::MAX {
            let loc = u64::from_le_bytes(table[at + 8..at + 16].try_into().unwrap());
            fdes.push((rd32(at + 4) as usize, loc));
        }
        at += 4 + rd32(at) as usize;
    }
    fdes
}

/// libgcc's unwinder steps from a badc function through badc callers to
/// an assembly function that loaded the callee-saved registers, and reads
/// there the values it loaded: each badc frame between restores the
/// registers it saved -- in a large frame, a small one and across a call --
/// from its FDE; glibc's `backtrace()` passes through three badc frames to
/// the C library's. Without the tables neither holds.
#[cfg(target_os = "linux")]
#[test]
fn libgcc_unwinds_badc_frames_and_restores_their_saves() {
    let dir = tempdir("libgcc_unwinds_badc_frames_and_restores_their_saves");
    write_source(&dir, "unwind.c", UNWIND_PROBE);
    for (opt, tables) in [("-O0", true), ("-O", true), ("-O", false)] {
        let mut cmd = Command::new(badc());
        cmd.args(["-q", opt, "unwind.c", "-ldl", "-o", "unwind"]);
        if !tables {
            cmd.arg("-fno-asynchronous-unwind-tables");
        }
        run(cmd.current_dir(&dir), "link the probe");
        let out = Command::new(dir.join("unwind"))
            .output()
            .expect("run the probe");
        let text = String::from_utf8_lossy(&out.stdout);
        assert_eq!(
            out.status.success(),
            tables,
            "{opt} tables={tables}: {text}"
        );
    }
}

/// The program [`libgcc_unwinds_badc_frames_and_restores_their_saves`] runs.
#[cfg(target_os = "linux")]
const UNWIND_PROBE: &str = r#"#include <dlfcn.h>
#include <execinfo.h>
#include <stdint.h>
#include <stdio.h>
long chain(long);
long seed(long);
extern char seed_return[];
#if defined(__x86_64__)
/* seed(x): rbx, r12-r15 = 0x300, 0x1200..0x1500, then chain(x). */
__asm__(".text\n.globl seed\nseed:\n"
        "push %rbx\npush %r12\npush %r13\npush %r14\npush %r15\n"
        "mov $0x300, %rbx\nmov $0x1200, %r12\nmov $0x1300, %r13\n"
        "mov $0x1400, %r14\nmov $0x1500, %r15\ncall chain\n"
        ".globl seed_return\nseed_return:\n"
        "pop %r15\npop %r14\npop %r13\npop %r12\npop %rbx\nret\n");
static const int regs[] = {3, 12, 13, 14, 15};
static const uintptr_t want[] = {0x300, 0x1200, 0x1300, 0x1400, 0x1500};
#else
/* seed(x): x19..x28 = 0x1900, 0x2000..0x2800, then chain(x). */
__asm__(".text\n.p2align 2\n.globl seed\nseed:\n"
        "stp x29, x30, [sp, #-96]!\nmov x29, sp\n"
        "stp x19, x20, [sp, #16]\nstp x21, x22, [sp, #32]\nstp x23, x24, [sp, #48]\n"
        "stp x25, x26, [sp, #64]\nstp x27, x28, [sp, #80]\n"
        "mov x19, #0x1900\nmov x20, #0x2000\nmov x21, #0x2100\nmov x22, #0x2200\n"
        "mov x23, #0x2300\nmov x24, #0x2400\nmov x25, #0x2500\nmov x26, #0x2600\n"
        "mov x27, #0x2700\nmov x28, #0x2800\nbl chain\n"
        ".globl seed_return\nseed_return:\n"
        "ldp x19, x20, [sp, #16]\nldp x21, x22, [sp, #32]\nldp x23, x24, [sp, #48]\n"
        "ldp x25, x26, [sp, #64]\nldp x27, x28, [sp, #80]\nldp x29, x30, [sp], #96\nret\n");
static const int regs[] = {19, 20, 21, 22, 23, 24, 25, 26, 27, 28};
static const uintptr_t want[] = {0x1900, 0x2000, 0x2100, 0x2200, 0x2300,
                                 0x2400, 0x2500, 0x2600, 0x2700, 0x2800};
#endif
typedef int (*trace_fn)(void *, void *);
static int (*unwind_backtrace)(trace_fn, void *);
static uintptr_t (*unwind_get_ip)(void *);
static uintptr_t (*unwind_get_gr)(void *, int);
struct walk { int frames, found, bad; };
/* At seed's frame, the registers seed loaded. */
static int step(void *ctx, void *arg) {
    struct walk *w = arg;
    w->frames++;
    if (unwind_get_ip(ctx) != (uintptr_t)seed_return)
        return 0;
    w->found = 1;
    for (unsigned i = 0; i < sizeof regs / sizeof regs[0]; i++) {
        uintptr_t v = unwind_get_gr(ctx, regs[i]);
        if (v != want[i])
            w->bad++, printf("reg %d = %#lx\n", regs[i], (unsigned long)v);
    }
    return 5;
}
volatile long sink;
__attribute__((noinline)) long walk(long x) {
    long keep[4] = {x * 3, x * 5, x ^ 9, x + 11};
    char big[1500];
    struct walk w = {0, 0, 0};
    for (int i = 0; i < (int)sizeof big; i++)
        big[i] = (char)(x + i);
    unwind_backtrace(step, &w);
    if (!w.found)
        printf("no seed frame in %d frames\n", w.frames);
    sink = keep[0] + keep[1] + keep[2] + keep[3] + big[x & 1023];
    return w.found ? w.bad : 1000;
}
__attribute__((noinline)) double mid(long x) {
    double a = x * 1.5, b = x * 2.5;
    long p = x * 3, q = x * 5, r = x ^ 7, s = x + 13;
    long w = walk(x + 1);
    return a + b + (double)(p + q + r + s) + (double)w * 1e6;
}
__attribute__((noinline)) long chain(long x) {
    double m = mid(x * 11);
    return (long)(m / 1e6);
}
__attribute__((noinline)) int depth3(void) { void *b[64]; return backtrace(b, 64); }
__attribute__((noinline)) int depth2(void) { return depth3() + 0 * (int)sink; }
__attribute__((noinline)) int depth1(void) { return depth2() + 0 * (int)sink; }
int main(void) {
    void *gcc = dlopen("libgcc_s.so.1", RTLD_NOW);
    if (!gcc)
        return puts("no libgcc_s.so.1"), 2;
    unwind_backtrace = (int (*)(trace_fn, void *))dlsym(gcc, "_Unwind_Backtrace");
    unwind_get_ip = (uintptr_t (*)(void *))dlsym(gcc, "_Unwind_GetIP");
    unwind_get_gr = (uintptr_t (*)(void *, int))dlsym(gcc, "_Unwind_GetGR");
    long bad = seed(3);
    int frames = depth1();
    printf("restored %s, backtrace %d frames\n", bad ? "FAIL" : "ok", frames);
    /* depth3, depth2, depth1, main and the C library's start. */
    return bad != 0 || frames < 5;
}
"#;

/// An object compiled against glibc's headers with `_FORTIFY_SOURCE`, and in
/// C23 mode on glibc 2.38 and later, calls glibc's checking entry points
/// (`__printf_chk`, ...) and its C23 ones (`__isoc23_strtol`, ...) in place of
/// the plain functions. A badc link binds them to libc.so.6 and the program
/// runs.
#[cfg(target_os = "linux")]
#[test]
fn glibcs_checking_and_c23_entry_points_bind() {
    let test = "glibcs_checking_and_c23_entry_points_bind";
    let cc = std::env::var_os("CC").unwrap_or_else(|| "cc".into());
    let glibc = Command::new("getconf").arg("GNU_LIBC_VERSION").output();
    let Some(version) = glibc
        .ok()
        .map(|o| String::from_utf8_lossy(&o.stdout).into_owned())
    else {
        eprintln!("skipping {test}: no getconf");
        return;
    };
    let minor: u32 = (version.trim().rsplit('.').next())
        .and_then(|m| m.parse().ok())
        .unwrap_or(0);
    let dir = tempdir(test);
    write_source(
        &dir,
        "fort.c",
        "#include <stdio.h>\n#include <stdlib.h>\n#include <string.h>\n\
         #include <fcntl.h>\n#include <unistd.h>\n\
         int main(int argc, char **argv) {\n\
           char buf[32], copy[16], word[16];\n\
           snprintf(buf, sizeof buf, \"%d-%s\", argc, \"x\");\n\
           memcpy(copy, buf, (size_t)argc * 4);\n\
           strcpy(word, argc > 5 ? argv[1] : \"ok\");\n\
           int fd = open(argv[0], O_RDONLY);\n\
           ssize_t got = read(fd, buf, (size_t)argc * 4);\n\
           long v = strtol(\"0x10\", 0, 0);\n\
           int s = 0;\n\
           sscanf(\"7\", \"%d\", &s);\n\
           printf(\"%s %s %zd %ld %d\\n\", copy, word, got, v, s);\n\
           return 0;\n\
         }\n",
    );
    let compiled = Command::new(&cc)
        .args([
            "-O2",
            "-fPIE",
            "-std=gnu2x",
            "-D_FORTIFY_SOURCE=2",
            "-c",
            "fort.c",
        ])
        .current_dir(&dir)
        .status();
    if !compiled.is_ok_and(|s| s.success()) {
        eprintln!("skipping {test}: no system C compiler");
        return;
    }
    let nm = Command::new("nm")
        .args(["-u", "fort.o"])
        .current_dir(&dir)
        .output();
    let undefined = String::from_utf8_lossy(&nm.expect("run nm").stdout).into_owned();
    let mut wanted = vec![
        "__printf_chk",
        "__snprintf_chk",
        "__memcpy_chk",
        "__strcpy_chk",
        "__read_chk",
    ];
    if minor >= 38 {
        wanted.extend(["__isoc23_strtol", "__isoc23_sscanf"]);
    }
    for name in &wanted {
        assert!(
            undefined.contains(name),
            "the object calls {name}:\n{undefined}"
        );
    }
    run(
        Command::new(badc())
            .args(["fort.o", "-o", "fort"])
            .current_dir(&dir),
        "link",
    );
    let out = Command::new(dir.join("fort")).output().expect("run");
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "1-x ok 4 16 7\n",
        "{out:?}"
    );
}

/// A C++ exception thrown below a badc-compiled C function reaches the
/// caller's `catch` with the caller's values intact, linked by the system
/// compiler and by badc.
#[cfg(target_os = "linux")]
#[test]
fn a_cxx_exception_crosses_a_badc_function() {
    let test = "a_cxx_exception_crosses_a_badc_function";
    let cxx = std::env::var_os("CXX").unwrap_or_else(|| "c++".into());
    let probe = |args: &[&str]| {
        Command::new(&cxx)
            .args(args)
            .output()
            .ok()
            .filter(|o| o.status.success())
            .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
    };
    let (Some(stdcxx), Some(gcc_s)) = (
        probe(&["-print-file-name=libstdc++.so"]),
        probe(&["-print-file-name=libgcc_s.so.1"]),
    ) else {
        eprintln!("skipping {test}: no system C++ compiler");
        return;
    };
    let dir = tempdir(test);
    write_source(
        &dir,
        "call.c",
        "volatile long sink;\n\
         long call(void (*f)(void), long a, long b) {\n\
           long x = a * 3, y = b * 5, z = a ^ b;\n\
           f();\n\
           sink = x + y + z;\n\
           return x + y + z;\n\
         }\n",
    );
    write_source(
        &dir,
        "main.cc",
        "#include <cstdio>\n\
         extern \"C\" long call(void (*)(), long, long);\n\
         static void thrower() { throw 42; }\n\
         int main(int argc, char **) {\n\
           long p = argc * 7, q = argc * 11, r = argc * 13;\n\
           try { call(thrower, p, q); } catch (int e) {\n\
             std::fputs(e == 42 ? \"caught 42\\n\" : \"caught\\n\", stdout);\n\
             return e == 42 && p + q + r == 31 ? 0 : 2;\n\
           }\n\
           return 1;\n\
         }\n",
    );
    run(
        Command::new(&cxx)
            .args(["-O2", "-fPIE", "-c", "main.cc", "-o", "main.o"])
            .current_dir(&dir),
        "compile the C++ unit",
    );
    let lib_dir = Path::new(&stdcxx).parent().expect("libstdc++'s directory");
    for opt in ["-O0", "-O"] {
        run(
            Command::new(badc())
                .args(["-q", opt, "-c", "call.c", "-o", "call.o"])
                .current_dir(&dir),
            "compile the C unit",
        );
        run(
            Command::new(&cxx)
                .args(["main.o", "call.o", "-o", "by_cxx"])
                .current_dir(&dir),
            "link with the system compiler",
        );
        run(
            Command::new(badc())
                .args([
                    "-q", "main.o", "call.o", "-lstdc++", &gcc_s, "-o", "by_badc",
                ])
                .arg(format!("-L{}", lib_dir.display()))
                .current_dir(&dir),
            "link with badc",
        );
        for image in ["by_cxx", "by_badc"] {
            let out = Command::new(dir.join(image)).output().expect("run");
            let text = String::from_utf8_lossy(&out.stdout);
            assert!(out.status.success(), "{opt} {image}: {out:?}");
            assert_eq!(text.trim(), "caught 42", "{opt} {image}");
        }
    }
}

/// The entry stub of a Linux executable is the global function `_start`
/// in `.symtab`, at `e_entry` and covering the stub, as crt1's entry is in a
/// GNU-linked image, so a debugger or a crash report names the outermost
/// frame; a program defining its own `_start` keeps the one name.
#[test]
fn the_entry_stub_is_named_start() {
    let dir = tempdir("the_entry_stub_is_named_start");
    write_source(&dir, "plain.c", "int main(void) { return 0; }\n");
    write_source(
        &dir,
        "own.c",
        "int _start_calls;\nvoid _start(void) { _start_calls++; }\nint main(void) { return 0; }\n",
    );
    for target in ["linux-x64", "linux-aarch64"] {
        for (src, own) in [("plain.c", false), ("own.c", true)] {
            run(
                Command::new(badc())
                    .args([&format!("--target={target}"), src, "-o", "image"])
                    .current_dir(&dir),
                "link",
            );
            let bytes = std::fs::read(dir.join("image")).expect("read image");
            let entry = u64::from_le_bytes(bytes[24..32].try_into().unwrap());
            let (rows, locals) = elf_symtab(&bytes);
            let starts: Vec<_> = rows.iter().filter(|r| r.0 == "_start").collect();
            assert_eq!(starts.len(), 1, "{target} {src}: {starts:?}");
            let (_, info, value, size, _) = starts[0];
            assert_eq!(*info, 0x12, "{target} {src}: a global function");
            assert_eq!(*value == entry, !own, "{target} {src}: e_entry {entry:#x}");
            assert!(*size > 0, "{target} {src}");
            let first_global = rows.iter().position(|r| r.1 >> 4 != 0).unwrap();
            assert_eq!(first_global as u32, locals, "{target} {src}: locals first");
        }
    }
}

/// A Linux image's unwind tables cost their bytes, not a page: every field
/// of badc's `.eh_frame` is a link-time PC-relative value, so the relro
/// region holding it joins the read-only load, as `.rodata` does, rather
/// than moving the writable data to the next 64K boundary on aarch64. A
/// table of pointers, which the loader relocates, keeps its relro.
#[test]
fn unwind_tables_cost_their_bytes_not_a_page() {
    let dir = tempdir("unwind_tables_cost_their_bytes_not_a_page");
    write_source(
        &dir,
        "hello.c",
        "#include <stdio.h>\nint main(int c, char **v) { printf(\"%s\\n\", v[0]); return c; }\n",
    );
    for target in ["linux-x64", "linux-aarch64"] {
        let link = |extra: &[&str], out: &str| {
            run(
                Command::new(badc())
                    .args([&format!("--target={target}"), "hello.c", "-o", out])
                    .args(extra)
                    .current_dir(&dir),
                "link",
            );
            std::fs::read(dir.join(out)).expect("read image")
        };
        let with = link(&[], "with");
        let without = link(&["-fno-asynchronous-unwind-tables"], "without");
        assert!(
            with.len() < without.len() + 4096,
            "{target}: {} bytes with the tables, {} without",
            with.len(),
            without.len()
        );
        let flags = (elf_sections(&with).into_iter())
            .find(|s| s.0 == ".eh_frame")
            .map(|s| s.2);
        assert_eq!(flags.map(|f| f & SHF_WRITE), Some(0), "{target}");
    }
}

/// Every function badc compiles for Linux takes an FDE under the default
/// `-fasynchronous-unwind-tables`, which the image's `.eh_frame_hdr` indexes
/// by the function's address; without the tables the image has none.
#[test]
fn every_lowered_function_has_an_fde_in_the_image() {
    let dir = tempdir("every_lowered_function_has_an_fde_in_the_image");
    write_source(
        &dir,
        "fns.c",
        "__attribute__((noinline)) int leaf(int a) { return a * 3; }\n\
         __attribute__((noinline)) int mid(int a) { return leaf(a) + leaf(a + 1); }\n\
         int main(int argc, char **argv) { (void)argv; return mid(argc) == 9 ? 0 : 1; }\n",
    );
    for target in ["linux-x64", "linux-aarch64"] {
        for opt in ["-O0", "-O"] {
            run(
                Command::new(badc())
                    .args([&format!("--target={target}"), opt, "fns.c", "-o", "fns"])
                    .current_dir(&dir),
                "link with unwind tables",
            );
            let bytes = std::fs::read(dir.join("fns")).expect("read image");
            let spans = elf_section_spans(&bytes);
            let hdr = (spans.iter()).find(|s| s.0 == ".eh_frame_hdr");
            let (_, _, hdr_addr, hdr_off, _, _) = hdr.expect("an .eh_frame_hdr");
            let rd32 = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
            let starts: Vec<u64> = (0..rd32(hdr_off + 8) as usize)
                .map(|i| hdr_addr.wrapping_add(rd32(hdr_off + 12 + 8 * i) as i32 as u64))
                .collect();
            assert!(starts.is_sorted(), "{target} {opt}: {starts:x?}");
            let syms = elf_symbols(&bytes);
            for f in ["leaf", "mid", "main"] {
                let at = syms.iter().find(|s| s.0 == f).expect(f).1;
                assert!(starts.contains(&at), "{target} {opt}: no FDE for `{f}`");
            }
            run(
                Command::new(badc())
                    .args([&format!("--target={target}"), opt])
                    .args(["-fno-asynchronous-unwind-tables", "fns.c", "-o", "bare"])
                    .current_dir(&dir),
                "link without unwind tables",
            );
            let bytes = std::fs::read(dir.join("bare")).expect("read image");
            let names: Vec<_> = elf_section_spans(&bytes).into_iter().map(|s| s.0).collect();
            assert!(
                !names.iter().any(|n| n.starts_with(".eh_frame")),
                "{target} {opt}: {names:?}"
            );
        }
    }
}

/// Another producer's call-frame information reaches the image: every
/// input's `.eh_frame` forms one terminated section that `.eh_frame_hdr`
/// indexes under `PT_GNU_EH_FRAME`, as `ld --eh-frame-hdr` links it; an
/// input's `.debug_frame` records stay, and the link adds records only for
/// the functions it lowered, so a debugger unwinds each function by its
/// producer's rules. The table rides the relro region, which the loader
/// writes none of here, so it takes a read-only load in either form.
#[test]
fn input_call_frame_tables_reach_the_image() {
    const PT_GNU_EH_FRAME: u32 = 0x6474_e550;
    const SHF_WRITE: u64 = 1;
    for (target, form) in [
        ("linux-x64", "-pie"),
        ("linux-x64", "-no-pie"),
        ("linux-aarch64", "-pie"),
        ("linux-aarch64", "-no-pie"),
    ] {
        let dir = tempdir(&format!("call-frames-{target}{form}"));
        write_source(&dir, "eh.s", &framed_asm(target, "eh_fn", ".eh_frame"));
        write_source(&dir, "dbg.s", &framed_asm(target, "dbg_fn", ".debug_frame"));
        write_source(
            &dir,
            "main.c",
            "int eh_fn(void);\nint dbg_fn(void);\n\
             int main(void) { return eh_fn() + dbg_fn() == 40 ? 0 : 1; }\n",
        );
        for unit in ["eh", "dbg"] {
            run(
                Command::new(badc())
                    .arg(format!("--target={target}"))
                    .args(["-c", &format!("{unit}.s"), "-o", &format!("{unit}.o")])
                    .current_dir(&dir),
                "assemble a framed function",
            );
        }
        // badc's own tables off: the image's is the input's alone.
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .args([form, "-g", "-fno-asynchronous-unwind-tables"])
                .args(["main.c", "eh.o", "dbg.o", "-o", "prog"])
                .current_dir(&dir),
            "link the framed functions",
        );
        let bytes = std::fs::read(dir.join("prog")).expect("read image");
        let what = format!("{target} {form}");
        let spans = elf_section_spans(&bytes);
        // The table fills the relro family here, which then takes no
        // header of its own.
        let empty = empty_alloc_sections(&bytes);
        assert!(empty.is_empty(), "{what}: empty sections {empty:?}");
        let flags = (elf_sections(&bytes).into_iter())
            .find(|s| s.0 == ".eh_frame")
            .map(|s| s.2);
        assert_eq!(
            flags.map(|f| f & SHF_WRITE != 0),
            Some(false),
            "{what}: .eh_frame flags {flags:?}"
        );
        let rd32 = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
        let rel = |at: u64, o: usize| at.wrapping_add(rd32(o) as i32 as u64);
        let span = |name: &str| {
            let s = spans.iter().find(|s| s.0 == name);
            let s = s.unwrap_or_else(|| panic!("{what}: no {name} in {spans:?}"));
            (s.2, s.3, s.4)
        };
        let syms = elf_symbols(&bytes);
        let addr = |name: &str| syms.iter().find(|s| s.0 == name).expect(name).1;
        let (eh_addr, eh_off, eh_size) = span(".eh_frame");
        let (hdr_addr, hdr_off, _) = span(".eh_frame_hdr");
        assert!(
            (elf_segment_ranges(&bytes).iter()).any(|s| s.0 == PT_GNU_EH_FRAME && s.2 == hdr_off),
            "{what}: PT_GNU_EH_FRAME covers .eh_frame_hdr"
        );
        assert_eq!(
            rd32(eh_off + eh_size - 4),
            0,
            "{what}: the table is terminated"
        );
        assert_eq!(bytes[hdr_off..hdr_off + 4], [1, 0x1b, 0x03, 0x3b], "{what}");
        assert_eq!(
            rel(hdr_addr + 4, hdr_off + 4),
            eh_addr,
            "{what}: eh_frame_ptr"
        );
        assert_eq!(rd32(hdr_off + 8), 1, "{what}: eh_fn's FDE alone");
        assert_eq!(rel(hdr_addr, hdr_off + 12), addr("eh_fn"), "{what}");
        let fde = rel(hdr_addr, hdr_off + 16);
        let fde_off = eh_off + (fde - eh_addr) as usize;
        assert_eq!(rel(fde + 8, fde_off + 8), addr("eh_fn"), "{what}: pc_begin");
        let (_, frame_off, frame_size) = span(".debug_frame");
        let frames = &bytes[frame_off..frame_off + frame_size];
        let fdes = debug_frame_fdes(frames);
        let locs: Vec<u64> = fdes.iter().map(|f| f.1).collect();
        for (name, present) in [("main", true), ("dbg_fn", true), ("eh_fn", false)] {
            assert_eq!(
                locs.contains(&addr(name)),
                present,
                "{what}: {name} in {locs:x?}"
            );
        }
        for (cie, _) in fdes {
            assert_eq!(
                frames[cie + 4..cie + 8],
                [0xff; 4],
                "{what}: a CIE at {cie:#x}"
            );
        }
    }
}

/// `(segment, section)` pairs of a Mach-O image, in declaration order.
fn macho_section_names(bytes: &[u8]) -> Vec<(String, String)> {
    let u32at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
    let name = |at: usize| {
        let end = at
            + bytes[at..at + 16]
                .iter()
                .position(|&b| b == 0)
                .unwrap_or(16);
        String::from_utf8_lossy(&bytes[at..end]).into_owned()
    };
    let mut out = Vec::new();
    let mut lc = 32;
    for _ in 0..u32at(16) {
        if u32at(lc) == 0x19 {
            for s in 0..u32at(lc + 64) {
                let sh = lc + 72 + s * 80;
                out.push((name(sh + 16), name(sh)));
            }
        }
        lc += u32at(lc + 4);
    }
    out
}

/// Section names of a PE image, in section-table order, each with its
/// characteristics word.
fn pe_section_names(bytes: &[u8]) -> Vec<(String, u32)> {
    let u16at = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap()) as usize;
    let u32at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let pe = u32at(0x3C) as usize;
    let table = pe + 24 + u16at(pe + 20);
    (0..u16at(pe + 6))
        .map(|i| {
            let at = table + i * 40;
            let end = at + bytes[at..at + 8].iter().position(|&b| b == 0).unwrap_or(8);
            (
                String::from_utf8_lossy(&bytes[at..end]).into_owned(),
                u32at(at + 36),
            )
        })
        .collect()
}

/// Sources exercising one named section per storage class, plus a name
/// over the 16-byte Mach-O section-name limit.
fn write_named_section_sources(dir: &std::path::Path) {
    write_source(
        dir,
        "a.c",
        "static const long ro __attribute__((section(\"myro\"), used)) = 1;\n\
         static long rw __attribute__((section(\"myrw\"), used)) = 2;\n\
         static long over __attribute__((section(\"a_name_past_the_macho_limit\"), used)) = 3;\n",
    );
    write_source(
        dir,
        "main.c",
        "extern const long __start_myro[], __stop_myro[];\n\
         extern const long __start_a_name_past_the_macho_limit[];\n\
         extern const long __stop_a_name_past_the_macho_limit[];\n\
         int main(void) {\n\
         if (__stop_myro - __start_myro != 1) return 1;\n\
         return __stop_a_name_past_the_macho_limit\n\
         - __start_a_name_past_the_macho_limit == 1 ? 0 : 2; }\n",
    );
}

/// The merged path gives a grouped named section its own Mach-O
/// section inside the segment its family maps, and the family sections
/// stay for what was not grouped out. A name past the 16-byte section
/// name field keeps the folded placement its bounds already describe.
#[test]
fn named_sections_get_their_own_macho_section() {
    let dir = tempdir("named-section-macho");
    write_named_section_sources(&dir);
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("--target=macos-aarch64")
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("a.c"))
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "link named sections for Mach-O",
    );
    let image = std::fs::read(&exe).expect("read image");
    let names = macho_section_names(&image);
    let find = |s: &str| names.iter().find(|(_, n)| n == s).map(|(g, _)| g.clone());
    assert_eq!(
        find("myro").as_deref(),
        Some("__TEXT"),
        "a read-only name maps in __TEXT: {names:?}"
    );
    assert_eq!(
        find("myrw").as_deref(),
        Some("__DATA"),
        "a writable name maps in __DATA: {names:?}"
    );
    assert!(
        find("a_name_past_the_macho_limit").is_none(),
        "a name past 16 bytes has no section of its own: {names:?}"
    );
    for (seg, sect) in [
        ("__TEXT", "__text"),
        ("__TEXT", "__const"),
        ("__DATA", "__data"),
    ] {
        assert!(
            names.iter().any(|(g, n)| g == seg && n == sect),
            "`{seg},{sect}` in {names:?}"
        );
    }
    // Sections are declared in address order within each segment.
    for (seg, _) in &names {
        let addrs: Vec<u64> = section_addrs(&image, seg);
        assert!(
            addrs.windows(2).all(|w| w[0] <= w[1]),
            "`{seg}` sections out of address order: {addrs:?}"
        );
    }
    #[cfg(target_os = "macos")]
    {
        let out = Command::new(&exe).output().expect("run the image");
        assert_eq!(out.status.code(), Some(0), "named-section bounds hold");
    }
}

/// Section `addr` fields of one Mach-O segment, in declaration order.
fn section_addrs(bytes: &[u8], seg: &str) -> Vec<u64> {
    let u32at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
    let mut out = Vec::new();
    let mut lc = 32;
    for _ in 0..u32at(16) {
        if u32at(lc) == 0x19 && bytes[lc + 8..lc + 8 + seg.len()] == *seg.as_bytes() {
            for s in 0..u32at(lc + 64) {
                let sh = lc + 72 + s * 80;
                out.push(u64::from_le_bytes(
                    bytes[sh + 32..sh + 40].try_into().unwrap(),
                ));
            }
        }
        lc += u32at(lc + 4);
    }
    out
}

/// The PE writer gives a grouped named section a section header of
/// its own. A PE section RVA is SectionAlignment-aligned, so each
/// takes a slot past `.data`; the read-only families keep `.rdata`'s
/// characteristics and the writable ones `.data`'s, and the table
/// stays in ascending RVA order.
#[test]
fn named_sections_get_their_own_pe_section() {
    const CNT_INITIALIZED: u32 = 0x40;
    const MEM_READ: u32 = 0x4000_0000;
    const MEM_WRITE: u32 = 0x8000_0000;
    let dir = tempdir("named-section-pe");
    write_named_section_sources(&dir);
    let exe = dir.join("prog.exe");
    run(
        Command::new(badc())
            .arg("--target=windows-x64")
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("a.c"))
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "link named sections for PE",
    );
    let image = std::fs::read(&exe).expect("read image");
    let names = pe_section_names(&image);
    let chars = |s: &str| names.iter().find(|(n, _)| n == s).map(|(_, c)| *c);
    assert_eq!(
        chars("myro"),
        Some(CNT_INITIALIZED | MEM_READ),
        "a read-only name maps without write permission: {names:?}"
    );
    assert_eq!(
        chars("myrw"),
        Some(CNT_INITIALIZED | MEM_READ | MEM_WRITE),
        "a writable name keeps .data's characteristics: {names:?}"
    );
    // A name past the 8-byte header field is truncated, as link.exe
    // truncates its own; the bytes still get a section.
    assert!(
        chars("a_name_p").is_some(),
        "a truncated name still gets a section: {names:?}"
    );
    for n in [".text", ".rdata", ".data"] {
        assert!(names.iter().any(|(s, _)| s == n), "`{n}` in {names:?}");
    }
    let rvas = pe_section_rvas(&image);
    assert!(
        rvas.windows(2).all(|w| w[0] < w[1]),
        "the section table must ascend by RVA: {rvas:?}"
    );
}

/// Section `VirtualAddress` fields of a PE image, in table order.
fn pe_section_rvas(bytes: &[u8]) -> Vec<u32> {
    let u16at = |o: usize| u16::from_le_bytes(bytes[o..o + 2].try_into().unwrap()) as usize;
    let u32at = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let pe = u32at(0x3C) as usize;
    let table = pe + 24 + u16at(pe + 20);
    (0..u16at(pe + 6))
        .map(|i| u32at(table + i * 40 + 12))
        .collect()
}

/// A unit defining `__start_<name>` itself keeps that definition: the
/// pair is synthesized only where nothing else defines it, and
/// `__start_tty` is an ordinary function in at least one real tree.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn an_object_definition_outranks_a_synthesized_section_bound() {
    let dir = tempdir("start-stop-conflict");
    write_source(
        &dir,
        "main.c",
        "static const int t __attribute__((section(\"tty\"), used)) = 5;\n\
         int __start_tty(void) { return 7; }\n\
         int main(void) { return __start_tty() == 7 && t == 5 ? 0 : 1; }\n",
    );
    let exe = dir.join("prog");
    run(
        Command::new(badc())
            .arg("-o")
            .arg(&exe)
            .arg(dir.join("main.c"))
            .current_dir(&dir),
        "link a unit defining __start_tty itself",
    );
    let out = Command::new(&exe).output().expect("run prog");
    assert_eq!(out.status.code(), Some(0), "the object's definition wins");
}

/// `--gc-sections` through the ld persona: an identifier-named section
/// nothing reaches is dropped, one bracketed by a referenced
/// `__start_` / `__stop_` pair is kept, and without the option both
/// survive.
#[cfg(target_os = "linux")]
#[test]
fn gc_sections_drops_unreachable_named_sections() {
    let dir = tempdir("gc-sections");
    let src = write_source(
        &dir,
        "gc.c",
        "static const int live[2] __attribute__((section(\"livetab\"), used)) = { 1, 2 };\n\
         static const int dead[8] __attribute__((section(\"deadtab\"), used)) = { 0 };\n\
         extern const int __start_livetab[], __stop_livetab[];\n\
         int main(void) { return __stop_livetab - __start_livetab; }\n",
    );
    let obj = dir.join("gc.o");
    run(
        Command::new(badc())
            .args(["-q", "-c"])
            .arg(&src)
            .arg("-o")
            .arg(&obj)
            .current_dir(&dir),
        "compile the gc unit",
    );
    let link = |out: &str, gc: bool| -> Vec<(String, u32, u64)> {
        let exe = dir.join(out);
        let mut c = Command::new(badc());
        c.arg("--ld");
        if gc {
            c.arg("--gc-sections");
        }
        run(
            c.args(["-e", "main", "-o"])
                .arg(&exe)
                .arg(&obj)
                .current_dir(&dir),
            "link the gc unit",
        );
        elf_sections(&std::fs::read(&exe).expect("read image"))
    };
    let kept = link("gc_off", false);
    assert!(kept.iter().any(|s| s.0 == "deadtab"), "{kept:?}");
    assert!(kept.iter().any(|s| s.0 == "livetab"), "{kept:?}");
    let swept = link("gc_on", true);
    assert!(!swept.iter().any(|s| s.0 == "deadtab"), "{swept:?}");
    assert!(swept.iter().any(|s| s.0 == "livetab"), "{swept:?}");
}

// AArch64 input-section alignment and the MOVW group relocations.
// Every golden here was measured against GNU ld 2.46.1 on
// linux-aarch64; the cross-target links run on any host.
mod aarch64_link {
    use super::{badc, run, tempdir};
    use std::path::{Path, PathBuf};
    use std::process::Command;

    fn write(dir: &Path, name: &str, body: &str) -> PathBuf {
        let p = dir.join(name);
        std::fs::write(&p, body).expect("write source");
        p
    }

    /// Write each source and assemble it for linux-aarch64.
    fn assemble_a64(dir: &Path, srcs: &[(&str, &str)]) -> Vec<PathBuf> {
        let mut objs: Vec<PathBuf> = Vec::new();
        for (name, body) in srcs {
            let src = write(dir, name, body);
            let obj = dir.join(format!("{}.o", name.trim_end_matches(".s")));
            run(
                Command::new(badc())
                    .args(["-q", "-c", "--target=linux-aarch64"])
                    .arg(&src)
                    .arg("-o")
                    .arg(&obj)
                    .current_dir(dir),
                "assemble for linux-aarch64",
            );
            objs.push(obj);
        }
        objs
    }

    /// Link the sources into a freestanding linux-aarch64 image and
    /// return `(image bytes, link map)`.
    fn link_a64(dir: &Path, srcs: &[(&str, &str)]) -> (Vec<u8>, String) {
        let objs = assemble_a64(dir, srcs);
        let exe = dir.join("prog");
        let map = dir.join("prog.map");
        let mut c = Command::new(badc());
        c.args(["-q", "--target=linux-aarch64", "--freestanding"]);
        run(
            c.args(&objs)
                .arg("-o")
                .arg(&exe)
                .arg(format!("-Map={}", map.display()))
                .current_dir(dir),
            "link for linux-aarch64",
        );
        (
            std::fs::read(&exe).expect("read image"),
            std::fs::read_to_string(&map).expect("read map"),
        )
    }

    /// Attempt the same link and return the driver's stderr on failure.
    fn link_a64_err(dir: &Path, srcs: &[(&str, &str)]) -> String {
        let objs = assemble_a64(dir, srcs);
        let out = Command::new(badc())
            .args(["-q", "--target=linux-aarch64", "--freestanding"])
            .args(&objs)
            .arg("-o")
            .arg(dir.join("prog"))
            .current_dir(dir)
            .output()
            .expect("run the link");
        assert!(!out.status.success(), "the link was expected to fail");
        String::from_utf8_lossy(&out.stderr).into_owned()
    }

    /// Runtime address a link map gives a global symbol.
    fn map_symbol(map: &str, name: &str) -> u64 {
        for line in map.lines() {
            let mut f = line.split_whitespace();
            let (Some(addr), Some(sym)) = (f.next(), f.next()) else {
                continue;
            };
            if sym == name
                && f.next().is_none()
                && let Some(hex) = addr.strip_prefix("0x")
            {
                return u64::from_str_radix(hex, 16).expect("map address");
            }
        }
        panic!("`{name}` not in the link map:\n{map}");
    }

    /// Little-endian word an ELF64 image holds at `vaddr`.
    fn word_at(bytes: &[u8], vaddr: u64) -> u32 {
        let rd16 = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize;
        let rd32 = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
        let rd64 = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
        let e_phoff = rd64(0x20) as usize;
        let e_phentsize = rd16(0x36);
        for i in 0..rd16(0x38) {
            let ph = e_phoff + i * e_phentsize;
            let (p_vaddr, p_offset, p_filesz) = (rd64(ph + 16), rd64(ph + 8), rd64(ph + 32));
            if rd32(ph) == 1 && (p_vaddr..p_vaddr + p_filesz).contains(&vaddr) {
                return rd32((p_offset + (vaddr - p_vaddr)) as usize);
            }
        }
        panic!("vaddr {vaddr:#x} is in no PT_LOAD");
    }

    const ISLANDS: &str = "	.text\n\
                           	nop\n\
                           	nop\n\
                           	nop\n\
                           	.balign 16\n\
                           	.globl isle16\n\
                           isle16:\n\
                           	.quad 0x1122334455667788\n\
                           	.quad 0x99aabbccddeeff00\n\
                           	nop\n\
                           	.section .text.k32,\"ax\",@progbits\n\
                           	.balign 32\n\
                           	.globl isle32\n\
                           isle32:\n\
                           	.quad 1\n\
                           	.quad 2\n\
                           	nop\n\
                           	.section .text.k64,\"ax\",@progbits\n\
                           	.balign 64\n\
                           	.globl isle64\n\
                           isle64:\n\
                           	.quad 5\n";

    /// Each input text section keeps the alignment it claims
    /// (`sh_addralign`) once the image is laid out: the three islands
    /// land at 16-, 32- and 64-aligned addresses, and `.text` reports the
    /// widest of them.
    #[test]
    fn merged_text_keeps_each_input_section_alignment() {
        let dir = tempdir("a64-text-align");
        let main = "	.text\n\
                    	.globl __c5_entry\n\
                    __c5_entry:\n\
                    	adrp	x0, isle16\n\
                    	ldr	q0, [x0, #:lo12:isle16]\n\
                    	ret\n";
        let (image, map) = link_a64(&dir, &[("m.s", main), ("i.s", ISLANDS)]);
        for (name, align) in [("isle16", 16u64), ("isle32", 32), ("isle64", 64)] {
            let at = map_symbol(&map, name);
            assert_eq!(at % align, 0, "{name} at {at:#x} is not {align}-aligned");
        }
        // `.text`'s own header has to agree with where it starts.
        let rd16 = |o: usize| u16::from_le_bytes([image[o], image[o + 1]]) as usize;
        let rd64 = |o: usize| u64::from_le_bytes(image[o..o + 8].try_into().unwrap());
        let e_shoff = rd64(0x28) as usize;
        let (esz, num, strndx) = (rd16(0x3a), rd16(0x3c), rd16(0x3e));
        let str_off = rd64(e_shoff + strndx * esz + 0x18) as usize;
        let mut seen = false;
        for i in 0..num {
            let sh = e_shoff + i * esz;
            let n = str_off + u32::from_le_bytes(image[sh..sh + 4].try_into().unwrap()) as usize;
            if image[n..n + 6] != *b".text\0" {
                continue;
            }
            let (addr, align) = (rd64(sh + 16), rd64(sh + 48));
            assert_eq!(align, 64, ".text should report the widest input alignment");
            assert_eq!(addr % align, 0, ".text at {addr:#x} is not {align}-aligned");
            seen = true;
        }
        assert!(seen, "no .text section header");
    }

    /// A 16-byte load reaching a 16-aligned island: the scaled imm12
    /// can only carry a multiple of the access size, so a dropped
    /// alignment stops the link.
    #[test]
    fn scaled_16_byte_load_reaches_an_aligned_text_island() {
        let dir = tempdir("a64-scaled-ldr");
        let main = "	.text\n\
                    	.globl __c5_entry\n\
                    __c5_entry:\n\
                    	adrp	x0, isle16\n\
                    	ldr	q0, [x0, #:lo12:isle16]\n\
                    	ret\n";
        let (image, map) = link_a64(&dir, &[("m.s", main), ("i.s", ISLANDS)]);
        let entry = map_symbol(&map, "__c5_entry");
        let isle = map_symbol(&map, "isle16");
        // `ldr q0, [x0, #imm12]`: imm12 at bits 21:10, scaled by 16.
        let ldr = word_at(&image, entry + 4);
        assert_eq!(
            u64::from((ldr >> 10) & 0xfff) * 16,
            isle & 0xfff,
            "the scaled offset must reach the island's in-page address"
        );
    }

    /// Every MOVW group relocation over a link-time constant, against
    /// the words GNU ld writes for the same input.
    #[test]
    fn movw_group_relocations_match_gnu_ld() {
        // (specifier, symbol value, the word `ld` produced)
        let cases: &[(&str, &str, u32)] = &[
            ("movz	x5, :abs_g3:K", "0xfedc89ab1234f0f0", 0xd2ff_db85),
            ("movz	x5, :abs_g2_nc:K", "0xfedc89ab1234f0f0", 0xd2d1_3565),
            ("movz	x5, :abs_g1_nc:K", "0xfedc89ab1234f0f0", 0xd2a2_4685),
            ("movz	x5, :abs_g0_nc:K", "0xfedc89ab1234f0f0", 0xd29e_1e05),
            ("movk	x5, :abs_g2_nc:K", "0xfedc89ab1234f0f0", 0xf2d1_3565),
            ("movk	x5, :abs_g1_nc:K", "0xfedc89ab1234f0f0", 0xf2a2_4685),
            ("movk	x5, :abs_g0_nc:K", "0xfedc89ab1234f0f0", 0xf29e_1e05),
            ("movz	x5, :abs_g0:K", "0xbeef", 0xd297_dde5),
            ("movz	x5, :abs_g1:K", "0xcafe0000", 0xd2b9_5fc5),
            ("movz	x5, :abs_g2:K", "0xdead00000000", 0xd2db_d5a5),
            ("movz	x5, :abs_g0_s:K", "0x7fff", 0xd28f_ffe5),
            ("movz	x5, :abs_g0_s:K", "-0x8000", 0x928f_ffe5),
            ("movz	x5, :abs_g1_s:K", "0x7fffffff", 0xd2af_ffe5),
            ("movz	x5, :abs_g1_s:K", "-0x80000000", 0x92af_ffe5),
            ("movz	x5, :abs_g2_s:K", "0x123456789abc", 0xd2c2_4685),
            ("movz	x5, :abs_g2_s:K", "-0x800", 0x92c0_0005),
            ("movz	w5, :abs_g0_nc:K", "0xbeef", 0x5297_dde5),
            ("movk	w5, :abs_g1_nc:K", "0xcafe0000", 0x72b9_5fc5),
        ];
        for (i, (insn, value, want)) in cases.iter().enumerate() {
            let dir = tempdir(&format!("a64-movw-{i}"));
            let main = format!("	.text\n	.globl __c5_entry\n__c5_entry:\n	{insn}\n	ret\n");
            let defs = format!("	.globl K\n	.set K, {value}\n");
            let (image, map) = link_a64(&dir, &[("m.s", &main), ("d.s", &defs)]);
            let got = word_at(&image, map_symbol(&map, "__c5_entry"));
            assert_eq!(
                got, *want,
                "`{insn}` over {value}: got {got:#010x}, ld writes {want:#010x}"
            );
        }
    }

    /// The checked groups refuse a value they cannot hold, as ld does
    /// rather than narrowing it. The `_NC` groups take the same values.
    #[test]
    fn movw_checked_groups_refuse_an_out_of_range_value() {
        for (i, (insn, value)) in [
            ("movz	x5, :abs_g0:K", "0x10000"),
            ("movz	x5, :abs_g1:K", "0x100000000"),
            ("movz	x5, :abs_g2:K", "0x1000000000000"),
            ("movz	x5, :abs_g0_s:K", "0x10000"),
            ("movz	x5, :abs_g1_s:K", "0x100000000"),
            ("movz	x5, :abs_g2_s:K", "0x1000000000000"),
        ]
        .iter()
        .enumerate()
        {
            let dir = tempdir(&format!("a64-movw-range-{i}"));
            let main = format!("	.text\n	.globl __c5_entry\n__c5_entry:\n	{insn}\n	ret\n");
            let defs = format!("	.globl K\n	.set K, {value}\n");
            let err = link_a64_err(&dir, &[("m.s", &main), ("d.s", &defs)]);
            assert!(
                err.contains("relocation truncated to fit"),
                "`{insn}` over {value} should be refused: {err}"
            );
        }
    }

    /// A MOVW group over a section-relative symbol, `tgt` at the end of
    /// the same section.
    const MOVW_MAIN: &str = "\t.text\n\
                             \t.globl __c5_entry\n\
                             __c5_entry:\n\
                             \tmovz\tx5, :abs_g2_s:tgt\n\
                             \tmovk\tx5, :abs_g1_nc:tgt\n\
                             \tmovk\tx5, :abs_g0_nc:tgt\n\
                             \tret\n\
                             \t.globl tgt\n\
                             tgt:\n\
                             \tnop\n";

    /// The group holds part of a runtime address, which a freestanding
    /// image has at link time: each instruction takes its 16-bit slice.
    #[test]
    fn movw_against_a_placed_symbol_resolves_in_a_freestanding_image() {
        let dir = tempdir("a64-movw-placed");
        let (image, map) = link_a64(&dir, &[("m.s", MOVW_MAIN)]);
        let entry = map_symbol(&map, "__c5_entry");
        let tgt = map_symbol(&map, "tgt");
        for (i, group) in [2u32, 1, 0].into_iter().enumerate() {
            let word = word_at(&image, entry + 4 * i as u64);
            assert_eq!((word >> 21) & 3, group, "hw field of {word:#010x}");
            assert_eq!(
                ((word >> 5) & 0xffff) as u64,
                (tgt >> (16 * group)) & 0xffff,
                "group {group} of {tgt:#x} in {word:#010x}"
            );
        }
    }

    /// An image the loader places refuses the group in a `-shared` link,
    /// since no dynamic form carries an instruction field.
    #[test]
    fn movw_against_a_placed_symbol_is_refused_in_a_shared_object() {
        let dir = tempdir("a64-movw-shared");
        let objs = assemble_a64(&dir, &[("m.s", MOVW_MAIN)]);
        let out = Command::new(badc())
            .args(["-q", "--target=linux-aarch64", "--shared"])
            .args(&objs)
            .arg("-o")
            .arg(dir.join("libm.so"))
            .current_dir(&dir)
            .output()
            .expect("run the link");
        assert!(!out.status.success(), "the link was expected to fail");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(
            err.contains("R_AARCH64_MOVW_SABS_G2")
                && err.contains("can not be used when making a shared object"),
            "{err}"
        );
        assert!(err.contains("m.o(.text+0x0)"), "the site is named: {err}");
    }

    /// The group in a hosted image: the default position-independent
    /// link refuses it, and a `-no-pie` one places the image, where the
    /// group takes the object's address and the image runs.
    #[test]
    fn movw_against_a_placed_symbol_links_into_a_no_pie_image() {
        let dir = tempdir("a64-movw-no-pie");
        let asm = write(
            &dir,
            "addr.s",
            "\t.text\n\
             \t.globl obj_addr\n\
             obj_addr:\n\
             \tmovz\tx0, :abs_g2_s:obj\n\
             \tmovk\tx0, :abs_g1_nc:obj\n\
             \tmovk\tx0, :abs_g0_nc:obj\n\
             \tret\n\
             \t.data\n\
             \t.balign 8\n\
             \t.globl obj\n\
             obj:\n\
             \t.quad 7\n",
        );
        let main = write(
            &dir,
            "main.c",
            "extern long obj;\nextern long *obj_addr(void);\n\
             int main(void) { return obj_addr() == &obj && obj == 7 ? 0 : 1; }\n",
        );
        let link = |flag: Option<&str>, exe: &Path| {
            Command::new(badc())
                .args(["-q", "--target=linux-aarch64"])
                .args(flag)
                .arg(&asm)
                .arg(&main)
                .arg("-o")
                .arg(exe)
                .current_dir(&dir)
                .output()
                .expect("run badc")
        };
        let refused = link(None, &dir.join("pie"));
        let err = String::from_utf8_lossy(&refused.stderr);
        assert!(
            !refused.status.success()
                && err.contains("R_AARCH64_MOVW_SABS_G2")
                && err.contains("position-independent executable"),
            "{err}"
        );
        let exe = dir.join("placed");
        let placed = link(Some("-no-pie"), &exe);
        assert!(
            placed.status.success(),
            "{}",
            String::from_utf8_lossy(&placed.stderr)
        );
        if super::host_linux_target() == "linux-aarch64" {
            let out = Command::new(&exe).output().expect("run the image");
            assert_eq!(out.status.code(), Some(0), "the group holds &obj");
        }
    }

    /// Build a host-native image from one asm source plus a `main` that
    /// exits nonzero on the first check it fails, run it, and require 0.
    /// The `main` compiles for the host data model, which is LLP64 on
    /// Windows, so a 64-bit value the asm returns needs `long long`.
    #[cfg(target_arch = "aarch64")]
    fn run_host_image(tag: &str, asm: &str, main: &str) {
        let dir = tempdir(tag);
        let exe = dir.join("prog");
        run(
            Command::new(badc())
                .arg("-q")
                .arg(write(&dir, "unit.s", asm))
                .arg(write(&dir, "main.c", main))
                .arg("-o")
                .arg(&exe)
                .current_dir(&dir),
            "build the host-native image",
        );
        let out = Command::new(&exe).output().expect("run prog");
        assert_eq!(
            out.status.code(),
            Some(0),
            "stdout={:?} stderr={:?}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    /// The alignment fix on the host: a 16-aligned island read through
    /// a scaled 16-byte load, in a Mach-O image on macOS, an ELF one on
    /// Linux and a PE one on Windows.
    #[cfg(target_arch = "aarch64")]
    #[test]
    fn aligned_text_island_runs_on_the_host() {
        let asm = "	.text\n\
                   	nop\n\
                   	nop\n\
                   	nop\n\
                   	.balign 16\n\
                   	.globl isle16\n\
                   isle16:\n\
                   	.quad 0x1122334455667788\n\
                   	.quad 0x99aabbccddeeff00\n\
                   	.globl load_isle\n\
                   load_isle:\n\
                   	adrp	x1, isle16\n\
                   	ldr	q0, [x1, #:lo12:isle16]\n\
                   	mov	x0, v0.d[0]\n\
                   	ret\n\
                   	.globl isle_addr\n\
                   isle_addr:\n\
                   	adrp	x0, isle16\n\
                   	add	x0, x0, #:lo12:isle16\n\
                   	ret\n";
        let main = "extern unsigned long long load_isle(void), isle_addr(void);\n\
                    int main(void) {\n\
                    	if (isle_addr() % 16) return 1;\n\
                    	if (load_isle() != 0x1122334455667788ULL) return 2;\n\
                    	return 0;\n\
                    }\n";
        let asm = super::host_c_symbols(asm, &["load_isle", "isle_addr"]);
        run_host_image("a64-align-run", &asm, main);
    }

    /// The MOVW groups on the host: a value assembled from four
    /// unsigned groups, one from the signed top group, and a negative
    /// one that turns the leading `movz` into a `movn`.
    #[cfg(target_arch = "aarch64")]
    #[test]
    fn movw_constants_run_on_the_host() {
        let asm = "	.globl KBIG\n\
                   	.globl KMID\n\
                   	.globl KNEG\n\
                   	.set KBIG, 0xfedc89ab1234f0f0\n\
                   	.set KMID, 0x123456789abc\n\
                   	.set KNEG, -0x800\n\
                   	.text\n\
                   	.globl get_kbig\n\
                   get_kbig:\n\
                   	movz	x0, :abs_g3:KBIG\n\
                   	movk	x0, :abs_g2_nc:KBIG\n\
                   	movk	x0, :abs_g1_nc:KBIG\n\
                   	movk	x0, :abs_g0_nc:KBIG\n\
                   	ret\n\
                   	.globl get_kmid\n\
                   get_kmid:\n\
                   	movz	x0, :abs_g2_s:KMID\n\
                   	movk	x0, :abs_g1_nc:KMID\n\
                   	movk	x0, :abs_g0_nc:KMID\n\
                   	ret\n\
                   	.globl get_kneg\n\
                   get_kneg:\n\
                   	movz	x0, :abs_g2_s:KNEG\n\
                   	movk	x0, :abs_g1_nc:KNEG\n\
                   	movk	x0, :abs_g0_nc:KNEG\n\
                   	ret\n";
        let main = "extern unsigned long long get_kbig(void), get_kmid(void), get_kneg(void);\n\
                    int main(void) {\n\
                    	if (get_kbig() != 0xfedc89ab1234f0f0ULL) return 1;\n\
                    	if (get_kmid() != 0x123456789abcULL) return 2;\n\
                    	if (get_kneg() != (unsigned long long)-0x800LL) return 3;\n\
                    	return 0;\n\
                    }\n";
        let asm = super::host_c_symbols(asm, &["get_kbig", "get_kmid", "get_kneg"]);
        run_host_image("a64-movw-run", &asm, main);
    }

    /// An `R_AARCH64_ABS64` data slot naming an absolute symbol takes
    /// the constant, with no load-time relocation behind it.
    #[test]
    fn abs64_data_slot_over_an_absolute_symbol_takes_the_constant() {
        let dir = tempdir("a64-abs64-const");
        let main = "	.text\n\
                    	.globl __c5_entry\n\
                    __c5_entry:\n\
                    	ret\n\
                    	.data\n\
                    	.globl slot\n\
                    slot:\n\
                    	.quad K\n";
        let defs = "	.globl K\n	.set K, 0x123456789abc\n";
        let (image, map) = link_a64(&dir, &[("m.s", main), ("d.s", defs)]);
        let at = map_symbol(&map, "slot");
        let lo = u64::from(word_at(&image, at));
        let hi = u64::from(word_at(&image, at + 4));
        assert_eq!(lo | (hi << 32), 0x1234_5678_9abc);
    }

    // Cortex-A53 erratum 843419, end to end through `badc --ld`.
    //
    // Whether a link reaches this path at all is decided by its final
    // addresses: an erratum sequence must land at a 0xff8/0xffc page
    // offset. The sequence here is placed by the script, so the cover does
    // not depend on a corpus.

    /// An ADRP at page offset 0xff8 whose dependent load/store follows,
    /// in a section a debug section precedes. The words are `.inst`:
    /// the scan skips `$d` data spans, and a relocated `adrp` would put
    /// the addressed page in the assembler's hands rather than the
    /// test's.
    const A53_UNIT: &str = "	.section .debug_info,\"\",@progbits\n\
                            	.byte 0,0,0,0\n\
                            	.section .text.f,\"ax\",@progbits\n\
                            	.globl f\n\
                            f:\n\
                            	.inst 0x90001000\n\
                            	.inst 0xf9400041\n\
                            	.inst 0xf9400403\n\
                            	.inst 0xd65f03c0\n";

    /// The veneer symbols an erratum link leaves, `(name, address)`.
    fn a53_veneers(dir: &Path, obj: &Path, tag: &str, strip_debug: bool) -> Vec<(String, u64)> {
        let script = write(
            dir,
            "a53.lds",
            "SECTIONS { . = 0xff8; .text : { *(.text.f) } }\n",
        );
        let exe = dir.join(format!("{tag}.elf"));
        let mut c = Command::new(badc());
        c.arg("--ld")
            .arg("-T")
            .arg(&script)
            .arg("--fix-cortex-a53-843419")
            .args(["-z", "max-page-size=0x1000"]);
        if strip_debug {
            c.arg("--strip-debug");
        }
        run(
            c.arg(obj).arg("-o").arg(&exe).current_dir(dir),
            "erratum link",
        );
        let mut v: Vec<(String, u64)> =
            super::elf_symbols(&std::fs::read(&exe).expect("read image"))
                .into_iter()
                .filter(|s| s.0.starts_with("e843419@"))
                .map(|s| (s.0, s.1))
                .collect();
        v.sort();
        v
    }

    /// Runtime address an unconditional `B` at `pc` names.
    fn b_target(word: u32, pc: u64) -> u64 {
        assert_eq!(word & 0xfc00_0000, 0x1400_0000, "{word:#010x} is not a B");
        let imm = ((word & 0x03ff_ffff) as i32) << 6 >> 6;
        pc.wrapping_add(i64::from(imm * 4) as u64)
    }

    /// The dependent load/store moves into a veneer and its site takes a
    /// branch, and the veneer keeps its name across a `--strip-debug`
    /// link, so a stripped link and an unstripped one of the same inputs
    /// produce the same symbol table.
    #[test]
    fn a53_veneers_survive_a_strip_debug_link_unchanged() {
        let dir = tempdir("a64-erratum-843419");
        let obj = assemble_a64(&dir, &[("e.s", A53_UNIT)]).remove(0);
        let kept = a53_veneers(&dir, &obj, "kept", false);
        assert_eq!(kept.len(), 1, "the sequence must take a veneer: {kept:?}");
        let image = std::fs::read(dir.join("kept.elf")).expect("read image");
        let (site, veneer) = (0x1000u64, kept[0].1);
        assert_eq!(
            word_at(&image, 0xff8),
            0x9000_1000,
            "the ADRP is left alone"
        );
        assert_eq!(b_target(word_at(&image, site), site), veneer);
        assert_eq!(word_at(&image, veneer), 0xf940_0403, "the load/store moved");
        assert_eq!(b_target(word_at(&image, veneer + 4), veneer + 4), site + 4);
        assert_eq!(kept, a53_veneers(&dir, &obj, "stripped", true));
    }
}

/// A shared object's default-visibility definitions may be preempted
/// (System V gABI, symbol visibility), so read-only code reaches one
/// through the GOT or the PLT. A PC-relative address of one is refused
/// rather than bound to the object's own definition; a branch, a GOT load
/// and a hidden definition's address link.
#[test]
fn a_pc_relative_address_of_a_preemptible_definition_is_refused_in_a_shared_object() {
    let dir = tempdir("preempt-pcrel");
    let defs =
        "\t.globl\thook\nhook:\n\tret\n\t.globl\tlocal_fn\n\t.hidden\tlocal_fn\nlocal_fn:\n\tret\n";
    for (target, linked, refused, rtype) in [
        (
            "linux-x64",
            "\tcall\thook\n\tmovq\thook@GOTPCREL(%rip), %rax\n\tleaq\tlocal_fn(%rip), %rax\n",
            "\tleaq\thook(%rip), %rax\n",
            "R_X86_64_PC32",
        ),
        (
            "linux-aarch64",
            "\tbl\thook\n\tadrp\tx0, :got:hook\n\tldr\tx0, [x0, :got_lo12:hook]\n\
             \tadrp\tx0, local_fn\n\tadd\tx0, x0, :lo12:local_fn\n",
            "\tadrp\tx0, hook\n\tadd\tx0, x0, :lo12:hook\n",
            "R_AARCH64_ADR_PREL_PG_HI21",
        ),
    ] {
        for (body, ok) in [(linked, true), (refused, false)] {
            let src = write_source(
                &dir,
                "u.s",
                &format!("\t.text\n\t.globl\tuse\nuse:\n{body}\tret\n{defs}"),
            );
            let obj = dir.join("u.o");
            run(
                Command::new(badc())
                    .args(["-q", "-c", &format!("--target={target}")])
                    .arg(&src)
                    .arg("-o")
                    .arg(&obj),
                "assemble",
            );
            let out = Command::new(badc())
                .args(["-q", &format!("--target={target}"), "-shared"])
                .arg(&obj)
                .arg("-o")
                .arg(dir.join("libu.so"))
                .output()
                .expect("run the link");
            let err = String::from_utf8_lossy(&out.stderr);
            if ok {
                assert!(out.status.success(), "{target}: {err}");
            } else {
                assert!(
                    !out.status.success()
                        && err.contains(&format!("{rtype} "))
                        && err.contains(
                            "against symbol `hook` can not be used when making a shared object"
                        ),
                    "{target}: {err}"
                );
            }
        }
    }
}

// COMDAT groups reach the linker from C++ inline functions and from
// gcc's PIC thunks, and no compiler here emits one, so the inputs are
// written out directly. x86-64 only: the bodies are machine code.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
mod comdat {
    use super::{badc, run, tempdir};
    use std::path::{Path, PathBuf};
    use std::process::Command;

    const SHT_PROGBITS: u32 = 1;
    const SHT_SYMTAB: u32 = 2;
    const SHT_STRTAB: u32 = 3;
    const SHT_RELA: u32 = 4;
    const SHT_GROUP: u32 = 17;
    const SHF_ALLOC: u64 = 0x2;
    const SHF_EXECINSTR: u64 = 0x4;
    const SHF_GROUP: u64 = 0x200;
    const GRP_COMDAT: u32 = 1;
    const R_X86_64_PLT32: u32 = 4;

    struct Sec<'a> {
        name: &'a str,
        flags: u64,
        body: &'a [u8],
        /// `(offset, symbol index, type, addend)`.
        relocs: &'a [(u64, u32, u32, i64)],
    }

    /// `(name, st_info, one-based section index)`.
    struct Sym<'a>(&'a str, u8, u16);

    /// Write an ELF64 x86-64 ET_REL object. `group`, where given, is
    /// `(flags, signature symbol index, zero-based member sections)`.
    fn write_object(
        path: &Path,
        secs: &[Sec<'_>],
        syms: &[Sym<'_>],
        group: Option<(u32, u32, &[u32])>,
    ) {
        let n = secs.len();
        let group_shndx = 1 + n as u32;
        let has_group = group.is_some();
        let symtab_shndx = group_shndx + u32::from(has_group);
        let mut shstr = vec![0u8];
        let name_of = |s: &str, tab: &mut Vec<u8>| -> u32 {
            let at = tab.len() as u32;
            tab.extend_from_slice(s.as_bytes());
            tab.push(0);
            at
        };
        let sec_names: Vec<u32> = secs.iter().map(|s| name_of(s.name, &mut shstr)).collect();
        let n_group = has_group.then(|| name_of(".group", &mut shstr));
        let n_symtab = name_of(".symtab", &mut shstr);
        let n_strtab = name_of(".strtab", &mut shstr);
        let rela_of: Vec<usize> = (0..n).filter(|&i| !secs[i].relocs.is_empty()).collect();
        let n_rela: Vec<u32> = rela_of
            .iter()
            .map(|&i| name_of(&format!(".rela{}", secs[i].name), &mut shstr))
            .collect();
        let n_shstr = name_of(".shstrtab", &mut shstr);

        let mut strtab = vec![0u8];
        let sym_names: Vec<u32> = syms.iter().map(|s| name_of(s.0, &mut strtab)).collect();
        let mut symtab = vec![0u8; 24];
        for (k, s) in syms.iter().enumerate() {
            let mut e = [0u8; 24];
            e[0..4].copy_from_slice(&sym_names[k].to_le_bytes());
            e[4] = s.1;
            e[6..8].copy_from_slice(&s.2.to_le_bytes());
            symtab.extend_from_slice(&e);
        }

        let mut out = vec![0u8; 64];
        let mut off = Vec::new();
        for s in secs {
            off.push(out.len());
            out.extend_from_slice(s.body);
            while !out.len().is_multiple_of(8) {
                out.push(0);
            }
        }
        let group_at = out.len();
        if let Some((flags, _, members)) = group {
            out.extend_from_slice(&flags.to_le_bytes());
            for &m in members {
                out.extend_from_slice(&(m + 1).to_le_bytes());
            }
        }
        let symtab_at = out.len();
        out.extend_from_slice(&symtab);
        let strtab_at = out.len();
        out.extend_from_slice(&strtab);
        let mut rela_at = Vec::new();
        for &i in &rela_of {
            rela_at.push(out.len());
            for &(o, sym, ty, add) in secs[i].relocs {
                out.extend_from_slice(&o.to_le_bytes());
                out.extend_from_slice(&(((sym as u64) << 32) | ty as u64).to_le_bytes());
                out.extend_from_slice(&(add as u64).to_le_bytes());
            }
        }
        let shstr_at = out.len();
        out.extend_from_slice(&shstr);
        while !out.len().is_multiple_of(8) {
            out.push(0);
        }
        let shoff = out.len();

        let mut hdr = |name: u32,
                       ty: u32,
                       flags: u64,
                       offset: usize,
                       size: usize,
                       link: u32,
                       info: u32,
                       align: u64,
                       entsize: u64| {
            let mut h = [0u8; 64];
            h[0..4].copy_from_slice(&name.to_le_bytes());
            h[4..8].copy_from_slice(&ty.to_le_bytes());
            h[8..16].copy_from_slice(&flags.to_le_bytes());
            h[24..32].copy_from_slice(&(offset as u64).to_le_bytes());
            h[32..40].copy_from_slice(&(size as u64).to_le_bytes());
            h[40..44].copy_from_slice(&link.to_le_bytes());
            h[44..48].copy_from_slice(&info.to_le_bytes());
            h[48..56].copy_from_slice(&align.to_le_bytes());
            h[56..64].copy_from_slice(&entsize.to_le_bytes());
            out.extend_from_slice(&h);
        };
        hdr(0, 0, 0, 0, 0, 0, 0, 0, 0);
        for (i, s) in secs.iter().enumerate() {
            hdr(
                sec_names[i],
                SHT_PROGBITS,
                s.flags,
                off[i],
                s.body.len(),
                0,
                0,
                1,
                0,
            );
        }
        if let Some((_, sig, members)) = group {
            hdr(
                n_group.unwrap(),
                SHT_GROUP,
                0,
                group_at,
                4 + 4 * members.len(),
                symtab_shndx,
                sig,
                4,
                4,
            );
        }
        hdr(
            n_symtab,
            SHT_SYMTAB,
            0,
            symtab_at,
            symtab.len(),
            symtab_shndx + 1,
            1,
            8,
            24,
        );
        hdr(n_strtab, SHT_STRTAB, 0, strtab_at, strtab.len(), 0, 0, 1, 0);
        for (k, &i) in rela_of.iter().enumerate() {
            hdr(
                n_rela[k],
                SHT_RELA,
                0,
                rela_at[k],
                secs[i].relocs.len() * 24,
                symtab_shndx,
                1 + i as u32,
                8,
                24,
            );
        }
        hdr(n_shstr, SHT_STRTAB, 0, shstr_at, shstr.len(), 0, 0, 1, 0);

        let shnum = 1 + n + usize::from(has_group) + 2 + rela_of.len() + 1;
        out[0..16].copy_from_slice(&[0x7f, b'E', b'L', b'F', 2, 1, 1, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
        out[16..18].copy_from_slice(&1u16.to_le_bytes()); // ET_REL
        out[18..20].copy_from_slice(&62u16.to_le_bytes()); // EM_X86_64
        out[20..24].copy_from_slice(&1u32.to_le_bytes());
        out[40..48].copy_from_slice(&(shoff as u64).to_le_bytes());
        out[52..54].copy_from_slice(&64u16.to_le_bytes());
        out[58..60].copy_from_slice(&64u16.to_le_bytes());
        out[60..62].copy_from_slice(&(shnum as u16).to_le_bytes());
        out[62..64].copy_from_slice(&((shnum - 1) as u16).to_le_bytes());
        std::fs::write(path, out).expect("write object");
    }

    /// One translation unit's copy of an inline function: `scale`
    /// multiplies by `k` and sits in its own COMDAT group, and the
    /// unit's own entry tail-calls it with `arg`.
    fn unit(dir: &Path, name: &str, caller: &str, k: u8, arg: u8) -> PathBuf {
        let scale = [0x89, 0xf8, 0x6b, 0xc0, k, 0xc3];
        let call = [0xbf, arg, 0x00, 0x00, 0x00, 0xe9, 0, 0, 0, 0];
        let p = dir.join(name);
        write_object(
            &p,
            &[
                Sec {
                    name: ".text.scale",
                    flags: SHF_ALLOC | SHF_EXECINSTR | SHF_GROUP,
                    body: &scale,
                    relocs: &[],
                },
                Sec {
                    name: ".text.caller",
                    flags: SHF_ALLOC | SHF_EXECINSTR,
                    body: &call,
                    relocs: &[(6, 1, R_X86_64_PLT32, -4)],
                },
            ],
            &[Sym("scale", 0x22, 1), Sym(caller, 0x12, 2)],
            Some((GRP_COMDAT, 1, &[0])),
        );
        p
    }

    /// `_start` sums the two units' results and exits with the total.
    fn main_object(dir: &Path) -> PathBuf {
        let body = [
            0xe8, 0, 0, 0, 0, // call from_a
            0x89, 0xc3, // mov %eax,%ebx
            0xe8, 0, 0, 0, 0, // call from_b
            0x01, 0xd8, // add %ebx,%eax
            0x89, 0xc7, // mov %eax,%edi
            0xb8, 0x3c, 0x00, 0x00, 0x00, // mov $60,%eax
            0x0f, 0x05, // syscall
        ];
        let p = dir.join("m.o");
        write_object(
            &p,
            &[Sec {
                name: ".text",
                flags: SHF_ALLOC | SHF_EXECINSTR,
                body: &body,
                relocs: &[(1, 2, R_X86_64_PLT32, -4), (8, 3, R_X86_64_PLT32, -4)],
            }],
            &[
                Sym("_start", 0x12, 1),
                Sym("from_a", 0x12, 0),
                Sym("from_b", 0x12, 0),
            ],
            None,
        );
        p
    }

    /// Two objects carry the same inline function, each in its own
    /// COMDAT group, and the bodies differ so the exit status names
    /// the copy that survived. Without the dedup the link fails on the
    /// duplicate; with it, the first copy serves both call sites.
    #[test]
    fn one_copy_of_a_comdat_inline_function_serves_every_caller() {
        let dir = tempdir("comdat-inline");
        let m = main_object(&dir);
        let a = unit(&dir, "a.o", "from_a", 3, 10);
        let b = unit(&dir, "b.o", "from_b", 7, 20);
        let exe = dir.join("prog");
        run(
            Command::new(badc())
                .arg("--ld")
                .arg("-static")
                .arg("-e")
                .arg("_start")
                .args([&m, &a, &b])
                .arg("-o")
                .arg(&exe),
            "link with comdat groups",
        );
        let out = Command::new(&exe).output().expect("run prog");
        assert_eq!(
            out.status.code(),
            Some(90),
            "10*3 + 20*3: the first group's body serves both callers"
        );
        let swapped = dir.join("swapped");
        run(
            Command::new(badc())
                .arg("--ld")
                .arg("-static")
                .arg("-e")
                .arg("_start")
                .args([&m, &b, &a])
                .arg("-o")
                .arg(&swapped),
            "link with the groups in the other order",
        );
        let out = Command::new(&swapped).output().expect("run swapped");
        assert_eq!(
            out.status.code(),
            Some(210),
            "10*7 + 20*7: first in link order wins"
        );
    }
}

/// Every option value the ld driver refuses, named in the message it
/// prints. `LdArgs::parse` rejects the first four while reading the
/// command line; the emulation is resolved once parsing is done.
#[test]
fn ld_driver_names_the_option_value_it_refuses() {
    let cases: [(&[&str], &str); 6] = [
        (&["--hash-style=bogus"], "unknown hash style `bogus`"),
        (
            &["-z", "max-page-size=3"],
            "-z max-page-size requires a power of two",
        ),
        (
            &["--build-id=bogus"],
            "unsupported --build-id style `bogus`",
        ),
        (
            &["--orphan-handling=bogus"],
            "unknown --orphan-handling kind `bogus`",
        ),
        (&["--frobnicate"], "unrecognized option `--frobnicate`"),
        (&["-m", "bogus"], "unsupported emulation `bogus`"),
    ];
    for (args, want) in cases {
        let out = Command::new(badc())
            .arg("--ld")
            .args(args)
            .output()
            .expect("run the ld driver");
        assert!(!out.status.success(), "{args:?} should have been refused");
        let err = String::from_utf8_lossy(&out.stderr).into_owned();
        assert!(err.contains(want), "{args:?}: stderr {err}");
    }
}

/// A malformed input is reported as the user's, under the
/// malformed-input row, with no internal-compiler-error marker.
#[test]
fn a_malformed_archive_is_not_reported_as_an_internal_error() {
    let dir = tempdir("malformed-archive");
    std::fs::write(dir.join("bad.a"), b"!<arch>\ntruncated").expect("write archive");
    let result = Command::new(badc())
        .arg("-o")
        .arg(dir.join("x"))
        .arg(dir.join("bad.a"))
        .current_dir(&dir)
        .output()
        .expect("invoke badc");
    assert!(
        !result.status.success(),
        "a truncated archive fails the link"
    );
    let stderr = String::from_utf8_lossy(&result.stderr);
    assert!(
        stderr.contains("ar header truncated") && stderr.contains("[B6014] [malformed-input]"),
        "expected the malformed-input diagnostic: {stderr}"
    );
    assert!(
        !stderr.contains("internal compiler error"),
        "a malformed input is not badc's fault: {stderr}"
    );
}

/// An ELF64 file with `sh_addralign` of the section named `name` set to
/// `align`, or with the first `SHT_RELA` entry naming symbol `sym`.
fn elf_with_field(bytes: &[u8], name: &str, align: Option<u64>, sym: Option<u32>) -> Vec<u8> {
    let mut out = bytes.to_vec();
    let rd16 = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize;
    let rd32 = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap()) as usize;
    let rd64 = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap()) as usize;
    let (shoff, shentsize, shnum, shstrndx) = (rd64(0x28), rd16(0x3a), rd16(0x3c), rd16(0x3e));
    let names = rd64(shoff + shstrndx * shentsize + 0x18);
    let mut patched = false;
    for i in 0..shnum {
        let sh = shoff + i * shentsize;
        let at = names + rd32(sh);
        let end = at + bytes[at..].iter().position(|&b| b == 0).unwrap();
        if let (Some(align), true) = (align, &bytes[at..end] == name.as_bytes()) {
            out[sh + 0x30..sh + 0x38].copy_from_slice(&align.to_le_bytes());
            patched = true;
        }
        // SHT_RELA: r_info's high half is the symbol index.
        if let (Some(sym), 4, false) = (sym, rd32(sh + 4), patched) {
            let entry = rd64(sh + 0x18);
            out[entry + 12..entry + 16].copy_from_slice(&sym.to_le_bytes());
            patched = true;
        }
    }
    assert!(patched, "no field to patch in the object");
    out
}

/// A section alignment that is not a power of two (ELF gABI, "Sections")
/// or is wider than the linker places, and a relocation naming a symbol
/// the table does not hold, are reported in every link mode: the hosted
/// link, the linker-script link, and a shared library read for a copy
/// relocation. Each was a panic or an allocation the size of the field.
#[test]
fn a_bad_alignment_or_relocation_symbol_fails_the_link_with_a_diagnostic() {
    let dir = tempdir("malformed-fields");
    let compile = |name: &str, body: &str, opts: &[&str]| {
        let src = write_source(&dir, &format!("{name}.c"), body);
        let out = dir.join(format!("{name}.o"));
        let mut cmd = Command::new(badc());
        cmd.args(["-q", "--target=linux-x64"]).args(opts);
        run(cmd.arg(&src).arg("-o").arg(&out), "compile");
        std::fs::read(&out).expect("read the object")
    };
    let unit = compile(
        "m",
        "extern int ext(int);\nint g = 5;\nint main(void) { return ext(g); }\n",
        &["-c"],
    );
    let lib = compile(
        "lib",
        "int shared = 5;\nint ext(int x) { return x + shared; }\n",
        &["-shared"],
    );
    let user = compile(
        "user",
        "extern int shared;\nint main(void) { return shared - 5; }\n",
        &["-fno-pic", "-c"],
    );
    let script = write_source(
        &dir,
        "t.lds",
        "ENTRY(main) SECTIONS { . = 0x400000; .text : { *(.text*) } .data : { *(.data*) } }\n",
    );
    let wide = "exceeds 0x10000000, the widest alignment the linker places a section on";
    let odd = "is not a power of two";
    let stray = "names symbol 1048575; the symbol table has";
    let cases = [
        (".text", Some(1u64 << 63), None, wide, "[B4002]"),
        (".data", Some(1 << 29), None, wide, "[B4002]"),
        (".text", Some(3), None, odd, "[B6014]"),
        ("", None, Some(0xfffffu32), stray, "[B6014]"),
    ];
    let link = |inputs: &[&Path], opts: &[&str]| {
        let mut cmd = Command::new(badc());
        cmd.args(["-q", "--target=linux-x64"])
            .args(opts)
            .args(inputs);
        let result = cmd.arg("-o").arg(dir.join("out")).output().expect("badc");
        (
            result.status.success(),
            String::from_utf8_lossy(&result.stderr).into_owned(),
        )
    };
    let bad = dir.join("bad.o");
    for (section, align, sym, want, code) in cases {
        std::fs::write(&bad, elf_with_field(&unit, section, align, sym)).expect("write");
        let script_opt = script.to_str().expect("utf-8 path");
        for opts in [
            &["-shared"][..],
            &["-T", script_opt],
            &["-shared", "-T", script_opt],
        ] {
            let (ok, stderr) = link(&[&bad], opts);
            assert!(
                !ok && stderr.contains(want) && stderr.contains(code),
                "{section} {align:?} {sym:?} under {opts:?}: {stderr}"
            );
            assert!(
                !stderr.contains("internal compiler error") && !stderr.contains("panicked"),
                "{opts:?}: {stderr}"
            );
        }
    }
    // e_shnum 0 defers the count to section header 0's sh_size (ELF gABI,
    // "ELF Header"); the table it describes lies in the file.
    let mut counted = unit.clone();
    let shoff = u64::from_le_bytes(counted[0x28..0x30].try_into().unwrap()) as usize;
    counted[0x3c..0x3e].copy_from_slice(&0u16.to_le_bytes());
    counted[shoff + 0x20..shoff + 0x28].copy_from_slice(&(1u64 << 60).to_le_bytes());
    std::fs::write(&bad, counted).expect("write");
    let (ok, stderr) = link(&[&bad], &["-T", script.to_str().expect("utf-8 path")]);
    assert!(
        !ok && stderr.contains("section header table runs past end of file"),
        "a section count past the file: {stderr}"
    );
    assert!(!stderr.contains("panicked"), "{stderr}");
    // The shared library's `.data` holds the object a copy relocation takes.
    let (user_o, lib_so) = (dir.join("user.o"), dir.join("libbad.so"));
    std::fs::write(&user_o, &user).expect("write");
    for (align, want, code) in [
        ((1u64 << 63) + 1, odd, "[B6014]"),
        (1 << 40, wide, "[B4002]"),
    ] {
        std::fs::write(&lib_so, elf_with_field(&lib, ".data", Some(align), None)).expect("write");
        let (ok, stderr) = link(&[&user_o, &lib_so], &["-no-pie"]);
        assert!(
            !ok && stderr.contains(want) && stderr.contains(code),
            "shared library alignment {align:#x}: {stderr}"
        );
        assert!(!stderr.contains("panicked"), "{stderr}");
    }
    std::fs::write(&lib_so, &lib).expect("write");
    let (ok, stderr) = link(&[&user_o, &lib_so], &["-no-pie"]);
    assert!(ok, "the unpatched library links: {stderr}");
}

/// What an object's contents make impossible is the object's fault: a
/// relocation naming the null symbol, and a `.tbss` whose size takes the
/// thread's block past what a thread-pointer offset reaches. The first was
/// reported as an internal compiler error; the second sized the
/// thread-local template, which holds no bytes for zero fill now, and
/// panicked on the allocation.
#[test]
fn an_impossible_relocation_or_tls_size_is_the_inputs_error() {
    let dir = tempdir("malformed-records");
    let src = write_source(
        &dir,
        "m.c",
        "extern int ext(int);\n_Thread_local char z[64];\n\
         int main(void) { z[1] = 1; return ext(z[1]); }\n",
    );
    let obj = dir.join("m.o");
    run(
        Command::new(badc())
            .args(["-q", "--target=linux-x64", "-c"])
            .arg(&src)
            .arg("-o")
            .arg(&obj),
        "compile",
    );
    let unit = std::fs::read(&obj).expect("read the object");
    let null_symbol = elf_with_field(&unit, "", None, Some(0));
    let mut huge_tbss = unit.clone();
    let rd = |o: usize, n: usize| {
        let mut v = [0u8; 8];
        v[..n].copy_from_slice(&unit[o..o + n]);
        u64::from_le_bytes(v) as usize
    };
    let (shoff, shentsize, shnum, shstrndx) = (rd(0x28, 8), rd(0x3a, 2), rd(0x3c, 2), rd(0x3e, 2));
    let names = rd(shoff + shstrndx * shentsize + 0x18, 8);
    let tbss = (0..shnum)
        .map(|i| shoff + i * shentsize)
        .find(|&sh| unit[names + rd(sh, 4)..].starts_with(b".tbss\0"))
        .expect("a .tbss section");
    huge_tbss[tbss + 0x20..tbss + 0x28].copy_from_slice(&(u64::MAX - 255).to_le_bytes());
    let bad = dir.join("bad.o");
    for (bytes, want, code) in [
        (null_symbol, "unnamed UNDEF symbol", "[B6014]"),
        (
            huge_tbss,
            "zero-initialized thread-local storage",
            "[B4002]",
        ),
    ] {
        std::fs::write(&bad, bytes).expect("write");
        let result = Command::new(badc())
            .args(["-q", "--target=linux-x64", "-shared"])
            .arg(&bad)
            .arg("-o")
            .arg(dir.join("out"))
            .output()
            .expect("badc");
        let stderr = String::from_utf8_lossy(&result.stderr);
        assert!(
            !result.status.success() && stderr.contains(want) && stderr.contains(code),
            "{want}: {stderr}"
        );
        assert!(
            !stderr.contains("internal compiler error") && !stderr.contains("panicked"),
            "{stderr}"
        );
    }
}

/// `symbol -> version` for every undefined dynamic symbol an ELF64
/// image versions, read from `.gnu.version` and `.gnu.version_r`.
fn elf_import_versions(bytes: &[u8]) -> std::collections::BTreeMap<String, String> {
    let rd16 = |o: usize| u16::from_le_bytes([bytes[o], bytes[o + 1]]) as usize;
    let rd32 = |o: usize| u32::from_le_bytes(bytes[o..o + 4].try_into().unwrap());
    let rd64 = |o: usize| u64::from_le_bytes(bytes[o..o + 8].try_into().unwrap());
    let e_shoff = rd64(0x28) as usize;
    let (e_shentsize, e_shnum, e_shstrndx) = (rd16(0x3a), rd16(0x3c), rd16(0x3e));
    let sh = |i: usize| e_shoff + i * e_shentsize;
    let names_off = rd64(sh(e_shstrndx) + 0x18) as usize;
    let cstr = |at: usize| {
        let end = bytes[at..].iter().position(|&b| b == 0).unwrap() + at;
        String::from_utf8_lossy(&bytes[at..end]).into_owned()
    };
    let named = |want: &str| (0..e_shnum).find(|&i| cstr(names_off + rd32(sh(i)) as usize) == want);
    let (Some(dynsym), Some(dynstr), Some(versym), Some(verneed)) = (
        named(".dynsym"),
        named(".dynstr"),
        named(".gnu.version"),
        named(".gnu.version_r"),
    ) else {
        return Default::default();
    };
    let str_off = rd64(sh(dynstr) + 0x18) as usize;
    // Verneed: each entry lists the versions one library supplies; a
    // Vernaux's `vna_other` is the index `.gnu.version` references.
    let mut version_of_index: std::collections::BTreeMap<u16, String> = Default::default();
    let vn_base = rd64(sh(verneed) + 0x18) as usize;
    let mut vn = vn_base;
    loop {
        let cnt = rd16(vn + 2);
        let aux = rd32(vn + 8) as usize;
        let next = rd32(vn + 12) as usize;
        let mut a = vn + aux;
        for _ in 0..cnt {
            let other = rd16(a + 6) as u16;
            let name = rd32(a + 8) as usize;
            version_of_index.insert(other, cstr(str_off + name));
            let anext = rd32(a + 12) as usize;
            if anext == 0 {
                break;
            }
            a += anext;
        }
        if next == 0 {
            break;
        }
        vn += next;
    }
    let sym_off = rd64(sh(dynsym) + 0x18) as usize;
    let sym_size = rd64(sh(dynsym) + 0x20) as usize;
    let vs_off = rd64(sh(versym) + 0x18) as usize;
    let mut out = std::collections::BTreeMap::new();
    for i in 0..sym_size / 24 {
        let name = rd32(sym_off + i * 24) as usize;
        if name == 0 || rd16(sym_off + i * 24 + 6) != 0 {
            continue; // named undefined entries only
        }
        let idx = (rd16(vs_off + i * 2) as u16) & 0x7fff;
        if let Some(version) = version_of_index.get(&idx) {
            out.insert(cstr(str_off + name), version.clone());
        }
    }
    out
}

/// `(soname, symbol) -> version` from one committed manifest.
fn version_manifest(text: &str) -> std::collections::BTreeMap<(String, String), String> {
    let mut out = std::collections::BTreeMap::new();
    let mut soname = String::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        if let Some(name) = line.strip_prefix('[').and_then(|l| l.strip_suffix(']')) {
            soname = name.to_string();
            continue;
        }
        let mut f = line.split_whitespace();
        let (symbol, version) = (f.next().unwrap(), f.next().unwrap());
        if version != "-" {
            out.insert((soname.clone(), symbol.to_string()), version.to_string());
        }
    }
    out
}

// An import's version requirement is a property of the target, not of
// the machine that ran the link: it comes from `libc/versions/`, which
// pins the ABI floor, or from a library the command line named. Both
// probes below have a newer default in any current glibc --
// `cfgetispeed@@GLIBC_2.42`, `pow@@GLIBC_2.29` -- so a link that read
// the host's libraries would stamp those instead, and this fails. The
// `memcpy` takes a runtime size, which keeps it a call.
const VERSIONED_IMPORT_SRC: &str = "\
#include <termios.h>\n\
#include <math.h>\n\
#include <string.h>\n\
int main(int argc, char **argv) {\n\
    struct termios t; char b[4];\n\
    memcpy(b, \"ab\", (size_t)argc + 2);\n\
    return (int)cfgetispeed(&t) + (int)pow(2.0, 3.0) + b[0];\n\
}\n";

#[test]
fn elf_import_versions_come_from_the_target_not_the_host() {
    let dir = tempdir("elf-import-versions");
    let src = write_source(&dir, "m.c", VERSIONED_IMPORT_SRC);
    for (target, manifest) in [
        ("linux-x64", include_str!("../libc/versions/elf-x86_64.txt")),
        (
            "linux-aarch64",
            include_str!("../libc/versions/elf-aarch64.txt"),
        ),
    ] {
        let exe = dir.join(format!("m-{target}"));
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .arg("-o")
                .arg(&exe)
                .arg(&src)
                .current_dir(&dir),
            &format!("link {target}"),
        );
        let bytes = std::fs::read(&exe).unwrap();
        let manifest = version_manifest(manifest);
        let versions = elf_import_versions(&bytes);
        for (soname, probe) in [
            ("libc.so.6", "cfgetispeed"),
            ("libm.so.6", "pow"),
            ("libc.so.6", "memcpy"),
            ("libc.so.6", "exit"),
        ] {
            let want = manifest
                .get(&(soname.to_string(), probe.to_string()))
                .cloned();
            assert_eq!(
                versions.get(probe).cloned(),
                want,
                "{target}: `{probe}` must bind the version the manifest states"
            );
        }
        // Nothing may carry a version the manifest does not state.
        for (symbol, version) in &versions {
            let stated = manifest
                .iter()
                .any(|((_, s), v)| s == symbol && v == version);
            assert!(stated, "{target}: `{symbol}@{version}` is in no manifest");
        }
    }
}

// C99 7.1.4p2 lets a program declare a library function itself; the
// reference is admitted through the target's C library description and
// must bind the same versioned definition the header's call binds. An
// unversioned reference takes the library's base-version definition
// (`memcpy@GLIBC_2.2.5` rather than `memcpy@@GLIBC_2.14`).
#[test]
fn header_less_c_library_imports_carry_the_manifest_version() {
    let dir = tempdir("elf-header-less-versions");
    let src = write_source(
        &dir,
        "h.c",
        "extern void *memcpy(void *, const void *, unsigned long);\n\
         extern int puts(const char *);\n\
         int main(int argc, char **argv) {\n\
             char b[4];\n\
             memcpy(b, \"ab\", (unsigned long)argc + 2);\n\
             return puts(b);\n\
         }\n",
    );
    for (target, manifest) in [
        ("linux-x64", include_str!("../libc/versions/elf-x86_64.txt")),
        (
            "linux-aarch64",
            include_str!("../libc/versions/elf-aarch64.txt"),
        ),
    ] {
        let exe = dir.join(format!("h-{target}"));
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .arg("-o")
                .arg(&exe)
                .arg(&src)
                .current_dir(&dir),
            &format!("link {target}"),
        );
        let manifest = version_manifest(manifest);
        let versions = elf_import_versions(&std::fs::read(&exe).unwrap());
        for (soname, probe) in [("libc.so.6", "memcpy"), ("libc.so.6", "puts")] {
            let want = manifest.get(&(soname.to_string(), probe.to_string()));
            assert!(want.is_some(), "{target}: the manifest states `{probe}`");
            assert_eq!(
                versions.get(probe),
                want,
                "{target}: header-less `{probe}` must bind the version the manifest states"
            );
        }
    }
}

// The same command must emit the same image whatever shared objects sit
// where the loader would search. The probe calls `pow`, which routes to
// `libm.so.6`; a decoy under that SONAME on `LD_LIBRARY_PATH` is the
// first file a link that read the host would consume, and it exports no
// `pow`. badc itself does not load `libm.so.6`, so the decoy reaches the
// link without disturbing the compiler's own startup. Needs a system
// shared object to stand one up; skipped where there is none, which is
// every non-ELF host.
#[test]
fn elf_import_versions_ignore_the_library_search_path() {
    let source = [
        "/lib64/libgcc_s.so.1",
        "/usr/lib/x86_64-linux-gnu/libgcc_s.so.1",
        "/usr/lib/aarch64-linux-gnu/libgcc_s.so.1",
    ]
    .into_iter()
    .find(|p| Path::new(p).exists());
    let Some(source) = source else {
        return;
    };
    let dir = tempdir("elf-search-path");
    let decoy = dir.join("decoy");
    std::fs::create_dir_all(&decoy).unwrap();
    std::fs::copy(source, decoy.join("libm.so.6")).unwrap();
    let src = write_source(&dir, "m.c", VERSIONED_IMPORT_SRC);
    let build = |name: &str, poison: bool| -> Option<Vec<u8>> {
        let exe = dir.join(name);
        let mut cmd = Command::new(badc());
        cmd.arg("--target=linux-x64")
            .arg("-o")
            .arg(&exe)
            .arg(&src)
            .current_dir(&dir);
        if poison {
            cmd.env("LD_LIBRARY_PATH", &decoy);
        } else {
            cmd.env_remove("LD_LIBRARY_PATH");
        }
        let out = cmd.output().expect("run badc");
        if !out.status.success() {
            // A badc that loads `libm.so.6` itself cannot run with the
            // decoy in scope; the property is untestable this way there.
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(poison && err.contains("libm.so.6"), "link failed: {err}");
            return None;
        }
        Some(std::fs::read(&exe).unwrap())
    };
    let Some(poisoned) = build("poisoned", true) else {
        return;
    };
    assert_eq!(
        elf_import_versions(&poisoned)
            .get("pow")
            .map(String::as_str),
        Some("GLIBC_2.2.5"),
        "`pow` must keep the version the manifest states"
    );
    assert_eq!(
        build("clean", false).expect("a link with no decoy in scope must succeed"),
        poisoned,
        "a shared object on the loader's search path must not reach the image"
    );
}

// A library the command line names states its own version data, the
// absence of it included: the target's manifest covers a library no
// input supplied, not one the link read. Stamping a manifest version
// against a named library that versions nothing produces an image the
// loader rejects, since the version it names is not in that library.
#[test]
fn a_named_library_without_versions_stamps_none() {
    let dir = tempdir("elf-named-library-versions");
    let lib = dir.join("lib");
    std::fs::create_dir_all(&lib).unwrap();
    let fake = write_source(
        &dir,
        "fake.c",
        "#pragma export(pow)\ndouble pow(double a, double b) { return a * b; }\n",
    );
    run(
        Command::new(badc())
            .arg("--target=linux-x64")
            .arg("--shared")
            .arg("-o")
            .arg(lib.join("libm.so.6"))
            .arg(&fake)
            .current_dir(&dir),
        "build a shared library with no version tables",
    );
    let src = write_source(&dir, "m.c", VERSIONED_IMPORT_SRC);
    let exe = dir.join("m");
    run(
        Command::new(badc())
            .arg("--target=linux-x64")
            .arg("-o")
            .arg(&exe)
            .arg(&src)
            .arg("-L")
            .arg(&lib)
            .arg("-lm")
            .current_dir(&dir),
        "link against the versionless library",
    );
    let versions = elf_import_versions(&std::fs::read(&exe).unwrap());
    assert_eq!(
        versions.get("pow"),
        None,
        "`pow` resolves against the named library, which versions nothing"
    );
    assert_eq!(
        versions.get("memcpy").map(String::as_str),
        Some("GLIBC_2.14"),
        "an import the named library does not supply keeps the manifest's version"
    );
}

// A shared library's thread-locals take the dynamic TLS models (psABI TLS
// supplement, AAELF64): `-fPIC` code reaches its own through the module's
// TLS descriptor and another library's through the variable's, the GOT
// entries carry the loader's TLS relocations, and the variables are
// exported `STT_TLS`. Each thread sees its own copies, in the library, in
// a library reading another one's variable, and in a `-fPIC` executable,
// whose link rewrites the descriptors.
#[cfg(target_os = "linux")]
#[test]
fn a_shared_librarys_thread_locals_take_the_dynamic_models() {
    let dir = tempdir("shared-tls");
    let lib_src = write_source(
        &dir,
        "tl.c",
        "_Thread_local int tv = 3;\nstatic _Thread_local int sv = 10;\n\
         _Thread_local long big[4] = {1, 2, 3, 4};\n\
         int get(void) { return tv + sv++ + (int)big[2]; }\n\
         void set(int v) { tv = v; big[2] = v; }\nint *addr(void) { return &tv; }\n",
    );
    let use_src = write_source(
        &dir,
        "use.c",
        "extern _Thread_local int tv;\nint peek(void) { return tv * 2; }\n",
    );
    let main_src = write_source(
        &dir,
        "main.c",
        "#include <pthread.h>\n#include <stdio.h>\n\
         int get(void); void set(int); int *addr(void); int peek(void);\n\
         static void *run(void *arg) {\n\
           set((int)(long)arg);\n\
           int a = get(), b = get();\n\
           return (void *)(long)(a * 1000 + b + (addr() != 0) + (peek() == 2 * (int)(long)arg));\n\
         }\n\
         int main(void) {\n\
           pthread_t t[2]; void *r[2];\n\
           for (int i = 0; i < 2; i++) pthread_create(&t[i], 0, run, (void *)(long)(i * 100));\n\
           for (int i = 0; i < 2; i++) pthread_join(t[i], &r[i]);\n\
           printf(\"%ld %ld %d\\n\", (long)r[0], (long)r[1], get());\n\
           return 0;\n\
         }\n",
    );
    for level in ["-O0", "-O"] {
        run(
            Command::new(badc())
                .args([
                    "-q",
                    level,
                    "-shared",
                    "-fPIC",
                    "--export-all",
                    "--export-data",
                ])
                .arg(&lib_src)
                .arg("-o")
                .arg(dir.join("libtl.so")),
            "build the thread-local library",
        );
        run(
            Command::new(badc())
                .args(["-q", level, "-shared", "-fPIC", "--export-all"])
                .arg(&use_src)
                .arg(format!("-L{}", dir.display()))
                .args(["-ltl", "-o"])
                .arg(dir.join("libuse.so")),
            "build the library reading another's thread-local",
        );
        let lib = std::fs::read(dir.join("libtl.so")).expect("read the library");
        let lib = badc::parse_shared_library(&lib).expect("parse");
        for name in ["tv", "big"] {
            assert!(
                lib.tls_exports.contains(name),
                "{level}: {name} is exported STT_TLS"
            );
        }
        let exe = dir.join("prog");
        run(
            Command::new(badc())
                .args(["-q", level])
                .arg(&main_src)
                .arg(format!("-L{}", dir.display()))
                .args(["-luse", "-ltl", "-o"])
                .arg(&exe),
            "link the executable",
        );
        let out = run(Command::new(&exe).env("LD_LIBRARY_PATH", &dir), "run");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).trim(),
            "10013 210213 16",
            "{level}"
        );
        // The same units in one `-fPIC` executable.
        let pic = dir.join("prog-pic");
        run(
            Command::new(badc())
                .args(["-q", level, "-fPIC"])
                .arg(&lib_src)
                .arg(&use_src)
                .arg(&main_src)
                .arg("-o")
                .arg(&pic),
            "link the -fPIC executable",
        );
        let out = run(&mut Command::new(&pic), "run the -fPIC executable");
        assert_eq!(
            String::from_utf8_lossy(&out.stdout).trim(),
            "10013 210213 16",
            "{level}"
        );
    }
}

/// `ar rcs` fails on a member that reads as an object but does not parse,
/// naming the member and the reader's error, rather than writing an index
/// that leaves the member's symbols out.
#[test]
fn ar_s_fails_on_an_unreadable_member() {
    let dir = tempdir("ar-unreadable");
    write_source(&dir, "good.c", "int good(void) { return 1; }\n");
    run(
        Command::new(badc())
            .args(["-q", "-c", "good.c"])
            .current_dir(&dir),
        "compile good.c",
    );
    let object = std::fs::read(dir.join("good.o")).expect("read good.o");
    std::fs::write(dir.join("bad.o"), &object[..64]).expect("write bad.o");
    let out = Command::new(badc())
        .args(["--ar", "rcs", "lib.a", "good.o", "bad.o"])
        .current_dir(&dir)
        .output()
        .expect("run badc --ar");
    let err = String::from_utf8_lossy(&out.stderr);
    assert_eq!(out.status.code(), Some(1), "{err}");
    assert!(err.contains("bad.o") && err.contains("truncated"), "{err}");
    let ok = Command::new(badc())
        .args(["--ar", "rcs", "lib.a", "good.o"])
        .current_dir(&dir)
        .output()
        .expect("run badc --ar");
    assert!(
        ok.status.success(),
        "{}",
        String::from_utf8_lossy(&ok.stderr)
    );
}

/// A `-T` link writes an ELF image, so a PE or Mach-O target refuses it by
/// name rather than producing an image its loader does not take.
#[test]
fn script_link_refuses_a_non_elf_target() {
    let dir = tempdir("script-link-format");
    let src = write_source(&dir, "s.c", "int start(void) { return 0; }\n");
    let script = write_source(&dir, "s.ld", "SECTIONS { .text : { *(.text) } }\n");
    for (target, format) in [
        ("windows-x64", "PE/COFF"),
        ("windows-arm64", "PE/COFF"),
        ("macos-aarch64", "Mach-O"),
    ] {
        let obj = dir.join(format!("{target}.o"));
        run(
            Command::new(badc())
                .args(["-q", &format!("--target={target}"), "-c"])
                .arg(&src)
                .arg("-o")
                .arg(&obj),
            "compile",
        );
        let out = Command::new(badc())
            .args(["-q", &format!("--target={target}"), "-T"])
            .arg(&script)
            .arg(&obj)
            .arg("-o")
            .arg(dir.join(format!("{target}.img")))
            .output()
            .expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{target}: {err}");
        assert!(
            err.contains(&format!(
                "-T/--script links write ELF images; {target} takes {format}"
            )),
            "{target}: {err}"
        );
    }
}

/// An archive of the platform compiler's Mach-O objects carries the BSD
/// index ld64 reads, so the system linker takes it as `ar` and `ranlib`
/// would have written it.
#[cfg(target_os = "macos")]
#[test]
fn ld64_reads_an_archive_of_mach_o_objects() {
    let dir = tempdir("ar-mach-o-bsd");
    let a = write_source(
        &dir,
        "forty.c",
        "int forty(void) { return 40; }\nint data = 2;\n",
    );
    let b = write_source(
        &dir,
        "a_member_with_a_long_name.c",
        "int two(void) { return 2; }\n",
    );
    let main = write_source(
        &dir,
        "main.c",
        "int forty(void); int two(void); extern int data;\n\
         int main(void) { return forty() + two() + data - 44; }\n",
    );
    for src in [&a, &b] {
        run(
            Command::new("cc")
                .arg("-c")
                .arg(src)
                .arg("-o")
                .arg(src.with_extension("o")),
            "cc -c",
        );
    }
    let lib = dir.join("libbadc.a");
    run(
        Command::new(badc())
            .args(["-q", "--ar", "-o"])
            .arg(&lib)
            .arg(a.with_extension("o"))
            .arg(b.with_extension("o")),
        "badc --ar",
    );
    let exe = dir.join("m");
    run(
        Command::new("cc")
            .arg(&main)
            .arg("-L")
            .arg(&dir)
            .arg("-lbadc")
            .arg("-o")
            .arg(&exe),
        "cc link",
    );
    let status = Command::new(&exe).status().expect("run the program");
    assert_eq!(status.code(), Some(0));
}

/// The ld persona and the `-T` link read an archive member only when the
/// symbol index lists a name the link still needs, as the native link does:
/// a member the index names under nothing wanted is never read, so one
/// that would not parse does not fail the link.
#[test]
fn script_links_read_only_the_members_the_index_pulls() {
    let dir = tempdir("index-pull");
    let compile = |name: &str, body: &str| {
        let src = write_source(&dir, &format!("{name}.c"), body);
        let obj = dir.join(format!("{name}.o"));
        run(
            Command::new(badc())
                .args(["-q", "--target=linux-x64", "-c"])
                .arg(&src)
                .arg("-o")
                .arg(&obj),
            "compile",
        );
        obj
    };
    let main = compile(
        "main",
        "int helper(void);\nint main(void) { return helper(); }\n",
    );
    let helper = compile("helper", "int helper(void) { return 0; }\n");
    let blob = badc::write_archive(
        &[
            badc::ArchiveMember {
                name: "helper.o".into(),
                bytes: std::fs::read(&helper).unwrap(),
            },
            badc::ArchiveMember {
                name: "junk.o".into(),
                bytes: b"not an object at all".to_vec(),
            },
        ],
        &[(0, vec!["helper".into()]), (1, vec!["never_wanted".into()])],
    );
    let lib = dir.join("libpull.a");
    std::fs::write(&lib, blob).unwrap();
    let script = write_source(
        &dir,
        "t.lds",
        "ENTRY(main) SECTIONS { . = 0x400000; .text : { *(.text*) } .data : { *(.data*) } }\n",
    );
    let persona = Command::new(badc())
        .args(["--ld", "-m", "elf_x86_64", "-T"])
        .arg(&script)
        .arg(&main)
        .arg(&lib)
        .arg("-o")
        .arg(dir.join("persona"))
        .output()
        .expect("run badc --ld");
    let driver = Command::new(badc())
        .args(["-q", "--target=linux-x64", "-T"])
        .arg(&script)
        .arg(&main)
        .arg(&lib)
        .arg("-o")
        .arg(dir.join("driver"))
        .output()
        .expect("run badc");
    for (front, out) in [("--ld", &persona), ("-T", &driver)] {
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{front}: {err}");
    }
}

/// An `.init_array` entry may name a function another unit defines, which
/// the link resolves through the slot's relocation; one naming
/// a function nothing defines is refused.
#[test]
fn an_init_array_entry_may_name_another_units_function() {
    let dir = tempdir("init-array-named-entry");
    let c = write_source(
        &dir,
        "m.c",
        "#include <stdio.h>\n\
         int ran;\n\
         void c_from_asm(void) { ran = 1; }\n\
         int main(void) { printf(\"%d\\n\", ran); return ran ? 0 : 1; }\n",
    );
    let entry =
        |name: &str| format!("\t.section .init_array,\"aw\"\n\t.p2align 3\n\t.quad {name}\n");
    let host_entry = host_c_symbols(&entry("c_from_asm"), &["c_from_asm"]);
    let s = write_source(&dir, "host.s", &host_entry);
    let exe = dir.join("host");
    let out = Command::new(badc())
        .args([&c, &s])
        .arg("-o")
        .arg(&exe)
        .output()
        .expect("run badc");
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&exe).output().expect("run the image");
    assert_eq!(String::from_utf8_lossy(&run.stdout).trim(), "1", "{run:?}");
    let s = write_source(&dir, "e.s", &entry("c_from_asm"));
    let missing = write_source(&dir, "missing.s", &entry("missing_fn"));
    for target in ["linux-x64", "linux-aarch64"] {
        let link = |asm: &Path| {
            Command::new(badc())
                .arg(format!("--target={target}"))
                .args([&c, asm])
                .arg("-o")
                .arg(dir.join(target))
                .output()
                .expect("run badc")
        };
        let out = link(&s);
        assert!(
            out.status.success(),
            "{target}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let out = link(&missing);
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(!out.status.success(), "{target}: {err}");
        assert!(
            err.contains("names `missing_fn`, which no unit defines as a function"),
            "{target}: {err}"
        );
    }
}

/// A PE link's `-l` searches the `LIB` environment variable's directories,
/// as link.exe searches them for every library it names; another format's
/// does not.
#[test]
fn a_pe_link_searches_lib_for_a_named_library() {
    let dir = tempdir("pe-lib-env-search");
    let libs = dir.join("libs");
    std::fs::create_dir_all(&libs).expect("create the library directory");
    let util = write_source(&dir, "util.c", "int doubled(int x) { return 2 * x; }\n");
    let main = write_source(
        &dir,
        "main.c",
        "extern int doubled(int);\nint main(void) { return doubled(7); }\n",
    );
    for (target, archive) in [("windows-x64", "util.lib"), ("linux-x64", "libutil.a")] {
        run(
            Command::new(badc())
                .arg(format!("--target={target}"))
                .args(["--ar", "-o"])
                .arg(libs.join(archive))
                .arg(&util),
            "build the archive",
        );
        let out = Command::new(badc())
            .arg(format!("--target={target}"))
            .env("LIB", &libs)
            .arg(&main)
            .args(["-lutil", "-o"])
            .arg(dir.join(target))
            .output()
            .expect("run badc");
        let err = String::from_utf8_lossy(&out.stderr);
        assert_eq!(
            out.status.success(),
            target.starts_with("windows"),
            "{target}: {err}"
        );
    }
}

/// A C++ exception thrown by cl-compiled code below badc functions built at
/// -O, whose frames keep no frame pointer, reaches the cl caller's `catch`
/// with the values that caller holds across the call intact: the unwind
/// codes of each badc frame -- the pushes, the allocation and the xmm
/// saves -- restore the registers it saved.
#[cfg(windows)]
#[test]
fn a_cpp_throw_crosses_badc_frames_without_a_frame_pointer() {
    let Some(WindowsCc::Msvc { cl, env }) = msvc_cl() else {
        eprintln!("skipping a_cpp_throw_crosses_badc_frames_without_a_frame_pointer: no cl.exe");
        return;
    };
    let dir = tempdir("cpp-throw-no-fp");
    let cpp = write_source(
        &dir,
        "eh.cpp",
        "extern \"C\" long relay(long v);\n\
         extern \"C\" long thrower(long v) { if (v > 2) throw v; return v; }\n\
         extern \"C\" long catcher(long v) {\n\
             long a = v * 3, b = v ^ 5;\n\
             double d = v * 1.5;\n\
             long r;\n\
             try { r = relay(v); } catch (long e) { r = e * 100; }\n\
             return r + a + b + (long)d;\n\
         }\n",
    );
    let main = write_source(
        &dir,
        "main.c",
        "long thrower(long v);\n\
         long catcher(long v);\n\
         volatile long seed = 1;\n\
         __attribute__((noinline)) long inner(long v) {\n\
             double x = v * 0.5 + seed, y = x * x;\n\
             long p = v * 7, q = v ^ 9, s = v + 11;\n\
             long r = thrower(v);\n\
             return r + p + q + s + (long)(x + y);\n\
         }\n\
         long relay(long v) { long k = v * 13 + seed; return inner(v) + k; }\n\
         int main(void) { return catcher(3) == 300 + 9 + 6 + 4 ? 0 : 1; }\n",
    );
    let obj = dir.join("eh.obj");
    run(
        Command::new(&cl)
            .envs(env.iter().map(|(k, v)| (k, v)))
            // `/EHs`: under `/EHsc` cl takes an `extern "C"` callee to throw
            // nothing and drops the `catch` around `relay`.
            .args(["/nologo", "/c", "/O2", "/MT", "/EHs"])
            .arg(format!("/Fo{}", obj.display()))
            .arg(&cpp),
        "compile the throwing unit with cl",
    );
    let exe = dir.join("eh.exe");
    run(
        Command::new(badc())
            .envs(env.iter().map(|(k, v)| (k, v)))
            .args(["--msvc", "-O"])
            .arg(&main)
            .arg(&obj)
            .args(["-llibvcruntime", "-llibcmt", "-lucrt", "-o"])
            .arg(&exe),
        "link with the static VC runtime",
    );
    let out = Command::new(&exe).output().expect("run the image");
    assert_eq!(out.status.code(), Some(0), "{out:?}");
}

/// A C++ throw in a cl object linked with MSVC's static VC runtime is
/// caught: a link naming `libvcruntime` runs its initialization before the
/// C initializers, as the VC startup code does.
#[cfg(windows)]
#[test]
fn a_cpp_throw_through_the_static_vc_runtime_is_caught() {
    let Some(WindowsCc::Msvc { cl, env }) = msvc_cl() else {
        eprintln!("skipping a_cpp_throw_through_the_static_vc_runtime_is_caught: no cl.exe");
        return;
    };
    let dir = tempdir("vcrt-throw");
    let cpp = write_source(
        &dir,
        "eh.cpp",
        "extern \"C\" int may_throw(int v) {\n    try {\n        if (v)\n            throw v;\n    \
         } catch (int e) {\n        return e;\n    }\n    return 0;\n}\n",
    );
    let main = write_source(
        &dir,
        "main.c",
        "int may_throw(int v);\nint main(void) { return may_throw(3) == 3 ? 0 : 1; }\n",
    );
    let obj = dir.join("eh.obj");
    run(
        Command::new(&cl)
            .envs(env.iter().map(|(k, v)| (k, v)))
            .args(["/nologo", "/c", "/O2", "/MT", "/EHsc"])
            .arg(format!("/Fo{}", obj.display()))
            .arg(&cpp),
        "compile the throwing unit with cl",
    );
    let exe = dir.join("eh.exe");
    run(
        Command::new(badc())
            .envs(env.iter().map(|(k, v)| (k, v)))
            .arg("--msvc")
            .arg(&main)
            .arg(&obj)
            .args(["-llibvcruntime", "-llibcmt", "-lucrt", "-o"])
            .arg(&exe),
        "link with the static VC runtime",
    );
    let out = Command::new(&exe).output().expect("run the image");
    assert_eq!(out.status.code(), Some(0), "{out:?}");
}

/// gABI, Symbol Table: a weak undefined reference pulls no archive member,
/// and a name `-u` lists is a reference ahead of every input, which does.
/// The driver's -T link selects members as `badc --ld -T` does.
#[test]
fn a_script_link_pulls_members_for_strong_and_command_line_references_only() {
    let dir = tempdir("script-link-archive-pulls");
    let asm = |name: &str, body: &str| {
        let src = write_source(&dir, &format!("{name}.s"), body);
        let obj = dir.join(format!("{name}.o"));
        run(
            Command::new(badc())
                .args(["-q", "--target=linux-x64", "-c"])
                .arg(&src)
                .arg("-o")
                .arg(&obj),
            "assemble",
        );
        obj
    };
    let weak = asm(
        "weak",
        ".text\n.globl _start\n.weak w\n_start:\nmovq w@GOTPCREL(%rip), %rax\nret\n",
    );
    let bare = asm("bare", ".text\n.globl _start\n_start:\nret\n");
    let members = [
        asm("w", ".text\n.globl w\nw:\nmovl $0x44444444, %eax\nret\n"),
        asm("u", ".text\n.globl u\nu:\nmovl $0x55555555, %eax\nret\n"),
    ];
    let lib = dir.join("libwu.a");
    run(
        Command::new(badc())
            .arg("--ar")
            .arg("-o")
            .arg(&lib)
            .args(&members),
        "archive the members",
    );
    let script = write_source(
        &dir,
        "s.lds",
        "ENTRY(_start)\nSECTIONS { . = 0x400000; .text : { *(.text*) } .data : { *(.data*) } }\n",
    );
    // Whether the image holds `w`'s and `u`'s code.
    let pulled = |kind: &str, start: &Path, opts: &[&str]| {
        let out = dir.join("out");
        let mut cmd = Command::new(badc());
        if kind == "--ld" {
            cmd.arg("--ld");
        } else {
            cmd.args(["-q", "--target=linux-x64"]);
        }
        cmd.args(opts).arg("-T").arg(&script).arg(start).arg(&lib);
        run(cmd.arg("-o").arg(&out), "link");
        let image = std::fs::read(&out).expect("read the image");
        let has = |imm: u8| image.windows(5).any(|w| w == [0xb8, imm, imm, imm, imm]);
        (has(0x44), has(0x55))
    };
    for kind in ["-T", "--ld"] {
        assert_eq!(
            pulled(kind, &weak, &[]),
            (false, false),
            "{kind}: a weak reference"
        );
        assert_eq!(
            pulled(kind, &bare, &["-u", "u"]),
            (false, true),
            "{kind}: -u u"
        );
    }
}

/// A shared library's constructors run when the loader maps it, before
/// `dlopen` returns: the ELF loader runs its `DT_INIT_ARRAY`, and dyld the
/// functions a Mach-O image names in `__init_offsets`.
#[cfg(any(target_os = "linux", target_os = "macos"))]
#[test]
fn a_shared_library_runs_its_constructors_when_it_is_loaded() {
    let dir = tempdir("shared-library-constructors");
    write_source(
        &dir,
        "lib.c",
        "static int value;\n\
         __attribute__((constructor)) static void init(void) { value += 40; }\n\
         __attribute__((constructor)) static void more(void) { value += 2; }\n\
         int lib_value(void) { return value; }\n",
    );
    write_source(
        &dir,
        "main.c",
        "#include <dlfcn.h>\n\
         int main(int argc, char **argv) {\n\
         \x20   void *h = argc > 1 ? dlopen(argv[1], RTLD_NOW) : 0;\n\
         \x20   int (*f)(void) = h ? (int (*)(void))dlsym(h, \"lib_value\") : 0;\n\
         \x20   return f ? f() : 1;\n\
         }\n",
    );
    let lib = dir.join(if cfg!(target_os = "macos") {
        "libctor.dylib"
    } else {
        "libctor.so"
    });
    run(
        Command::new(badc())
            .args(["-shared", "-fPIC", "lib.c", "-o"])
            .arg(&lib)
            .current_dir(&dir),
        "link the library",
    );
    run(
        Command::new(badc())
            .args(["main.c", "-o", "main"])
            .current_dir(&dir),
        "link the program",
    );
    let out = Command::new(dir.join("main"))
        .arg(&lib)
        .output()
        .expect("run the program");
    assert_eq!(out.status.code(), Some(42), "{out:?}");
}

/// A 32-bit data field holding the distance to a symbol's GOT slot
/// (`.long x@GOTPCREL`) reads the slot the link gives the symbol.
#[cfg(all(target_os = "linux", target_arch = "x86_64"))]
#[test]
fn a_gotpcrel_data_field_reads_the_symbols_slot() {
    let dir = tempdir("gotpcrel-data");
    write_source(&dir, "ref.s", ".data\n.globl ref\nref: .long x@GOTPCREL\n");
    write_source(
        &dir,
        "main.c",
        "int x = 42;\n\
         extern int ref;\n\
         int main(void) {\n\
         \x20   int **slot = (int **)((char *)&ref + ref);\n\
         \x20   return *slot == &x ? **slot : 1;\n\
         }\n",
    );
    run(
        Command::new(badc())
            .args(["main.c", "ref.s", "-o", "main"])
            .current_dir(&dir),
        "link",
    );
    let out = Command::new(dir.join("main")).output().expect("run");
    assert_eq!(out.status.code(), Some(42), "{out:?}");
}

/// `sym@GOT - .` in a data section of a host-assembled object reads the
/// slot the link gives the symbol, for a symbol the link defines and for
/// an import.
#[cfg(all(target_os = "macos", target_arch = "aarch64"))]
#[test]
fn a_pointer_to_got_field_reads_the_symbols_slot() {
    let Some(cc) = host_cc() else {
        eprintln!("skipping: no host C compiler");
        return;
    };
    let dir = tempdir("pointer-to-got");
    write_source(
        &dir,
        "ref.s",
        ".section __DATA,__const\n.p2align 2\n.globl _ref, _ref_import\n\
         _ref: .long _x@GOT - .\n_ref_import: .long _puts@GOT - .\n",
    );
    run(
        Command::new(&cc)
            .args(["-c", "ref.s", "-o", "ref.o"])
            .current_dir(&dir),
        "assemble",
    );
    write_source(
        &dir,
        "main.c",
        "#include <stdio.h>\n\
         int x = 42;\n\
         extern int ref, ref_import;\n\
         static void *slot(int *f) { return *(void **)((char *)f + *f); }\n\
         int main(void) {\n\
         \x20   return slot(&ref) == &x && slot(&ref_import) == (void *)puts ? x : 1;\n\
         }\n",
    );
    run(
        Command::new(badc())
            .args(["main.c", "ref.o", "-o", "main"])
            .current_dir(&dir),
        "link",
    );
    let out = Command::new(dir.join("main")).output().expect("run");
    assert_eq!(out.status.code(), Some(42), "{out:?}");
}
