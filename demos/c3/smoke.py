#!/usr/bin/env python3
"""End-to-end smoke for badc against the C3 language compiler (`c3c`).

Builds `c3c` in its no-LLVM C-backend configuration (`-DLLVM_AVAILABLE=0`,
107 C translation units including miniz and xz-embedded) directly with badc
-- no CMake, make, or host C compiler -- at both `-O0` and `-O --verify-ssa`,
self-linking the native executable with badc's own linker on all five targets
(macOS aarch64, Linux x64/aarch64, Windows x64/arm64).

Then exercises both `-O0` and `-O` builds of `c3c`:
  1. `c3c --version` sanity check against the pinned commit.
  2. `c3c utest` -- upstream internal unit tests (128-bit integers, arenas,
     JSON parser, strings).
  3. Full stdlib + unit-suite C codegen (`test/unit`, excluding `stdlib/net`
     which requires live networking) into C files, asserting byte-for-byte
     parity between the `-O0` and `-O` `c3c` builds across all ~440-455
     emitted C files (modulo the single compile-time `$$TIME` literal in
     `std.math.random.c`).
  4. Full `badc -> c3c -> badc` native pipeline: compiles all ~440-455 emitted
     C files with badc (`-O0` for the `-O0` lane, `-O --verify-ssa` for the
     `-O` lane), self-links the C3 test runner with badc against host system
     libraries, and executes all ~2,100+ upstream C3 stdlib/language unit
     tests with zero failures.
  5. Compiles and runs a non-test C3 program (`main()`) through the same
     `badc -> c3c -> badc` pipeline and checks exact output parity.

Override the badc binary via `$BADC` (default: `target/release/badc[.exe]`).
"""

from __future__ import annotations

import concurrent.futures
import os
import platform
import re
import shutil
import subprocess
import sys
import tempfile
import time
from pathlib import Path

C3_DEMO = Path(__file__).resolve().parent
REPO_ROOT = C3_DEMO.parents[1]
SRC = C3_DEMO / "src"

IS_WIN = sys.platform == "win32"
IS_MAC = sys.platform == "darwin"
EXE = ".exe" if IS_WIN else ""

