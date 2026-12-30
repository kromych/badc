//! End-to-end CLI tests for hosted `wasm32-wasi` executables, bundled WASI
//! Preview 1 libc, constructors/destructors/`atexit`, reactor modules,
//! external `--sysroot`, and `-g` / `--strip-debug` DWARF output, validated
//! and executed under Node.js (`node:wasi`).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

mod common;
use common::TempDir;

fn badc() -> PathBuf {
    PathBuf::from(env!("CARGO_BIN_EXE_badc"))
}

fn tempdir(name: &str) -> TempDir {
    TempDir::new(&format!("badc-wasi-cli-{name}"))
}

fn write_src(dir: &Path, name: &str, body: &str) -> PathBuf {
    let p = dir.join(name);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).expect("create parent dir");
    }
    std::fs::write(&p, body).expect("write source");
    p
}

fn run_badc(dir: &Path, args: &[&str]) -> std::process::Output {
    Command::new(badc())
        .args(args)
        .current_dir(dir)
        .output()
        .expect("run badc")
}

fn must_badc(dir: &Path, args: &[&str]) -> std::process::Output {
    let out = run_badc(dir, args);
    assert!(
        out.status.success() && common::signatures_match(&out),
        "badc {:?} failed:\nstdout: {}\nstderr: {}",
        args,
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    out
}

struct WasiOut {
    exit: i32,
    stdout: String,
    stderr: String,
    /// The WASI calls the host answered with ENOSYS.
    refused: Vec<String>,
}

/// The WASI calls node implements on every host but Windows, where uvwasi
/// returns ENOSYS for them.
const ABSENT_ON_WINDOWS: &[&str] = &["fd_readdir"];

impl WasiOut {
    /// The calls of a run on a Windows host that node refused, when each is
    /// one [`ABSENT_ON_WINDOWS`] names: a run that failed after them checked
    /// what the host cannot do.
    fn host_lacks(&self) -> Option<String> {
        let absent = |c: &String| ABSENT_ON_WINDOWS.contains(&c.as_str());
        let lacks = !self.refused.is_empty() && self.refused.iter().all(absent);
        (cfg!(windows) && lacks).then(|| self.refused.join(", "))
    }
}

fn run_wasi(
    wasm_path: &Path,
    args: &[&str],
    env: &[(&str, &str)],
    preopens: &[(&str, &Path)],
    stdin_bytes: &[u8],
) -> WasiOut {
    let args_json = {
        let mut s = String::from("[");
        for (i, a) in args.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!("{a:?}"));
        }
        s.push(']');
        s
    };
    let env_json = {
        let mut s = String::from("{");
        for (i, (k, v)) in env.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            s.push_str(&format!("{k:?}:{v:?}"));
        }
        s.push('}');
        s
    };
    let preopens_json = {
        let mut s = String::from("{");
        for (i, (k, p)) in preopens.iter().enumerate() {
            if i > 0 {
                s.push(',');
            }
            let ps = p.to_string_lossy();
            s.push_str(&format!("{k:?}:{ps:?}"));
        }
        s.push('}');
        s
    };

    let script = format!(
        r#"
        const fs = require('node:fs');
        const {{ WASI }} = require('node:wasi');
        const bytes = fs.readFileSync(process.argv[1]);
        if (!WebAssembly.validate(bytes)) {{
            new WebAssembly.Module(bytes);
            process.exit(2);
        }}
        const mod = new WebAssembly.Module(bytes);
        const wasi = new WASI({{
            version: 'preview1',
            returnOnExit: true,
            args: {args_json},
            env: {env_json},
            preopens: {preopens_json},
        }});
        const calls = wasi.getImportObject().wasi_snapshot_preview1;
        const refused = new Set();
        const imports = {{}};
        for (const name of Object.keys(calls)) {{
            imports[name] = (...args) => {{
                const errno = calls[name](...args);
                if (errno === 52) refused.add(name);
                return errno;
            }};
        }}
        let rc;
        try {{
            rc = wasi.start(new WebAssembly.Instance(mod, {{ wasi_snapshot_preview1: imports }}));
        }} finally {{
            fs.writeFileSync(process.argv[2], [...refused].join(','));
        }}
        process.exit(rc & 0xff);
        "#
    );

    let refused_path = wasm_path.with_extension("refused");
    let mut child = Command::new("node")
        .arg("--no-warnings")
        .arg("-e")
        .arg(&script)
        .arg(wasm_path)
        .arg(&refused_path)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .expect("spawn node WASI");
    if !stdin_bytes.is_empty() {
        use std::io::Write;
        child
            .stdin
            .as_mut()
            .expect("stdin")
            .write_all(stdin_bytes)
            .expect("write stdin");
    }
    let output = child.wait_with_output().expect("wait node WASI");
    let refused = std::fs::read_to_string(&refused_path).unwrap_or_default();
    let _ = std::fs::remove_file(&refused_path);
    WasiOut {
        exit: output.status.code().unwrap_or(-1),
        stdout: String::from_utf8_lossy(&output.stdout).into_owned(),
        stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        refused: refused
            .split(',')
            .filter(|c| !c.is_empty())
            .map(str::to_string)
            .collect(),
    }
}

#[test]
fn wasi_main_signatures_and_custom_entry() {
    let dir = tempdir("main_sigs");

    let cases: &[(&str, &str, &[&str], i32)] = &[
        ("void_args.c", "int main(void) { return 7; }\n", &[], 7),
        (
            "argc_argv.c",
            "#include <string.h>\nint main(int argc, char **argv) { return argc == 3 && strcmp(argv[2], \"hi\") == 0 ? 11 : 1; }\n",
            &[],
            11,
        ),
        (
            "argc_argv_envp.c",
            "#include <string.h>\nint main(int argc, char **argv, char **envp) { (void)argv; int n = 0; while (envp[n]) n++; return argc + n == 5 ? 19 : 2; }\n",
            &[],
            19,
        ),
        (
            "void_ret.c",
            "#include <stdio.h>\nvoid main(void) { puts(\"void-ok\"); }\n",
            &[],
            0,
        ),
        (
            "custom_entry.c",
            "int custom_go(int argc, char **argv) { (void)argv; return argc == 3 ? 23 : 3; }\n",
            &["--entry=custom_go"],
            23,
        ),
        (
            "pragma_entry.c",
            "#pragma entrypoint(begin)\nint begin(void) { return 31; }\n",
            &[],
            31,
        ),
        (
            "wide_int.c",
            "long long main(long long argc, char **argv) { return argc == 3 && argv[2][0] == 'h' ? 29 : 4; }\n",
            &[],
            29,
        ),
    ];

    for &(file, src, extra, want) in cases {
        write_src(&dir, file, src);
        let out_name = format!("{file}.wasm");
        let mut args = vec!["--target=wasm32-wasi", "-O"];
        args.extend_from_slice(extra);
        args.push("-o");
        args.push(&out_name);
        args.push(file);
        must_badc(&dir, &args);
        if common::requires("node", common::node_runs()) {
            let res = run_wasi(
                &dir.join(&out_name),
                &["prog", "a", "hi"],
                &[("K1", "V1"), ("K2", "V2")],
                &[],
                b"",
            );
            assert_eq!(res.exit, want, "case {file} stderr={}", res.stderr);
            if file == "void_ret.c" {
                assert_eq!(res.stdout.trim(), "void-ok");
            }
        }
    }
}

