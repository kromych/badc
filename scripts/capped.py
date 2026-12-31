#!/usr/bin/env python3
"""Run a command with limits for memory and time.

    python3 scripts/capped.py [--gib N] [--seconds S] -- command...

All processes that the command starts count together: 20 GiB, or twice the
memory of a small machine, and one hour unless the options lower them. No
option goes beyond. What the command leaves behind ends with it. Linux uses a
systemd scope, Windows a job object, and macOS a process group and a look at
the processes twice a second. There the physical footprint counts, which has
compressed memory and no pages that a process has freed. The exit status is the
command's, 137 after too much memory, and 124 after too much time. A command
inside another one of these keeps the outer limits.
"""
from __future__ import annotations

import argparse
import os
import signal
import subprocess
import sys
import time
from pathlib import Path

GIB = 1 << 30


def total_memory_gib() -> float | None:
    if os.name == "nt":
        import ctypes

        class Status(ctypes.Structure):
            _fields_ = [
                ("length", ctypes.c_ulong),
                ("load", ctypes.c_ulong),
                ("total", ctypes.c_ulonglong),
                ("rest", ctypes.c_ulonglong * 6),
            ]

        status = Status(length=ctypes.sizeof(Status))
        if not ctypes.windll.kernel32.GlobalMemoryStatusEx(ctypes.byref(status)):
            return None
        return status.total / 2**30
    try:
        return os.sysconf("SC_PAGE_SIZE") * os.sysconf("SC_PHYS_PAGES") / 2**30
    except (ValueError, OSError):
        return None


MAX_GIB = min(20.0, 2 * (total_memory_gib() or 10.0))
MAX_SECONDS = 3600.0
INSIDE = "BADC_CAPPED"
TOO_LARGE, TOO_LONG = 137, 124


def report(status: int, seconds: float, peak: int, why: str = "") -> int:
    print(f"capped: rc={status} {seconds:.0f}s peak={peak / GIB:.1f}GiB{why}", file=sys.stderr)
    return status


def plain_status(status: int) -> int:
    """A shell's status for a process that a signal ended."""
    return 128 - status if status < 0 else status


def in_scope(limit: int, seconds: float) -> list[str]:
    """The command that repeats this one in a scope of its own. The memory
    and the swap together stay within the limit."""
    memory = os.sysconf("SC_PAGE_SIZE") * os.sysconf("SC_PHYS_PAGES")
    of_memory = min(limit, memory)
    return [
        "systemd-run", "--user", "--scope", "--quiet", "--collect",
        "-p", f"MemoryMax={of_memory}", "-p", f"MemorySwapMax={limit - of_memory}",
        "-p", "OOMPolicy=continue", "--",
        sys.executable, __file__, "--in-scope",
        "--gib", str(limit / GIB), "--seconds", str(seconds), "--",
    ]


def run_in_scope(command: list[str], seconds: float) -> int:
    """Runs the command in the present control group, which has the limit."""
    path = Path("/proc/self/cgroup").read_text().strip().rsplit(":", 1)[1]
    group = Path("/sys/fs/cgroup" + path)
    start = time.monotonic()
    child = subprocess.Popen(command)
    try:
        status = plain_status(child.wait(seconds))
    except subprocess.TimeoutExpired:
        status = TOO_LONG
    for pid in map(int, (group / "cgroup.procs").read_text().split()):
        if pid != os.getpid():
            try:
                os.kill(pid, signal.SIGKILL)
            except ProcessLookupError:
                pass
    events = dict(line.split() for line in (group / "memory.events").read_text().splitlines())
    try:
        peak = int((group / "memory.peak").read_text())
    except OSError:
        peak = 0
    why = " (stopped: time)" if status == TOO_LONG else ""
    if int(events.get("oom_kill", 0)):
        status, why = TOO_LARGE, " (stopped: memory)"
    return report(status, time.monotonic() - start, peak, why)


