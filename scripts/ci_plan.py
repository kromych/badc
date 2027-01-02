#!/usr/bin/env python3
"""Choose what a CI run tests, from what runs that passed have tested.

The `verified` job of .github/workflows/ci.yml runs `plan`, which writes the
job's outputs: `plan`, the rows of the jobs `test` and `frontends`,
whether the jobs on the `snapshots` and the `features` run, and the tag for
which the jobs on the `packages` make them, if they do.

* `plan=none` where a run passed on this very tree. `run` and `head` are that
  run and the head commit it ran for.
* `plan=partial` where a run that passed has tested this code generator and
  back end: the sources `CODEGEN` names, byte for byte. The tests of the other
  parts that differ from what that run had run on Linux x86-64, and nothing
  that builds other programs with badc does.
* `plan=full` otherwise, for a run started by hand, and where GitHub does not
  answer.

The packages are made unless a run that passed has made them from the same
sources, those that `PACKAGES` names, whatever else the run tests.

`record` writes the file that a run uploads under the name `plan` looks for.
The record counts once its run has succeeded, so a failed or canceled run
leaves the next one the same work. Comparing contents and not commits needs
no base commit, and holds over merges and rebases.

Runs for a fork's pull request are not taken: the fork has its own copy of the
workflow, which can upload any name.

    python3 scripts/ci_plan.py plan >> "$GITHUB_OUTPUT"
    python3 scripts/ci_plan.py record tested/parts.json
"""

from __future__ import annotations

import argparse
import hashlib
import io
import json
import os
import re
import subprocess
import sys
import tomllib
import zipfile
from pathlib import Path
from typing import Callable, Iterable

CODEGEN = ("src/badc_codegen/", "src/badc_backend/", "rust-toolchain.toml")
# What every frontend is built from or tested with.
SHARED = ("src/", "libc/", "tests/common/", "examples/", "build.rs", "Cargo.toml", "Cargo.lock",
          "scripts/cargo_test.py")
RUST = ("src/rust/", "src/cli/rust", "tests/rust", "tests/cli_rust", "demos/rust/", "hello.rs")
OTHERS = tuple(
    path
    for name, demo in (("c3", "c3"), ("fortran", "fortran"), ("hare", "hare"), ("m2", "modula2"),
                       ("zig", "zig"))
    for path in (f"src/{name}/", f"src/cli/{name}", f"tests/cli_{demo}", f"demos/{demo}/")
) + ("hello.c3", "hello.f90", "hello.ha", "hello.mod", "hello.zig", "tests/cli_wasm_frontends")
C = ("src/c5/", "tests/", "hello.c", "scripts/snapshots.py")
FRONTENDS = ("scripts/frontend_checks.py",)
PACKAGES = ("packaging/", "scripts/packages.py", "scripts/package_share.py",
            "scripts/build_drivers.py", "scripts/archive_drivers.sh", "scripts/badr_cargo.py",
            ".github/workflows/build-packages.yml", "hello.", "tests/perf/", "playground/examples/",
            "src/cli/usage.rs")
PLAYGROUND = ("playground/wasm/", "scripts/feature_combos.py", "scripts/backend_layers.py")


def parts_of(path: str) -> set[str]:
    """The parts that a file of the repository belongs to."""
    if path.startswith(CODEGEN):
        return {"codegen"}
    if path.startswith(RUST):
        return {"rust", "features"}
    if path.startswith(OTHERS):
        return {"others", "features"}
    if path.startswith("src/c5/"):
        return {"c", "features"}
    if path.startswith(SHARED):
        return {"c", "others", "rust", "features"}
    if path.startswith(C):
        return {"c"}
    if path.startswith(FRONTENDS):
        return {"others", "rust"}
    if path.startswith(PLAYGROUND):
        return {"features"}
    return set()


PARTS = ("codegen", "c", "others", "rust", "features")
LINUX = "ubuntu-latest"
RUNNERS = (LINUX, "ubuntu-24.04-arm", "macos-latest", "windows-latest", "windows-11-arm")
# The unit tests of the library, and the tests in `tests/` with the others.
TEST_PARTS = ("unit", "cli")
# The caps on the registers of a bank. N=1 leaves too few for some calls.
CAPS = (2, 3, 5, 7, 8, 9, 16)