/// The startup code passes `argc`, `argv`, and `envp`, of which the entry takes as many as it has
/// parameters. It has nothing to pass for a fourth parameter, and no value of another type.
#[test]
fn wasi_an_entry_that_the_startup_code_cannot_call_warns_and_traps() {
    let dir = tempdir("main_unlike");
    let cases = [
        (
            "four.c",
            "int main(int c, char **v, char **e, char **a) { return a == 0; }\n",
            "i32, i32, i32, i32",
        ),
        (
            "floating.c",
            "int main(double x) { return x == 0; }\n",
            "f64",
        ),
    ];
    for (file, src, params) in cases {
        write_src(&dir, file, src);
        let args = [
            "-q",
            "-w",
            "--target=wasm32-wasi",
            file,
            "-o",
            "unlike.wasm",
        ];
        let silent = run_badc(&dir, &args);
        assert!(silent.status.success() && common::signatures_match(&silent));
        let out = run_badc(&dir, &[&args[..1], &args[2..]].concat());
        let err = String::from_utf8_lossy(&out.stderr);
        let text = format!(
            "`main` is `({params}) -> i32` in `{file}`, and `runtime/runtime.c` calls it as \
             `(i32, i32, i32) -> i32`"
        );
        assert!(out.status.success() && err.contains(&text), "{err}");
        if common::requires("node", common::node_runs()) {
            let run = run_wasi(&dir.join("unlike.wasm"), &["prog"], &[], &[], b"");
            assert!(
                run.exit != 0 && run.stderr.contains("unreachable"),
                "{}",
                run.stderr
            );
        }
    }
}

/// C17 7.1.3p1 reserves the names of the library, whose functions call one another by name. A
/// definition of the program replaces one, and a call from the library to it is as any other.
#[test]
fn wasi_a_program_function_with_a_library_name_and_another_signature_warns() {
    let dir = tempdir("reserved");
    write_src(
        &dir,
        "own.c",
        "int puts(const char *);\n\
         double fwrite(double x) { return x * 2; }\n\
         int main(int argc, char **argv) {\n\
             return argc > 1 ? puts(argv[1]) : (int)fwrite(1.5);\n\
         }\n",
    );
    let args = [
        "-q",
        "-fno-builtin",
        "--target=wasm32-wasi",
        "own.c",
        "-o",
        "own.wasm",
    ];
    let out = run_badc(&dir, &args);
    let err = String::from_utf8_lossy(&out.stderr);
    let text = "function signature mismatch: `fwrite` is `(f64) -> f64` in `own.c`";
    assert!(out.status.success() && err.contains(text), "{err}");
    if common::requires("node", common::node_runs()) {
        let run = run_wasi(&dir.join("own.wasm"), &["own"], &[], &[], b"");
        assert_eq!(run.exit, 3, "{}", run.stderr);
        // The trace of the trap names the function.
        let run = run_wasi(&dir.join("own.wasm"), &["own", "text"], &[], &[], b"");
        assert!(
            run.stderr.contains("signature_mismatch:fwrite"),
            "{}",
            run.stderr
        );
    }
}

#[test]
fn wasi_readdir_lists_a_preopened_directory() {
    let dir = tempdir("readdir");
    let work = dir.join("work");
    std::fs::create_dir_all(&work).expect("create work dir");
    write_src(
        &dir,
        "dirs.c",
        r#"
#include <assert.h>
#include <dirent.h>
#include <stdio.h>
#include <string.h>
#include <unistd.h>

int main(void) {
    FILE *fp = fopen("/tmp/a.txt", "w");
    assert(fp != NULL && fclose(fp) == 0);
    assert(rename("/tmp/a.txt", "/tmp/b.txt") == 0);
    DIR *dp = opendir("/tmp");
    assert(dp != NULL);
    int saw_a = 0, saw_b = 0;
    struct dirent *de;
    while ((de = readdir(dp)) != NULL) {
        saw_a |= strcmp(de->d_name, "a.txt") == 0;
        saw_b |= strcmp(de->d_name, "b.txt") == 0;
    }
    assert(closedir(dp) == 0);
    assert(saw_b && !saw_a);
    assert(unlink("/tmp/b.txt") == 0);
    return 0;
}
"#,
    );
    for opt in ["-O0", "-O"] {
        let out_name = format!("dirs{opt}.wasm");
        must_badc(
            &dir,
            &["--target=wasm32-wasi", opt, "-o", &out_name, "dirs.c"],
        );
        if !common::requires("node", common::node_runs()) {
            continue;
        }
        let res = run_wasi(
            &dir.join(&out_name),
            &["dirs"],
            &[],
            &[("/tmp", &work)],
            b"",
        );
        if res.exit != 0
            && let Some(calls) = res.host_lacks()
        {
            common::skip(&format!("node's WASI lacks {calls} ({opt})"));
            continue;
        }
        assert_eq!(res.exit, 0, "opt={opt} stderr={}", res.stderr);
    }
}

/// `off_t` has 64 bits, and `struct stat` one layout, whichever header comes first.
#[test]
fn wasi_off_t_does_not_depend_on_the_order_of_headers() {
    let dir = tempdir("off_t");
    let work = dir.join("work");
    std::fs::create_dir_all(&work).expect("create work dir");
    let body = r#"
#include <fcntl.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

_Static_assert(sizeof(off_t) == 8 && sizeof(struct stat) == 112, "the layout of the library");

int main(void) {
    struct { struct stat st; char after[16]; } info;
    memset(&info, 0x5a, sizeof info);
    FILE *f = fopen("/tmp/f", "w+");
    if (!f || fwrite("hello world", 1, 11, f) != 11 || fflush(f)) return 1;
    if (fstat(fileno(f), &info.st) || info.st.st_size != 11 || info.st.st_mtime < 1000) return 2;
    for (int i = 0; i < 16; i++) if (info.after[i] != 0x5a) return 3;
    off_t far = (off_t)5 << 30;
    if (fseeko(f, far, SEEK_SET) || ftello(f) != far) return 4;
    if (lseek(fileno(f), 3, SEEK_SET) != 3) return 5;
    return fclose(f) || unlink("/tmp/f") ? 6 : 0;
}
"#;
    for (file, first) in [("stdio.c", "stdio.h"), ("types.c", "sys/types.h")] {
        let source = format!("#include <{first}>\n#include <stdio.h>\n{body}");
        write_src(&dir, file, &source);
        let out_name = format!("{file}.wasm");
        must_badc(&dir, &["--target=wasm32-wasi", "-o", &out_name, file]);
        if common::requires("node", common::node_runs()) {
            let preopens: &[(&str, &Path)] = &[("/tmp", &work)];
            let res = run_wasi(&dir.join(&out_name), &["off"], &[], preopens, b"");
            assert_eq!(res.exit, 0, "{file}: {}", res.stderr);
        }
    }
}

