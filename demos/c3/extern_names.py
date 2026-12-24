#!/usr/bin/env python3
"""c3c's external names, for badc's C3 tests: compiles each case below with
the pinned c3c (demos/c3/setup.py) and its C backend, and writes the global
symbols the case's modules define, or c3c's error, and the `cname` strings
its program prints, to tests/fixtures/c3/extern_names.txt. src/c3/tests.rs
checks badc against that file without c3c. The C backend writes each `.` of
a name as `__`, `*` as `p`, and any other character a C identifier cannot
hold as `_` (`c_sanitize_name`); the test writes badc's names the same way.
The `cname` strings are c3c's front-end names, as they are.

    python3 demos/c3/extern_names.py --c3c C3C [--out FILE]
    python3 demos/c3/extern_names.py --self-test
"""

from __future__ import annotations

import argparse
import re
import subprocess
import sys
import tempfile
from pathlib import Path

HERE = Path(__file__).resolve().parent
C3C_STD = HERE / "src" / "lib" / "std"
OUT = HERE.parent.parent / "tests" / "fixtures" / "c3" / "extern_names.txt"

DECLS = {
    "var": "int v1{a};",
    "fn": "fn int f1(){a} => 1;",
    "tlocal": "tlocal int t1{a};",
    "const": "const int K1{a} = 4;",
    "struct method": "struct Sx {{ int v; }}\nfn int Sx.meth(&self){a} => self.v;",
    "typedef method": "typedef Dx = int;\nfn int Dx.dm(self){a} => (int)self;",
    "enum method": "enum Ee {{ AA }}\nfn int Ee.em(self){a} => 1;",
    "builtin method": "fn int int.im(self){a} => self;",
    "cname struct method": "struct Cs @cname(\"CS\") {{ int v; }}\nfn int Cs.cm(&self){a} => self.v;",
    "cname fn": "fn int cf() @cname(\"cnf\"){a} => 1;",
}

GENERIC_TYPES = """module g <Type> @export;
struct Box { Type v; }
fn Type Box.get(&self) => self.v;
fn Type gf(Type x) => x;
int counter;
module h;
struct Hs { int q; }
struct He @export { int q; }
enum En { AA, BB }
module u;
import g, h;
fn int use() @export
{
  g::Box{int} b; b.v = 1;
  g::Box{h::Hs*} c; g::Box{int[3]} d; g::Box{float[]} e; g::Box{h::Hs} f; g::Box{h::He} f2;
  g::Box{String} s; g::Box{int[<4>]} v;
  return g::gf{int}(1) + b.get() + (int)g::gf{h::En}(h::En.AA) + g::counter{int};
}"""

GENERIC_VALUES = """module k <N> @export;
fn int kf() => (int)N;
module q <F> @export;
fn int qf() => 1;
module h;
enum En { AA, BB }
typedef Dn = int;
constdef Cd : int { X = 5, Y = 9 }
faultdef BAD;
module u;
import k, q, h;
const h::En EB = h::En.BB;
const fault NF = {};
fn int use() @export => k::kf{3}() + k::kf{-2}() + k::kf{true}() + k::kf{EB}() + k::kf{(char)7}() + k::kf{7}()
    + k::kf{(h::Dn)4}() + k::kf{h::Cd.X}() + q::qf{h::BAD}() + q::qf{NF}() + k::kf{(ichar)-1}()
    + k::kf{(char)255}() + k::kf{(char)-1}() + k::kf{(int128)-2}() + k::kf{(uint128)1 << 100}();"""


