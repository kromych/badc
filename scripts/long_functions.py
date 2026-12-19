#!/usr/bin/env python3
"""The functions of `src/` longer than 500 lines, tests excluded.

A function runs from its `fn` line to the first line at its indentation
that is a closing brace. Test code is left out: the files under
`src/c5/tests/` and every `#[cfg(test)] mod` block.

    python3 scripts/long_functions.py            # list them
    python3 scripts/long_functions.py --check    # fail past CEILING
    python3 scripts/long_functions.py --self-test

`--check` fails when more functions are past the limit than `CEILING`
holds, so splitting one lowers what the next change may add back.
"""

from __future__ import annotations

import re
import sys
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
LIMIT = 500
CEILING = 0

FN = re.compile(r"^(\s*)(?:pub(?:\([a-z]+\))? )?(?:const )?(?:unsafe )?(?:extern \"C\" )?fn (\w+)")
TEST_MOD = re.compile(r"^(\s*)mod \w+ \{")


def functions(lines: list[str]) -> list[tuple[str, int, int]]:
    """`(name, first line, length)` of each function outside test blocks."""
    out = []
    i = 0
    while i < len(lines):
        line = lines[i]
        m = TEST_MOD.match(line)
        if m and i > 0 and lines[i - 1].strip() == "#[cfg(test)]":
            end = closing(lines, i, m.group(1))
            i = end + 1
            continue
        m = FN.match(line)
        if m and not declaration(lines, i):
            # A body that opens and closes on the `fn` line is that line.
            one_line = line.count("{") > 0 and line.count("{") == line.count("}")
            end = i if one_line else closing(lines, i, m.group(1))
            out.append((m.group(2), i + 1, end - i + 1))
        i += 1
    return out


def declaration(lines: list[str], start: int) -> bool:
    """Whether the signature at `start` ends in `;` before a body opens."""
    for line in lines[start:]:
        if "{" in line:
            return False
        if line.rstrip().endswith(";"):
            return True
    return False


def closing(lines: list[str], start: int, indent: str) -> int:
    for j in range(start + 1, len(lines)):
        if lines[j].rstrip() == indent + "}":
            return j
    return start


def long_functions(root: Path) -> list[tuple[int, str, str, int]]:
    found = []
    for path in sorted((root / "src").rglob("*.rs")):
        rel = path.relative_to(root).as_posix()
        if rel.startswith("src/c5/tests/"):
            continue
        lines = path.read_text(errors="replace").splitlines()
        for name, at, length in functions(lines):
            if length > LIMIT:
                found.append((length, name, rel, at))
    return sorted(found, reverse=True)


def self_test() -> int:
    src = [
        "fn short() {",
        "    let x = 1;",
        "}",
        "fn empty(_a: usize) {}",
        "pub(crate) fn decl();",
        "    fn extern_decl(",
        "        a: usize,",
        "    ) -> usize;",
        "#[cfg(test)]",
        "mod tests {",
        "    fn in_test() {",
        "    }",
        "}",
        "    pub fn nested() {",
        "        if x {",
        "        }",
        "    }",
    ]
    got = functions(src)
    want = [("short", 1, 3), ("empty", 4, 1), ("nested", 14, 4)]
    if got != want:
        print(f"long_functions self-test: {got} != {want}", file=sys.stderr)
        return 1
    return 0


def main() -> int:
    args = sys.argv[1:]
    if args == ["--self-test"]:
        return self_test()
    found = long_functions(REPO_ROOT)
    for length, name, rel, at in found:
        print(f"{length:6} {name} {rel}:{at}")
    print(f"{len(found)} functions past {LIMIT} lines; the ceiling is {CEILING}")
    if args == ["--check"] and len(found) > CEILING:
        print(f"long_functions: {len(found)} past {LIMIT} lines, over the ceiling of {CEILING}",
              file=sys.stderr)
        return 1
    return 0


if __name__ == "__main__":
    sys.exit(main())