/// POSIX `chdir`: the directory is where a path without a leading `/` starts.
#[test]
fn wasi_relative_paths_start_at_the_working_directory() {
    let dir = tempdir("chdir");
    let (named, initial) = (dir.join("named"), dir.join("initial"));
    std::fs::create_dir_all(named.join("a/b")).expect("create the named directory");
    std::fs::create_dir_all(initial.join("tmp")).expect("create the initial directory");
    write_src(
        &dir,
        "chdir.c",
        r#"
#include <errno.h>
#include <stdio.h>
#include <string.h>
#include <sys/stat.h>
#include <unistd.h>

static int is_at(const char *want) {
    char cwd[256];
    return getcwd(cwd, sizeof cwd) && strcmp(cwd, want) == 0;
}
static int makes(const char *path, const char *same) {
    struct stat a, b;
    FILE *f = fopen(path, "w");
    return f && !fclose(f) && !stat(path, &a) && !stat(same, &b) && a.st_ino == b.st_ino;
}
int main(void) {
    struct stat st;
    // A name of the initial directory, not of the directory `/tmp`.
    if (!is_at("/") || !makes("tmp/x", "./tmp/x") || !stat("/tmp/x", &st)) return 1;
    if (chdir("tmp") || !is_at("/tmp") || !makes("y", "../tmp/y") || !stat("/tmp/y", &st)) return 2;
    if (!chdir("../..") || !is_at("/tmp")) return 3;
    if (chdir("/tmp/a/./b//") || !is_at("/tmp/a/b") || !makes("f", "/tmp/a/b/f")) return 4;
    if (chdir("..") || !is_at("/tmp/a") || rename("b/f", "g") || stat("/tmp/a/g", &st)) return 5;
    if (!chdir("g") || errno != ENOTDIR || !chdir("no") || errno != ENOENT) return 6;
    if (!is_at("/tmp/a") || chdir("../a/../a") || unlink("g") || !stat("/tmp/a/g", &st)) return 7;
    return 0;
}
"#,
    );
    must_badc(
        &dir,
        &["--target=wasm32-wasi", "-o", "chdir.wasm", "chdir.c"],
    );
    if !common::requires("node", common::node_runs()) {
        return;
    }
    // Without a directory of the first kind the initial one is the root, and so is its parent.
    write_src(
        &dir,
        "root.c",
        r#"
#include <string.h>
#include <unistd.h>
int main(void) {
    char cwd[256];
    if (chdir("..") || !getcwd(cwd, sizeof cwd) || strcmp(cwd, "/")) return 1;
    return chdir("a/../a/b") || !getcwd(cwd, sizeof cwd) || strcmp(cwd, "/a/b") ? 2 : 0;
}
"#,
    );
    must_badc(&dir, &["--target=wasm32-wasi", "-o", "root.wasm", "root.c"]);
    let preopens: &[(&str, &Path)] = &[("/", &named)];
    let res = run_wasi(&dir.join("root.wasm"), &["root"], &[], preopens, b"");
    assert_eq!(res.exit, 0, "stderr={}", res.stderr);

    let wasm = dir.join("chdir.wasm");
    let preopens: &[(&str, &Path)] = &[("/tmp", &named), (".", &initial)];
    let res = run_wasi(&wasm, &["chdir"], &[], preopens, b"");
    if res.exit != 0
        && let Some(calls) = res.host_lacks()
    {
        return common::skip(&format!("node's WASI lacks {calls}"));
    }
    assert_eq!(res.exit, 0, "stderr={}", res.stderr);
}