# Canonical no-LLVM translation unit list from upstream CMakeLists.txt
# (104 compiler/utils units + miniz/zlib_compat + xz standalone = 107 TUs).
SOURCES = [
    "src/build/builder.c",
    "src/build/build_options.c",
    "src/build/common_build.c",
    "src/build/libraries.c",
    "src/build/project.c",
    "src/build/project_creation.c",
    "src/build/project_manipulation.c",
    "src/compiler/abi/c_abi.c",
    "src/compiler/abi/c_abi_aarch64.c",
    "src/compiler/abi/c_abi_riscv.c",
    "src/compiler/abi/c_abi_wasm.c",
    "src/compiler/abi/c_abi_win64.c",
    "src/compiler/abi/c_abi_x64.c",
    "src/compiler/abi/c_abi_x86.c",
    "src/compiler/asm_target.c",
    "src/compiler/ast.c",
    "src/compiler/bigint.c",
    "src/compiler/c_codegen.c",
    "src/compiler/c_codegen_builtins.c",
    "src/compiler/c_codegen_expr.c",
    "src/compiler/c_codegen_function.c",
    "src/compiler/c_codegen_int128.c",
    "src/compiler/c_codegen_lvalue.c",
    "src/compiler/c_codegen_module.c",
    "src/compiler/c_codegen_stmt.c",
    "src/compiler/c_codegen_type.c",
    "src/compiler/codegen_asm.c",
    "src/compiler/codegen_general.c",
    "src/compiler/compiler.c",
    "src/compiler/compiler_stats.c",
    "src/compiler/context.c",
    "src/compiler/copying.c",
    "src/compiler/darwin_support.c",
    "src/compiler/decltable.c",
    "src/compiler/diagnostics.c",
    "src/compiler/docgen.c",
    "src/compiler/expr.c",
    "src/compiler/float.c",
    "src/compiler/headers.c",
    "src/compiler/json_output.c",
    "src/compiler/lexer.c",
    "src/compiler/linker.c",
    "src/compiler/methodtable.c",
    "src/compiler/module.c",
    "src/compiler/number.c",
    "src/compiler/parse_expr.c",
    "src/compiler/parse_global.c",
    "src/compiler/parse_stmt.c",
    "src/compiler/parser.c",
    "src/compiler/sema_asm.c",
    "src/compiler/sema_builtins.c",
    "src/compiler/sema_casts.c",
    "src/compiler/sema_const.c",
    "src/compiler/sema_decls.c",
    "src/compiler/sema_errors.c",
    "src/compiler/sema_expr.c",
    "src/compiler/sema_generics.c",
    "src/compiler/sema_initializers.c",
    "src/compiler/sema_liveness.c",
    "src/compiler/sema_name_resolution.c",
    "src/compiler/sema_passes.c",
    "src/compiler/sema_static_analysis.c",
    "src/compiler/sema_stmts.c",
    "src/compiler/sema_types.c",
    "src/compiler/semantic_analyser.c",
    "src/compiler/source_file.c",
    "src/compiler/subprocess.c",
    "src/compiler/symtab.c",
    "src/compiler/target.c",
    "src/compiler/tokens.c",
    "src/compiler/types.c",
    "src/compiler/windows_support.c",
    "src/compiler_tests/benchmark.c",
    "src/compiler_tests/tests.c",
    "src/main.c",
    "src/utils/byte_buffer.c",
    "src/utils/cpio.c",
    "src/utils/cpus.c",
    "src/utils/errors.c",
    "src/utils/fetch_sdk/android_ndk.c",
    "src/utils/fetch_sdk/fetch_sdk.c",
    "src/utils/fetch_sdk/fetch_utils.c",
    "src/utils/fetch_sdk/macos_sdk.c",
    "src/utils/fetch_sdk/windows_sdk.c",
    "src/utils/file_utils.c",
    "src/utils/find_msvc.c",
    "src/utils/hostinfo.c",
    "src/utils/http.c",
    "src/utils/json.c",
    "src/utils/malloc.c",
    "src/utils/msi.c",
    "src/utils/pbzx.c",
    "src/utils/sha256.c",
    "src/utils/stats.c",
    "src/utils/stringutils.c",
    "src/utils/sucatalog.c",
    "src/utils/symlink.c",
    "src/utils/taskqueue.c",
    "src/utils/time.c",
    "src/utils/unzipper.c",
    "src/utils/vmem.c",
    "src/utils/whereami.c",
    "src/utils/xar.c",
    "src/utils/xz_stream.c",
    "dependencies/miniz/miniz.c",
    "dependencies/miniz/zlib_compat.c",
    "dependencies/xz/standalone.c",
]

SAMPLE_C3 = """\
module smoke;
import std::io;
import std::math;
import std::collections::list;
import std::sort;

fn int fib(int n) {
    if (n <= 1) return n;
    return fib(n - 1) + fib(n - 2);
}

fn int128 sum128(int n) {
    int128 acc = 0;
    for (int i = 1; i <= n; i++) acc += (int128)i * (int128)i * (int128)i;
    return acc;
}

fn int main() {
    List{int} nums;
    nums.init(mem);
    defer nums.free();
    int[8] seed = { 42, 7, 19, 3, 99, 1, 55, 12 };
    foreach (v : seed) nums.push(v);
    sort::quicksort(&nums);
    int f = fib(15);
    int128 s = sum128(100);
    double e = math::exp10(2.0);
    io::printfn("fib=%d sum128=%d sorted=%d..%d exp10=%.1f",
                f, (long)s, nums[0], nums[7], e);
    return (f == 610 && s == 25502500 && nums[0] == 1 && nums[7] == 99
            && e > 99.9 && e < 100.1) ? 0 : 1;
}
"""
SAMPLE_EXPECTED = "fib=610 sum128=25502500 sorted=1..99 exp10=100.0"

