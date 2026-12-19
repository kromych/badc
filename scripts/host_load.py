"""The host-wide lock between lanes that share a machine.

Several lanes run on one box at once: the queues' lanes and the gate's, and
on the Mac every worktree's. The phases that load the host -- a test suite
(`cargo_test.py`), a demo pool (`run_demos.py`), a kernel build
(`demos/linux/verify.py`) -- hold `~/.badc-load.lock` shared. A phase whose
tests race a timer against the scheduler holds it exclusively, so no lane's
load runs beside it.

A shared holder passes through `~/.badc-load.turnstile` first, and an
exclusive one keeps it while it waits, so shared holders that arrive after
an exclusive waiter queue behind it instead of starving it. A holder marks
its environment with the lock's directory, and its child processes do not
take that lock again: a nested shared request behind a waiting exclusive one
would wait forever. A nested exclusive request therefore runs under the
caller's hold, and says so. A host without `fcntl` (Windows) takes no lock.
"""

from __future__ import annotations

import contextlib
import os
import pathlib
import time
from typing import Iterator

try:
    import fcntl
except ImportError:  # Windows
    fcntl = None

HELD = "BADC_LOAD_LOCK_HELD"


def held_directories(marker: str, home: str) -> list[str]:
    """The lock directories a `HELD` value names. A holder that marks no
    directory, `shared` or `exclusive`, holds the home lock."""
    return [home if h in ("shared", "exclusive") else h for h in marker.split(os.pathsep) if h]


@contextlib.contextmanager
def held(exclusive: bool, directory: pathlib.Path | None = None) -> Iterator[float]:
    """Hold the host's load lock for the block; yields the seconds waited."""
    home = str(pathlib.Path.home())
    where = str(directory or home)
    holds = os.environ.get(HELD, "")
    if fcntl is None or where in held_directories(holds, home):
        if fcntl is not None and exclusive:
            print(f"[host_load] runs under the caller's hold of {where}/.badc-load.lock, not alone", flush=True)
        yield 0.0
        return
    start = time.time()
    with open(os.path.join(where, ".badc-load.turnstile"), "a") as turnstile, open(
        os.path.join(where, ".badc-load.lock"), "a"
    ) as lock:
        fcntl.flock(turnstile, fcntl.LOCK_EX)
        fcntl.flock(lock, fcntl.LOCK_EX if exclusive else fcntl.LOCK_SH)
        fcntl.flock(turnstile, fcntl.LOCK_UN)
        os.environ[HELD] = os.pathsep.join(filter(None, [holds, where]))
        try:
            yield time.time() - start
        finally:
            if holds:
                os.environ[HELD] = holds
            else:
                del os.environ[HELD]
            fcntl.flock(lock, fcntl.LOCK_UN)