def rows(plan: str, changed: list[str]) -> dict[str, str]:
    """The outputs of a run that tests the parts `changed`."""
    test, frontends = [], []
    if plan == "full":
        test = [{"os": os, "part": part, "pressure": 0} for os in RUNNERS for part in TEST_PARTS]
        test += [{"os": os, "pressure": n} for os in RUNNERS[:2] for n in CAPS]
        # The x86-64 scratch pair first in the bank, two registers beside it:
        # each site that takes scratch meets a register that holds a value,
        # which the caps alone do not reach.
        test.append({"os": LINUX, "pressure": 4, "scratch_first": True})
    elif "c" in changed:
        test = [{"os": LINUX, "part": part, "pressure": 0} for part in TEST_PARTS]
    for part, groups in (("others", ("others", "suites")), ("rust", ("rust", "rust-cli"))):
        for group in groups if part in changed else ():
            # On Windows the suites are short, and follow the tests.
            runners = [r for r in RUNNERS if group != "suites" or not r.startswith("windows")]
            runners = runners if plan == "full" else [LINUX]
            frontends += [{"os": runner, "group": group} for runner in runners]
    return {
        "plan": plan,
        "test": json.dumps(test),
        "frontends": json.dumps(frontends),
        "snapshots": json.dumps("c" in changed),
        "features": json.dumps("features" in changed),
    }


def digests(listing: Iterable[str]) -> dict[str, str]:
    """The digest of each part, and that of the packages, over its lines of
    `git ls-tree -r`: mode, type, object, and path."""
    found = {part: hashlib.sha256() for part in (*PARTS, "packages")}
    for line in listing:
        path = line.partition("\t")[2]
        for part in parts_of(path) | ({"packages"} if path.startswith(PACKAGES) else set()):
            found[part].update(line.encode() + b"\n")
    return {part: digest.hexdigest()[:40] for part, digest in found.items()}


def git(*args: str) -> str:
    return subprocess.run(["git", *args], check=True, capture_output=True, text=True).stdout


def head_digests() -> dict[str, str]:
    return digests(git("-c", "core.quotePath=off", "ls-tree", "-r", "HEAD").splitlines())


def api(path: str) -> bytes:
    url = f"repos/{os.environ['GITHUB_REPOSITORY']}/{path}"
    return subprocess.run(["gh", "api", url], check=True, capture_output=True).stdout


def passed(name: str, get: Callable[[str], bytes]) -> dict | None:
    """The newest artifact `name` of a run of this repository that passed."""
    found = json.loads(get(f"actions/artifacts?name={name}&per_page=100"))["artifacts"]
    for artifact in found:
        run = artifact["workflow_run"]
        if artifact["expired"] or run["head_repository_id"] != run["repository_id"]:
            continue
        if json.loads(get(f"actions/runs/{run['id']}"))["conclusion"] == "success":
            return artifact
    return None


def release_tag() -> str:
    """The tag that the version of the crate will have."""
    with open("Cargo.toml", "rb") as manifest:
        return f"v{tomllib.load(manifest)['package']['version']}"


def plan(event: str, tree: str, now: dict[str, str], get: Callable[[str], bytes]) -> dict[str, str]:
    full = {**rows("full", list(PARTS)), "packages": release_tag()}
    if event == "workflow_dispatch":
        return full
    try:
        if event == "push" and (same := passed(f"tested-tree-{tree}", get)):
            run = same["workflow_run"]
            return {**rows("none", []), "packages": "", "run": str(run["id"]), "head": run["head_sha"]}
        if passed(f"tested-packages-{now['packages']}", get):
            full["packages"] = ""
        before = passed(f"tested-codegen-{now['codegen']}", get)
        if before is None:
            return full
        with zipfile.ZipFile(io.BytesIO(get(f"actions/artifacts/{before['id']}/zip"))) as archive:
            had = json.loads(archive.read("parts.json"))
    except (subprocess.CalledProcessError, ValueError, KeyError, zipfile.BadZipFile) as e:
        print(f"ci_plan: the lookup failed, so everything runs: {e}", file=sys.stderr)
        return full
    changed = [part for part in PARTS if had.get(part) != now[part]]
    return full if "codegen" in changed else {**rows("partial", changed), "packages": full["packages"]}


