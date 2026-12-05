#!/usr/bin/env python3
"""Build the playground's WebAssembly module into `site/`.

The crate under `wasm/` links badc from this tree for wasm32-unknown-unknown;
the module lands at `site/badc_playground.wasm`, beside the page that loads
it. `wasm-opt -Oz` shrinks it where binaryen is installed.
"""

import argparse
import gzip
import re
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
CRATE = HERE / "wasm"
MODULE = HERE / "site" / "badc_playground.wasm"
TARGET = "wasm32-unknown-unknown"
# The wasm features rustc enables for the target, by its names, and the
# wasm-opt flags that allow them. wasm-opt is told each one, so the result
# does not depend on whether the installed binaryen reads them from the module.
WASM_OPT_FLAGS = {
    "bulk-memory": "--enable-bulk-memory",
    "extended-const": "--enable-extended-const",
    "multivalue": "--enable-multivalue",
    "mutable-globals": "--enable-mutable-globals",
    "nontrapping-fptoint": "--enable-nontrapping-float-to-int",
    "reference-types": "--enable-reference-types",
    "sign-ext": "--enable-sign-ext",
    "simd128": "--enable-simd",
    "tail-call": "--enable-tail-call",
}


def wasm_opt_features() -> list[str]:
    out = subprocess.run(
        ["rustc", "--print", "cfg", "--target", TARGET],
        cwd=CRATE, check=True, capture_output=True, text=True,
    ).stdout
    names = re.findall(r'target_feature="([^"]+)"', out)
    unknown = [n for n in names if n not in WASM_OPT_FLAGS]
    if unknown:
        sys.exit(f"build.py: no wasm-opt flag for the target features {unknown}")
    return [WASM_OPT_FLAGS[n] for n in names]


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--target-dir", type=Path, default=CRATE / "target")
    ap.add_argument("--no-opt", action="store_true", help="skip wasm-opt")
    args = ap.parse_args()
    target_dir = args.target_dir.resolve()
    # The crate's .cargo/config.toml sets the module's stack size, so cargo
    # runs from the crate's directory.
    cmd = ["cargo", "build", "--release", "--locked", "--target", TARGET]
    subprocess.run(cmd + ["--target-dir", str(target_dir)], cwd=CRATE, check=True)
    shutil.copyfile(target_dir / TARGET / "release" / "badc_playground_wasm.wasm", MODULE)
    if not args.no_opt and shutil.which("wasm-opt"):
        flags = wasm_opt_features()
        subprocess.run(["wasm-opt", "-Oz", *flags, str(MODULE), "-o", str(MODULE)], check=True)
    data = MODULE.read_bytes()
    packed = len(gzip.compress(data, 9))
    print(f"{MODULE.relative_to(HERE)}: {len(data)} bytes, {packed} gzipped")
    return 0


if __name__ == "__main__":
    sys.exit(main())
