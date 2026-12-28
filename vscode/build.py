#!/usr/bin/env python3
"""Stage the playground's runtime for the VS Code extension, check its manifest,
and with --vsix package it.

vscode/runtime/ receives playground/worker_thread.mjs and the files of
playground/site/ the extension loads, with those they import;
playground/build.py runs first when the module is missing. The manifest's
referenced files must exist and the JSON among them parse. --vsix writes
vscode/dist/<name>-<version>.vsix, the zip layout
`code --install-extension` reads.
"""

import argparse
import json
import re
import shutil
import subprocess
import sys
import xml.sax.saxutils as xml_escape
import zipfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
REPO = HERE.parent
DIST_DIR = HERE / "dist"
PLAYGROUND = REPO / "playground"
RUNTIME_DIR = HERE / "runtime"
SITE_FILES = (
    "badc_playground.wasm",
    "worker.js",
    "protocol.js",
    "program.js",
    "traps.js",
    "highlight.js",
    "starters.js",
    "examples.js",
    "limits.js",
    "projects.js",
    "share.js",
    "sign.js",
    "transfer.js",
)

IMPORT = re.compile(r'\b(?:from|import)\s*\(?\s*"\./([\w./-]+)"')

EXTENSION_DIRS = ("src", "syntaxes", "languages", "snippets", "walkthrough", "runtime")
EXTENSION_ROOT_FILES = ("package.json", "README.md")


def with_imports(site: Path) -> list[str]:
    """SITE_FILES and what their scripts import, directly or not."""
    files = list(SITE_FILES)
    for name in files:
        if name.endswith(".js"):
            named = IMPORT.findall((site / name).read_text(encoding="utf-8"))
            files += [f for f in dict.fromkeys(named) if f not in files]
    return files


def stage_runtime(rebuild: bool, runtime: Path) -> None:
    site = PLAYGROUND / "site"
    if rebuild or not all((site / name).is_file() for name in SITE_FILES):
        subprocess.run([sys.executable, str(PLAYGROUND / "build.py")], cwd=REPO, check=True)
    if runtime == RUNTIME_DIR:
        shutil.rmtree(runtime, ignore_errors=True)
    (runtime / "site").mkdir(parents=True)
    files = with_imports(site)
    for name in files:
        shutil.copyfile(site / name, runtime / "site" / name)
    if (site / "examples").is_dir():
        shutil.copytree(site / "examples", runtime / "site" / "examples")
    shutil.copyfile(PLAYGROUND / "worker_thread.mjs", runtime / "worker_thread.mjs")
    # The page's scripts are ES modules; Node needs to be told.
    (runtime / "package.json").write_text('{ "type": "module" }\n', encoding="utf-8")
    print(f"staged {len(files) + 1} files in {runtime}")


def referenced_files(pkg: dict) -> list:
    out = [pkg["main"]] if "main" in pkg else []
    contributes = pkg["contributes"]
    out += [lang["configuration"] for lang in contributes.get("languages", []) if "configuration" in lang]
    out += [g["path"] for g in contributes.get("grammars", [])]
    out += [s["path"] for s in contributes.get("snippets", [])]
    for wt in contributes.get("walkthroughs", []):
        out += [step["media"]["markdown"] for step in wt.get("steps", []) if "markdown" in step.get("media", {})]
    return out


def validate_manifest() -> dict:
    pkg = json.loads((HERE / "package.json").read_text(encoding="utf-8"))
    for key in ("name", "displayName", "version", "publisher", "engines", "contributes"):
        if key not in pkg:
            sys.exit(f"package.json: missing `{key}`")
    for rel in referenced_files(pkg):
        path = (HERE / rel).resolve()
        if not path.is_file():
            sys.exit(f"package.json: `{rel}` does not exist")
        if path.suffix == ".json":
            json.loads(path.read_text(encoding="utf-8"))
    return pkg


CONTENT_TYPES = {
    ".json": "application/json",
    ".js": "application/javascript",
    ".mjs": "application/javascript",
    ".cjs": "application/javascript",
    ".wasm": "application/wasm",
    ".md": "text/markdown",
    ".txt": "text/plain",
    ".vsixmanifest": "text/xml",
}


