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

A lane in a virtual machine shares the CPUs of the host the VM runs on, whose
lock its own kernel cannot reach. Its gate driver holds the host's lock for
it (`Hold`) and names a socket in `RELAY`; an exclusive holder in the VM
asks through that socket, and holds the host's lock exclusively as well
until it lets its own go.
"""

from __future__ import annotations

import contextlib
import os
import pathlib
import socket
import time
from typing import Iterator, TextIO

try:
    import fcntl
except ImportError:  # Windows
    fcntl = None

HELD = "BADC_LOAD_LOCK_HELD"
RELAY = "BADC_HOST_LOAD_RELAY"
GRANTED = b"granted\n"


def held_directories(marker: str, home: str) -> list[str]:
    """The lock directories a `HELD` value names. A holder that marks no
    directory, `shared` or `exclusive`, holds the home lock."""
    return [home if h in ("shared", "exclusive") else h for h in marker.split(os.pathsep) if h]


def lock_in(where: str, exclusive: bool) -> TextIO:
    """Lock `where`'s load lock through its turnstile; the open lock file,
    whose closing lets the lock go."""
    lock = open(os.path.join(where, ".badc-load.lock"), "a")
    with open(os.path.join(where, ".badc-load.turnstile"), "a") as turnstile:
        fcntl.flock(turnstile, fcntl.LOCK_EX)
        fcntl.flock(lock, fcntl.LOCK_EX if exclusive else fcntl.LOCK_SH)
    return lock


class Hold:
    """A hold that leaves the environment unmarked, so the processes its
    owner starts take the lock as holders of their own: a gate driver's, for
    a lane whose steps run on another kernel."""

    def __init__(self, directory: pathlib.Path | None = None):
        self.where = str(directory or pathlib.Path.home())
        self.lock: TextIO | None = None

    def take(self, exclusive: bool) -> float:
        """Lock in the given mode, letting a previous hold go first; the
        seconds waited."""
        self.release()
        start = time.time()
        self.lock = lock_in(self.where, exclusive)
        return time.time() - start

    def release(self) -> None:
        if self.lock is not None:
            self.lock.close()
            self.lock = None


def ask_host(address: str) -> socket.socket:
    """The host's lock, exclusively, through the relay at `address`, a
    socket path or `host:port`; held until the returned socket closes."""
    if address.startswith("/"):
        conn = socket.socket(socket.AF_UNIX, socket.SOCK_STREAM)
        conn.connect(address)
    else:
        host, port = address.rsplit(":", 1)
        conn = socket.create_connection((host, int(port)))
    conn.sendall(b"exclusive\n")
    if conn.recv(len(GRANTED)) != GRANTED:
        conn.close()
        raise RuntimeError(f"[host_load] {address}: the host did not grant its load lock")
    return conn


@contextlib.contextmanager
def held(exclusive: bool, directory: pathlib.Path | None = None) -> Iterator[float]:
    """Hold the host's load lock for the block; yields the seconds waited."""
    home = str(pathlib.Path.home())
    where = str(directory or home)
    holds = os.environ.get(HELD, "")
    relay = os.environ.get(RELAY, "").strip() if exclusive else ""
    if where in held_directories(holds, home):
        if exclusive:
            print(f"[host_load] runs under the caller's hold of {where}/.badc-load.lock, not alone", flush=True)
        yield 0.0
        return
    if fcntl is None and not relay:
        yield 0.0
        return
    start = time.time()
    with lock_in(where, exclusive) if fcntl else contextlib.nullcontext():
        host = ask_host(relay) if relay else None
        if host is not None:
            print(f"[host_load] the VM's host holds its load lock exclusively too, "
                  f"after {time.time() - start:.0f} s", flush=True)
        os.environ[HELD] = os.pathsep.join(filter(None, [holds, where]))
        try:
            yield time.time() - start
        finally:
            if holds:
                os.environ[HELD] = holds
            else:
                del os.environ[HELD]
            if host is not None:
                host.close()
