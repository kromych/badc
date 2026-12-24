#!/usr/bin/env python3
"""Write the export list badc bundles for macOS's libSystem from an SDK's text
stub: `src/badc_backend/linker/dylibs/libSystem.txt`, every symbol `usr/lib/libSystem.tbd`
exports to an arm64 macOS image, one per line as the image spells it, sorted.

The reading follows badc's `.tbd` reader (`parse_tbd` in
src/badc_backend/linker/mach_o_shared.rs): the file's first document and the documents
its `reexported-libraries` name, transitively; the entries for `arm64-macos`
or `arm64e-macos`; the `symbols`, `weak-symbols` and `thread-local-symbols`
lists of `exports` and `reexports`, and the Objective-C names spelled as the
runtime's symbols. The `$ld$` entries are directives to the linker about other
deployment targets, not symbols, and are left out.

Usage: gen_libsystem_exports.py SDK_DIR OUT_FILE
"""

from __future__ import annotations

import json
import sys
from pathlib import Path

TARGETS = {"arm64-macos", "arm64e-macos"}
LISTS = {
    "symbols": [""],
    "weak-symbols": [""],
    "thread-local-symbols": [""],
    "objc-classes": ["_OBJC_CLASS_$_", "_OBJC_METACLASS_$_"],
    "objc-ivars": ["_OBJC_IVAR_$_"],
    "objc-eh-types": ["_OBJC_EHTYPE_$_"],
}


def balance(line: str) -> int:
    n, quote = 0, None
    for c in line:
        if quote:
            quote = None if c == quote else quote
        elif c in "'\"":
            quote = c
        elif c == "#":
            break
        else:
            n += {"[": 1, "]": -1}.get(c, 0)
    return n


def flow_list(value: str) -> list[str]:
    inner = value.strip()
    if not (inner.startswith("[") and inner.endswith("]")):
        raise SystemExit(f"expected a flow list, got {value!r}")
    return [i.strip().strip("'\"") for i in inner[1:-1].split(",") if i.strip()]


def documents(text: str) -> list[dict]:
    """Each `!tapi-tbd` document's install name, reexported libraries and
    symbol lists, each with the targets of its entry."""
    docs = []
    for chunk in text.split("--- !tapi-tbd")[1:]:
        logical, open_ = [], 0
        for line in chunk.splitlines():
            if line.strip() == "...":
                break
            if open_ > 0:
                logical[-1] += " " + line.strip()
            else:
                logical.append(line)
            open_ += balance(line)
        doc = {"name": "", "libs": [], "symbols": []}
        section, targets = None, []
        for line in logical:
            body = line.lstrip()
            item = body.startswith("- ")
            body = body[2:] if item else body
            if ":" not in body or body.startswith("#"):
                continue
            key, value = (s.strip() for s in body.split(":", 1))
            if not line[:1].isspace() and not item:
                section = key if key in ("exports", "reexports", "reexported-libraries") else None
                if key == "tbd-version" and value != "4":
                    raise SystemExit(f"tbd-version {value} is not read")
                if key == "install-name":
                    doc["name"] = value.strip("'\"")
            elif item and key == "targets":
                targets = flow_list(value)
            elif section == "reexported-libraries" and key == "libraries":
                doc["libs"].append((targets, flow_list(value)))
            elif section in ("exports", "reexports") and key in LISTS:
                names = [p + n for n in flow_list(value) for p in LISTS[key]]
                doc["symbols"].append((targets, names))
        docs.append(doc)
    return docs


def exports(text: str) -> tuple[str, set[str]]:
    docs = documents(text)
    by_name = {d["name"]: d for d in docs}
    out: set[str] = set()
    pending, folded = [docs[0]], {docs[0]["name"]}
    while pending:
        doc = pending.pop()
        for targets, names in doc["symbols"]:
            if TARGETS & set(targets):
                out.update(n for n in names if not n.startswith("$ld$"))
        for targets, libs in doc["libs"]:
            if TARGETS & set(targets):
                for lib in libs:
                    if lib not in folded and lib in by_name:
                        folded.add(lib)
                        pending.append(by_name[lib])
    return docs[0]["name"], out


def main() -> int:
    if len(sys.argv) != 3:
        print(__doc__, file=sys.stderr)
        return 2
    sdk, out = Path(sys.argv[1]), Path(sys.argv[2])
    version = json.loads((sdk / "SDKSettings.json").read_text())["Version"]
    name, symbols = exports((sdk / "usr/lib/libSystem.tbd").read_text())
    head = f"# The exports of {name} to an arm64 macOS image, from the macOS {version} SDK\n"
    head += "# (scripts/gen_libsystem_exports.py).\n"
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(head + "".join(f"{s}\n" for s in sorted(symbols)))
    return 0


if __name__ == "__main__":
    sys.exit(main())
