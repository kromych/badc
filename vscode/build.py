#!/usr/bin/env python3
"""Stage playground runtime assets for the VS Code extension and optionally build a .vsix.

Runs `playground/build.py` when the WASM module is missing (or `--rebuild-wasm`
is passed), copies the shared playground runtime modules into `vscode/runtime/`
with `{"type": "module"}`, validates extension manifests and grammars, and with
`--vsix` writes a self-contained `.vsix` archive under `vscode/dist/`.
"""

import argparse
import json
import shutil
import subprocess
import sys
import xml.sax.saxutils as xml_escape
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent
PLAYGROUND = REPO / "playground"
PLAYGROUND_SITE = PLAYGROUND / "site"
RUNTIME_DIR = HERE / "runtime"
DIST_DIR = HERE / "dist"

RUNTIME_FILES = (
    "badc_playground.wasm",
    "worker.js",
    "protocol.js",
    "highlight.js",
    "starters.js",
    "examples.js",
    "projects.js",
    "share.js",
    "sign.js",
    "transfer.js",
)

EXTENSION_DIRS = ("src", "syntaxes", "languages", "snippets", "media", "walkthrough", "runtime")
EXTENSION_ROOT_FILES = ("package.json", "README.md")


def ensure_playground_built(rebuild: bool, no_opt: bool) -> None:
    wasm = PLAYGROUND_SITE / "badc_playground.wasm"
    examples = PLAYGROUND_SITE / "examples.js"
    if rebuild or not wasm.is_file() or not examples.is_file():
        cmd = [sys.executable, str(PLAYGROUND / "build.py")]
        if no_opt:
            cmd.append("--no-opt")
        subprocess.run(cmd, cwd=REPO, check=True)


def stage_runtime() -> None:
    RUNTIME_DIR.mkdir(parents=True, exist_ok=True)
    for name in RUNTIME_FILES:
        src = PLAYGROUND_SITE / name
        if not src.is_file():
            sys.exit(f"build.py: missing {src.relative_to(REPO)} (run playground/build.py first)")
        shutil.copyfile(src, RUNTIME_DIR / name)
    (RUNTIME_DIR / "package.json").write_text('{\n  "type": "module"\n}\n', encoding="utf-8")
    wasm_size = (RUNTIME_DIR / "badc_playground.wasm").stat().st_size
    print(f"staged {len(RUNTIME_FILES)} runtime files into vscode/runtime/ (wasm: {wasm_size} B)")


def validate_manifest() -> dict:
    pkg_path = HERE / "package.json"
    pkg = json.loads(pkg_path.read_text(encoding="utf-8"))
    for key in ("name", "displayName", "version", "publisher", "main", "engines", "contributes"):
        if key not in pkg:
            sys.exit(f"package.json: missing required key `{key}`")

    referenced = [pkg["main"]]
    if "icon" in pkg:
        referenced.append(pkg["icon"])
    contributes = pkg["contributes"]
    for lang in contributes.get("languages", []):
        if "configuration" in lang:
            referenced.append(lang["configuration"])
    for g in contributes.get("grammars", []):
        referenced.append(g["path"])
    for s in contributes.get("snippets", []):
        referenced.append(s["path"])
    for wt in contributes.get("walkthroughs", []):
        for step in wt.get("steps", []):
            md = step.get("media", {}).get("markdown")
            if md:
                referenced.append(md)

    for rel in referenced:
        target = (HERE / rel).resolve()
        if not target.is_file():
            sys.exit(f"package.json: referenced file does not exist: {rel}")
        if target.suffix == ".json":
            json.loads(target.read_text(encoding="utf-8"))
    return pkg


def build_content_types_xml() -> str:
    return (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">\n'
        '  <Default Extension=".json" ContentType="application/json"/>\n'
        '  <Default Extension=".js" ContentType="application/javascript"/>\n'
        '  <Default Extension=".mjs" ContentType="application/javascript"/>\n'
        '  <Default Extension=".cjs" ContentType="application/javascript"/>\n'
        '  <Default Extension=".wasm" ContentType="application/wasm"/>\n'
        '  <Default Extension=".md" ContentType="text/markdown"/>\n'
        '  <Default Extension=".svg" ContentType="image/svg+xml"/>\n'
        '  <Default Extension=".txt" ContentType="text/plain"/>\n'
        '  <Default Extension=".vsixmanifest" ContentType="text/xml"/>\n'
        '</Types>\n'
    )


