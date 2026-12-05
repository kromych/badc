#!/usr/bin/env python3
"""Build tclsh 8.6.18 with badc and run the Tcl test suite.

Pipeline:
  - ``setup.py`` fetches + extracts the source under ``.cache/tcl8.6.18``.
  - ``unix/configure`` generates the Makefile; ``make -n binaries`` yields
    the per-translation-unit compile commands, which are replayed through
    badc, plus the bundled zlib the Makefile skips when configured against
    a system libz.
  - badc links the objects into ``tclsh``.
  - ``tests/all.tcl`` runs the suite; the total failure count is checked
    against a pinned baseline so a codegen regression fails the smoke.

Each run gets its own working directory and its own process group, so a
run that times out is killed whole rather than leaving an interpreter
behind, and no two runs share the scratch space tcltest writes into.

POSIX only (the build runs ``configure`` + ``make``). Linux is the
supported host; the CI lane and ``validate_local_boxes`` invoke it there.
The tests in ``SKIP``, and on darwin those in ``DARWIN_SKIP``, are skipped
for the reasons recorded there. ``BADC_TCL_TESTS`` selects the whole suite
(the default), all but the timer-bound tests in ``TIMED``, or only those.
"""

from __future__ import annotations

import argparse
import os
import re
import shlex
import shutil
import signal
import subprocess
import sys
import tempfile
from pathlib import Path


def _first_diagnostic(text: str, rc: int) -> str:
    """The first line naming a severity, so the echoed source line that follows
    a diagnostic is not mistaken for the message."""
    lines = text.strip().splitlines()
    for line in lines:
        if ": error: " in line or ": warning: " in line:
            return line
    return lines[-1] if lines else f"rc{rc}"

REPO_ROOT = Path(__file__).resolve().parents[2]
TCL_DIR = Path(__file__).resolve().parent
VERSION = "8.6.18"
SRC = TCL_DIR / ".cache" / f"tcl{VERSION}"

# Bundled zlib units tclZlib references; the Makefile omits them when Tcl
# is configured against a system libz.
ZLIB_UNITS = (
    "adler32 compress crc32 deflate infback inffast inflate inftrees "
    "trees uncompr zutil"
).split()

# Maximum total test failures tolerated. The suite is green with badc; a
# regression that raises the count fails the smoke.
BASELINE_FAILURES = 0

SUITE_TIMEOUT = 1800

# unixFCmd-2.4 copies a FIFO, and Tcl then hands the pair to macOS's
# copyfile(3) in TclMacOSXCopyFileAttributes. copyfile_set_dst_permissions
# opens the destination, and open() on a FIFO blocks until the other end is
# opened, which nothing does -- so the suite stops there at 0% CPU. The
# same block occurs in a tclsh built by the system compiler, and in a C
# program that calls copyfile() over two FIFOs with the flags
# tclMacOSXFCmd.c passes, so no badc-generated code is involved.
DARWIN_SKIP = ("unixFCmd-2.4",)

# http-4.15 requests //not_a_host.tcl.tk and expects the lookup to fail.
# tcl.tk answers every subdomain with one address (168.144.86.202 from
# 8.8.8.8 and 1.1.1.1 on 2026-10-30), so the request completes and the
# test fails whatever compiled tclsh.
SKIP = ("http-4.15",)

# Tests that race a timer against the host's scheduler, so a loaded host
# decides them whatever compiled tclsh, keyed by the file defining them.
# BADC_TCL_TESTS=untimed skips them and =timed runs only them, which lets a
# parallel demo pass run the rest and leave these to a phase with the host
# to itself (scripts/run_demos.py AFTER_POOL); unset runs the whole suite.
TIMED = {
    # timerate's measurement window while the measured command slows down,
    # and one or ten iterations of a `break` or `continue` each bounded at a
    # millisecond of wall time.
    "cmdMZ.test": ("cmdMZ-6.6", "cmdMZ-6.8", "cmdMZ-6.8.1"),
    # A 10 ms timer against an idle-time handler.
    "interp.test": ("interp-36.7",),
    # A 5 ms timer against a 720000-byte client write, and a 200 ms one
    # against a failed asynchronous connect's writable and readable events.
    "socket.test": ("socket_*-2.13", "socket-14.2", "socket-14.14"),
    # A 10 ms timer that `after info` must find after `update`: when more
    # than 10 ms pass before the `update`, it fires and is gone.
    "timer.test": ("timer-6.29",),
}
TEST_SETS = ("all", "untimed", "timed")


def run(cmd, **kw):
    return subprocess.run(cmd, capture_output=True, text=True, **kw)