#[test]
fn wasi_stdio_files_heap_math_time_regex_and_assert() {
    let dir = tempdir("hosted_libc");
    let work = dir.join("work");
    std::fs::create_dir_all(&work).expect("create work dir");

    write_src(
        &dir,
        "full.c",
        r#"
#include <assert.h>
#include <errno.h>
#include <getopt.h>
#include <math.h>
#include <regex.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/stat.h>
#include <time.h>
#include <unistd.h>

static int cmp_int(const void *a, const void *b) {
    int x = *(const int *)a, y = *(const int *)b;
    return (x > y) - (x < y);
}

int main(int argc, char **argv) {
    // 1. getopt + argv
    int opt, saw_v = 0;
    const char *name = NULL;
    while ((opt = getopt(argc, argv, "vn:")) != -1) {
        if (opt == 'v') saw_v = 1;
        else if (opt == 'n') name = optarg;
    }
    assert(saw_v == 1);
    assert(name && strcmp(name, "wasi") == 0);

    // 2. environ: getenv / setenv / unsetenv
    assert(getenv("INIT_VAR") && strcmp(getenv("INIT_VAR"), "hello") == 0);
    assert(setenv("DYN_VAR", "world", 1) == 0);
    assert(strcmp(getenv("DYN_VAR"), "world") == 0);
    assert(unsetenv("DYN_VAR") == 0);
    assert(getenv("DYN_VAR") == NULL);

    // 3. stdin -> stdout & stderr
    char line[64];
    assert(fgets(line, sizeof(line), stdin) != NULL);
    assert(strncmp(line, "ping", 4) == 0);
    printf("OUT:%s %.4f %a\n", name, 3.14159265, 1.5);
    fprintf(stderr, "ERR:ok\n");

    // 4. sscanf + strtod
    int si = 0;
    double sd = 0.0;
    assert(sscanf("42 -12.5", "%d %lf", &si, &sd) == 2);
    assert(si == 42 && fabs(sd + 12.5) < 1e-12);
    char *ep = NULL;
    assert(fabs(strtod("0x1.8p+2!", &ep) - 6.0) < 1e-12 && *ep == '!');

    // 5. heap growth across multiple Wasm pages + realloc + free
    unsigned char *big = calloc(1, 200000);
    assert(big != NULL && big[0] == 0 && big[199999] == 0);
    memset(big, 0x5A, 200000);
    big = realloc(big, 300000);
    assert(big != NULL && big[0] == 0x5A && big[199999] == 0x5A);
    free(big);

    // 6. qsort + bsearch
    int arr[6] = {9, 1, 5, 3, 7, 2};
    qsort(arr, 6, sizeof(int), cmp_int);
    assert(arr[0] == 1 && arr[5] == 9);
    int key = 5;
    int *found = bsearch(&key, arr, 6, sizeof(int), cmp_int);
    assert(found && *found == 5);

    // 7. math + software fma
    assert(fabs(sin(0.5) * sin(0.5) + cos(0.5) * cos(0.5) - 1.0) < 1e-12);
    assert(fma(1.0 + 0x1p-30, 1.0 + 0x1p-30, -(1.0 + 0x1p-29)) == 0x1p-60);
    assert(fabs(pow(2.0, 10.0) - 1024.0) < 1e-12);

    // 8. time + strftime
    struct timespec ts;
    assert(clock_gettime(CLOCK_REALTIME, &ts) == 0 && ts.tv_sec > 1000000000);
    time_t epoch = 0;
    struct tm g;
    assert(gmtime_r(&epoch, &g) != NULL);
    char tbuf[32];
    assert(strftime(tbuf, sizeof(tbuf), "%Y-%m-%d", &g) == 10);
    assert(strcmp(tbuf, "1970-01-01") == 0);

    // 9. POSIX regex
    regex_t rx;
    assert(regcomp(&rx, "^[a-z]+-[0-9]+$", REG_EXTENDED) == 0);
    assert(regexec(&rx, "wasm-32", 0, NULL, 0) == 0);
    assert(regexec(&rx, "WASM-32", 0, NULL, 0) == REG_NOMATCH);
    regfree(&rx);

    // 10. preopened dir file IO, stat, rename, unlink
    FILE *fp = fopen("/tmp/a.txt", "w+");
    assert(fp != NULL);
    fprintf(fp, "data=%d\n", 123);
    rewind(fp);
    char fbuf[32];
    assert(fgets(fbuf, sizeof(fbuf), fp) != NULL && strcmp(fbuf, "data=123\n") == 0);
    fclose(fp);
    struct stat st;
    assert(stat("/tmp/a.txt", &st) == 0 && st.st_size == 9);
    assert(rename("/tmp/a.txt", "/tmp/b.txt") == 0);
    assert(stat("/tmp/b.txt", &st) == 0 && st.st_size == 9);
    assert(unlink("/tmp/b.txt") == 0);
    assert(stat("/tmp/b.txt", &st) == -1 && errno == ENOENT);
    return 0;
}
"#,
    );

    for opt in ["-O0", "-O"] {
        let out_name = format!("full{opt}.wasm");
        must_badc(
            &dir,
            &["--target=wasm32-wasi", opt, "-o", &out_name, "full.c"],
        );
        if common::requires("node", common::node_runs()) {
            let res = run_wasi(
                &dir.join(&out_name),
                &["full", "-v", "-n", "wasi"],
                &[("INIT_VAR", "hello")],
                &[("/tmp", &work)],
                b"ping\n",
            );
            assert_eq!(res.exit, 0, "opt={opt} stderr={}", res.stderr);
            assert_eq!(res.stdout, "OUT:wasi 3.1416 0x1.8p+0\n");
            assert_eq!(res.stderr, "ERR:ok\n");
        }
    }

    // Verify failing assert() writes diagnostic to stderr and exits 134 (128 + SIGABRT).
    write_src(
        &dir,
        "fail_assert.c",
        "#include <assert.h>\nint main(void) { assert(2 + 2 == 5); return 0; }\n",
    );
    must_badc(
        &dir,
        &[
            "--target=wasm32-wasi",
            "-o",
            "fail_assert.wasm",
            "fail_assert.c",
        ],
    );
    if !common::requires("node", common::node_runs()) {
        return;
    }
    let res = run_wasi(&dir.join("fail_assert.wasm"), &["fail"], &[], &[], b"");
    assert_eq!(res.exit, 134, "assert abort exit code");
    assert!(
        res.stderr.contains("2 + 2 == 5"),
        "expected failing expression in stderr, got: {}",
        res.stderr
    );
}

#[test]
fn wasi_formats_and_parses_long_double_in_binary128() {
    let dir = tempdir("ldbl_io");
    write_src(&dir, "io.c", include_str!("fixtures/wasi/ldbl_io.c"));
    for target in ["--target=wasm32-wasi", "--target=wasm64-wasi"] {
        for opt in ["-O0", "-O"] {
            must_badc(&dir, &["-q", target, opt, "io.c", "-o", "io.wasm"]);
            let wasm = dir.join("io.wasm");
            if common::engine_runs(&wasm) {
                let run = run_wasi(&wasm, &["io"], &[], &[], b"");
                assert_eq!(
                    (run.exit, run.stdout.as_str()),
                    (0, ""),
                    "{target} {opt}: {}",
                    run.stderr
                );
            }
        }
    }
}

/// The `long double` functions of <math.h> exact by definition compute on the
/// binary128 value: each row's result is glibc's on aarch64 Linux, whose
/// `long double` is the same format, outside double's range and precision.
#[test]
fn wasi_exact_long_double_functions_compute_in_binary128() {
    let dir = tempdir("ldbl_exact");
    write_src(&dir, "ldbl.c", LDBL_EXACT);
    for target in ["--target=wasm32-wasi", "--target=wasm64-wasi"] {
        for opt in ["-O0", "-O"] {
            must_badc(&dir, &["-q", target, opt, "ldbl.c", "-o", "ldbl.wasm"]);
            if common::engine_runs(&dir.join("ldbl.wasm")) {
                let res = run_wasi(&dir.join("ldbl.wasm"), &["ldbl"], &[], &[], b"");
                assert_eq!((res.exit, res.stdout.as_str()), (0, ""), "{target} {opt}");
            }
        }
    }
}

#[test]
fn interp_binary128_math_matches_exact_results_and_mpfr() {
    let dir = tempdir("interp-ldbl");
    write_src(&dir, "exact.c", LDBL_EXACT);
    let check = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/wasi/ldbl_math/check.c");
    for target in [
        "--target=linux-aarch64",
        "--target=wasm32-wasi",
        "--target=wasm64-wasi",
    ] {
        must_badc(&dir, &["-q", target, "--interp", "exact.c"]);
        let out = must_badc(
            &dir,
            &[
                "-q",
                target,
                "--interp",
                check.to_str().expect("a UTF-8 path"),
            ],
        );
        assert!(
            out.stdout.is_empty(),
            "{target}: {}",
            String::from_utf8_lossy(&out.stdout)
        );
    }
}

const LDBL_EXACT: &str = r#"
#include <fenv.h>
#include <math.h>
#include <stdio.h>
#include <string.h>

static int fails;

static void eq(int line, long double got, long double want) {
    if (isnan(want) ? !isnan(got) : memcmp(&got, &want, sizeof got) != 0) {
        printf("line %d\n", line);
        fails++;
    }
}

static void ieq(int line, long long got, long long want) {
    if (got != want) {
        printf("line %d: %lld\n", line, got);
        fails++;
    }
}

#define T(e, w) eq(__LINE__, e, w)
#define I(e, w) ieq(__LINE__, e, w)

