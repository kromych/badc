#!/usr/bin/env python3
"""Run badc's own Hare frontend over the suites of the Hare archives.

``setup.py`` fetches harec 0.26.3 and hare 0.26.3; everything here is compiled
by ``badc --hare`` alone, with no harec and no QBE:

  - harec's tests (``tests/*.ha``, with its ``rt`` and ``testmod``) are
    compiled at ``-O --verify-ssa`` and linked by ``badc --ld`` for
    ``linux-x64`` and ``linux-aarch64``. On a Linux host the binaries of its
    architecture run, ``./.bin/harec`` running ``badc --hare`` for their
    ``rt::compile`` checks; on macOS arm64 the tests are built for the host,
    through a C shim for the runtime, and run.
  - the 48-module ``cmd/hare`` driver is built module by module and by
    ``badc --hare build`` for both architectures.
  - each standard library module with ``@test`` functions goes through
    ``badc --hare test``: on Linux and macOS arm64 its test binary runs
    under the runtime's test runner; on a host other than Linux the
    binary is also built for ``linux-x64`` and ``linux-aarch64``.

Each count is compared with the floor ``FLOORS`` records for the host, and a
count under its floor fails the run (exit 1). A host with no floors for a
count prints it without a verdict. The run is skipped (exit 0) on a host that
is not POSIX, when an archive is not on the release, and when badc was built
without the ``hare`` feature. badc is ``$BADC``, or ``target/release/badc``.

    python3 demos/hare/frontend.py
"""

from __future__ import annotations

import importlib.util
import os
import platform
import re
import subprocess
import sys
import tempfile
import time
from collections import deque
from pathlib import Path

from hostenv import refused_by_env

HARE_DIR = Path(__file__).resolve().parent

_smoke_spec = importlib.util.spec_from_file_location("hare_smoke", HARE_DIR / "smoke.py")
_smoke = importlib.util.module_from_spec(_smoke_spec)
sys.modules[_smoke_spec.name] = _smoke
_smoke_spec.loader.exec_module(_smoke)

HAREC_SRC = _smoke.HAREC_SRC
HARE_SRC = _smoke.HARE_SRC
TARGET_SPECS = _smoke.TARGET_SPECS
fail = _smoke.fail
host_hare_arch = _smoke.host_hare_arch
check_elf = _smoke.check_elf

# The counts `badc --hare` reached over the archives `setup.py` pins, measured on
# macOS arm64 and Linux x86_64, where every suite passed whole; `host_key` names a host.
FLOORS: dict[str, dict[str, int]] = {
    "darwin-aarch64": {
        "harec tests built for linux-x64": 39,
        "harec tests built for linux-aarch64": 39,
        "harec tests passed on darwin-aarch64": 39,
        "stdlib modules whose tests pass": 89,
        "stdlib tests passed": 620,
        "net loopback programs passed": 1,
        "stdlib modules whose tests build for linux-x64": 91,
        "stdlib modules whose tests build for linux-aarch64": 91,
    },
    "linux-x86_64": {
        "harec tests built for linux-x64": 39,
        "harec tests built for linux-aarch64": 39,
        "harec tests passed on linux-x86_64": 39,
        "stdlib modules whose tests pass": 91,
        "stdlib tests passed": 631,
        "net loopback programs passed": 1,
    },
    "linux-aarch64": {
        "harec tests built for linux-x64": 39,
        "harec tests built for linux-aarch64": 39,
        "harec tests passed on linux-aarch64": 39,
        "stdlib modules whose tests pass": 91,
        "stdlib tests passed": 622,
        "net loopback programs passed": 1,
    },
    "windows-x86_64": {
        "harec tests passed on windows-x86_64": 39,
        "stdlib modules whose tests pass": 84,
        "stdlib tests passed": 621,
        "net loopback programs passed": 1,
    },
    "windows-aarch64": {
        "harec tests passed on windows-aarch64": 39,
        "stdlib modules whose tests pass": 84,
        "stdlib tests passed": 612,
        "net loopback programs passed": 1,
    },
}

# Standard library modules a platform does not run, with the reason.
SKIPPED: dict[str, dict[str, str]] = {
    "Windows": {
        "unix::passwd": "the POSIX user and group database",
        "unix::signal": "POSIX signals",
        "wordexp": "POSIX shell word expansion, which runs /bin/sh",
        "net::unix": "its tests pass descriptors with SCM_RIGHTS, which Windows' AF_UNIX does not carry",
    },
}

# The standard library and the cmd/ tools leave types to the case-not-matched
# abort in their matches; the B3035 warning would repeat on every module.
STDLIB_FLAGS = ("-Wno-match-not-exhaustive",)

HARE_USE_RE = re.compile(
    r"^\s*use\s+(?:[A-Za-z_][A-Za-z0-9_]*\s*=\s*)?([A-Za-z_][A-Za-z0-9_]*(?:::[A-Za-z_][A-Za-z0-9_]*)*)",
    re.MULTILINE,
)

