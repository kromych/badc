#!/usr/bin/env python3
"""Check the compiler's shared modules without building any frontend.

    python3 scripts/backend_layers.py

Compile badc_codegen on its own, then with badc_backend. The temporary
crate roots omit the driver, runtime adapters, and compatibility exports.
All features are active so a call from a language-specific path is checked
even when that frontend is optional. No test code or tools are linked.
"""

from __future__ import annotations

import os
import subprocess
import tempfile
from pathlib import Path

from feature_combos import REPO_ROOT, feature_lists


def check(out: Path) -> None:
    # Generate the symbol tables as in a Cargo build. Only metadata is
    # emitted, so the version and banner can be placeholders.
    env = dict(
        os.environ,
        CARGO_MANIFEST_DIR=str(REPO_ROOT),
        OUT_DIR=str(out),
        CARGO_PKG_VERSION="0.0.0",
    )
    rustc = [os.environ.get("RUSTC", "rustc"), "--edition=2024"]
    build = out / ("build.exe" if os.name == "nt" else "build")
    subprocess.run([*rustc, "build.rs", "-o", build], cwd=REPO_ROOT, env=env, check=True)
    subprocess.run([build], cwd=REPO_ROOT, env=env, stdout=subprocess.DEVNULL, check=True)

    manifest = (REPO_ROOT / "Cargo.toml").read_text(encoding="utf-8")
    args = [*rustc, "--crate-type=lib", "--emit=metadata", "--out-dir", out]
    args.extend(["--cfg", "badc_aarch64", "--cfg", "badc_x86_64"])
    for feature in feature_lists(manifest):
        args.extend(["--cfg", f'feature="{feature}"'])
    # Public entry points normally used by the frontends have no callers here.
    root = """#![allow(dead_code, unused_imports)]
extern crate alloc;
pub const OUTPUT_MARKER: &str = "badc";
pub const BUILD_INFO: &str = "badc";
"""
    for name in ("hash", "math", "badc_codegen", "badc_backend"):
        path = REPO_ROOT / "src" / name / "mod.rs"
        root += f'#[path = r#"{path}"#] pub mod {name};\n'
        if name.startswith("badc_"):
            print(f"Checking {name} without frontends", flush=True)
            source = out / f"{name}.rs"
            source.write_text(root, encoding="utf-8")
            subprocess.run([*args, source], cwd=REPO_ROOT, env=env, check=True)


if __name__ == "__main__":
    try:
        with tempfile.TemporaryDirectory(prefix="badc-") as tmp:
            check(Path(tmp).resolve())
    except subprocess.CalledProcessError as error:
        raise SystemExit(error.returncode)
