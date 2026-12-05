"""Hare standard library tests the host's `env` refuses.

Hare's os::exec starts a program with execveat(fd, "", argv, envp,
AT_EMPTY_PATH), so the program's file is /dev/fd/N. uutils' multicall env
takes the utility from that name and refuses ("Requested utility `4` does not
match executable name"); GNU env does not look. With uutils' env the tests
that run env fail on the host, whatever compiled them.
"""

from __future__ import annotations

import re
import shutil
import subprocess

EXEC_ENV_TESTS = {"os::exec::env", "os::exec::args"}


def env_is_uutils() -> bool:
    env = shutil.which("env")
    if env is None:
        return False
    out = subprocess.run([env, "--version"], capture_output=True, text=True)
    return "uutils" in out.stdout + out.stderr


def failed_tests(output: str) -> list[str]:
    """The tests a Hare test runner lists under `Failures:`."""
    _, _, failures = output.partition("\nFailures:\n")
    return re.findall(r"(?m)^([A-Za-z_][\w:]*): \S+:\d+:\d+: ", failures)


def refused_by_env(output: str) -> list[str]:
    """The failed tests of a run when each is one the host's uutils env
    refuses; empty when any other test failed or `env` is not uutils'."""
    failed = failed_tests(output)
    if failed and set(failed) <= EXEC_ENV_TESTS and env_is_uutils():
        return failed
    return []