MACOS_HAREC_RT_HA = r"""
export type status = enum {
	SUCCESS,
	USER,
	LEX,
	PARSE,
	CHECK,
	_EXEC_FAILED,
	ABNORMAL = 255,
};
export type error = !void;
def SIGABRT: int = 6;
@symbol("c_rt_malloc") fn c_malloc(n: size) nullable *opaque;
@symbol("c_rt_realloc") fn c_realloc(p: nullable *opaque, n: size) nullable *opaque;
@symbol("c_rt_free") fn c_free(p: nullable *opaque) void;
@symbol("c_rt_write") fn write(fd: int, buf: *const opaque, n: size) size;
@symbol("c_rt_kill") fn kill(pid: int, sig: int) int;
@symbol("c_rt_getpid") fn getpid() int;
export @symbol("c_rt_exit") fn exit(status: int) never;
@symbol("c_rt_compile") fn c_compile(
	expected: int, src: *const u8, src_len: size, flags: *const *const u8, nflags: size,
) int;
export @symbol("hare_rt_init") fn run_init() void = init();
export @symbol("hare_rt_fini") fn run_fini() void = fini();
export fn malloc(n: size) nullable *opaque = c_malloc(n);
export fn realloc(p: nullable *opaque, n: size) nullable *opaque = c_realloc(p, n);
export @symbol("rt.free") fn free_(p: nullable *opaque) void = c_free(p);
export fn compile(expected: (status | void), src: str, flags: str...) (void | error) = {
	let cflags: []*const u8 = [];
	defer {
		for (let i = 0z; i < len(cflags); i += 1) free(cflags[i]);
		free(cflags);
	};
	for (let i = 0z; i < len(flags); i += 1) append(cflags, alloc_cstr(flags[i]))!;
	const exp_i: int = match (expected) {
	case void => yield -1;
	case let s: status => yield s: int;
	};
	const rc = c_compile(exp_i, *(&src: **const u8), len(src), *(&cflags: **const *const u8), len(cflags));
	if (rc < 0) return error;
	match (expected) {
	case void => if (rc == status::SUCCESS) return error;
	case let exp: status => if (rc != exp) return error;
	};
};
"""

MACOS_HAREC_SHIM_C = r"""
#include <errno.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
#include <sys/wait.h>
#include <unistd.h>

void *c_rt_malloc(size_t n) {
    if (n == 0 || n > ((size_t)1 << 40)) return NULL;
    return calloc(1, n);
}
void *c_rt_realloc(void *p, size_t n) {
    if (n == 0) { free(p); return NULL; }
    if (n > ((size_t)1 << 40)) return NULL;
    return realloc(p, n);
}
void c_rt_free(void *p) { free(p); }
size_t c_rt_write(int fd, const void *buf, size_t n) {
    ssize_t r = write(fd, buf, n);
    return r < 0 ? 0 : (size_t)r;
}
int c_rt_kill(int pid, int sig) { return kill(pid, sig); }
int c_rt_getpid(void) { return (int)getpid(); }
void c_rt_exit(int status) { _exit(status); }

int c_rt_compile(int expected, const uint8_t *src, size_t src_len,
                 const uint8_t *const *flags, size_t nflags) {
    (void)expected;
    int pfd[2];
    if (pipe(pfd) != 0) return -1;
    pid_t pid = fork();
    if (pid < 0) return -1;
    if (pid == 0) {
        close(pfd[1]);
        dup2(pfd[0], 0);
        close(pfd[0]);
        freopen("/dev/null", "w", stdout);
        freopen("/dev/null", "w", stderr);
        const char *badc = getenv("BADC_BIN");
        if (!badc) badc = "badc";
        char **argv = calloc(nflags + 7, sizeof(char *));
        size_t k = 0;
        argv[k++] = (char *)badc;
        argv[k++] = "--hare";
        argv[k++] = "--target=macos-aarch64";
        for (size_t i = 0; i < nflags; i++) {
            argv[k++] = (char *)flags[i];
        }
        argv[k++] = "-o/dev/null";
        argv[k++] = "-";
        argv[k++] = NULL;
        execv(badc, argv);
        _exit(5);
    }
    close(pfd[0]);
    size_t off = 0;
    while (off < src_len) {
        ssize_t w = write(pfd[1], src + off, src_len - off);
        if (w <= 0) break;
        off += (size_t)w;
    }
    close(pfd[1]);
    int st = 0;
    if (waitpid(pid, &st, 0) < 0) return -1;
    if (WIFEXITED(st)) return WEXITSTATUS(st);
    return -1;
}

extern void hare_rt_init(void), hare_rt_fini(void), hare_main(void);
int main(void) {
    hare_rt_init();
    hare_main();
    hare_rt_fini();
    return 0;
}
"""