def cases() -> list[tuple[str, str]]:
    out = []
    for mod in ("m", "a::b", "a::b::c"):
        for kind, d in DECLS.items():
            out.append((f"{mod} {kind} @export", f"module {mod};\n" + d.format(a=" @export")))
            if kind != "cname fn":
                named = ' @export("x_' + kind.split()[0] + '")'
                out.append((f"{mod} {kind} @export(name)", f"module {mod};\n" + d.format(a=named)))
        out.append((f"{mod} module @export", f"module {mod} @export;\nint g1;\nfn int g2() => 1;\n"
                    "const int G3 = 4;\nstruct Sy { int v; }\nfn int Sy.ym(&self) => self.v;"))
    out += [
        ("module @cname", "module a::b @cname(\"zz\");\nfn int f1() @export => 1;\nint v1 @export;\n"
         "struct Sx { int v; }\nfn int Sx.meth(&self) @export => self.v;"),
        ("exported struct method", "module a::b;\nstruct Sx @export { int v; }\n"
         "fn int Sx.meth(&self) @export => self.v;"),
        ("main @export", "module a::b;\nfn int main() @export => 0;"),
        ("extension method", "module a::b;\nstruct Sx { int v; }\nmodule c;\nimport a::b;\n"
         "fn int Sx.ext(&self) @export => self.v;"),
        ("generic fn @export", "module g <Type>;\nfn Type gf(Type x) @export => x;\nmodule u;\n"
         "import g;\nfn int use() => g::gf{int}(1);"),
        ("generic fn @export not instantiated", "module g <Type>;\nfn Type gf(Type x) @export => x;\n"
         "module u;\nfn int use() @export => 1;"),
        ("generic module @export", "module g <Type> @export;\nfn Type gf(Type x) => x;\nmodule u;\n"
         "import g;\nfn int use() @export => g::gf{int}(1);"),
        ("generic module @export types", GENERIC_TYPES),
        ("generic module @export values", GENERIC_VALUES),
        ("generic item @export", "module a::b;\nstruct Bx <Type> @export { Type v; }\nmodule u;\n"
         "import a::b;\nfn int use() @export { a::b::Bx{int} x; return x.v; }"),
        ("generic item method in exported module", "module a::b @export;\nstruct Bx <Type> { Type v; }\n"
         "fn Type Bx.get(&self) => self.v;\nmodule u;\nimport a::b;\n"
         "fn int use() @export { a::b::Bx{int} x; return x.get(); }"),
    ]
    return out


CNAME_SOURCE = """module a::b;
struct Sx { int v; }
struct Se @export { int v; }
struct Cs @cname("CS") { int v; }
enum Ee { AA, BB }
typedef Dx = int;
fn int f1() @export => 1;
int v1 @export;
tlocal int t1 @export;
fn int f2() => 2;
fn int f3() @export("nm3") => 3;
module c::d @export;
struct Sy { int v; }
fn int g1() => 1;
module zz::q @cname("zz");
struct Sz { int v; }
fn int h1() @export => 1;
module g <Type> @export;
struct Box { Type v; }
module k <Type>;
struct Kx { Type v; }
module u;
import a::b, c::d, zz::q, g, k;
alias BoxI = g::Box{int};
alias BoxP = g::Box{Sx*};
alias BoxA = g::Box{int[3]};
alias BoxY = g::Box{Sy};
alias KxF = k::Kx{float[]};"""

CNAME_EXPRS = [
    "$reflect(a::b::f1).cname", "$reflect(a::b::v1).cname", "$reflect(a::b::t1).cname",
    "$reflect(a::b::f2).cname", "$reflect(a::b::f3).cname", "$reflect(c::d::g1).cname",
    "$reflect(zz::q::h1).cname", "Sx::cname", "Se::cname", "Cs::cname", "Ee::cname",
    "Dx::cname", "Sy::cname", "Sz::cname", "BoxI::cname", "BoxP::cname", "BoxA::cname",
    "BoxY::cname", "KxF::cname", "String::cname",
]


def c_sanitize(name: str) -> str:
    return "".join("__" if c == "." else "p" if c == "*" else c if c.isalnum() or c == "_" else "_"
                   for c in name)


def first_error(text: str) -> str:
    m = re.search(r"error: (.*)", text)
    return "error: " + (m.group(1).strip() if m else "?")


def defined_symbols(objs: list[Path]) -> list[str]:
    out = []
    for o in objs:
        p = subprocess.run(["nm", "-g", "--defined-only", str(o)], capture_output=True, text=True)
        for ln in p.stdout.splitlines():
            t = ln.split()
            if len(t) == 3:
                out.append(t[2][1:] if sys.platform == "darwin" and t[2].startswith("_") else t[2])
    return sorted(s for s in out if not s.startswith(("std", "_c3", "__")))


def c3c_symbols(c3c: str, src: str, work: Path) -> str:
    (work / "t.c3").write_text(src + "\n")
    r = subprocess.run([c3c, "compile-only", "--backend=c", "-O0", "--stdlib", str(C3C_STD),
                        "--no-entry", "t.c3", "--obj-out", "o"], cwd=work, capture_output=True, text=True)
    if r.returncode:
        return first_error(r.stdout + r.stderr)
    mods = [ln.split()[1].rstrip(";") for ln in src.splitlines() if ln.startswith("module ")]
    objs = [work / "o" / (m.replace("::", ".") + ".o") for m in mods]
    return " ".join(defined_symbols([o for o in objs if o.exists()]))