def badc_path() -> str:
    p = REPO_ROOT / "target" / "release" / "badc"
    if not p.is_file():
        sys.exit(f"smoke: badc not built at {p} -- run `cargo build --release --features full`")
    return str(p)


def ensure_source(verbose: bool) -> None:
    if (SRC / "unix" / "configure").is_file():
        return
    r = run([sys.executable, str(TCL_DIR / "setup.py")] + (["-v"] if verbose else []))
    if r.returncode != 0:
        sys.stderr.write(r.stdout + r.stderr)
        sys.exit("smoke: setup.py failed")


def configure(unix: Path, log) -> None:
    if (unix / "Makefile").is_file():
        log("configure: Makefile present, skipping")
        return
    args = ["./configure"]
    if sys.platform == "darwin":
        # Build the pure-POSIX interpreter on macOS: the CoreFoundation
        # path pulls in the macOS framework notifier and bundle code,
        # which is outside the C / POSIX surface this demo exercises.
        args.append("--disable-corefoundation")
    log(f"configure ({' '.join(args[1:]) or 'default'})")
    r = run(args, cwd=unix)
    if r.returncode != 0:
        sys.stderr.write(r.stdout + r.stderr)
        sys.exit("smoke: configure failed")


def compile_units(badc: str, unix: Path, generic: Path, out: Path, log) -> list[str]:
    """Replay the Makefile's compile commands through badc."""
    trace = run(["make", "-n", "-B", "binaries"], cwd=unix).stdout.replace("\\\n", " ")
    cmds, seen = [], set()
    for line in trace.splitlines():
        s = line.strip()
        if not (s.startswith("gcc ") and " -c " in s):
            continue
        try:
            toks = shlex.split(s)
        except ValueError:
            continue
        srcs = [t for t in toks if t.endswith(".c")]
        if not srcs:
            continue
        src = srcs[-1]
        flags = [t for t in toks if t[:2] in ("-D", "-I", "-U")]
        obj = Path(src).stem
        if obj in seen:
            obj = f"{obj}_{len(cmds)}"
        seen.add(obj)
        cmds.append((src, obj, flags))
    log(f"compile commands: {len(cmds)}")

    includes = ["-I" + str(p) for p in (unix, generic, SRC / "compat" / "zlib", SRC / "libtommath")]
    # configure detects TCL_LOAD_FROM_MEMORY from the macOS SDK's
    # <mach-o/dyld.h>, which exposes the deprecated NSModule loader.
    # Modern macOS loads extensions via dlopen (TCL_DYLD_USE_DLFCN);
    # undefine the macro so tclLoadDyld.c takes the dlfcn path.
    extra = ["-UTCL_LOAD_FROM_MEMORY"] if sys.platform == "darwin" else []
    if os.environ.get("BADC_TCL_DEBUG"):
        extra.append("-g")
    objs, fails = [], []
    for src, obj, flags in cmds:
        objp = out / f"{obj}.o"
        cmd = [badc, "-O", "-c", *extra, *flags, *includes, src, "-o", str(objp)]
        r = run(cmd, timeout=180)
        if r.returncode != 0:
            msg = _first_diagnostic(r.stderr, r.returncode)
            fails.append((Path(src).name, msg[:160]))
        else:
            objs.append(str(objp))

    # Bundled zlib (configured against system libz, so `make` skips it).
    zdir = SRC / "compat" / "zlib"
    zflags = ["-DHAVE_ZLIB=1", "-DBUILD_tcl", "-DSTDC", "-I" + str(zdir)]
    for name in ZLIB_UNITS:
        objp = out / f"Z{name}.o"
        r = run([badc, "-O", "-c", *zflags, str(zdir / f"{name}.c"), "-o", str(objp)], timeout=180)
        if r.returncode != 0:
            fails.append((f"zlib {name}", _first_diagnostic(r.stderr, r.returncode)[:160]))
        else:
            objs.append(str(objp))

    log(f"compiled {len(objs)} objects, {len(fails)} failures")
    if fails:
        for s, e in fails[:30]:
            print(f"  COMPILE FAIL {s}: {e}", file=sys.stderr)
        sys.exit(f"smoke: {len(fails)} translation unit(s) failed to compile")
    return objs


def link(badc: str, objs: list[str], out: Path, log) -> Path:
    tclsh = out / "tclsh"
    log(f"link {len(objs)} objects -> {tclsh}")
    dbg = ["-g"] if os.environ.get("BADC_TCL_DEBUG") else []
    r = run([badc, *dbg, *objs, "-o", str(tclsh)], timeout=600)
    if r.returncode != 0:
        sys.stderr.write((r.stderr or r.stdout)[-2000:])
        sys.exit("smoke: link failed")
    return tclsh