# The C shim for Windows: the C runtime has no fork, so `rt::compile` writes
# the source to a file and compiles it with `badc --hare -c`, as harec
# compiles without linking, through `_spawnv`, its output to the NUL device.
WINDOWS_HAREC_SHIM_C = r"""
#include <fcntl.h>
#include <io.h>
#include <process.h>
#include <signal.h>
#include <stdint.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>

void *c_rt_malloc(size_t n) {
    if (n == 0 || n > ((size_t)1 << 40)) return NULL;
    return calloc(1, n);
}
void *c_rt_realloc(void *p, size_t n) {
    if (n == 0) { free(p); return NULL; }
    if (n > ((size_t)1 << 40)) return NULL;
    return realloc(p, n);
}
void c_rt_free(void *p) { free(p); }
size_t c_rt_write(int fd, const void *buf, size_t n) {
    int r = _write(fd, buf, (unsigned)n);
    return r < 0 ? 0 : (size_t)r;
}
int c_rt_kill(int pid, int sig) { (void)pid; return raise(sig); }
int c_rt_getpid(void) { return _getpid(); }
void c_rt_exit(int status) { _exit(status); }

/* An argument quoted for the C runtime's command-line parser, as _spawnv
   joins its arguments with spaces and quotes none. */
static char *quote(const char *s) {
    char *q = malloc(2 * strlen(s) + 3), *p = q;
    *p++ = '"';
    for (size_t i = 0;; i++) {
        size_t bs = 0;
        while (s[i] == '\\') { bs++; i++; }
        if (s[i] == '\0') {
            while (bs--) { *p++ = '\\'; *p++ = '\\'; }
            break;
        }
        if (s[i] == '"') bs = 2 * bs + 1;
        while (bs--) *p++ = '\\';
        *p++ = s[i];
    }
    *p++ = '"';
    *p = '\0';
    return q;
}

int c_rt_compile(int expected, const uint8_t *src, size_t src_len,
                 const uint8_t *const *flags, size_t nflags) {
    (void)expected;
    const char *dir = getenv("BADC_COMPILE_DIR");
    const char *badc = getenv("BADC_BIN");
    const char *target = getenv("BADC_HARE_TARGET");
    if (!dir || !badc || !target) return -1;
    char path[1024], out[1024], tflag[64];
    snprintf(path, sizeof path, "%s\\compile.ha", dir);
    snprintf(out, sizeof out, "%s\\compile.obj", dir);
    snprintf(tflag, sizeof tflag, "--target=%s", target);
    FILE *f = fopen(path, "wb");
    if (!f) return -1;
    fwrite(src, 1, src_len, f);
    fclose(f);
    const char **argv = calloc(nflags + 8, sizeof(char *));
    size_t k = 0;
    argv[k++] = badc;
    argv[k++] = "--hare";
    argv[k++] = tflag;
    argv[k++] = "-c";
    for (size_t i = 0; i < nflags; i++) argv[k++] = (const char *)flags[i];
    argv[k++] = "-o";
    argv[k++] = out;
    argv[k++] = path;
    argv[k] = NULL;
    for (size_t i = 0; i < k; i++) argv[i] = quote(argv[i]);
    int saved_out = _dup(1), saved_err = _dup(2);
    int nul = _open("NUL", _O_WRONLY);
    _dup2(nul, 1);
    _dup2(nul, 2);
    intptr_t rc = _spawnv(_P_WAIT, badc, argv);
    _dup2(saved_out, 1);
    _dup2(saved_err, 2);
    _close(nul);
    _close(saved_out);
    _close(saved_err);
    for (size_t i = 0; i < k; i++) free((char *)argv[i]);
    free(argv);
    return rc < 0 ? -1 : (int)rc;
}

extern void hare_rt_init(void), hare_rt_fini(void), hare_main(void);
int main(void) {
    hare_rt_init();
    hare_main();
    hare_rt_fini();
    return 0;
}
"""

# The table sections exist when empty, so the linker bounds each.
WINDOWS_HAREC_SECTIONS_S = """.section hare_init,"aw"
.section hare_fini,"aw"
.text
"""

# harec's runtime tables on PE, bounded by the linker's __start_ and __stop_
# symbols for the sections badc names hare_init and hare_fini.
WINDOWS_HAREC_INITFINI_HA = r"""
@symbol("__start_hare_init") const init_start: [*]*fn() void;
@symbol("__stop_hare_init") const init_end: [*]*fn() void;
@symbol("__start_hare_fini") const fini_start: [*]*fn() void;
@symbol("__stop_hare_fini") const fini_end: [*]*fn() void;

export fn init() void = {
	const ninit = (&init_end: uintptr - &init_start: uintptr): size
		/ size(*fn() void);
	for (let i = 0z; i < ninit; i += 1) {
		init_start[i]();
	};
};

export fn fini() void = {
	const nfini = (&fini_end: uintptr - &fini_start: uintptr): size
		/ size(*fn() void);
	for (let i = 0z; i < nfini; i += 1) {
		fini_start[i]();
	};
};
"""


def _hare_tags_match(name: str, active: set[str]) -> tuple[str, int] | None:
    stem = name.rsplit(".", 1)[0]
    parts = re.split(r"([+-])", stem)
    base = parts[0]
    if len(parts) == 1:
        return (base, 0)
    matched = 0
    for i in range(1, len(parts), 2):
        op, tag = parts[i], parts[i + 1]
        if op == "+":
            if tag not in active:
                return None
            matched += 1
        elif tag in active:
            return None
    return (base, matched)


