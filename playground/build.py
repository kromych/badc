#!/usr/bin/env python3
"""Build the playground's WebAssembly module into `site/`.

The crate under `wasm/` links badc from this tree for wasm32-unknown-unknown;
the module lands at `site/badc_playground.wasm`, beside the page that loads
it. `wasm-opt -Oz` shrinks it where binaryen is installed.
"""

import argparse
import gzip
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
CRATE = HERE / "wasm"
MODULE = HERE / "site" / "badc_playground.wasm"
TARGET = "wasm32-unknown-unknown"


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
        subprocess.run(["wasm-opt", "-Oz", str(MODULE), "-o", str(MODULE)], check=True)
    data = MODULE.read_bytes()
    packed = len(gzip.compress(data, 9))
    print(f"{MODULE.relative_to(HERE)}: {len(data)} bytes, {packed} gzipped")
    return 0


if __name__ == "__main__":
    sys.exit(main())