def c3c_cnames(c3c: str, work: Path) -> list[str]:
    body = "".join(f"\tio::printn({e});\n" for e in CNAME_EXPRS)
    src = (f"{CNAME_SOURCE}\nmodule u;\nimport std::io, a::b, c::d, zz::q, g, k;\n"
           f"fn int main()\n{{\n{body}\treturn 0;\n}}\n")
    (work / "t.c3").write_text(src)
    r = subprocess.run([c3c, "compile", "--backend=c", "-O0", "--stdlib", str(C3C_STD), "t.c3",
                        "-o", "t"], cwd=work, capture_output=True, text=True)
    if r.returncode:
        sys.exit(f"extern_names.py: c3c refused the cname program: {first_error(r.stdout + r.stderr)}")
    lines = subprocess.run([str(work / "t")], capture_output=True, text=True).stdout.splitlines()
    if len(lines) != len(CNAME_EXPRS):
        sys.exit(f"extern_names.py: {len(lines)} cname lines for {len(CNAME_EXPRS)} expressions")
    return lines


def render(rows: list[tuple[str, str, str]], cnames: list[str], version: str) -> str:
    out = [f"# c3c {version}'s external names, written by demos/c3/extern_names.py.",
           "# `->` gives the symbols its C backend defines, or its error; `::` a cname."]
    for name, src, result in rows:
        out += [f"== {name}", src, f"-> {result}"]
    out += ["== cnames", CNAME_SOURCE]
    out += [f":: {e} = {v}" for e, v in zip(CNAME_EXPRS, cnames)]
    return "\n".join(out) + "\n"


def parse(text: str) -> list[tuple[str, str, list[str]]]:
    """(name, source, result lines) of each case."""
    out = []
    for block in text.split("\n== ")[1:]:
        name, _, rest = block.partition("\n")
        lines = rest.rstrip("\n").split("\n")
        src = [ln for ln in lines if not ln.startswith(("-> ", ":: "))]
        out.append((name, "\n".join(src), [ln for ln in lines if ln.startswith(("-> ", ":: "))]))
    return out


def self_test() -> int:
    assert c_sanitize("a.b.Sx__meth") == "a__b__Sx__meth"
    assert c_sanitize("g__gf$p$a.b.Sx$") == "g__gf_p_a__b__Sx_"
    assert c_sanitize("x*y") == "xpy"
    text = render([("m fn @export", "module m;\nfn int f1() @export => 1;", "m__f1")],
                  [f"v{i}" for i in range(len(CNAME_EXPRS))], "0.0.0")
    got = parse(text)
    assert got[0] == ("m fn @export", "module m;\nfn int f1() @export => 1;", ["-> m__f1"]), got[0]
    assert got[1][0] == "cnames" and got[1][1] == CNAME_SOURCE and len(got[1][2]) == len(CNAME_EXPRS)
    assert len({n for n, _ in cases()}) == len(cases())
    print("extern_names.py: self-test passed")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--c3c")
    ap.add_argument("--out", type=Path, default=OUT)
    ap.add_argument("--self-test", action="store_true")
    args = ap.parse_args()
    if args.self_test:
        return self_test()
    if not args.c3c:
        ap.error("--c3c is required")
    version = subprocess.run([args.c3c, "--version"], capture_output=True, text=True).stdout
    m = re.search(r"\b(\d+\.\d+\.\d+)\b", version)
    rows = []
    with tempfile.TemporaryDirectory() as tmp:
        for i, (name, src) in enumerate(cases()):
            work = Path(tmp) / f"c{i:02}"
            work.mkdir()
            rows.append((name, src, c3c_symbols(args.c3c, src, work)))
        work = Path(tmp) / "cnames"
        work.mkdir()
        cnames = c3c_cnames(args.c3c, work)
    args.out.parent.mkdir(parents=True, exist_ok=True)
    args.out.write_text(render(rows, cnames, m.group(1) if m else "?"))
    print(f"extern_names.py: {len(rows)} cases and {len(cnames)} cnames written to {args.out}")
    return 0


if __name__ == "__main__":
    sys.exit(main())
