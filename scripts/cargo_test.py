#!/usr/bin/env python3
"""Run `cargo test` with the given arguments and fail when a test binary
ends without reporting every test it announced.

cargo judges a test binary by its exit status alone. A binary that one of
its tests ends early -- a C `exit` reached in-process, `std::process::exit`
-- exits with whatever status that call passed, and a 0 there reads as
success although the tests after it never ran. libtest prints `running N
tests` before the first test and `test result: ... P passed; F failed; I
ignored; M measured; X filtered out` after the last, N counting the tests
the filters left. So every binary has to print the second line, with
P + F + I + M equal to N.

    python3 scripts/cargo_test.py --release --features full
    python3 scripts/cargo_test.py --self-test

The tests under a `scaling` module time a pass against a larger input;
the run leaves them out and then runs them alone, one at a time, holding
the host's load lock exclusively. A caller naming its own tests after
`--` gets one run of them.

`--except-lib` stands for the targets besides the library: the binaries, the
examples, and the files under `tests/` whose features the run has. cargo
leaves the others out by itself only where the library is a target too.

cargo's output passes through as it arrives. The exit status is cargo's,
or 1 when cargo succeeded and a binary's count does not add up.

libtest names a test still running after 60 seconds. One still running
`HUNG_SECONDS` after that is taken as hung: the run's process group is
stopped and the test named, so a compiler that loops fails the suite
instead of holding the host, and the load lock with it, until someone
looks.

The build runs one job on a host whose memory does not hold two compiles of
the crate at once, and one per CPU elsewhere; `CARGO_BUILD_JOBS` or `-j`
from the caller takes precedence.
On small hosts the test profile also omits Rust debug symbols unless
the caller requests them. Debug assertions and overflow checks stay on.

A test that leaves checks out, for want of an external tool (a WebAssembly
engine, a cross compiler) or another condition, names itself and the reason
in the file `BADC_SKIP_LOG` names; the run lists those tests after it ends,
so a lane reports what it did not cover.
"""

from __future__ import annotations

import io
import os
import re
import signal
import subprocess
import sys
import tempfile
import threading
import time
import tomllib
from pathlib import Path
from typing import BinaryIO, Mapping

import capped
import host_load

BINARY = re.compile(r"^\s+(Running|Doc-tests) (.+)$")
RUNNING = re.compile(r"^running (\d+) tests?$")
RESULT = re.compile(
    r"^test result: \w+\. (\d+) passed; (\d+) failed; (\d+) ignored; (\d+) measured; "
    r"\d+ filtered out"
)


SLOW = re.compile(r"^test (\S+) has been running for over \d+ seconds$")
# A fixture can write raw bytes without a newline before libtest's completion.
# Require a result so a progress message cannot retire a live timer.
DONE = re.compile(r"test (\S+) \.\.\. (?:\x1b\[[0-9;]*m)*(?:ok|FAILED|ignored|bench)\b")
# Past libtest's own 60-second notice.
HUNG_SECONDS = 1800

# Two jobs let cargo test compile the library and its test harness at once: a
# clean debug build held 11.3 GiB at its peak with 2 jobs and 11.7 GiB with 4,
# resident and swapped, against 6.9 GiB with one (aarch64 Linux).
TWO_COMPILES_GIB = 12.0

# Windows counts the memory that a process reserves. 8 jobs that link the test
# programs with symbols took 12.4 GiB, and 12 jobs did not fit into 20 GiB.
WINDOWS_JOB_GIB = 2.5


def memory_jobs(total_gib: float, cpus: int, is_windows: bool = os.name == "nt") -> int:
    """The build jobs that a run with the limits of capped.py holds, on a
    machine with `total_gib` of memory."""
    if total_gib < TWO_COMPILES_GIB:
        return 1
    limit = min(total_gib, capped.MAX_GIB)
    return min(cpus, int(limit / WINDOWS_JOB_GIB)) if is_windows else cpus