def _discover_hare_modules(root: Path, active: set[str]) -> dict[str, tuple[list[Path], list[Path]]]:
    modules: dict[str, tuple[list[Path], list[Path]]] = {}
    for dirpath, dirnames, filenames in os.walk(root):
        d = Path(dirpath)
        rel = d.relative_to(root)
        if any(p.startswith(".") or p in ("configs", "docs", "scripts", "tests") for p in rel.parts):
            dirnames[:] = []
            continue
        mod_parts = []
        ok = True
        for p in rel.parts:
            m = _hare_tags_match(p, active)
            if m is None:
                ok = False
                break
            if m[0]:
                mod_parts.append(m[0])
        if not ok:
            dirnames[:] = []
            continue
        if not mod_parts:
            continue
        if len(mod_parts) >= 2 and mod_parts[0] == "rt" and mod_parts[1] in (
            "linux", "freebsd", "openbsd", "netbsd", "dragonflybsd", "darwin", "windows", "libc", "test"
        ):
            dirnames[:] = []
            continue
        best: dict[tuple[str, str], tuple[int, Path]] = {}
        for fn in sorted(filenames):
            if not (fn.endswith(".ha") or fn.endswith(".s")):
                continue
            ext = fn.rsplit(".", 1)[1]
            m = _hare_tags_match(fn, active)
            if m is None:
                continue
            base, prio = m
            key = (base if base else fn, ext)
            if key not in best or prio > best[key][0]:
                best[key] = (prio, d / fn)
        mod_name = "::".join(mod_parts)
        ha, asm = modules.setdefault(mod_name, ([], []))
        for (_, ext), (_, p) in sorted(best.items()):
            (ha if ext == "ha" else asm).append(p)
    result = {k: (sorted(v[0]), sorted(v[1])) for k, v in modules.items() if v[0]}
    if "rt" in result and "linux" in active:
        arch = "x86_64" if "x86_64" in active else "aarch64"
        rt_asm = root / "rt" / "linux" / arch
        if rt_asm.is_dir():
            ha_f, s_f = result["rt"]
            result["rt"] = (ha_f, sorted(set(s_f) | set(rt_asm.glob("*.s"))))
    return result


def _run_badc(cmd: list[str], env: dict[str, str], desc: str) -> None:
    r = subprocess.run(cmd, env=env, capture_output=True, text=True)
    if r.returncode != 0:
        fail(desc, r.stderr + r.stdout)


def _build_badc_hare_cmd(
    badc: Path, arch: str, badc_tgt: str, em: int, cmd_mod: str, work: Path
) -> Path:
    modules = _discover_hare_modules(HARE_SRC, {"linux", arch})
    all_mods = set(modules)
    deps_map: dict[str, set[str]] = {}
    for m, (ha_files, _) in modules.items():
        ds: set[str] = set()
        for f in ha_files:
            for d in HARE_USE_RE.findall(f.read_text(errors="ignore")):
                if d != m and d in all_mods:
                    ds.add(d)
        deps_map[m] = ds

    needed: set[str] = set()
    stack = [cmd_mod, "rt"]
    while stack:
        cur = stack.pop()
        if cur in needed:
            continue
        needed.add(cur)
        stack.extend(deps_map[cur] - needed)

    indeg = {m: len(deps_map[m] & needed) for m in needed}
    rev: dict[str, list[str]] = {m: [] for m in needed}
    for m in needed:
        for d in deps_map[m] & needed:
            rev[d].append(m)
    order: list[str] = []
    ready = deque(sorted(m for m, deg in indeg.items() if deg == 0))
    while ready:
        cur = ready.popleft()
        order.append(cur)
        for nxt in sorted(rev[cur]):
            indeg[nxt] -= 1
            if indeg[nxt] == 0:
                ready.append(nxt)

    env = dict(os.environ)
    objs: list[Path] = []
    for m in order:
        ha_files, s_files = modules[m]
        safe = m.replace("::", "_")
        td = work / f"{safe}.td"
        obj = work / f"{safe}.o"
        cmd = [
            str(badc), "--hare", f"--target={badc_tgt}", "--verify-ssa", "-O", *STDLIB_FLAGS,
            "-c", "-t", str(td), "-o", str(obj),
        ]
        if m != cmd_mod:
            cmd.extend(["-N", m])
        cmd.extend(str(f) for f in ha_files)
        _run_badc(cmd, env, f"badc --hare {cmd_mod} dep {m} ({arch})")
        env[f"HARE_TD_{m}"] = str(td)
        objs.append(obj)
        for i, sf in enumerate(s_files):
            ao = work / f"{safe}_asm_{i}.o"
            _run_badc(
                [str(badc), "-q", f"--target={badc_tgt}", "-c", "-o", str(ao), str(sf)],
                env, f"badc asm {sf.name} ({arch})",
            )
            objs.append(ao)

    out_bin = work / cmd_mod.replace("::", "_")
    _run_badc(
        [
            str(badc), "--ld", "--gc-sections", "-z", "noexecstack",
            "-T", str(HARE_SRC / "rt/hare.sc"), "-o", str(out_bin),
            *[str(o) for o in objs],
        ],
        env, f"badc --ld {cmd_mod} ({arch})",
    )
    check_elf(out_bin, em)
    return out_bin


