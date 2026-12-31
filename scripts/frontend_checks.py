#!/usr/bin/env python3
"""Build and test the optional frontends with the same filters on every host."""

from __future__ import annotations

import argparse
import subprocess
import sys
from pathlib import Path

FEATURES = "full modula2 hare c3 zig fortran rust"
FILTERS = (
    "m2::", "hare::", "c3::", "zig::", "fortran::", "rust::",
    "c5::tests::vm_debugger", "c5::tests::wasm::frontends_",
)
CLI = (
    "cli_modula2", "cli_hare_smoke", "cli_c3", "cli_zig", "cli_fortran",
    "cli_rust", "rust_programs", "cli_wasm_frontends", "cli_variadic_calls",
    "cli_hello",
)
# The tests of the Rust frontend take as long as those of all others, so CI
# runs the two groups side by side.
RUST = ("rust::", "cli_rust", "rust_programs")
GROUPS = ("all", "rust", "others")
STEPS = ("build", "unit", "cli", "debug-unit", "debug-cli", "clippy", "doc", "dist")


def chosen(tests: tuple[str, ...], group: str) -> list[str]:
    return [t for t in tests if group == "all" or (t in RUST) == (group == "rust")]


def command(
    step: str, target_dir: str | None = None, target: str | None = None, group: str = "all"
) -> list[str]:
    flags = ["--locked", "--features", "full rust" if group == "rust" else FEATURES]
    if target_dir:
        flags += ["--target-dir", target_dir]
    if step == "dist":
        if not target:
            raise ValueError("dist needs --target")
        return ["cargo", "build", *flags, "--profile", "dist", "--target", target, "--verbose"]
    if target:
        raise ValueError("only dist takes --target")
    if step == "clippy":
        return ["cargo", "clippy", *flags, "--all-targets", "--", "-D", "warnings"]
    if step == "doc":
        return ["cargo", "doc", *flags, "--no-deps", "--document-private-items"]
    if not step.startswith("debug-"):
        flags.insert(0, "--release")
    if step == "build":
        return ["cargo", "build", *flags]
    tests = [sys.executable, "scripts/cargo_test.py", *flags]
    if step in ("unit", "debug-unit"):
        return [*tests, "--lib", "--", *chosen(FILTERS, group)]
    if step in ("cli", "debug-cli"):
        return [*tests, *(arg for name in chosen(CLI, group) for arg in ("--test", name))]
    raise ValueError(step)


def self_test() -> None:
    for suite in ("unit", "cli"):
        release = command(suite, "target/frontends")
        debug = command("debug-" + suite, "target/frontends")
        release.remove("--release")
        assert release == debug
        assert debug[1] == "scripts/cargo_test.py" and "--locked" in debug
    for tests in (FILTERS, CLI):
        parts = [chosen(tests, group) for group in ("rust", "others")]
        assert all(parts) and sorted(parts[0] + parts[1]) == sorted(chosen(tests, "all"))
    assert set(RUST) <= set(FILTERS + CLI)
    root = Path(__file__).resolve().parents[1]
    assert all((root / "tests" / (name + ".rs")).is_file() for name in CLI)
    dist = command("dist", "target/x", "aarch64-apple-darwin")
    assert dist[dist.index("--profile") + 1] == "dist"
    for step in ("build", "debug-unit", "debug-cli", "clippy", "doc"):
        args = command(step, "target/x")
        for flag in ("--target-dir", "--features"):
            assert args[args.index(flag) + 1] == dist[dist.index(flag) + 1]


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("step", choices=STEPS, nargs="?")
    parser.add_argument("--target-dir")
    parser.add_argument("--target")
    parser.add_argument("--group", choices=GROUPS, default="all")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return 0
    if not args.step:
        parser.error("a step is required")
    try:
        cmd = command(args.step, args.target_dir, args.target, args.group)
    except ValueError as exc:
        parser.error(str(exc))
    print("+", subprocess.list2cmdline(cmd), flush=True)
    return subprocess.call(cmd)


if __name__ == "__main__":
    sys.exit(main())