TEST_RUNNER_C3 = """\
module badc_c3_test_entry;
import std::core::runtime;

fn int badc_c3_run_tests() @export("badc_c3_run_tests")
{
    String[1] args = { "testrun" };
    return runtime::default_test_runner(&args) ? 0 : 1;
}
"""

TEST_RUNNER_MAIN_C = """\
extern int badc_c3_run_tests(void);
int main(void) { return badc_c3_run_tests(); }
"""

TIME_LITERAL_RE = re.compile(rb'"\d{2}:\d{2}:\d{2}"')


def log(msg: str) -> None:
    print(f"c3 smoke: {msg}", flush=True)


def fail(msg: str) -> "None":
    print(f"c3 smoke FAIL: {msg}", file=sys.stderr, flush=True)
    sys.exit(1)


def resolve_badc() -> Path:
    env = os.environ.get("BADC")
    cands = [Path(env)] if env else []
    default = REPO_ROOT / "target" / "release" / "badc"
    cands += [default, default.with_suffix(".exe")]
    for c in cands:
        if c.is_file() and os.access(c, os.X_OK):
            return c
    fail("BADC binary not found; hint: cargo build --release --features full")
    raise SystemExit(2)


def host_target() -> str:
    mach = platform.machine().lower()
    aarch = mach in ("arm64", "aarch64")
    if IS_MAC:
        return "macos-aarch64" if aarch else "macos-x64"
    if IS_WIN:
        return "windows-arm64" if aarch else "windows-x64"
    return "linux-aarch64" if aarch else "linux-x64"


def pinned_info() -> tuple[str, str]:
    """Return (STAMP_VALUE, UPSTREAM_SHA) pinned in setup.py."""
    text = (C3_DEMO / "setup.py").read_text(encoding="utf-8")
    ver = re.search(r'^VERSION = "([^"]+)"', text, re.M).group(1)
    sha = re.search(r'^UPSTREAM_SHA = "([^"]+)"', text, re.M).group(1)
    return f"{ver}-{sha[:8]}", sha


def ensure_source() -> str:
    stamp_val, upstream_sha = pinned_info()
    stamp = SRC / ".badc-c3-stamp"
    if (
        (SRC / "src" / "main.c").is_file()
        and (SRC / "lib" / "std" / "libc" / "libc.c3").is_file()
        and stamp.is_file()
        and stamp.read_text(encoding="utf-8").strip() == stamp_val
    ):
        return upstream_sha
    log("fetching c3c source via setup.py")
    subprocess.run([sys.executable, str(C3_DEMO / "setup.py")], check=True)
    return upstream_sha


def _embed_header(src_path: Path, dst_path: Path, var_name: str) -> None:
    """Replicate c3c/scripts/embed.cmake in pure Python."""
    data = src_path.read_bytes()
    lines = [
        f"/* Auto-generated from {src_path.name} */",
        "#pragma once",
        f"static const unsigned char {var_name}[] = {{",
    ]
    for i in range(0, len(data), 16):
        chunk = data[i : i + 16]
        row = ", ".join(f"0x{b:02x}" for b in chunk)
        lines.append(f"    {row},")
    lines.append("    0x00")
    lines.append("};")
    lines.append(
        f"static const unsigned int {var_name}_len = sizeof({var_name}) - 1;"
    )
    dst_path.write_text("\n".join(lines) + "\n", encoding="utf-8")


def generate_headers(gen_dir: Path, upstream_sha: str) -> None:
    gen_dir.mkdir(parents=True, exist_ok=True)
    (gen_dir / "git_hash.h").write_text(
        f'#pragma once\n#define GIT_HASH "{upstream_sha}"\n',
        encoding="utf-8",
    )
    _embed_header(
        SRC / "resources" / "docs.html",
        gen_dir / "docs_template.h",
        "docs_html",
    )
    _embed_header(
        SRC / "src" / "compiler" / "c_runtime.h",
        gen_dir / "c_runtime_header.h",
        "c_runtime_header_boilerplate",
    )


def worker_count() -> int:
    return max(1, min(os.cpu_count() or 4, 16))