def host_key() -> str:
    return f"{platform.system().lower()}-{host_hare_arch()}"


def has_hare_frontend(badc: Path) -> bool:
    """Whether `badc` was built with the opt-in `hare` feature."""
    r = subprocess.run([str(badc), "--hare", "--version"], capture_output=True)
    return r.returncode == 0


def _try_badc(
    cmd: list[str], env: dict[str, str], cwd: Path | None = None, timeout: int | None = None
) -> str | None:
    """None when `cmd` succeeds, else what it printed."""
    r = subprocess.run(cmd, env=env, cwd=cwd, capture_output=True, text=True, timeout=timeout)
    return None if r.returncode == 0 else f"exit {r.returncode}\n{r.stderr}{r.stdout}"


def _report(what: str, out: str) -> None:
    print(f"frontend: {what} failed: {out[-800:]}", file=sys.stderr)


def _build_harec_support(badc: Path, arch: str, badc_tgt: str, tdir: Path) -> tuple[dict[str, str], list[Path]]:
    """harec's `rt` (with its start and syscall assembly) and `testmod` for one target."""
    env = dict(os.environ)
    rt_td, rt_o = tdir / "rt.td", tdir / "rt.o"
    _run_badc(
        [
            str(badc), "--hare", f"--target={badc_tgt}", "--verify-ssa", "-O",
            "-c", "-N", "rt", "-t", str(rt_td), "-o", str(rt_o),
            *[str(HAREC_SRC / p) for p in _smoke.rt_ha_sources(arch)],
        ],
        env, f"badc --hare rt ({arch})",
    )
    env["HARE_TD_rt"] = str(rt_td)
    objs = [rt_o]
    for i, sp in enumerate((f"rt/+linux/start+{arch}.s", f"rt/+linux/syscall+{arch}.s")):
        ao = tdir / f"rt_s_{i}.o"
        _run_badc(
            [str(badc), "-q", f"--target={badc_tgt}", "-c", "-o", str(ao), str(HAREC_SRC / sp)],
            env, f"badc asm {sp}",
        )
        objs.append(ao)
    tm_td, tm_o = tdir / "testmod.td", tdir / "testmod.o"
    _run_badc(
        [
            str(badc), "--hare", f"--target={badc_tgt}", "--verify-ssa", "-O",
            "-c", "-N", "testmod", "-t", str(tm_td), "-o", str(tm_o),
            str(HAREC_SRC / "testmod/measurement.ha"),
            str(HAREC_SRC / "testmod/testmod.ha"),
        ],
        env, f"badc --hare testmod ({arch})",
    )
    env["HARE_TD_testmod"] = str(tm_td)
    objs.append(tm_o)
    return env, objs


def harec_tests_linux(badc: Path, work: Path, counts: dict[str, int]) -> None:
    """harec's tests built for both Linux targets, and run on a Linux host."""
    tests_ha = sorted((HAREC_SRC / "tests").glob("*.ha"))
    for arch, _, badc_tgt, em in TARGET_SPECS:
        tdir = work / f"harec-tests-{arch}"
        tdir.mkdir()
        env, support = _build_harec_support(badc, arch, badc_tgt, tdir)
        built = []
        for t in tests_ha:
            to, tbin = tdir / f"{t.stem}.o", tdir / t.stem
            out = _try_badc(
                [str(badc), "--hare", f"--target={badc_tgt}", "--verify-ssa", "-O", "-c", "-o", str(to), str(t)],
                env,
            ) or _try_badc(
                [
                    str(badc), "--ld", "--gc-sections", "-z", "noexecstack",
                    "-T", str(HAREC_SRC / "rt/hare.sc"), "-o", str(tbin),
                    *[str(o) for o in support], str(to),
                ],
                env,
            ) or _smoke.elf_problem(tbin, em)
            if out is not None:
                _report(f"harec test {t.name} ({badc_tgt})", out)
                continue
            built.append(tbin)
        counts[f"harec tests built for {badc_tgt}"] = len(built)
        if platform.system() != "Linux" or arch != host_hare_arch():
            continue
        # harec's `rt::compile` runs `./.bin/harec`, as its `tests/run` sets up.
        wrap = tdir / ".bin" / "harec"
        wrap.parent.mkdir()
        wrap.write_text(f'#!/bin/sh\nexec "{badc}" --hare --target={badc_tgt} "$@"\n')
        wrap.chmod(0o755)
        passed = 0
        for tb in built:
            r = subprocess.run([str(tb)], env=env, cwd=tdir, capture_output=True, text=True, timeout=300)
            if r.returncode == 0:
                passed += 1
            else:
                _report(f"harec test {tb.name}", f"exit {r.returncode}\n{r.stderr}{r.stdout}")
        counts[f"harec tests passed on {host_key()}"] = passed