int main(void) {
    volatile long double big = 0x1p2000L, one_up = 0x1.0000000000000000000000000001p0L;
    volatile long double half_up = 0x1.0000000000000000000000000001p+111L;
    long double ip;
    int e, q;

    T(fabsl(-big), 0x1p2000L);
    T(copysignl(big, -0.0L), -0x1p2000L);
    T(ldexpl(3, 2000), 0x1.8p2001L);
    T(scalbnl(big, -18000), 0x1p-16000L);
    T(scalbnl(0x1p-16494L, 16494), 1.0L);
    T(scalbnl(0x1p-16382L, -112), 0x1p-16494L);
    T(scalblnl(1, 16384), INFINITY);
    T(frexpl(0x1.8p-16400L, &e), 0.75L);
    I(e, -16399);
    T(frexpl(big, &e), 0.5L);
    I(e, 2001);
    T(modfl(half_up, &ip), 0.5L);
    T(ip, 0x1p111L);
    T(modfl(-0x1.123456789abcdef0123456789abcp+2000L, &ip), -0.0L);
    T(ip, -0x1.123456789abcdef0123456789abcp+2000L);
    T(floorl(-half_up), -0x1.0000000000000000000000000002p+111L);
    T(ceill(half_up), 0x1.0000000000000000000000000002p+111L);
    T(truncl(-half_up), -0x1p111L);
    T(roundl(half_up), 0x1.0000000000000000000000000002p+111L);
    T(rintl(half_up), 0x1p111L);
    T(rintl(0x1.0000000000000000000000000003p+111L), 0x1.0000000000000000000000000004p+111L);
    T(nearbyintl(-2.5L), -2.0L);
    T(sqrtl(big), 0x1p1000L);
    T(sqrtl(2), 0x1.6a09e667f3bcc908b2fb1366ea95p+0L);
    T(sqrtl(-1), NAN);
    T(fmodl(big, 0x1.8p1999L), 0x1p1998L);
    T(fmodl(big, 3), 1.0L);
    T(remainderl(big, 3), 1.0L);
    T(remainderl(3, 2), -1.0L);
    T(remquol(1, one_up, &q), -0x1p-112L);
    I(q, 1);
    T(remquol(7, -2, &q), -1.0L);
    I(q < 0 && -q % 8 == 4, 1);
    T(nextafterl(1, 2), 0x1.0000000000000000000000000001p0L);
    T(nextafterl(0, -1), -0x1p-16494L);
    T(nextafterl(0x1.ffffffffffffffffffffffffffffp+16383L, INFINITY), INFINITY);
    T(nexttowardl(big, 0), 0x1.ffffffffffffffffffffffffffffp1999L);
    T(logbl(0x1p-16494L), -16494.0L);
    I(ilogbl(0x1.8p-16400L), -16400);
    I(ilogbl(big), 2000);
    T(fmaxl(-0.0L, 0.0L), 0.0L);
    T(fminl(0.0L, -0.0L), -0.0L);
    T(fmaxl(NAN, big), 0x1p2000L);
    T(fdiml(big, 0x1p1999L), 0x1p1999L);
    T(fdiml(1, 2), 0.0L);
    T(fmal(one_up, 0x1.fffffffffffffffffffffffffffep-1L, -1), -0x1p-224L);
    I(llrintl(0x1.fffffffffffffff4p+61L), 4611686018427387902LL);
    I(llroundl(0x1.fffffffffffffff4p+61L), 4611686018427387903LL);
    I(lrintl(2.5L), 2);
    I(lroundl(-2.5L), -3);
    fesetround(FE_UPWARD);
    T(rintl(half_up), 0x1.0000000000000000000000000002p+111L);
    I(lrintl(-2.5L), -2);
    fesetround(FE_DOWNWARD);
    T(nearbyintl(-0.5L), -1.0L);
    fesetround(FE_TOWARDZERO);
    T(rintl(-2.5L), -2.0L);
    fesetround(FE_TONEAREST);
    return fails;
}
"#;

/// The fixture `name` returns 0 on the WASI targets, optimized or not.
fn wasi_runs_fixture(name: &str) {
    let dir = tempdir(name);
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/fixtures/c")
        .join(name);
    let src = fixture.to_str().expect("a UTF-8 path");
    for target in ["--target=wasm32-wasi", "--target=wasm64-wasi"] {
        for opt in ["-O0", "-O"] {
            must_badc(&dir, &["-q", target, opt, src, "-o", "a.wasm"]);
            if common::engine_runs(&dir.join("a.wasm")) {
                let res = run_wasi(&dir.join("a.wasm"), &["a"], &[], &[], b"");
                let output = res.stdout + &res.stderr;
                assert_eq!(res.exit, 0, "{target} {opt}: {output}");
            }
        }
    }
}

/// C17 7.12p8 on the WASI targets: ilogb returns <math.h>'s FP_ILOGB0 for a
/// zero and FP_ILOGBNAN for a NaN.
#[test]
fn wasi_ilogb_returns_fp_ilogb0_and_fp_ilogbnan() {
    wasi_runs_fixture("libc_math_ilogb_zero_and_nan.c");
}

/// A word that some paths read as a double keeps every bit where paths join,
/// also as a signaling NaN: only the arithmetic of the engine may change a
/// NaN, not a load, a store, or a local.
#[test]
fn wasi_nans_keep_their_bits_across_joins() {
    wasi_runs_fixture("nans_across_joins.c");
}