def run_in_job(command: list[str], limit: int, seconds: float) -> int:
    """Windows: a job object that this process and its children belong to."""
    import ctypes
    from ctypes import wintypes

    class Basic(ctypes.Structure):
        _fields_ = [
            ("PerProcessUserTimeLimit", ctypes.c_int64), ("PerJobUserTimeLimit", ctypes.c_int64),
            ("LimitFlags", wintypes.DWORD), ("MinimumWorkingSetSize", ctypes.c_size_t),
            ("MaximumWorkingSetSize", ctypes.c_size_t), ("ActiveProcessLimit", wintypes.DWORD),
            ("Affinity", ctypes.c_size_t), ("PriorityClass", wintypes.DWORD),
            ("SchedulingClass", wintypes.DWORD),
        ]

    class Extended(ctypes.Structure):
        _fields_ = [
            ("Basic", Basic), ("Io", ctypes.c_uint64 * 6), ("ProcessMemoryLimit", ctypes.c_size_t),
            ("JobMemoryLimit", ctypes.c_size_t), ("PeakProcessMemoryUsed", ctypes.c_size_t),
            ("PeakJobMemoryUsed", ctypes.c_size_t),
        ]

    JOB_MEMORY, KILL_ON_JOB_CLOSE, EXTENDED = 0x200, 0x2000, 9
    kernel = ctypes.WinDLL("kernel32", use_last_error=True)
    kernel.CreateJobObjectW.restype = wintypes.HANDLE
    kernel.GetCurrentProcess.restype = wintypes.HANDLE
    kernel.AssignProcessToJobObject.argtypes = [wintypes.HANDLE, wintypes.HANDLE]
    kernel.SetInformationJobObject.argtypes = [
        wintypes.HANDLE, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD]
    kernel.QueryInformationJobObject.argtypes = [
        wintypes.HANDLE, ctypes.c_int, ctypes.c_void_p, wintypes.DWORD, ctypes.c_void_p]
    job = kernel.CreateJobObjectW(None, None)
    limits = Extended()
    limits.Basic.LimitFlags = JOB_MEMORY | KILL_ON_JOB_CLOSE
    limits.JobMemoryLimit = limit
    if not (
        job
        and kernel.SetInformationJobObject(job, EXTENDED, ctypes.byref(limits), ctypes.sizeof(limits))
        and kernel.AssignProcessToJobObject(job, kernel.GetCurrentProcess())
    ):
        raise ctypes.WinError(ctypes.get_last_error())
    start = time.monotonic()
    child = subprocess.Popen(command)
    try:
        status = child.wait(seconds)
    except subprocess.TimeoutExpired:
        status = TOO_LONG
    kernel.QueryInformationJobObject(
        job, EXTENDED, ctypes.byref(limits), ctypes.sizeof(limits), None)
    why = " (stopped: time)" if status == TOO_LONG else ""
    # An allocation beyond the limit fails, and the command reports that itself.
    # Its size counts for the peak all the same.
    peak = min(limits.PeakJobMemoryUsed, limit)
    if status and peak == limit:
        why = why or " (at the limit)"
    report(status, time.monotonic() - start, peak, why)
    sys.stdout.flush()
    sys.stderr.flush()
    # The job ends all processes that are left, this one included. A crash is a number above
    # 2**31, such as 0xC0000005, and `_exit` takes a signed one.
    os._exit(status - (1 << 32) if status >= 1 << 31 else max(status, 1) if status else 0)


def footprint(pid: int) -> int | None:
    """ri_phys_footprint of rusage_info_v2 (macOS)."""
    if sys.platform != "darwin":
        return None
    import ctypes

    info = (ctypes.c_uint64 * 64)()
    status = ctypes.CDLL("/usr/lib/libproc.dylib").proc_pid_rusage(pid, 2, ctypes.byref(info))
    return info[9] if status == 0 else None


def descendants(root: int) -> dict[int, int]:
    """The processes that `root` started, with the memory that they use."""
    listing = subprocess.run(
        ["ps", "-axo", "pid=,ppid=,rss="], capture_output=True, text=True).stdout
    children: dict[int, list[int]] = {}
    memory: dict[int, int] = {}
    for pid, parent, rss in (map(int, line.split()) for line in listing.splitlines()):
        children.setdefault(parent, []).append(pid)
        memory[pid] = rss * 1024
    found, queue = {}, [root]
    while queue:
        pid = queue.pop()
        if pid in memory and pid not in found:
            own = footprint(pid)
            found[pid] = memory[pid] if own is None else own
            queue += children.get(pid, [])
    return found


