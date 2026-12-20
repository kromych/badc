#!/usr/bin/env python3
"""Check that the VS Code extension carries the crate's version.

    python3 scripts/version_sync.py --check
    python3 scripts/version_sync.py --self-test

`--check` exits 1, naming both versions, when `vscode/package.json` and the
`[package]` version in `Cargo.toml` differ.
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]


def crate_version(cargo_toml: str) -> str | None:
    in_package = False
    for line in cargo_toml.splitlines():
        header = re.match(r"\s*\[([^\]]+)\]", line)
        if header:
            in_package = header.group(1).strip() == "package"
            continue
        m = re.match(r'\s*version\s*=\s*"([^"]+)"', line)
        if in_package and m:
            return m.group(1)
    return None


def mismatch(cargo_toml: str, package_json: str) -> str | None:
    crate = crate_version(cargo_toml)
    extension = json.loads(package_json).get("version")
    if crate is None:
        return "Cargo.toml has no [package] version"
    if extension != crate:
        return f"vscode/package.json is {extension}, Cargo.toml is {crate}"
    return None


def self_test() -> int:
    cargo = '[package]\nname = "badc"\nversion = "1.2.3"\n\n[dependencies]\nx = { version = "9" }\n'
    assert crate_version(cargo) == "1.2.3"
    assert mismatch(cargo, '{"version": "1.2.3"}') is None
    assert mismatch(cargo, '{"version": "1.2.2"}') == "vscode/package.json is 1.2.2, Cargo.toml is 1.2.3"
    assert mismatch("[dependencies]\nversion = \"1\"\n", "{}") == "Cargo.toml has no [package] version"
    return 0


def main(argv: list[str]) -> int:
    if argv == ["--self-test"]:
        return self_test()
    if argv != ["--check"]:
        print(__doc__, file=sys.stderr)
        return 2
    problem = mismatch(
        (REPO_ROOT / "Cargo.toml").read_text(),
        (REPO_ROOT / "vscode" / "package.json").read_text(),
    )
    if problem:
        print(f"version_sync: {problem}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
