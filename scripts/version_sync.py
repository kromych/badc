#!/usr/bin/env python3
"""Check that the compiler crates and VS Code extension share one version.

    python3 scripts/version_sync.py --check
    python3 scripts/version_sync.py --self-test

`--check` names the file and exits 1 on a version mismatch. All three
crates identify the producer of an object by their own package version.
Published dependencies must pin the lower crates to that exact version.
"""

from __future__ import annotations

import json
import re
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
BACKEND = "src/badc_backend/Cargo.toml"
CODEGEN = "src/badc_codegen/Cargo.toml"
DEPENDENCIES = {
    "Cargo.toml": ("badc_backend", "badc_codegen"),
    BACKEND: ("badc_codegen",),
    CODEGEN: (),
}


def manifest_versions(text: str) -> tuple[str | None, dict[str, str]]:
    """Read the package version and inline dependency pins used in our manifests."""
    section = ""
    version = None
    pins = {}
    for line in text.splitlines():
        line = line.partition("#")[0].strip()
        if line.startswith("["):
            section = line
        elif section == "[package]":
            if m := re.match(r'version\s*=\s*"([^"]+)"', line):
                version = m.group(1)
        elif section == "[dependencies]":
            if m := re.match(r'([\w-]+)\s*=\s*\{(.*)\}', line):
                pin = re.search(r'(?:^|,)\s*version\s*=\s*"([^"]+)"', m.group(2))
                if pin:
                    pins[m.group(1)] = pin.group(1)
    return version, pins


def mismatch(manifests: dict[str, str], package_json: str) -> str | None:
    packages = {name: manifest_versions(text) for name, text in manifests.items()}
    crate, _ = packages["Cargo.toml"]
    extension = json.loads(package_json).get("version")
    if crate is None:
        return "Cargo.toml has no [package] version"
    if extension != crate:
        return f"vscode/package.json is {extension}, Cargo.toml is {crate}"
    for name, dependencies in DEPENDENCIES.items():
        actual, pins = packages[name]
        if actual != crate:
            return f"{name} is {actual}, Cargo.toml is {crate}"
        for dep in dependencies:
            pin = pins.get(dep)
            if pin != f"={crate}":
                found = repr(pin) if pin is not None else "no version"
                return f"{name} specifies {found} for {dep}, expected '={crate}'"
    return None


def self_test() -> int:
    package = '[package]\nversion = "1.2.3"\n[dependencies]\n'
    backend = 'badc_backend = { path = "src/badc_backend", version = "=1.2.3", default-features = false }\n'
    codegen = 'badc_codegen = { version = "=1.2.3" }\n'
    manifests = {
        "Cargo.toml": package + backend + codegen,
        BACKEND: package + codegen,
        CODEGEN: package,
    }
    extension = '{"version": "1.2.3"}'
    assert mismatch(manifests, extension) is None
    assert manifest_versions(package + "# " + backend + "[dev-dependencies]\n" + codegen) == (
        "1.2.3", {}
    )
    assert mismatch(manifests, '{"version": "1.2.2"}') == (
        "vscode/package.json is 1.2.2, Cargo.toml is 1.2.3"
    )
    missing = {"Cargo.toml": '[dependencies]\nversion = "1"\n'}
    assert mismatch(missing, "{}") == "Cargo.toml has no [package] version"
    old = {**manifests, CODEGEN: package.replace("1.2.3", "1.2.2")}
    assert mismatch(old, extension) == f"{CODEGEN} is 1.2.2, Cargo.toml is 1.2.3"
    for name, row, dep in [
        ("Cargo.toml", backend, "badc_backend"),
        ("Cargo.toml", codegen, "badc_codegen"),
        (BACKEND, codegen, "badc_codegen"),
    ]:
        for bad, found in [
            (row.replace("=1.2.3", "=1.2.2"), "'=1.2.2'"),
            (row.replace("=1.2.3", "1.2.3"), "'1.2.3'"),
            (f'{dep} = {{ path = "src/{dep}" }}\n', "no version"),
            ("", "no version"),
        ]:
            changed = {**manifests, name: manifests[name].replace(row, bad)}
            assert mismatch(changed, extension) == (
                f"{name} specifies {found} for {dep}, expected '=1.2.3'"
            )
    return 0


def main(argv: list[str]) -> int:
    if argv == ["--self-test"]:
        return self_test()
    if argv != ["--check"]:
        print(__doc__, file=sys.stderr)
        return 2
    problem = mismatch(
        {name: (REPO_ROOT / name).read_text() for name in DEPENDENCIES},
        (REPO_ROOT / "vscode" / "package.json").read_text(),
    )
    if problem:
        print(f"version_sync: {problem}", file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