/// C17 7.1.4p2: a program may declare a library function itself. Every
/// function C17 7.12 names, declared without <math.h>, links for each WASI
/// target, and those the header defines inline compute their values.
#[test]
fn wasi_math_functions_declared_without_the_header_link() {
    use std::fmt::Write as _;
    const SIGS: &[(&str, &str, &str)] = &[
        ("acos", "T", "T"),
        ("asin", "T", "T"),
        ("atan", "T", "T"),
        ("atan2", "T", "T, T"),
        ("cos", "T", "T"),
        ("sin", "T", "T"),
        ("tan", "T", "T"),
        ("acosh", "T", "T"),
        ("asinh", "T", "T"),
        ("atanh", "T", "T"),
        ("cosh", "T", "T"),
        ("sinh", "T", "T"),
        ("tanh", "T", "T"),
        ("exp", "T", "T"),
        ("exp2", "T", "T"),
        ("expm1", "T", "T"),
        ("frexp", "T", "T, int *"),
        ("ilogb", "int", "T"),
        ("ldexp", "T", "T, int"),
        ("log", "T", "T"),
        ("log10", "T", "T"),
        ("log1p", "T", "T"),
        ("log2", "T", "T"),
        ("logb", "T", "T"),
        ("modf", "T", "T, T *"),
        ("scalbn", "T", "T, int"),
        ("scalbln", "T", "T, long"),
        ("cbrt", "T", "T"),
        ("fabs", "T", "T"),
        ("hypot", "T", "T, T"),
        ("pow", "T", "T, T"),
        ("sqrt", "T", "T"),
        ("erf", "T", "T"),
        ("erfc", "T", "T"),
        ("lgamma", "T", "T"),
        ("tgamma", "T", "T"),
        ("ceil", "T", "T"),
        ("floor", "T", "T"),
        ("nearbyint", "T", "T"),
        ("rint", "T", "T"),
        ("lrint", "long", "T"),
        ("llrint", "long long", "T"),
        ("round", "T", "T"),
        ("lround", "long", "T"),
        ("llround", "long long", "T"),
        ("trunc", "T", "T"),
        ("fmod", "T", "T, T"),
        ("remainder", "T", "T, T"),
        ("remquo", "T", "T, T, int *"),
        ("copysign", "T", "T, T"),
        ("nan", "T", "const char *"),
        ("nextafter", "T", "T, T"),
        ("nexttoward", "T", "T, long double"),
        ("fdim", "T", "T, T"),
        ("fmax", "T", "T, T"),
        ("fmin", "T", "T, T"),
        ("fma", "T", "T, T, T"),
    ];
    let mut src = String::from("int puts(const char *);\n");
    let mut refs = Vec::new();
    for (name, ret, args) in SIGS {
        for (suffix, ty) in [("", "double"), ("f", "float"), ("l", "long double")] {
            let (ret, args) = (ret.replace('T', ty), args.replace('T', ty));
            writeln!(src, "{ret} {name}{suffix}({args});").unwrap();
            refs.push(format!("(void (*)(void)){name}{suffix}"));
        }
    }
    writeln!(src, "void (*const fns[])(void) = {{{}}};", refs.join(", ")).unwrap();
    src.push_str(
        r#"int main(void) {
    volatile double a = 1.5, b = -2.0;
    volatile float af = 1.5f, bf = -2.0f;
    for (unsigned i = 0; i < sizeof fns / sizeof fns[0]; i++)
        if (!fns[i]) puts("null");
    if (copysign(a, b) != -1.5) puts("copysign");
    if (copysignf(af, bf) != -1.5f) puts("copysignf");
    if (fdim(a, b) != 3.5) puts("fdim");
    if (fdimf(af, bf) != 3.5f) puts("fdimf");
    if (scalbn(a, 3) != 12.0) puts("scalbn");
    if (scalbnf(af, 3) != 12.0f) puts("scalbnf");
    if (scalbln(a, -1L) != 0.75) puts("scalbln");
    if (scalblnf(af, -1L) != 0.75f) puts("scalblnf");
    return 0;
}
"#,
    );
    let dir = tempdir("math_no_header");
    let file = write_src(&dir, "m.c", &src);
    let file = file.to_str().expect("a UTF-8 path");
    for target in ["--target=wasm32-wasi", "--target=wasm64-wasi"] {
        for opt in ["-O0", "-O"] {
            must_badc(&dir, &["-q", target, opt, file, "-o", "m.wasm"]);
            if common::engine_runs(&dir.join("m.wasm")) {
                let res = run_wasi(&dir.join("m.wasm"), &["m"], &[], &[], b"");
                let got = (res.exit, res.stdout.as_str());
                assert_eq!(got, (0, ""), "{target} {opt}: {}", res.stderr);
            }
        }
    }
}

/// C17 7.12: each `long double` function of <math.h> against mpfr's value
/// correctly rounded to binary128, over tests/fixtures/wasi/ldbl_math/
/// table.h. A row further than its function's bound prints.
#[test]
fn wasi_long_double_functions_stay_within_their_measured_error() {
    let dir = tempdir("ldbl_math");
    let check = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/wasi/ldbl_math/check.c");
    let check = check.to_str().expect("a UTF-8 path");
    for target in ["--target=wasm32-wasi", "--target=wasm64-wasi"] {
        for opt in ["-O0", "-O"] {
            must_badc(&dir, &["-q", target, opt, check, "-o", "check.wasm"]);
            if common::engine_runs(&dir.join("check.wasm")) {
                let res = run_wasi(&dir.join("check.wasm"), &["check"], &[], &[], b"");
                let got = (res.exit, res.stdout.as_str());
                assert_eq!(got, (0, ""), "{target} {opt}: {}", res.stderr);
            }
        }
    }
}

#[test]
fn wasi_constructors_destructors_and_atexit_order() {
    let dir = tempdir("ctor_dtor");
    write_src(
        &dir,
        "mod_a.c",
        r#"
#include <stdio.h>
#include <stdlib.h>

static void at_from_ctor(void) { puts("atexit-from-ctor"); }
static void at_from_main(void) { puts("atexit-from-main"); }

__attribute__((constructor(101))) static void c101(void) { puts("ctor-101"); }
__attribute__((constructor(200))) static void c200(void) {
    puts("ctor-200");
    atexit(at_from_ctor);
}
__attribute__((destructor)) static void d_a(void) { puts("dtor-a"); }

void register_main_atexit(void) { atexit(at_from_main); }
"#,
    );
    write_src(
        &dir,
        "main.c",
        r#"
#include <stdio.h>
extern void register_main_atexit(void);

__attribute__((constructor)) static void c_def(void) { puts("ctor-default"); }
__attribute__((destructor)) static void d_main(void) { puts("dtor-main"); }

int main(void) {
    puts("in-main");
    register_main_atexit();
    return 0;
}
"#,
    );
    must_badc(
        &dir,
        &[
            "--target=wasm32-wasi",
            "-O",
            "-o",
            "order.wasm",
            "mod_a.c",
            "main.c",
        ],
    );
    if !common::requires("node", common::node_runs()) {
        return;
    }
    let res = run_wasi(&dir.join("order.wasm"), &["order"], &[], &[], b"");
    assert_eq!(res.exit, 0, "stderr={}", res.stderr);
    let lines: Vec<&str> = res.stdout.lines().collect();
    // Priority constructors run in ascending priority order before main.
    let p101 = lines
        .iter()
        .position(|&l| l == "ctor-101")
        .expect("ctor-101");
    let p200 = lines
        .iter()
        .position(|&l| l == "ctor-200")
        .expect("ctor-200");
    let pdef = lines
        .iter()
        .position(|&l| l == "ctor-default")
        .expect("ctor-default");
    let pmain = lines.iter().position(|&l| l == "in-main").expect("in-main");
    // atexit handlers run LIFO: atexit-from-main runs before atexit-from-ctor,
    // and both run before the destructors.
    let pam = lines
        .iter()
        .position(|&l| l == "atexit-from-main")
        .expect("atexit-from-main");
    let pac = lines
        .iter()
        .position(|&l| l == "atexit-from-ctor")
        .expect("atexit-from-ctor");
    let pda = lines.iter().position(|&l| l == "dtor-a").expect("dtor-a");
    let pdm = lines
        .iter()
        .position(|&l| l == "dtor-main")
        .expect("dtor-main");
    assert!(
        p101 < p200 && p200 < pdef && pdef < pmain,
        "ctor order: {lines:?}"
    );
    assert!(
        pmain < pam && pam < pac && pac < pda && pac < pdm,
        "atexit/dtor order: {lines:?}"
    );
}