def build_c3c(
    badc: Path, gen_dir: Path, work_dir: Path, label: str, opt_flags: list[str]
) -> Path:
    obj_dir = work_dir / f"obj_{label}"
    obj_dir.mkdir(parents=True, exist_ok=True)

    common = [
        str(badc),
        "-c",
        *opt_flags,
        *(["--msvc"] if IS_WIN else ["-fgnuc-version=7.0.0"]),
        "-DLLVM_AVAILABLE=0",
        "-DC3_ENABLE_BENCHMARKS=0",
        "-DC3_USE_MIMALLOC=0",
        "-DC3_USE_TB=0",
        "-DC3_LINK_DYNAMIC=0",
        f"-I{SRC / 'src'}",
        f"-I{SRC / 'dependencies' / 'miniz'}",
        f"-I{SRC / 'dependencies' / 'xz'}",
        f"-I{gen_dir}",
    ]

    def compile_one(rel: str) -> tuple[str, Path, int, str]:
        src_path = SRC / rel
        obj_path = obj_dir / (rel.replace("/", "__") + ".o")
        proc = subprocess.run(
            [*common, str(src_path), "-o", str(obj_path)],
            capture_output=True,
            text=True,
            errors="replace",
        )
        return rel, obj_path, proc.returncode, proc.stderr

    t0 = time.monotonic()
    with concurrent.futures.ThreadPoolExecutor(max_workers=worker_count()) as ex:
        results = list(ex.map(compile_one, SOURCES))
    compile_s = time.monotonic() - t0

    fails = [r for r in results if r[2] != 0]
    if fails:
        for rel, _, rc, err in fails[:5]:
            print(f"  FAIL {rel} (rc={rc}):\n{err.strip()[:500]}", file=sys.stderr)
        fail(f"[{label}] {len(fails)}/{len(SOURCES)} c3c TUs failed to compile")

    objs = [r[1].name for r in results]
    exe_path = work_dir / f"c3c-{label}{EXE}"
    link_cmd = [str(badc), *objs, "-o", str(exe_path)]
    if IS_WIN:
        link_cmd.append("--stack=8388608")
    else:
        link_cmd.extend(["-lm", "-lpthread"])

    t1 = time.monotonic()
    lr = subprocess.run(
        link_cmd, cwd=obj_dir, capture_output=True, text=True, errors="replace"
    )
    link_s = time.monotonic() - t1
    if lr.returncode != 0:
        fail(f"[{label}] c3c link failed (rc={lr.returncode}):\n{lr.stderr.strip()[:800]}")

    size_mb = exe_path.stat().st_size / (1024 * 1024)
    log(
        f"[{label}] built c3c ({len(SOURCES)} TUs: compile {compile_s:.2f}s, "
        f"link {link_s:.2f}s, {size_mb:.2f} MiB)"
    )
    return exe_path


def c3_env() -> dict[str, str]:
    env = os.environ.copy()
    env["C3C_LIB"] = str(SRC / "lib")
    return env


def check_version_and_utest(c3c: Path, label: str, short_sha: str) -> None:
    env = c3_env()
    vr = subprocess.run(
        [str(c3c), "--version"],
        env=env,
        capture_output=True,
        text=True,
        errors="replace",
        timeout=30,
    )
    if vr.returncode != 0 or "C3 Compiler Version:" not in vr.stdout or short_sha not in vr.stdout:
        fail(f"[{label}] --version unexpected (rc={vr.returncode}): {vr.stdout!r} {vr.stderr!r}")

    t0 = time.monotonic()
    ur = subprocess.run(
        [str(c3c), "utest"],
        env=env,
        capture_output=True,
        text=True,
        errors="replace",
        timeout=60,
    )
    if ur.returncode != 0:
        fail(f"[{label}] c3c utest failed (rc={ur.returncode}):\n{ur.stdout[-600:]}\n{ur.stderr[-600:]}")
    log(f"[{label}] c3c --version + utest passed ({time.monotonic() - t0:.2f}s)")