def omit_test_symbols(total_gib: float | None, args: list[str], env: Mapping[str, str]) -> bool:
    """One rustc compiling the frontend tests with symbols exhausted a
    7.4 GiB host even with a single build job. Keep explicit profile choices."""
    cargo = args[: args.index("--")] if "--" in args else args
    return (
        total_gib is not None
        and total_gib < TWO_COMPILES_GIB
        and not any(a in ("--release", "-r", "--profile") or a.startswith("--profile=") for a in cargo)
        and "CARGO_PROFILE_TEST_DEBUG" not in env
        and "CARGO_PROFILE_DEV_DEBUG" not in env
    )


def tests(n: int) -> str:
    return f"{n} test" if n == 1 else f"{n} tests"


class Tally:
    """Follows a cargo test transcript a line at a time."""

    def __init__(self) -> None:
        self.binary = "a test binary"
        # The runs without a result line yet. A test can run a test program,
        # whose transcript is inside that of its own.
        self.open: list[tuple[str, int]] = []
        self.problems: list[str] = []
        # Tests libtest named as slow, with when it did, until they finish.
        self.slow: dict[str, float] = {}

    def line(self, text: str, now: float = 0.0) -> None:
        text = text.rstrip("\r\n")
        if m := SLOW.match(text):
            self.slow.setdefault(m.group(1), now)
        elif self.slow and (m := DONE.search(text)):
            self.slow.pop(m.group(1), None)
        if m := BINARY.match(text):
            self.finish()
            self.binary = f"{m.group(1)} {m.group(2)}"
        elif m := RUNNING.match(text):
            self.open.append((self.binary, int(m.group(1))))
        elif (m := RESULT.match(text)) and self.open:
            name, announced = self.open.pop()
            reported = sum(int(m.group(k)) for k in range(1, 5))
            if reported != announced:
                self.problems.append(f"{name}: announced {tests(announced)} and reported {reported}")
            if not self.open:
                self.slow.clear()

    def finish(self) -> list[str]:
        """The binary has ended, and with it every run."""
        # A lost completion line must never time out a later test binary.
        self.slow.clear()
        for name, announced in self.open:
            self.problems.append(
                f"{name}: announced {tests(announced)} and ended without a result line"
            )
        self.open.clear()
        return self.problems

    def hung(self, now: float, limit: float) -> list[str]:
        """The slow tests still running `limit` seconds after libtest named them."""
        return sorted(t for t, since in self.slow.items() if now - since > limit)


def stop(proc: subprocess.Popen) -> None:
    """Stop `proc` and the test binaries and compilers it started."""
    if os.name == "nt":
        subprocess.run(["taskkill", "/F", "/T", "/PID", str(proc.pid)], capture_output=True)
    else:
        os.killpg(proc.pid, signal.SIGKILL)


def run(argv: list[str], out: BinaryIO, limit: float = HUNG_SECONDS) -> int:
    """Run `argv`, passing its merged output through to `out`, and judge it."""
    tally = Tally()
    group = {"creationflags": subprocess.CREATE_NEW_PROCESS_GROUP} if os.name == "nt" else {
        "start_new_session": True
    }
    proc = subprocess.Popen(argv, stdout=subprocess.PIPE, stderr=subprocess.STDOUT, **group)
    assert proc.stdout is not None
    hung: list[str] = []
    lock = threading.Lock()
    ended = threading.Event()

    def watch() -> None:
        while not ended.wait(min(30.0, limit / 4)):
            with lock:
                hung[:] = tally.hung(time.monotonic(), limit)
            if hung:
                stop(proc)
                return

    watcher = threading.Thread(target=watch, daemon=True)
    watcher.start()
    # The run has a group of its own, which a terminal's interrupt or a
    # stopped gate lane no longer reaches, so the wrapper passes them on.
    def interrupted(signum, _frame) -> None:
        stop(proc)
        sys.exit(128 + signum)

    previous = {
        s: signal.signal(s, interrupted)
        for s in (signal.SIGINT, signal.SIGTERM)
        if threading.current_thread() is threading.main_thread()
    }
    try:
        for raw in proc.stdout:
            out.write(raw)
            out.flush()
            with lock:
                tally.line(raw.decode("utf-8", "replace"), time.monotonic())
        rc = proc.wait()
    finally:
        for s, h in previous.items():
            signal.signal(s, h)
    ended.set()
    watcher.join()
    problems = tally.finish()
    for t in hung:
        problems.append(f"{t} ran past {int(limit)} seconds after libtest's notice; the run was stopped")
    for p in problems:
        out.write(f"cargo_test.py: {p}\n".encode())
    out.flush()
    if hung:
        return 1
    if rc != 0:
        return rc
    return 1 if problems else 0