/// The functions that a unit puts into `.init_array` and `.fini_array` run
/// like its constructors and destructors, also those of another unit.
#[test]
fn wasi_functions_in_init_array_and_fini_array_run() {
    let dir = tempdir("init_array");
    write_src(
        &dir,
        "other.c",
        r#"
#include <stdio.h>
void other(void) { puts("other"); }
void last(void) { puts("last"); }
"#,
    );
    write_src(
        &dir,
        "main.c",
        r#"
#include <stdio.h>
#define IN(s) __attribute__((used, section(s))) static void (*const
extern void other(void), last(void);
static void first(void) { puts("first"); }
static void second(void) { puts("second"); }
__attribute__((constructor)) static void constructor(void) { puts("constructor"); }
__attribute__((destructor)) static void destructor(void) { puts("destructor"); }
IN(".init_array") a[])(void) = {second, other};
IN(".init_array.00101") b)(void) = first;
IN(".fini_array.00101") c)(void) = last;
int main(void) { puts("main"); return 0; }
"#,
    );
    for (target, level) in [
        ("wasm32-wasi", "-O0"),
        ("wasm32-wasi", "-O"),
        ("wasm64-wasi", "-O"),
    ] {
        let target = format!("--target={target}");
        must_badc(
            &dir,
            &[&target, level, "-o", "tables.wasm", "main.c", "other.c"],
        );
        let wasm = dir.join("tables.wasm");
        if !common::engine_runs(&wasm) {
            continue;
        }
        let res = run_wasi(&wasm, &["tables"], &[], &[], b"");
        assert_eq!(res.exit, 0, "stderr={}", res.stderr);
        assert_eq!(
            res.stdout, "first\nsecond\nother\nconstructor\nmain\ndestructor\nlast\n",
            "{target} {level}"
        );
    }
}

#[test]
fn wasi_reactor_mode_no_entry() {
    let dir = tempdir("reactor");
    write_src(
        &dir,
        "lib.c",
        r#"
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

int compute(int x) {
    char *buf = malloc(64);
    if (!buf) return -1;
    int n = snprintf(buf, 64, "v=%d", x * 3);
    int sum = n + (int)strlen(buf) + (int)buf[2];
    free(buf);
    return sum;
}
"#,
    );
    must_badc(
        &dir,
        &[
            "--target=wasm32-wasi",
            "--no-entry",
            "--export=compute",
            "-o",
            "reactor.wasm",
            "lib.c",
        ],
    );
    let script = r#"
        const fs = require('node:fs');
        const { WASI } = require('node:wasi');
        const bytes = fs.readFileSync(process.argv[1]);
        if (!WebAssembly.validate(bytes)) { new WebAssembly.Module(bytes); process.exit(2); }
        const mod = new WebAssembly.Module(bytes);
        const wasi = new WASI({ version: 'preview1', returnOnExit: true });
        const inst = new WebAssembly.Instance(mod, wasi.getImportObject());
        wasi.initialize(inst);
        if (typeof inst.exports._start === 'function') {
            console.error('unexpected _start export in reactor');
            process.exit(3);
        }
        console.log(inst.exports.compute(7));
    "#;
    if !common::requires("node", common::node_runs()) {
        return;
    }
    let out = Command::new("node")
        .arg("--no-warnings")
        .arg("-e")
        .arg(script)
        .arg(dir.join("reactor.wasm"))
        .output()
        .expect("run node reactor");
    assert!(
        out.status.success(),
        "reactor failed:\nstdout: {}\nstderr: {}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    // "v=21": len 4, sum = 4 + 4 + '2'(50) = 58
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "58");
}

#[test]
fn wasi_external_sysroot_overrides_bundled_libc() {
    let dir = tempdir("sysroot");
    let sysroot = dir.join("sysroot");
    let inc_dir = sysroot.join("include");
    let lib_dir = sysroot.join("lib").join("wasm32-wasi");
    std::fs::create_dir_all(&inc_dir).expect("create sysroot/include");
    std::fs::create_dir_all(&lib_dir).expect("create sysroot/lib/wasm32-wasi");

    // Custom header only present in the external sysroot.
    write_src(
        &inc_dir,
        "wasi_sysroot_sentinel.h",
        "int sysroot_magic(int x);\n",
    );

    // Mock external crt1.o calling `main()` and reporting via WASI `proc_exit`.
    write_src(
        &dir,
        "crt1.c",
        r#"
__attribute__((import_module("wasi_snapshot_preview1"), import_name("proc_exit")))
extern void __wasi_proc_exit(int code);
extern int main(void);
__attribute__((export_name("_start")))
void _start(void) {
    int r = main();
    __wasi_proc_exit(r + 10);
}
"#,
    );
    // Mock external libc.a providing `sysroot_magic`.
    write_src(
        &dir,
        "libc_stub.c",
        "int sysroot_magic(int x) { return x * 2 + 1; }\n",
    );

    must_badc(
        &dir,
        &[
            "--target=wasm32",
            "-ffreestanding",
            "-c",
            "-o",
            lib_dir.join("crt1.o").to_str().unwrap(),
            "crt1.c",
        ],
    );
    must_badc(
        &dir,
        &[
            "--target=wasm32",
            "-ffreestanding",
            "-c",
            "-o",
            "libc_stub.o",
            "libc_stub.c",
        ],
    );
    must_badc(
        &dir,
        &[
            "--ar",
            "rcs",
            lib_dir.join("libc.a").to_str().unwrap(),
            "libc_stub.o",
        ],
    );

    // User program compiled and linked with `--sysroot`: should find
    // `<wasi_sysroot_sentinel.h>`, link `sysroot/lib/wasm32-wasi/crt1.o` + `libc.a`,
    // and NOT use bundled runtime.c (so exit code is sysroot_magic(15) + 10 = 41).
    write_src(
        &dir,
        "app.c",
        "#include <wasi_sysroot_sentinel.h>\nint main(void) { return sysroot_magic(15); }\n",
    );
    let sysroot_flag = format!("--sysroot={}", sysroot.display());
    must_badc(
        &dir,
        &[
            "--target=wasm32-wasi",
            &sysroot_flag,
            "-o",
            "app.wasm",
            "app.c",
        ],
    );
    if !common::requires("node", common::node_runs()) {
        return;
    }
    let res = run_wasi(&dir.join("app.wasm"), &["app"], &[], &[], b"");
    assert_eq!(
        res.exit, 41,
        "expected external sysroot crt1+libc exit 41, stderr={}",
        res.stderr
    );
}