def run_watched(command: list[str], limit: int, seconds: float) -> int:
    """Runs the command in a group of its own, and looks at its processes twice a second."""
    start, peak = time.monotonic(), 0
    child = subprocess.Popen(command, start_new_session=True)

    def end_group(number: int = 0, _frame: object = None) -> None:
        """What the command leaves behind ends with it."""
        try:
            os.killpg(child.pid, signal.SIGKILL)
        except (ProcessLookupError, PermissionError):
            pass
        if number:
            sys.exit(128 + number)

    for number in (signal.SIGINT, signal.SIGTERM, signal.SIGHUP):
        signal.signal(number, end_group)
    while True:
        try:
            status = plain_status(child.wait(0.5))
            end_group()
            return report(status, time.monotonic() - start, peak)
        except subprocess.TimeoutExpired:
            pass
        now = descendants(child.pid)
        peak = max(peak, sum(now.values()))
        late = time.monotonic() - start > seconds
        if peak > limit or late:
            for pid in now:
                try:
                    os.kill(pid, signal.SIGKILL)
                except ProcessLookupError:
                    pass
            end_group()
            child.wait()
            why = "time" if late else "memory"
            return report(
                TOO_LONG if late else TOO_LARGE, time.monotonic() - start, peak, f" (stopped: {why})")


def run(command: list[str], gib: float, seconds: float) -> int:
    limit = int(min(gib, MAX_GIB) * GIB)
    seconds = min(seconds, MAX_SECONDS)
    if os.environ.get(INSIDE):
        return plain_status(subprocess.call(command))
    os.environ[INSIDE] = "1"
    if os.name == "nt":
        return run_in_job(command, limit, seconds)
    if sys.platform == "linux":
        return subprocess.call([*in_scope(limit, seconds), *command])
    return run_watched(command, limit, seconds)


def self_test() -> None:
    def status(code: str, *options: str) -> int:
        env = {name: value for name, value in os.environ.items() if name != INSIDE}
        command = [sys.executable, __file__, *options, "--", sys.executable, "-c", code]
        return subprocess.run(command, env=env, stderr=subprocess.DEVNULL).returncode

    if sys.platform == "linux" and subprocess.run(
        ["systemd-run", "--user", "--scope", "--quiet", "true"], capture_output=True
    ).returncode:
        print("capped.py self-test skipped: no systemd of the user")
        return
    assert status("raise SystemExit(7)") == 7
    if os.name == "nt":
        assert status("import os; os._exit(-0x3FFFFFFB)") == 0xC0000005
    child = "import subprocess, sys; sys.exit(subprocess.call([sys.executable, '-c', %r]))"
    large = "import time; data = bytearray(1 << 30); data[::4096] = b'x' * (1 << 18); time.sleep(3)"
    assert status(child % large, "--gib", "2") == 0
    # On Windows the allocation fails, and Python ends with 1.
    assert status(child % large, "--gib", "0.5") in ((1,) if os.name == "nt" else (TOO_LARGE,))
    start = time.monotonic()
    assert status(child % "import time; time.sleep(60)", "--seconds", "2") == TOO_LONG
    assert time.monotonic() - start < 30
    # A process that the command leaves behind ends with it, and so does its end of the pipe.
    leaves = "import subprocess, sys; subprocess.Popen([sys.executable, '-c', 'import time; time.sleep(60)'])"
    env = {name: value for name, value in os.environ.items() if name != INSIDE}
    command = [sys.executable, __file__, "--", sys.executable, "-c", leaves]
    subprocess.run(command, env=env, capture_output=True)
    assert time.monotonic() - start < 50
    print("capped.py self-test ok")


def main() -> int:
    parser = argparse.ArgumentParser(description="Run a command with limits for memory and time.")
    parser.add_argument("--gib", type=float, default=MAX_GIB)
    parser.add_argument("--seconds", type=float, default=MAX_SECONDS)
    parser.add_argument("--in-scope", action="store_true", help=argparse.SUPPRESS)
    parser.add_argument("--self-test", action="store_true")
    parser.add_argument("command", nargs=argparse.REMAINDER)
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return 0
    command = args.command[1:] if args.command[:1] == ["--"] else args.command
    if not command:
        parser.error("no command")
    if args.in_scope:
        return run_in_scope(command, args.seconds)
    return run(command, args.gib, args.seconds)


if __name__ == "__main__":
    sys.exit(main())