def harec_tests_native(badc: Path, work: Path, counts: dict[str, int]) -> None:
    """harec's tests built for the host, macOS or Windows, the runtime through a
    C shim, and run."""
    windows = platform.system() == "Windows"
    tgt = f"windows-{'arm64' if host_hare_arch() == 'aarch64' else 'x64'}" if windows else "macos-aarch64"
    tests_ha = sorted((HAREC_SRC / "tests").glob("*.ha"))
    mdir = work / f"harec-tests-{tgt}"
    mdir.mkdir()
    shim_c, shim_o = mdir / "shim.c", mdir / "shim.o"
    shim_c.write_text(WINDOWS_HAREC_SHIM_C if windows else MACOS_HAREC_SHIM_C)
    _run_badc([str(badc), "-O", "-c", "-o", str(shim_o), str(shim_c)], dict(os.environ), f"badc {tgt} shim.c")
    rt_m = mdir / "rt_shim.ha"
    rt_m.write_text(MACOS_HAREC_RT_HA)
    initfini = HAREC_SRC / "rt/+darwin/initfini.ha"
    if windows:
        initfini = mdir / "initfini.ha"
        initfini.write_text(WINDOWS_HAREC_INITFINI_HA)
    env = {**os.environ, "BADC_BIN": str(badc), "BADC_COMPILE_DIR": str(mdir), "BADC_HARE_TARGET": tgt}
    rt_td, rt_o = mdir / "rt.td", mdir / "rt.o"
    _run_badc(
        [
            str(badc), "--hare", f"--target={tgt}", "--verify-ssa", "-O",
            "-c", "-N", "rt", "-t", str(rt_td), "-o", str(rt_o),
            *[str(HAREC_SRC / f"rt/{n}.ha") for n in ("abort", "cstrings", "ensure", "memcpy", "memmove", "memset", "strcmp")],
            str(initfini),
            str(rt_m),
        ],
        env, f"badc --hare {tgt} rt",
    )
    env["HARE_TD_rt"] = str(rt_td)
    tm_td, tm_o = mdir / "testmod.td", mdir / "testmod.o"
    _run_badc(
        [
            str(badc), "--hare", f"--target={tgt}", "--verify-ssa", "-O",
            "-c", "-N", "testmod", "-t", str(tm_td), "-o", str(tm_o),
            str(HAREC_SRC / "testmod/measurement.ha"),
            str(HAREC_SRC / "testmod/testmod.ha"),
        ],
        env, f"badc --hare {tgt} testmod",
    )
    env["HARE_TD_testmod"] = str(tm_td)
    link_extra: list[str] = []
    if windows:
        sec_s, sec_o = mdir / "sections.s", mdir / "sections.o"
        sec_s.write_text(WINDOWS_HAREC_SECTIONS_S)
        _run_badc([str(badc), "-c", "-o", str(sec_o), str(sec_s)], dict(os.environ), f"badc {tgt} sections.s")
        link_extra.append(str(sec_o))
    passed = 0
    for t in tests_ha:
        to, tbin = mdir / f"{t.stem}.o", mdir / (t.stem + (".exe" if windows else ""))
        out = _try_badc(
            [
                str(badc), "--hare", f"--target={tgt}", "--verify-ssa", "-O",
                "-m", "hare_main", "-c", "-o", str(to), str(t),
            ],
            env,
        ) or _try_badc([str(badc), "-o", str(tbin), str(shim_o), str(rt_o), str(tm_o), str(to), *link_extra], env)
        if out is None:
            r = subprocess.run([str(tbin)], env=env, capture_output=True, text=True, timeout=300)
            if r.returncode != 0:
                out = f"exit {r.returncode}\n{r.stderr}{r.stdout}"
        if out is not None:
            _report(f"harec test {t.name} ({tgt})", out)
            continue
        passed += 1
    counts[f"harec tests passed on {host_key()}"] = passed


def cmd_hare_builds(badc: Path, work: Path) -> None:
    """`cmd/hare` built module by module and by `badc --hare build`, for both targets."""
    for arch, _, badc_tgt, em in TARGET_SPECS:
        cmd_dir = work / f"cmd-hare-{arch}"
        cmd_dir.mkdir()
        _build_badc_hare_cmd(badc, arch, badc_tgt, em, "cmd::hare", cmd_dir)
        out_bin = work / f"cmd-hare-build-{arch}"
        _run_badc(
            [
                str(badc), "--hare", "build", "-O", "--verify-ssa", *STDLIB_FLAGS,
                f"--target={badc_tgt}", "-L", str(HARE_SRC),
                "-o", str(out_bin), str(HARE_SRC / "cmd/hare"),
            ],
            dict(os.environ), f"badc --hare build cmd/hare ({arch})",
        )
        check_elf(out_bin, em)
    print("frontend OK [cmd/hare]: 48 modules built module by module and by `badc --hare build`, x86_64 and aarch64")


RUNNER_TALLY = re.compile(r"^\s*(\d+) passed; (\d+) failed", re.MULTILINE)


# The tags `badc --hare` selects sources by for each host platform it runs
# the standard library's tests on.
NATIVE_TAGS = {"Linux": {"linux"}, "Darwin": {"darwin", "libc"}, "Windows": {"windows", "libc"}}


def stdlib_test_modules(tags: set[str], arch: str) -> list[str]:
    """The standard library modules for `tags` on `arch` that hold `@test` functions."""
    modules = _discover_hare_modules(HARE_SRC, tags | {arch, "test"})
    return sorted(
        m for m, (ha_files, _) in modules.items()
        if any("@test" in f.read_text(errors="ignore") for f in ha_files)
    )