def collect_nonet_unit_sources() -> list[str]:
    unit_root = SRC / "test" / "unit"
    files = sorted(unit_root.rglob("*.c3"))
    out = []
    for p in files:
        rel_parts = p.relative_to(unit_root).parts
        if len(rel_parts) >= 2 and rel_parts[0] == "stdlib" and rel_parts[1] == "net":
            continue
        # Relative to `test/unit` so ~360 paths stay well below Windows'
        # 32 KiB CreateProcess command-line limit even in deep CI checkouts.
        out.append(p.relative_to(unit_root).as_posix())
    if len(out) < 300:
        fail(f"expected >= 300 non-net test/unit .c3 files, found {len(out)}")
    return out


def emit_c_files(
    c3c: Path,
    label: str,
    out_dir: Path,
    c3_files: list[str],
    testing: bool,
    cwd: Path | None = None,
) -> list[Path]:
    if out_dir.exists():
        shutil.rmtree(out_dir)
    out_dir.mkdir(parents=True)
    cmd = [str(c3c), "compile-only"]
    if testing:
        cmd.extend(["--testing", "--no-entry"])
    cmd.extend(["--no-obj", "--backend=c", "--obj-out", str(out_dir), *c3_files])
    t0 = time.monotonic()
    r = subprocess.run(
        cmd,
        cwd=cwd or out_dir,
        env=c3_env(),
        capture_output=True,
        text=True,
        errors="replace",
        timeout=120,
    )
    if r.returncode != 0:
        fail(
            f"[{label}] c3c C emit failed (rc={r.returncode}):\n"
            f"stdout: {r.stdout[-500:]}\nstderr: {r.stderr[-800:]}"
        )
    cfiles = sorted(out_dir.rglob("*.c"))
    if not cfiles:
        fail(f"[{label}] c3c emitted zero .c files under {out_dir}")
    log(f"[{label}] emitted {len(cfiles)} .c files in {time.monotonic() - t0:.2f}s")
    return cfiles


def normalize_emitted(name: str, data: bytes) -> bytes:
    if name == "std.math.random.c":
        return TIME_LITERAL_RE.sub(b'"00:00:00"', data)
    return data


def check_emit_parity(dir_a: Path, dir_b: Path) -> None:
    files_a = {
        p.relative_to(dir_a).as_posix(): p
        for p in sorted(dir_a.rglob("*"))
        if p.is_file() and p.suffix in (".c", ".h")
    }
    files_b = {
        p.relative_to(dir_b).as_posix(): p
        for p in sorted(dir_b.rglob("*"))
        if p.is_file() and p.suffix in (".c", ".h")
    }
    if set(files_a) != set(files_b):
        only_a = sorted(set(files_a) - set(files_b))[:5]
        only_b = sorted(set(files_b) - set(files_a))[:5]
        fail(f"-O0 vs -O emitted file-set mismatch: only_O0={only_a} only_O={only_b}")
    diffs = []
    for rel, pa in files_a.items():
        ba = normalize_emitted(pa.name, pa.read_bytes())
        bb = normalize_emitted(pa.name, files_b[rel].read_bytes())
        if ba != bb:
            diffs.append(rel)
    if diffs:
        fail(f"-O0 vs -O emitted C diverged in {len(diffs)} file(s): {diffs[:10]}")
    log(f"emitted C parity: {len(files_a)}/{len(files_a)} files byte-identical between -O0 and -O")


