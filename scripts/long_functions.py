#!/usr/bin/env python3
"""The functions of `src/` longer than 500 lines, tests excluded.

A function runs from its `fn` line to the first line at its indentation
that is a closing brace. The text of comments and literals is not read.
Test code is left out: the files under `src/c5/tests/`, every
`#[cfg(test)] mod` block, and the files a `#[cfg(test)] mod name;` names.

    python3 scripts/long_functions.py            # list them
    python3 scripts/long_functions.py --check    # fail past CEILING
    python3 scripts/long_functions.py --self-test

`--check` fails when more functions are past the limit than `CEILING`
holds, so splitting one lowers what the next change may add back.
"""

from __future__ import annotations

import re
import sys
import tempfile
from pathlib import Path

REPO_ROOT = Path(__file__).resolve().parents[1]
LIMIT = 500
CEILING = 0

VISIBILITY = r"(?:pub(?:\((?:crate|self|super|in [\w:]+)\))? )?"
FN = re.compile(r"^(\s*)" + VISIBILITY + r"(?:const )?(?:unsafe )?(?:extern \"C\" )?fn (\w+)")
TEST_MOD = re.compile(r"^(\s*)" + VISIBILITY + r"mod \w+ \{")
TEST_FILE = re.compile(
    r"^[ \t]*#\[cfg\(test\)\]\n(?:[ \t]*#\[(?!path)[^\n]*\n)*"
    r"(?:[ \t]*#\[path = \"([^\"]+)\"\]\n)?[ \t]*" + VISIBILITY + r"mod (\w+);",
    re.M,
)
OPAQUE = re.compile(
    r"""//[^\n]*|/\*.*?\*/"""
    r"""|(?<!\w)(?:b|c)?r(\#*)".*?"\1"""
    r"""|"(?:\\.|[^"\\])*"|'(?:\\[^\n']+|\\'|[^\\'\n])'""",
    re.S,
)


def code(text: str) -> list[str]:
    """The lines of `text` with comments and literals cut to their newlines."""
    return OPAQUE.sub(lambda m: "\n" * m.group(0).count("\n"), text).split("\n")


def test_files(path: Path, text: str) -> list[Path]:
    """What the `#[cfg(test)] mod name;` items of `path` name: files and
    the directories of their submodules."""
    own = path.parent if path.name in ("mod.rs", "lib.rs", "main.rs") else path.with_suffix("")
    out = []
    for m in TEST_FILE.finditer(text):
        if m.group(1):
            file = path.parent / m.group(1)
            out += [file, file.with_suffix("")]
        else:
            out += [own / f"{m.group(2)}.rs", own / m.group(2)]
    return out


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
    texts = {p: p.read_text(errors="replace") for p in sorted((root / "src").rglob("*.rs"))}
    tests = {t for p, text in texts.items() for t in test_files(p, text)}
    tests.add(root / "src/c5/tests")
    for path, text in texts.items():
        if path in tests or not tests.isdisjoint(path.parents):
            continue
        rel = path.relative_to(root).as_posix()
        for name, at, length in functions(code(text)):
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
        "pub(super) mod tests {",
        "    fn in_test() {",
        "    }",
        "}",
        "    pub(in crate::compiler) fn nested() {",
        "        if x {",
        "        }",
        "    }",
    ]
    got = functions(src)
    want = [("short", 1, 3), ("empty", 4, 1), ("nested", 14, 4)]
    if got != want:
        print(f"long_functions self-test: {got} != {want}", file=sys.stderr)
        return 1
    body = "    x();\n" * LIMIT
    long = "fn NAME<'a>(c: &'a u8) {\n" + body + "}\n"
    text = 'const A: &str = "\n    fn in_string() {{\n    }}\n";\n'
    text += 'const B: &str = r#"\nfn in_raw() {\n"q"\n"#;\nconst C: char = \'"\';\n'
    text += "/* fn in_comment() {\n*/\n" + long.replace("NAME", "real")
    with tempfile.TemporaryDirectory() as tmp:
        root = Path(tmp)
        for name, content in {
            "src/a/mod.rs": "#[cfg(test)]\nmod tests;\n" + text,
            "src/a/tests.rs": long,
            "src/a/tests/more.rs": long,
            "src/b.rs": '#[cfg(test)]\n#[path = "b_checks.rs"]\npub(in crate::b) mod checks;\n',
            "src/b_checks.rs": long,
        }.items():
            (root / name).parent.mkdir(parents=True, exist_ok=True)
            (root / name).write_text(content)
        got = [(name, rel) for _, name, rel, _ in long_functions(root)]
    if got != [("real", "src/a/mod.rs")]:
        print(f"long_functions self-test: {got}", file=sys.stderr)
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