def content_types_xml() -> str:
    rows = "".join(f'  <Default Extension="{ext}" ContentType="{ct}"/>\n' for ext, ct in CONTENT_TYPES.items())
    return (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types">\n'
        f"{rows}</Types>\n"
    )


def vsix_manifest(pkg: dict) -> str:
    esc = xml_escape.escape
    return (
        '<?xml version="1.0" encoding="utf-8"?>\n'
        '<PackageManifest Version="2.0.0" xmlns="http://schemas.microsoft.com/developer/vsx-schema/2011">\n'
        "  <Metadata>\n"
        f'    <Identity Language="en-US" Id="{esc(pkg["name"])}" Version="{esc(pkg["version"])}"'
        f' Publisher="{esc(pkg["publisher"])}" />\n'
        f'    <DisplayName>{esc(pkg["displayName"])}</DisplayName>\n'
        f'    <Description xml:space="preserve">{esc(pkg.get("description", ""))}</Description>\n'
        f'    <Tags>{esc(",".join(pkg.get("keywords", [])))}</Tags>\n'
        f'    <Categories>{esc(",".join(pkg.get("categories", [])))}</Categories>\n'
        "    <Properties>\n"
        f'      <Property Id="Microsoft.VisualStudio.Code.Engine" Value="{esc(pkg["engines"]["vscode"])}" />\n'
        f'      <Property Id="Microsoft.VisualStudio.Services.Links.Source"'
        f' Value="{esc(pkg.get("repository", {}).get("url", ""))}" />\n'
        "    </Properties>\n"
        "  </Metadata>\n"
        '  <Installation>\n    <InstallationTarget Id="Microsoft.VisualStudio.Code" />\n  </Installation>\n'
        "  <Dependencies />\n"
        "  <Assets>\n"
        '    <Asset Type="Microsoft.VisualStudio.Code.Manifest" Path="extension/package.json" Addressable="true" />\n'
        '    <Asset Type="Microsoft.VisualStudio.Services.Content.Details" Path="extension/README.md"'
        ' Addressable="true" />\n'
        '    <Asset Type="Microsoft.VisualStudio.Services.Content.License" Path="extension/LICENSE"'
        ' Addressable="true" />\n'
        "  </Assets>\n"
        "</PackageManifest>\n"
    )


def package_vsix(pkg: dict) -> Path:
    DIST_DIR.mkdir(parents=True, exist_ok=True)
    out = DIST_DIR / f'{pkg["name"]}-{pkg["version"]}.vsix'
    with zipfile.ZipFile(out, "w", compression=zipfile.ZIP_DEFLATED, compresslevel=9) as zf:
        zf.writestr("[Content_Types].xml", content_types_xml())
        zf.writestr("extension.vsixmanifest", vsix_manifest(pkg))
        for name in EXTENSION_ROOT_FILES:
            zf.write(HERE / name, f"extension/{name}")
        zf.write(REPO / "LICENSE", "extension/LICENSE")
        for sub in EXTENSION_DIRS:
            for f in sorted((HERE / sub).rglob("*")) if (HERE / sub).is_dir() else []:
                if f.is_file():
                    zf.write(f, f"extension/{f.relative_to(HERE).as_posix()}")
    print(f"wrote {out.relative_to(REPO)} ({out.stat().st_size} bytes)")
    return out


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--vsix", action="store_true", help="write vscode/dist/<name>-<version>.vsix")
    ap.add_argument("--rebuild-wasm", action="store_true", help="run playground/build.py first")
    ap.add_argument("--runtime", type=Path, metavar="DIR", help="stage the runtime in DIR, which has none, and stop")
    args = ap.parse_args()
    stage_runtime(args.rebuild_wasm, args.runtime or RUNTIME_DIR)
    if args.runtime:
        return 0
    pkg = validate_manifest()
    if args.vsix:
        package_vsix(pkg)
    return 0


if __name__ == "__main__":
    sys.exit(main())