def host_link_flags(work_dir: Path) -> tuple[list[str], list[Path]]:
    """Return (extra_link_flags, extra_c_stubs) for linking C3-emitted C on this host."""
    if IS_MAC:
        sdk = subprocess.check_output(["xcrun", "--show-sdk-path"], text=True).strip()
        return ["-isysroot", sdk, "-lSystem"], []
    if IS_WIN:
        sysroot = Path(os.environ.get("SystemRoot", r"C:\Windows")) / "System32"
        flags = [
            f"-L{sysroot}",
            "--stack=8388608",
            "-lkernel32",
            "-lntdll",
            # UCRT must precede msvcrt so stdio/heap/exit resolve from the same
            # CRT as `__acrt_iob_func`; msvcrt supplies only `_setjmp`/`_setjmpex`.
            "-lucrtbase",
            "-lmsvcrt",
            "-ldbghelp",
            "-lws2_32",
            "-luser32",
            "-lshell32",
            "-lshlwapi",
        ]
        stubs: list[Path] = []
        if host_target() == "windows-arm64":
            # Windows ARM64 msvcrt exports `_setjmpex`, not `_setjmp`; c3c's
            # own linker passes `/alternatename:_setjmp=_setjmpex`.
            stub = work_dir / "win_arm64_setjmp_alias.c"
            stub.write_text(
                '#pragma comment(linker, "/alternatename:_setjmp=_setjmpex")\n'
                "int __badc_c3_arm64_setjmp_stub(void) { return 0; }\n",
                encoding="utf-8",
            )
            stubs.append(stub)
        return flags, stubs
    return ["--sysroot=/", "-lc", "-lm", "-ldl", "-lpthread"], []


def compile_and_link_emitted(
    badc: Path,
    cfiles: list[Path],
    work_dir: Path,
    label: str,
    opt_flags: list[str],
    out_name: str,
) -> Path:
    obj_dir = work_dir / f"c3obj_{out_name}_{label}"
    obj_dir.mkdir(parents=True, exist_ok=True)
    link_flags, stubs = host_link_flags(work_dir)
    all_srcs = [*cfiles, *stubs]

    def compile_one(src_path: Path) -> tuple[str, Path, int, str]:
        obj_path = obj_dir / (src_path.name + ".o")
        proc = subprocess.run(
            [
                str(badc),
                "-c",
                *opt_flags,
                "-fgnuc-version=7.0.0",
                "-fno-builtin",
                "-fno-strict-aliasing",
                "-fno-fast-math",
                str(src_path),
                "-o",
                str(obj_path),
            ],
            capture_output=True,
            text=True,
            errors="replace",
        )
        return src_path.name, obj_path, proc.returncode, proc.stderr

    t0 = time.monotonic()
    with concurrent.futures.ThreadPoolExecutor(max_workers=worker_count()) as ex:
        results = list(ex.map(compile_one, all_srcs))
    compile_s = time.monotonic() - t0

    fails = [r for r in results if r[2] != 0]
    if fails:
        for name, _, rc, err in fails[:5]:
            print(f"  FAIL {name} (rc={rc}):\n{err.strip()[:500]}", file=sys.stderr)
        fail(f"[{label}] {len(fails)}/{len(all_srcs)} emitted C files failed to compile")

    exe = work_dir / f"{out_name}_{label}{EXE}"
    # Pass relative object names from `obj_dir` so ~450 inputs stay well below
    # Windows' 32 KiB CreateProcess command-line limit.
    objs = [r[1].name for r in results]
    t1 = time.monotonic()
    lr = subprocess.run(
        [str(badc), *objs, *link_flags, "-o", str(exe)],
        cwd=obj_dir,
        capture_output=True,
        text=True,
        errors="replace",
    )
    link_s = time.monotonic() - t1
    if lr.returncode != 0:
        fail(
            f"[{label}] link of emitted C ({out_name}) failed (rc={lr.returncode}):\n"
            f"{lr.stderr.strip()[:1200]}"
        )
    log(
        f"[{label}] badc compiled+linked {len(cfiles)} emitted .c ({out_name}: "
        f"compile {compile_s:.2f}s, link {link_s:.2f}s)"
    )
    return exe


def run_unit_runner(exe: Path, label: str, run_dir: Path) -> int:
    run_dir.mkdir(parents=True, exist_ok=True)
    t0 = time.monotonic()
    r = subprocess.run(
        [str(exe)],
        cwd=run_dir,
        capture_output=True,
        text=True,
        errors="replace",
        timeout=120,
    )
    dt = time.monotonic() - t0
    combined = r.stdout + "\n" + r.stderr
    if r.returncode != 0:
        tail = "\n".join(combined.splitlines()[-40:])
        fail(f"[{label}] C3 unit runner failed (rc={r.returncode}):\n{tail}")
    m = re.search(r"(\d+)\s+tests?\s+run", combined)
    if not m:
        fail(f"[{label}] could not parse test count from runner output:\n{combined[-500:]}")
    count = int(m.group(1))
    if count < 1500:
        fail(f"[{label}] expected >= 1500 C3 unit tests, got {count}")
    log(f"[{label}] C3 unit suite: {count}/{count} tests passed in {dt:.2f}s")
    return count