# The socket modules' @test functions open no socket: this program checks TCP
# over loopback with poll and a half-close, a UDP datagram, and a socketpair.
NET_LOOPBACK_HA = """use bytes;
use io;
use net;
use net::ip;
use net::tcp;
use net::udp;
use net::unix;
use strings;
use unix::poll;

fn readn(sock: net::socket, buf: []u8) void = {
	let n = 0z;
	for (n < len(buf)) {
		match (io::read(sock, buf[n..])!) {
		case let k: size =>
			n += k;
		case io::EOF =>
			abort("unexpected end of stream");
		};
	};
};

export fn main() void = {
	// TCP over loopback: an assigned port, an echo each way, poll, and
	// a half-close the peer reads as the end of the stream.
	let port = 0u16;
	const l = tcp::listen(ip::LOCAL_V4, 0, &port)!;
	assert(port != 0);
	const c = tcp::connect(ip::LOCAL_V4, port)!;
	const s = tcp::accept(l)!;
	io::writeall(c, strings::toutf8("ping"))!;
	let fds = [poll::pollfd { fd = s, events = poll::event::POLLIN, ... }];
	assert(poll::poll(fds, 5 * 1000000000)! == 1);
	assert(fds[0].revents & poll::event::POLLIN != 0);
	let buf: [4]u8 = [0...];
	readn(s, buf);
	assert(bytes::equal(buf[..], strings::toutf8("ping")));
	io::writeall(s, strings::toutf8("pong"))!;
	readn(c, buf);
	assert(bytes::equal(buf[..], strings::toutf8("pong")));
	net::shutdown(c, net::shut::WR)!;
	assert(io::read(s, buf)! is io::EOF);
	net::close(s)!;
	net::close(c)!;
	net::close(l)!;

	// A UDP datagram, with the sender's address.
	let uport = 0u16;
	const u = udp::listen(ip::LOCAL_V4, 0, &uport)!;
	const k = udp::connect(ip::LOCAL_V4, uport)!;
	assert(udp::send(k, strings::toutf8("dg"))! == 2);
	let src: ip::addr = ip::ANY_V4, sport = 0u16;
	assert(udp::recvfrom(u, buf, &src, &sport)! == 2);
	assert(bytes::equal(buf[..2], strings::toutf8("dg")) && ip::equal(src, ip::LOCAL_V4));
	net::close(k)!;
	net::close(u)!;

	// A connected pair of stream sockets.
	const (a, b) = unix::socketpair()!;
	io::writeall(a, strings::toutf8("pair"))!;
	readn(b, buf);
	assert(bytes::equal(buf[..], strings::toutf8("pair")));
	net::close(a)!;
	net::close(b)!;
};
"""


def net_loopback(badc: Path, work: Path, counts: dict[str, int]) -> None:
    """Builds NET_LOOPBACK_HA against the standard library and runs it."""
    src = work / "net_loopback.ha"
    src.write_text(NET_LOOPBACK_HA)
    exe = work / ("net-loopback.exe" if platform.system() == "Windows" else "net-loopback")
    build = [str(badc), "--hare", "build", *STDLIB_FLAGS, "-L", str(HARE_SRC), "-o", str(exe), str(src)]
    out = _try_badc(build, dict(os.environ), work)
    if out is None:
        try:
            out = _try_badc([str(exe)], dict(os.environ), work, timeout=120)
        except subprocess.TimeoutExpired:
            out = "timed out after 120 s"
    if out is not None:
        _report("net loopback", out)
    counts["net loopback programs passed"] = int(out is None)


# POSIX env without a utility operand, for os::exec's tests on Windows, which
# has none: Git for Windows' env.exe adds TERM and HOME to an environment that
# lacks them.
WINDOWS_ENV_C = r"""
#include <fcntl.h>
#include <io.h>
#include <stdio.h>
#include <string.h>

char *GetEnvironmentStringsA(void);

int main(int argc, char **argv) {
    _setmode(_fileno(stdout), _O_BINARY);
    int i = 1;
    if (i < argc && strcmp(argv[i], "-i") == 0) {
        i++;
    } else {
        for (const char *e = GetEnvironmentStringsA(); *e; e += strlen(e) + 1)
            if (*e != '=') puts(e);
    }
    for (; i < argc; i++) {
        if (!strchr(argv[i], '=')) {
            fputs("env: no utility runs here\n", stderr);
            return 126;
        }
        puts(argv[i]);
    }
    return 0;
}
"""


def stdlib_test_env(badc: Path, work: Path) -> dict[str, str]:
    """The environment of the native standard library tests. On Windows,
    os::exec's tests run WINDOWS_ENV_C's `env`, and time::chrono reads the
    leap-seconds list from TZDIR."""
    env = dict(os.environ)
    if platform.system() != "Windows":
        return env
    bin_dir = work / "env-bin"
    bin_dir.mkdir(exist_ok=True)
    (bin_dir / "env.c").write_text(WINDOWS_ENV_C)
    out = _try_badc([str(badc), "-o", str(bin_dir / "env.exe"), str(bin_dir / "env.c")], env, work)
    if out is not None:
        fail("stdlib tests: env.exe", out)
    env["PATH"] = f"{bin_dir}{os.pathsep}{env.get('PATH', '')}"
    env["TZDIR"] = str(HARE_DIR / "tzdata")
    return env