def kill_group(proc: subprocess.Popen) -> None:
    """Kill the interpreter and everything it started."""
    try:
        os.killpg(os.getpgid(proc.pid), signal.SIGKILL)
    except (ProcessLookupError, PermissionError):
        proc.kill()
    try:
        proc.wait(timeout=30)
    except subprocess.TimeoutExpired:
        pass


def suite_verdict(out: str) -> tuple[int, int, int, list[tuple[str, str]]]:
    """(test files sourced, tests passed, tests failed, (file, error) of
    each test file that exited with errors) of an all.tcl run. A file whose
    child interpreter dies adds nothing to the `Total` counts: tcltest
    prints `Test file error:` after its name and lists it at the end."""
    totals = re.findall(r"Total\s+\d+\s+Passed\s+(\d+)\s+Skipped\s+\d+\s+Failed\s+(\d+)", out)
    passed = sum(int(p) for p, _ in totals)
    failed = sum(int(f) for _, f in totals)
    sourced = re.search(r"^Sourced (\d+) Test Files\.", out, re.MULTILINE)
    files = int(sourced.group(1)) if sourced else 0
    errors: dict[str, str] = {}
    current = ""
    for line in out.splitlines():
        if line.endswith(".test") and not line.startswith(" "):
            current = line
        elif line.startswith("Test file error: ") and current:
            errors.setdefault(current, line[len("Test file error: "):])
    listed = out.split("Test files exiting with errors:", 1)
    names = [] if len(listed) == 1 else [w for w in listed[1].split() if w.endswith(".test")]
    return files, passed, failed, [(n, errors.get(n, "")) for n in names]


# tcltest 8.6's report of a run with one passing file and one whose first
# command is `exit 3`.
SELF_TEST_OUTPUT = """Tests began at Sat Nov 07 03:09:26 PST 2026
a.test
b.test
Test file error: child process exited abnormally

Tests ended at Sat Nov 07 03:09:26 PST 2026
all.tcl:\tTotal\t1\tPassed\t1\tSkipped\t0\tFailed\t0
Sourced 2 Test Files.

Test files exiting with errors:  

  b.test
"""


def self_test() -> int:
    files, passed, failed, errored = suite_verdict(SELF_TEST_OUTPUT)
    assert (files, passed, failed) == (2, 1, 0), (files, passed, failed)
    assert errored == [("b.test", "child process exited abnormally")], errored
    clean = SELF_TEST_OUTPUT.split("Test files exiting", 1)[0].replace(
        "Test file error: child process exited abnormally\n", "")
    assert suite_verdict(clean)[3] == [], clean
    print("tcl smoke self-test: OK")
    return 0