def run_sample(badc: Path, c3c: Path, work_dir: Path, label: str, opt_flags: list[str]) -> None:
    sample_c3 = work_dir / "smoke_sample.c3"
    sample_c3.write_text(SAMPLE_C3, encoding="utf-8")
    emit_dir = work_dir / f"sample_emit_{label}"
    cfiles = emit_c_files(c3c, f"{label}/sample", emit_dir, [str(sample_c3)], testing=False)
    exe = compile_and_link_emitted(badc, cfiles, work_dir, label, opt_flags, "sample")
    r = subprocess.run([str(exe)], capture_output=True, text=True, errors="replace", timeout=30)
    out = r.stdout.strip()
    if r.returncode != 0 or out != SAMPLE_EXPECTED:
        fail(
            f"[{label}] sample failed (rc={r.returncode}): "
            f"expected {SAMPLE_EXPECTED!r}, got {out!r} stderr={r.stderr!r}"
        )
    log(f"[{label}] sample C3 program passed: {out}")


def main() -> int:
    badc = resolve_badc()
    upstream_sha = ensure_source()
    short_sha = upstream_sha[:8]
    log(f"target={host_target()} badc={badc} c3c={short_sha}")

    lanes = [
        ("O0", ["-O0"]),
        ("O", ["-O", "--verify-ssa"]),
    ]

    with tempfile.TemporaryDirectory(prefix="badc-c3-smoke-") as tmp:
        work = Path(tmp)
        gen_dir = work / "gen"
        generate_headers(gen_dir, upstream_sha)

        unit_c3 = collect_nonet_unit_sources()
        runner_c3 = work / "test_runner_entry.c3"
        runner_c3.write_text(TEST_RUNNER_C3, encoding="utf-8")
        unit_c3_with_entry = [*unit_c3, str(runner_c3)]
        emit_dirs: dict[str, Path] = {}
        unit_counts: dict[str, int] = {}

        for label, opt_flags in lanes:
            c3c = build_c3c(badc, gen_dir, work, label, opt_flags)
            check_version_and_utest(c3c, label, short_sha)

            # Emit into a shared path so `#line` directives match byte-for-byte
            # across lanes, then move the directory aside for parity checking.
            shared_emit_dir = work / "unit_emit"
            if shared_emit_dir.exists():
                shutil.rmtree(shared_emit_dir)
            emit_c_files(
                c3c,
                f"{label}/unit",
                shared_emit_dir,
                unit_c3_with_entry,
                testing=True,
                cwd=SRC / "test" / "unit",
            )
            emit_dir = work / f"unit_emit_{label}"
            shared_emit_dir.rename(emit_dir)
            cfiles = sorted(emit_dir.rglob("*.c"))
            emit_dirs[label] = emit_dir

            runner_main = work / f"runner_main_{label}.c"
            runner_main.write_text(TEST_RUNNER_MAIN_C, encoding="utf-8")
            runner = compile_and_link_emitted(
                badc, [*cfiles, runner_main], work, label, opt_flags, "unit"
            )
            unit_counts[label] = run_unit_runner(runner, label, work / f"run_{label}")

            run_sample(badc, c3c, work, label, opt_flags)

        check_emit_parity(emit_dirs["O0"], emit_dirs["O"])
        if unit_counts["O0"] != unit_counts["O"]:
            fail(f"unit test count mismatch: -O0 ran {unit_counts['O0']}, -O ran {unit_counts['O']}")

    log(f"ALL PASS (O0 and O --verify-ssa, {unit_counts['O']} C3 unit tests per lane)")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())