def self_test() -> int:
    def problems(transcript: str) -> list[str]:
        tally = Tally()
        for text in transcript.splitlines():
            tally.line(text)
        return tally.finish()

    lib = "     Running unittests src/lib.rs (target/release/deps/badc-0)\n"
    done = "test result: ok. 2 passed; 0 failed; 1 ignored; 0 measured; 9 filtered out; finished\n"
    assert problems(lib + "\nrunning 3 tests\ntest a ... ok\n\n" + done) == []
    assert problems("   Doc-tests badc\n\nrunning 1 test\n" + done.replace("2 passed", "0 passed")) == []
    # A binary a test ended: its announcement has no result line, whether a
    # later binary runs or the transcript ends.
    cut = lib + "\nrunning 4474 tests\ntest a ... ok\n"
    assert problems(cut) == [
        "Running unittests src/lib.rs (target/release/deps/badc-0): announced 4474 tests "
        "and ended without a result line"
    ], problems(cut)
    assert len(problems(cut + "     Running tests/x.rs (t)\n\nrunning 3 tests\n" + done)) == 1
    assert problems(lib + "running 5 tests\n" + done) == [
        "Running unittests src/lib.rs (target/release/deps/badc-0): announced 5 tests "
        "and reported 3"
    ]
    # A test runs a test program of its own, which ends with a result line or
    # without one.
    inner = "\nrunning 1 test\ntest x ... ok\n\n" + done.replace("2 passed", "0 passed")
    outer = lib + "\nrunning 3 tests\n"
    assert problems(outer + inner + "test a ... ok\n" + done) == []
    assert len(problems(outer + inner)) == 1
    assert len(problems(outer + "\nrunning 1 test\ntest a ... ok\n" + done)) == 2
    # End to end: cargo's status wins, and a clean status with a cut binary
    # fails and says which.
    py = [sys.executable, "-c"]
    sink = io.BytesIO()
    assert run(py + ["print('running 2 tests')"], sink) == 1
    assert b"announced 2 tests and ended without a result line" in sink.getvalue()
    assert run(py + ["import sys; print('running 2 tests'); sys.exit(101)"], sink) == 101
    assert run(py + [f"print('running 3 tests'); print({done.strip()!r})"], sink) == 0
    # A test libtest named as slow and still running past the limit stops the
    # run and is named; one that finishes in time is not.
    tally = Tally()
    tally.line("test a::slow has been running for over 60 seconds", 10.0)
    tally.line("test b::quick has been running for over 60 seconds", 10.0)
    tally.line("test b::quick ... \x1b[32mok\x1b[0m", 20.0)
    tally.line("waiting for test a::slow ... still busy", 20.0)
    assert tally.hung(50.0, 30.0) == ["a::slow"] and tally.hung(30.0, 30.0) == []
    # sizeof_with_write.c writes a packet directly to stdout. Its bytes
    # preceded a passing Windows ARM64 parity test's completion in CI.
    tally.line("\x01\x00\x00\x00test a::slow ... ok", 25.0)
    assert tally.hung(50.0, 30.0) == []
    # Even a missing per-test line cannot carry a timer past the summary
    # or into the next binary. A missing summary still fails the run.
    for summary in (done, None):
        tally = Tally()
        tally.line("running 3 tests")
        tally.line("test a::slow has been running for over 60 seconds", 10.0)
        if summary:
            tally.line(summary)
            assert not tally.slow
        tally.line("     Running tests/x.rs (t)")
        tally.line("running 3 tests")
        assert not tally.hung(50.0, 30.0)
        tally.line(done)
        assert len(tally.finish()) == (0 if summary else 1)
    # The result line of an inner run leaves the timers of the outer one.
    tally = Tally()
    tally.line("running 3 tests")
    tally.line("test a::slow has been running for over 60 seconds", 10.0)
    for text in inner.splitlines():
        tally.line(text)
    assert tally.hung(50.0, 30.0) == ["a::slow"]
    sink = io.BytesIO()
    spin = "import time; print('running 1 test'); print('test x::spin has been running for over 60 seconds', flush=True); time.sleep(600)"
    t0 = time.monotonic()
    assert run(py + [spin], sink, limit=1.0) == 1
    assert time.monotonic() - t0 < 60, "the hung run was not stopped"
    assert b"x::spin ran past 1 seconds" in sink.getvalue(), sink.getvalue()
    assert phases(["--release", "--lib"]) == [
        (["cargo", "test", "--release", "--lib", "--", "--skip", SCALING], False),
        (["cargo", "test", "--release", "--lib", "--", SCALING, "--test-threads=1"], True),
    ]
    assert phases(["--lib", "--", "--nocapture", "table"]) == [
        (["cargo", "test", "--lib", "--", "--nocapture", "table"], False)
    ]
    manifest = {
        "features": {"default": ["std"], "full": ["std", "linker"], "linker": [], "zig": []},
        "test": [{"name": "cli", "required-features": ["linker"]},
                 {"name": "cli_zig", "required-features": ["full", "zig"]}],
    }
    files = ["cli", "cli_zig", "pdb"]
    assert name_targets(["--features", "full", EXCEPT_LIB, "-v"], manifest, files) == [
        "--features", "full", "--bins", "--examples", "--test", "cli", "--test", "pdb", "-v"]
    assert "cli_zig" in name_targets([EXCEPT_LIB, "--features", "zig full"], manifest, files)
    assert name_targets(["--lib"], manifest, files) == ["--lib"]
    hosts = ((7.39, 8), (15.99, 8), (31.17, 12), (4.0, 4))
    assert [memory_jobs(gib, cpus, False) for gib, cpus in hosts] == [1, 8, 12, 1]
    assert memory_jobs(15.99, 4, True) == 4 and memory_jobs(15.99, 16, True) < 16
    assert (capped.total_memory_gib() or 1.0) > 0
    assert omit_test_symbols(7.4, ["--lib", "--", "zig::"], {})
    assert not omit_test_symbols(None, [], {})
    assert not omit_test_symbols(16, [], {})
    for flags in (["--release"], ["-r"], ["--profile", "dev"], ["--profile=custom"]):
        assert not omit_test_symbols(7.4, flags, {})
    for key in ("CARGO_PROFILE_TEST_DEBUG", "CARGO_PROFILE_DEV_DEBUG"):
        assert not omit_test_symbols(7.4, [], {key: "2"})
    with tempfile.TemporaryDirectory() as tmp:
        log = os.path.join(tmp, "skipped.txt")
        assert skipped(log) == []
        with open(log, "w", encoding="utf-8") as f:
            f.write(
                "b::t (x.rs:1): no node\na::t (x.rs:2): no clang\n"
                "b::t (x.rs:1): no node\nb::t (x.rs:3): -O: no node\n"
            )
        sink = io.BytesIO()
        report_skips(log, sink)
        assert sink.getvalue() == (
            b"cargo_test.py: checks skipped in 2 tests:\n"
            b"cargo_test.py:   a::t (x.rs:2): no clang\n"
            b"cargo_test.py:   b::t (x.rs:1): no node\n"
            b"cargo_test.py:   b::t (x.rs:3): -O: no node\n"
        ), sink.getvalue()
    print("[cargo_test] self-test OK")
    return 0