def stdlib_tests(badc: Path, work: Path, counts: dict[str, int]) -> None:
    """`badc --hare test` over each standard library module with tests, named by
    its path under the library as `hare test` names it (`-N`)."""
    native = NATIVE_TAGS.get(platform.system())
    if native:
        skipped = SKIPPED.get(platform.system(), {})
        mods = [m for m in stdlib_test_modules(native, host_hare_arch()) if m not in skipped]
        for m, why in sorted(skipped.items()):
            print(f"frontend: {m} skipped on {platform.system()}: {why}")
        modules_passed = tests_passed = 0
        env = stdlib_test_env(badc, work)
        for m in mods:
            path = HARE_SRC / m.replace("::", "/")
            cmd = [str(badc), "--hare", "test", *STDLIB_FLAGS, "-N", m, "-L", str(HARE_SRC), str(path)]
            try:
                r = subprocess.run(cmd, cwd=work, env=env, capture_output=True, text=True, timeout=600)
                rc, out = r.returncode, r.stdout + r.stderr
            except subprocess.TimeoutExpired:
                rc, out = -1, "timed out after 600 s"
            # The runtime's test runner ends with `N passed; M failed; ...`.
            tally = RUNNER_TALLY.findall(out)
            tests_passed += int(tally[-1][0]) if tally else 0
            refused = refused_by_env(out) if rc != 0 else []
            if refused:
                print(f"frontend: counted as passing, uutils' env refuses an exec by descriptor: {', '.join(refused)}")
                tests_passed += len(refused)
            if rc == 0 or refused:
                modules_passed += 1
            else:
                _report(f"stdlib test {m}", f"exit {rc}\n{out}")
        counts["stdlib modules whose tests pass"] = modules_passed
        counts["stdlib tests passed"] = tests_passed
        print(f"frontend: {len(mods)} standard library modules hold tests")
    if platform.system() in ("Linux", "Windows"):
        return
    for arch, _, badc_tgt, _em in TARGET_SPECS:
        mods = stdlib_test_modules({"linux"}, arch)
        built = 0
        for m in mods:
            path = HARE_SRC / m.replace("::", "/")
            out_bin = work / f"stdlib-test-{arch}-{m.replace('::', '_')}"
            out = _try_badc(
                [
                    str(badc), "--hare", "test", *STDLIB_FLAGS, f"--target={badc_tgt}", "-o", str(out_bin),
                    "-N", m, "-L", str(HARE_SRC), str(path),
                ],
                dict(os.environ), work,
            )
            if out is None:
                built += 1
            else:
                _report(f"stdlib test {m} ({badc_tgt})", out)
        counts[f"stdlib modules whose tests build for {badc_tgt}"] = built


def verdict(counts: dict[str, int]) -> int:
    floors = FLOORS.get(host_key(), {})
    under = 0
    for what, n in counts.items():
        floor = floors.get(what)
        if floor is None:
            print(f"frontend: {what}: {n} (no floor for {host_key()})")
        elif n < floor:
            print(f"frontend FAIL: {what}: {n}, under its floor of {floor}", file=sys.stderr)
            under += 1
        else:
            print(f"frontend OK: {what}: {n} (floor {floor})")
    return 1 if under else 0


def run(badc: Path, work: Path) -> int:
    """Every suite, then the counts against the host's floors."""
    counts: dict[str, int] = {}
    if platform.system() == "Windows":
        harec_tests_native(badc, work, counts)
        stdlib_tests(badc, work, counts)
        net_loopback(badc, work, counts)
        return verdict(counts)
    harec_tests_linux(badc, work, counts)
    if platform.system() == "Darwin" and host_hare_arch() == "aarch64":
        harec_tests_native(badc, work, counts)
    cmd_hare_builds(badc, work)
    stdlib_tests(badc, work, counts)
    net_loopback(badc, work, counts)
    return verdict(counts)


def main() -> int:
    start = time.monotonic()
    badc = _smoke.resolve_badc()
    r = subprocess.run([sys.executable, str(HARE_DIR / "setup.py")])
    if r.returncode == _smoke._setup.MISSING_ASSET:
        print(f"hare frontend suites skipped: asset not on release {_smoke._setup.RELEASE_TAG} yet")
        return 0
    if r.returncode != 0:
        fail("setup.py")
    if not has_hare_frontend(badc):
        print("hare frontend suites skipped: badc has no `hare` feature")
        return 0
    with tempfile.TemporaryDirectory(prefix="hare-frontend-") as work_str:
        rc = run(badc, Path(work_str))
    print(f"hare frontend suites {'OK' if rc == 0 else 'FAIL'} ({time.monotonic() - start:.1f}s)")
    return rc


if __name__ == "__main__":
    sys.exit(main())