#[test]
fn wasi_cli_debug_info_and_strip_debug() {
    let dir = tempdir("dwarf_cli");
    write_src(&dir, "a.c", "int twice(int n) { return n + n; }\n");
    write_src(
        &dir,
        "b.c",
        "#include <stdio.h>\nextern int twice(int n);\nint main(void) { printf(\"%d\\n\", twice(21)); return 0; }\n",
    );
    must_badc(
        &dir,
        &["--target=wasm32-wasi", "-g", "-o", "dbg.wasm", "a.c", "b.c"],
    );
    must_badc(
        &dir,
        &[
            "--target=wasm32-wasi",
            "-g",
            "--strip-debug",
            "-o",
            "stripped.wasm",
            "a.c",
            "b.c",
        ],
    );

    if !common::requires("node", common::node_runs()) {
        return;
    }
    let res_dbg = run_wasi(&dir.join("dbg.wasm"), &["dbg"], &[], &[], b"");
    assert_eq!(res_dbg.exit, 0);
    assert_eq!(res_dbg.stdout.trim(), "42");
    let res_stripped = run_wasi(&dir.join("stripped.wasm"), &["s"], &[], &[], b"");
    assert_eq!(res_stripped.exit, 0);
    assert_eq!(res_stripped.stdout.trim(), "42");

    let check_script = r#"
        const fs = require('node:fs');
        const dbg = new WebAssembly.Module(fs.readFileSync(process.argv[1]));
        const str = new WebAssembly.Module(fs.readFileSync(process.argv[2]));
        const names = ['.debug_info', '.debug_abbrev', '.debug_line', '.debug_str'];
        for (const n of names) {
            if (WebAssembly.Module.customSections(dbg, n).length !== 1) {
                console.error('missing in dbg:', n); process.exit(2);
            }
            if (WebAssembly.Module.customSections(str, n).length !== 0) {
                console.error('not stripped:', n); process.exit(3);
            }
        }
        if (WebAssembly.Module.customSections(str, 'name').length !== 1) {
            console.error('name section missing in stripped'); process.exit(4);
        }
        console.log('ok');
    "#;
    let out = Command::new("node")
        .arg("--no-warnings")
        .arg("-e")
        .arg(check_script)
        .arg(dir.join("dbg.wasm"))
        .arg(dir.join("stripped.wasm"))
        .output()
        .expect("check custom sections");
    assert!(
        out.status.success(),
        "custom section check failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout).trim(), "ok");
}

#[test]
fn wasi_sleeps_last_the_whole_interval() {
    let dir = tempdir("sleep");
    write_src(
        &dir,
        "sleep.c",
        r#"
#include <time.h>
#include <unistd.h>

static long long now_ns(void) {
    struct timespec ts;
    clock_gettime(CLOCK_MONOTONIC, &ts);
    return ts.tv_sec * 1000000000LL + ts.tv_nsec;
}

int main(void) {
    // Intervals off a millisecond boundary, which a millisecond timer
    // rounds down.
    for (int i = 0; i < 4; i++) {
        long long t0 = now_ns();
        struct timespec rel = {0, 2900000 + i * 1000000};
        if (nanosleep(&rel, 0) != 0) return 1;
        if (now_ns() - t0 < rel.tv_nsec) return 2;
        struct timespec until;
        clock_gettime(CLOCK_MONOTONIC, &until);
        until.tv_nsec += 2700000;
        if (until.tv_nsec >= 1000000000) { until.tv_sec++; until.tv_nsec -= 1000000000; }
        if (clock_nanosleep(CLOCK_MONOTONIC, TIMER_ABSTIME, &until, 0) != 0) return 3;
        if (now_ns() < until.tv_sec * 1000000000LL + until.tv_nsec) return 4;
        t0 = now_ns();
        if (usleep(1500) != 0) return 5;
        if (now_ns() - t0 < 1500000) return 6;
    }
    return 0;
}
"#,
    );
    for target in ["--target=wasm32-wasi", "--target=wasm64-wasi"] {
        must_badc(&dir, &["-q", target, "sleep.c", "-o", "sleep.wasm"]);
        if common::engine_runs(&dir.join("sleep.wasm")) {
            let res = run_wasi(&dir.join("sleep.wasm"), &["sleep"], &[], &[], b"");
            assert_eq!(res.exit, 0, "{target}: {}", res.stderr);
        }
    }
}

// GNU exp10, exp10f and exp10l, BSD index and rindex, and isnan as a function,
// which the WASI library does not have, link from libc/lib; a program's own
// definition answers its calls.
#[test]
fn wasi_links_the_gnu_and_bsd_names_from_their_sources() {
    let dir = tempdir("gnu_names");
    let fixtures = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/libc");
    for (src, want) in [
        ("gnu_math_strings.c", "ok\n"),
        ("gnu_names_declared.c", "1000 100 0.01 /b/c /c 1 0\n"),
        ("gnu_names_own.c", "b/c /c 2 100\n"),
    ] {
        for target in ["--target=wasm32-wasi", "--target=wasm64-wasi"] {
            for opt in ["-O0", "-O"] {
                let wasm = dir.join(format!("{src}{opt}.wasm"));
                let (path, out) = (fixtures.join(src), wasm.to_string_lossy().into_owned());
                must_badc(&dir, &[target, opt, "-o", &out, &path.to_string_lossy()]);
                if common::engine_runs(&wasm) {
                    let res = run_wasi(&wasm, &[src], &[], &[], b"");
                    assert_eq!(res.exit, 0, "{target} {src} {opt}: {}", res.stderr);
                    assert_eq!(res.stdout, want, "{target} {src} {opt}");
                }
            }
        }
    }
}

/// An alias of a weak function keeps its body, called or by address, and the
/// strong definition runs in the place of a weak constructor or destructor.
#[test]
fn wasi_a_strong_definition_replaces_a_weak_one_by_name() {
    let dir = tempdir("weak");
    for (name, body) in common::ALIASES_OF_WEAK
        .iter()
        .chain(&common::WEAK_CONSTRUCTORS)
    {
        write_src(&dir, name, body);
    }
    for opt in ["-O0", "-O"] {
        for (sources, want) in [
            (&["def.c", "over.c", "main.c"][..], "2113114521 21131145"),
            (&["def.c", "main.c"], "1111114511 11111145"),
            (
                &["weak.c", "strong.c"],
                "first\nctor\nown\nonly\nmain\ndtor\n",
            ),
        ] {
            let mut args = vec!["-q", opt, "--target=wasm32-wasi", "-o", "out.wasm"];
            args.extend(sources);
            must_badc(&dir, &args);
            let wasm = dir.join("out.wasm");
            if common::engine_runs(&wasm) {
                let out = run_wasi(&wasm, &[], &[], &[], b"");
                assert_eq!(out.exit, 0, "{opt} {sources:?}: {}", out.stderr);
                assert_eq!(out.stdout, want, "{opt} {sources:?}: {}", out.stderr);
            }
        }
    }
}