# The tests that time a pass against a larger input. The tests running
# beside them slow the larger input more, through the cache, so they run
# after the rest, one at a time, with the host to themselves.
SCALING = "::scaling::"


def phases(args: list[str]) -> list[tuple[list[str], bool]]:
    """The `cargo test` runs for `args` and whether each holds the host's
    load lock exclusively. A caller naming its own tests runs them as given."""
    cargo, test = (args[: args.index("--")], args[args.index("--") + 1 :]) if "--" in args else (args, [])
    if any(not a.startswith("-") for a in test):
        return [(["cargo", "test", *args], False)]
    return [
        (["cargo", "test", *cargo, "--", *test, "--skip", SCALING], False),
        (["cargo", "test", *cargo, "--", *test, SCALING, "--test-threads=1"], True),
    ]


EXCEPT_LIB = "--except-lib"


def name_targets(args: list[str], manifest: dict, files: list[str]) -> list[str]:
    """`args` with the targets that `EXCEPT_LIB` stands for in its place.
    `files` are the names of the files under `tests/`."""
    if EXCEPT_LIB not in args:
        return args
    has: set[str] = set()
    found = ["default", *args[args.index("--features") + 1].split()]
    while found:
        feature = found.pop()
        if feature not in has:
            has.add(feature)
            found += manifest["features"].get(feature, [])
    needs = {name: set() for name in files}
    needs |= {test["name"]: set(test.get("required-features", ())) for test in manifest["test"]}
    named = [arg for name in sorted(needs) if needs[name] <= has for arg in ("--test", name)]
    at = args.index(EXCEPT_LIB)
    return [*args[:at], "--bins", "--examples", *named, *args[at + 1 :]]


