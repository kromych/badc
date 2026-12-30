#!/usr/bin/env python3
"""Build the playground's WebAssembly module and examples into `site/`.

The crate under `wasm/` links badc from this tree for wasm32-unknown-unknown;
the module lands at `site/badc_playground.wasm`, beside the page that loads
it. `wasm-opt -Oz` shrinks it where binaryen is installed. The examples under
`examples/` land in `site/examples.js`.
"""

import argparse
import gzip
import hashlib
import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
CRATE = HERE / "wasm"
MODULE = HERE / "site" / "badc_playground.wasm"
EXAMPLES = HERE / "examples"
EXAMPLES_JS = HERE / "site" / "examples.js"
EXAMPLE_FILES = HERE / "site" / "examples"
LIMITS_JS = HERE / "site" / "limits.js"
# The languages an example may come in, in the order the page offers them.
LANGS = ("c", "modula2", "hare", "c3", "zig", "fortran", "rust", "asm")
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


def lead_first(lang: str, files: list[dict]) -> list[dict]:
    """The files with the one the editor opens first: the assembly source, or
    `main.*`, the root of a Rust library, the Modula-2 program module, or the
    Fortran `PROGRAM` unit; the language's own sources come before C ones, and
    headers last."""
    def rank(f: dict) -> int:
        name = f["name"]
        if lang == "asm":
            return 0 if name.endswith((".S", ".s")) else 1
        program = re.match(r"\s*(\(\*.*?\*\)\s*)*MODULE\s", f["content"], re.S)
        f_prog = re.search(r"(?im)^\s*program\b", f["content"])
        if (name.startswith("main.")
                or (lang == "rust" and name == "lib.rs")
                or (name.endswith(".mod") and program)
                or (lang == "fortran" and f_prog)):
            return 0
        if name.endswith(".h"):
            return 3
        return 2 if lang != "c" and name.endswith(".c") else 1
    return sorted(files, key=lambda f: (rank(f), f["name"]))


# A path beside the page, or a page of another site.
LINK = r"(https://)?[A-Za-z0-9._][A-Za-z0-9._/%#?=&-]*"


def check_data(name: str, meta: dict) -> None:
    """`data` lists the files the page downloads before the example runs, and
    `links` the pages it names beside the example."""
    kinds = {"path": r"/data/[A-Za-z0-9._-]+", "url": r"[A-Za-z0-9._/-]+",
             "label": r".*\S.*", "sha256": r"[0-9a-f]{64}"}
    for entry in meta.get("data", []):
        for key, pattern in kinds.items():
            if not re.fullmatch(pattern, str(entry.get(key))):
                sys.exit(f"{name}: data: {key} is {entry.get(key)!r}")
        for key in ("size", "downloadSize"):
            if type(entry.get(key)) is not int or entry[key] <= 0:
                sys.exit(f"{name}: data: {key} is {entry.get(key)!r}")
        if "license" in entry and not re.fullmatch(LINK, str(entry["license"])):
            sys.exit(f"{name}: data: license is {entry['license']!r}")
    for link in meta.get("links", []):
        if not link.get("label") or not re.fullmatch(LINK, str(link.get("url"))):
            sys.exit(f"{name}: links: {link!r}")


def limit(name: str) -> int:
    return int(re.search(rf"{name} = (\d+);", LIMITS_JS.read_text())[1])