def run_suite(tclsh: Path, tests_set: str, log) -> None:
    tests = SRC / "tests"
    library = SRC / "library"
    # tcltest puts its scratch files in the working directory under fixed
    # names (tf1, tf2, ...) and deletes them between files, so two runs
    # sharing one delete each other's and report failures belonging to
    # neither. A directory a previous run may still hold is therefore not
    # reused: a timed-out run can leave an interpreter behind. all.tcl
    # takes its test files from its own location, so the working directory
    # is free to be a fresh one. It stays beside the sources: fCmd.test
    # sets its `xdev` constraint from the working directory's device
    # against /tmp's, so a working directory on /tmp skips six tests.
    runs = TCL_DIR / ".cache" / "runs"
    runs.mkdir(parents=True, exist_ok=True)
    work = Path(tempfile.mkdtemp(prefix=f"{os.getpid()}-", dir=runs))
    # The suite's temporary files go in the run's own directory, which a
    # passing run removes: tcltests.tcl's tempdir_alternate creates a
    # `file tempfile` to find the temporary directory and never deletes it,
    # with a gcc-built tclsh as with badc's. fCmd.test's `xdev` reads /tmp
    # itself, not TMPDIR.
    (work / "tmp").mkdir()
    env = dict(os.environ, TCL_LIBRARY=str(library), TMPDIR=str(work / "tmp"))
    cmd = [str(tclsh), str(tests / "all.tcl")]
    skip = SKIP + (DARWIN_SKIP if sys.platform == "darwin" else ())
    timed = [t for names in TIMED.values() for t in names]
    if tests_set == "untimed":
        skip += tuple(timed)
    elif tests_set == "timed":
        cmd += ["-file", " ".join(TIMED), "-match", " ".join(timed)]
    cmd += ["-skip", " ".join(skip)]
    log(f"skipping: {' '.join(skip)}")
    log(f"running tests/all.tcl in {work}")
    # Its own process group. tcltest runs each test file in a child
    # interpreter, so killing the process this starts leaves that child
    # orphaned and still holding the working directory; the group is what
    # has to be killed.
    proc = subprocess.Popen(
        cmd,
        cwd=work,
        stdout=subprocess.PIPE,
        stderr=subprocess.STDOUT,
        text=True,
        env=env,
        start_new_session=True,
    )
    try:
        out, _ = proc.communicate(timeout=SUITE_TIMEOUT)
    except subprocess.TimeoutExpired:
        kill_group(proc)
        out, _ = proc.communicate()
        sys.stderr.write((out or "")[-2000:])
        sys.exit(f"smoke: test suite did not finish in {SUITE_TIMEOUT}s "
                 f"(working directory {work})")
    files, passed, failed, errored = suite_verdict(out)
    print(f"tcl ({tests_set}): {files} test files run, {passed} passed, "
          f"{failed} failures (baseline {BASELINE_FAILURES}), "
          f"{len(errored)} test files exiting with errors")
    if errored:
        for name, error in errored:
            print(f"  {name}: {error or 'no error text'}")
        sys.exit(f"smoke: {len(errored)} test files exited with errors "
                 f"(working directory {work})")
    if failed > BASELINE_FAILURES:
        # Surface each failure's whole tcltest block -- the body, the result
        # and the expected one -- since CI keeps no working directory.
        # The opening marker carries the description, the closing one the
        # name alone.
        inside = False
        for line in out.splitlines():
            marker = line.startswith("==== ") and line.endswith(" FAILED")
            if marker or inside:
                print("  " + line)
            if marker:
                inside = len(line.split()) > 3
        # interp-36.7 races a 10 ms timer against an idle-time handler, and
        # socket_inet*-2.13 a 5 ms timer against a 720000-byte client write.
        if "==== interp-36.7 " in out:
            print("  interp-36.7 loses its timer race under load, more often in "
                  "the badc build: https://github.com/kromych/badc/issues/1516")
        if "==== socket_inet-2.13 " in out or "==== socket_inet6-2.13 " in out:
            print("  socket_inet*-2.13 loses its 5 ms timer race under load: "
                  "https://github.com/kromych/badc/issues/1516")
        sys.exit(f"smoke: {failed} test failures exceed baseline "
                 f"{BASELINE_FAILURES} (working directory {work})")
    if files == 0 or passed == 0:
        sys.stderr.write(out[-2000:])
        sys.exit(f"smoke: no test ran (working directory {work})")
    # Kept on every failure above, for triage.
    shutil.rmtree(work, ignore_errors=True)


def main(argv: list[str] | None = None) -> int:
    p = argparse.ArgumentParser(description=__doc__)
    p.add_argument("-v", "--verbose", action="store_true")
    p.add_argument("--self-test", action="store_true",
                   help="check the suite's verdict against recorded tcltest output")
    args = p.parse_args(argv)
    if args.self_test:
        return self_test()

    if os.name != "posix" or sys.platform.startswith("win"):
        print("tcl smoke skipped (POSIX-only build)")
        return 0

    def log(msg: str) -> None:
        if args.verbose:
            print(msg, file=sys.stderr)

    badc = badc_path()
    ensure_source(args.verbose)
    unix, generic = SRC / "unix", SRC / "generic"
    out = TCL_DIR / ".cache" / "obj"
    out.mkdir(parents=True, exist_ok=True)

    tests_set = os.environ.get("BADC_TCL_TESTS", "all")
    if tests_set not in TEST_SETS:
        sys.exit(f"smoke: BADC_TCL_TESTS={tests_set!r} is not one of {TEST_SETS}")
    # A timed run follows an untimed one in a demo phase, so a tclsh newer
    # than the badc binary is that run's build and is reused.
    tclsh = out / "tclsh"
    fresh = (tclsh.is_file()
             and tclsh.stat().st_mtime > Path(badc).stat().st_mtime)
    if tests_set != "timed" or not fresh:
        configure(unix, log)
        objs = compile_units(badc, unix, generic, out, log)
        tclsh = link(badc, objs, out, log)
    else:
        log(f"reusing {tclsh}, built after {badc}")
    run_suite(tclsh, tests_set, log)
    print("tcl smoke OK")
    return 0


if __name__ == "__main__":
    sys.exit(main())