def skipped(log: str) -> list[str]:
    """The distinct lines of the skip log `log`."""
    try:
        with open(log, encoding="utf-8", errors="replace") as f:
            return sorted({line.rstrip("\n") for line in f if line.strip()})
    except FileNotFoundError:
        return []


def report_skips(log: str, out: BinaryIO) -> None:
    lines = skipped(log)
    if lines:
        count = len({line.split(" (", 1)[0] for line in lines})
        out.write(f"cargo_test.py: checks skipped in {tests(count)}:\n".encode())
        for line in lines:
            out.write(f"cargo_test.py:   {line}\n".encode())
        out.flush()


def main() -> int:
    if sys.argv[1:] == ["--self-test"]:
        return self_test()
    with tempfile.TemporaryDirectory(prefix="cargo-test-") as tmp:
        log = os.environ.setdefault("BADC_SKIP_LOG", os.path.join(tmp, "skipped.txt"))
        # The suite's links take the runtime from sets generated once, into
        # the run's own directory and under its environment.
        os.environ.setdefault("BADC_RUNTIME_SETS_DIR", os.path.join(tmp, "runtime-sets"))
        status = run_phases()
        report_skips(log, sys.stdout.buffer)
        return status


def run_phases() -> int:
    with open("Cargo.toml", "rb") as f:
        args = name_targets(sys.argv[1:], tomllib.load(f), [p.stem for p in Path("tests").glob("*.rs")])
    total, cpus = capped.total_memory_gib(), os.cpu_count() or 1
    if omit_test_symbols(total, args, os.environ):
        os.environ["CARGO_PROFILE_TEST_DEBUG"] = "0"
        print(f"cargo_test.py: omitting Rust test symbols for {total:.1f} GiB of memory", flush=True)
    if total is not None and "CARGO_BUILD_JOBS" not in os.environ:
        jobs = memory_jobs(total, cpus)
        os.environ["CARGO_BUILD_JOBS"] = str(jobs)
        if jobs < cpus:
            print(f"cargo_test.py: {jobs} build jobs for {total:.1f} GiB of memory", flush=True)
    for argv, exclusive in phases(args):
        # A suite loads the host; a timer-bound phase waits for it.
        with host_load.held(exclusive=exclusive):
            status = run(argv, sys.stdout.buffer)
        if status:
            return status
    return 0


if __name__ == "__main__":
    sys.exit(main())