def bundle_examples(extra: list[Path]) -> None:
    """Write `site/examples.js`: each example's name, mode and flags from its
    `example.json`, and the files of each language it comes in. Assembly does
    not run in the interpreter, so a run example's assembly is built. A
    language named in `flagsByLang` takes those flags instead of `flags`.
    `extra` names directories of more examples in the same layout. A version
    past the size of a saved project goes to a file of its own under
    `site/examples/`, which the page reads when the example is opened."""
    saved_bytes, saved_files = limit("MAX_SAVED_BYTES"), limit("MAX_SAVED_FILES")
    shutil.rmtree(EXAMPLE_FILES, ignore_errors=True)
    out = []
    dirs = [p for root in (EXAMPLES, *extra) for p in root.iterdir() if p.is_dir()]
    names = [d.name for d in dirs]
    twice = sorted({n for n in names if names.count(n) > 1})
    if twice:
        sys.exit(f"build.py: more than one example named {twice}")
    for d in sorted(dirs):
        meta = json.loads((d / "example.json").read_text())
        group = meta.get("group")
        if group is not None:
            if (not isinstance(group, list)
                    or not all(isinstance(s, str) and s.strip() for s in group)):
                sys.exit(f"{d.name}: group must be a list of non-empty strings")
        check_data(d.name, meta)
        flags_by_lang = meta.pop("flagsByLang", {})
        unknown = set(flags_by_lang) - {lang for lang in LANGS if (d / lang).is_dir()}
        if unknown:
            sys.exit(f"{d.name}: flagsByLang names no version in {sorted(unknown)}")
        variants = {}
        for lang in LANGS:
            if not (d / lang).is_dir():
                continue
            files = [{"name": f.relative_to(d / lang).as_posix(), "content": f.read_text()}
                     for f in sorted((d / lang).rglob("*")) if f.is_file()]
            files = lead_first(lang, files)
            variant = {"files": files}
            size = sum(len(f["content"].encode()) for f in files)
            if size > saved_bytes or len(files) > saved_files:
                text = json.dumps(files)
                digest = hashlib.sha256(text.encode()).hexdigest()[:8]
                path = EXAMPLE_FILES / f"{d.name}-{lang}-{digest}.json"
                path.parent.mkdir(exist_ok=True)
                path.write_text(text)
                variant = {"src": f"examples/{path.name}", "bytes": size}
            if lang in flags_by_lang:
                variant["flags"] = flags_by_lang[lang]
            if lang == "asm" and meta["mode"] == "run":
                variant["mode"] = "build"
            variants[lang] = variant
        out.append({"id": d.name, **meta, "variants": variants})
    out.sort(key=lambda e: (e.get("order", 100), e["id"]))
    EXAMPLES_JS.write_text(
        "// Generated by build.py from playground/examples/; do not edit.\n"
        f"export const EXAMPLE_SOURCES = {json.dumps(out, indent=1)};\n")
    print(f"{EXAMPLES_JS.relative_to(HERE)}: {len(out)} examples")


def runtime_sets(target_dir: Path) -> str:
    """Build the archives on the host so the browser can link them directly."""
    provided = os.environ.get("BADC_RUNTIME_SETS")
    if provided:
        return str(Path(provided).resolve())
    root = target_dir / "runtime-sets"
    # Fortran contributes extra C library members to the playground's pool, and
    # Rust its parsed library.
    subprocess.run(
        ["cargo", "run", "--locked", "--features", "full,fortran,rust", "--bin", "badc",
         "--target-dir", str(target_dir), "--", "--emit-runtime-sets", str(root)],
        cwd=HERE.parent, check=True,
    )
    return str(root)


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--target-dir", type=Path, default=CRATE / "target")
    ap.add_argument("--no-opt", action="store_true", help="skip wasm-opt")
    ap.add_argument("--examples-only", action="store_true",
                    help="write site/examples.js and stop")
    ap.add_argument("--extra-examples", type=Path, action="append", default=[],
                    metavar="DIR", help="also bundle the examples under DIR")
    args = ap.parse_args()
    bundle_examples(args.extra_examples)
    if args.examples_only:
        return 0
    target_dir = args.target_dir.resolve()
    # The crate's .cargo/config.toml sets the module's stack size, so cargo
    # runs from the crate's directory.
    cmd = ["cargo", "build", "--release", "--locked", "--target", TARGET]
    env = dict(os.environ, BADC_RUNTIME_SETS=runtime_sets(target_dir))
    subprocess.run(cmd + ["--target-dir", str(target_dir)], cwd=CRATE, check=True, env=env)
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