def self_test() -> None:
    assert parts_of("src/badc_codegen/ssa/native.rs") == {"codegen"}
    assert parts_of("src/rust/parser/item.rs") == {"rust", "features"}
    assert parts_of("src/cli/rust_library.rs") == parts_of("src/rust/mod.rs")
    assert parts_of("src/cli/hare_build.rs") == parts_of("src/zig/mod.rs") == {"others", "features"}
    assert parts_of("src/c5/lexer.rs") == {"c", "features"}
    assert parts_of("src/cli/args.rs") == parts_of("libc/include/stdio.h") == set(PARTS[1:])
    assert parts_of("tests/snapshots/a.asm") == {"c"}
    for path in ("doc/testing.md", "README.md", "packaging/check.sh", ".github/workflows/ci.yml"):
        assert parts_of(path) == set(), path
    # Each source file is tested by some part, and each prefix names something.
    files = git("ls-files").splitlines()
    for path in files:
        assert parts_of(path) or not path.startswith(("src/", "libc/", "tests/")), path
    for prefix in (*CODEGEN, *SHARED, *RUST, *OTHERS, *C, *FRONTENDS, *PLAYGROUND, *PACKAGES):
        assert any(path.startswith(prefix) for path in files), prefix

    base = ["100644 blob 1\tsrc/badc_codegen/a.rs", "100644 blob 2\tsrc/rust/b.rs",
            "100644 blob 3\tdoc/c.md", "100644 blob 4\tsrc/cli/args.rs"]
    was = digests(base)
    assert digests([*base[:2], "100644 blob 9\tdoc/c.md", base[3]]) == was
    rust = digests([base[0], "100644 blob 9\tsrc/rust/b.rs", *base[2:]])
    assert [p for p in PARTS if rust[p] != was[p]] == ["rust", "features"]

    packed = io.BytesIO()
    with zipfile.ZipFile(packed, "w") as archive:
        archive.writestr("parts.json", json.dumps(was))

    def server(conclusion: str = "success", fork: bool = False, tree: str = "") -> Callable:
        run = {"id": 7, "head_sha": "abc", "repository_id": 1, "head_repository_id": 2 if fork else 1}

        def get(path: str) -> bytes:
            if path == "actions/artifacts/5/zip":
                return packed.getvalue()
            if path == "actions/runs/7":
                return json.dumps({"conclusion": conclusion}).encode()
            name = path.partition("name=")[2].partition("&")[0]
            known = name in (f"tested-codegen-{was['codegen']}", f"tested-packages-{was['packages']}",
                             f"tested-tree-{tree}")
            found = [{"id": 5, "expired": False, "workflow_run": run}] if known else []
            return json.dumps({"artifacts": found}).encode()

        return get

    full = plan("workflow_dispatch", "t", was, server(tree="t"))
    test, frontends = json.loads(full["test"]), json.loads(full["frontends"])
    assert full["plan"] == "full" and len(test) == 10 + 14 + 1 and len(frontends) == 15 + 3
    assert full["snapshots"] == full["features"] == "true"
    same = plan("pull_request", "t", was, server())
    assert re.fullmatch(r"v\d+\.\d+\.\d+", full["packages"])
    nothing = {"test": "[]", "frontends": "[]", "snapshots": "false", "features": "false", "packages": ""}
    assert same == {"plan": "partial", **nothing}
    some = plan("pull_request", "t", rust, server())
    assert [r["group"] for r in json.loads(some["frontends"])] == ["rust", "rust-cli"]
    assert {r["os"] for r in json.loads(some["frontends"])} == {LINUX}
    assert (some["test"], some["snapshots"], some["features"]) == ("[]", "false", "true")
    assert plan("push", "t", was, server(tree="t")) == {
        "plan": "none", **nothing, "run": "7", "head": "abc"}
    recipe = digests([*base, "100644 blob 5\tpackaging/check.sh"])
    assert plan("pull_request", "t", recipe, server()) == {**same, "packages": full["packages"]}
    assert plan("pull_request", "t", was, server("failure")) == full
    assert plan("pull_request", "t", was, server(fork=True)) == full
    other = digests(["100644 blob 8\tsrc/badc_codegen/a.rs", *base[1:]])
    assert plan("pull_request", "t", other, server()) == {**full, "packages": ""}

    def unreachable(path: str) -> bytes:
        raise subprocess.CalledProcessError(1, path)

    assert plan("push", "t", was, unreachable) == full


def main() -> int:
    parser = argparse.ArgumentParser(description=__doc__.partition("\n")[0])
    parser.add_argument("--self-test", action="store_true")
    steps = parser.add_subparsers(dest="step")
    steps.add_parser("plan")
    steps.add_parser("record").add_argument("file", type=Path)
    args = parser.parse_args()
    if args.self_test:
        self_test()
        return 0
    if args.step == "record":
        args.file.parent.mkdir(parents=True, exist_ok=True)
        args.file.write_text(json.dumps(head_digests(), indent=1) + "\n")
        return 0
    if args.step != "plan":
        parser.error("plan, record, or --self-test")
    tree = git("rev-parse", "HEAD^{tree}").strip()
    chosen = plan(os.environ["GITHUB_EVENT_NAME"], tree, head_digests(), api)
    for key, value in chosen.items():
        print(f"{key}={value}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