def build_vsix_manifest(pkg: dict) -> str:
    pub = xml_escape.escape(pkg["publisher"])
    name = xml_escape.escape(pkg["name"])
    ver = xml_escape.escape(pkg["version"])
    display = xml_escape.escape(pkg["displayName"])
    desc = xml_escape.escape(pkg.get("description", ""))
    tags = xml_escape.escape(",".join(pkg.get("keywords", [])))
    cats = xml_escape.escape(",".join(pkg.get("categories", [])))
    vscode_engine = xml_escape.escape(pkg["engines"]["vscode"])
    repo_url = xml_escape.escape(pkg.get("repository", {}).get("url", ""))
    icon_asset = (
        f'    <Asset Type="Microsoft.VisualStudio.Services.Icons.Default" '
        f'Path="extension/{xml_escape.escape(pkg["icon"])}" Addressable="true" />\n'
        if "icon" in pkg
        else ""
    )
    return (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011">\n'
        '  <Metadata>\n'
        f'    <Identity Language="en-US" Id="{name}" Version="{ver}" Publisher="{pub}" />\n'
        f'    <DisplayName>{display}</DisplayName>\n'
        f'    <Description xml:space="preserve">{desc}</Description>\n'
        f'    <Tags>{tags}</Tags>\n'
        f'    <Categories>{cats}</Categories>\n'
        '    <Properties>\n'
        f'      <Property Id="Microsoft.VisualStudio.Code.Engine" Value="{vscode_engine}" />\n'
        f'      <Property Id="Microsoft.VisualStudio.Services.Links.Source" Value="{repo_url}" />\n'
        '    </Properties>\n'
        '  </Metadata>\n'
        '  <Installation>\n'
        '    <InstallationTarget Id="Microsoft.VisualStudio.Code" />\n'
        '  </Installation>\n'
        '  <Dependencies />\n'
        '  <Assets>\n'
        '    <Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true" />\n'
        '    <Asset Type="Microsoft.VisualStudio.Services.Content.Details" Path="extension/README.md" Addressable="true" />\n'
        '    <Asset Type="Microsoft.VisualStudio.Services.Content.License" Path="extension/LICENSE" Addressable="true" />\n'
        f'{icon_asset}'
        '  </Assets>\n'
        '</PackageManifest>\n'
    )


def package_vsix(pkg: dict) -> Path:
    DIST_DIR.mkdir(parents=True, exist_ok=True)
    out_path = DIST_DIR / f'{pkg["name"]}-{pkg["version"]}.vsix'
    with zipfile.ZipFile(out_path, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
        zf.writestr("[Content_Types].xml", build_content_types_xml())
        zf.writestr("extension.vsixmanifest", build_vsix_manifest(pkg))

        for fname in EXTENSION_ROOT_FILES:
            zf.write(HERE / fname, f"extension/{fname}")
        license_path = REPO / "LICENSE"
        if license_path.is_file():
            zf.write(license_path, "extension/LICENSE")

        for sub in EXTENSION_DIRS:
            base = HERE / sub
            if not base.is_dir():
                continue
            for f in sorted(base.rglob("*")):
                if f.is_file():
                    rel = f.relative_to(HERE).as_posix()
                    zf.write(f, f"extension/{rel}")

    print(f"wrote {out_path.relative_to(REPO)} ({out_path.stat().st_size} bytes)")
    return out_path


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--rebuild-wasm", action="store_true", help="always rebuild playground/wasm")
    ap.add_argument("--no-opt", action="store_true", help="pass --no-opt to playground/build.py")
    ap.add_argument("--vsix", action="store_true", help="package an installable .vsix under vscode/dist/")
    args = ap.parse_args()

    ensure_playground_built(args.rebuild_wasm, args.no_opt)
    stage_runtime()
    pkg = validate_manifest()
    if args.vsix:
        package_vsix(pkg)
    return 0


if __name__ == "__main__":
    sys.exit(main())
