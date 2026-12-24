#!/usr/bin/env python3
"""Compile-time integer and float differential of badc's C3 frontend against
c3c: every operator, shift, comparison, unary operator, and cast on the edge
values of each integer width and of float and double, evaluated by c3c and by
each badc in four contexts:

  global  `$Typeof(E) g = E;` printed at run time
  const   `const C = E;` printed with `$Typeof(C)::name`
  assert  `$assert((E) == V);` with V the value c3c gives in `const`
  ctif    a function's `$if ((E) == V):` choosing 1 or 0, printed

c3c must be the pinned version (demos/c3/setup.py), built by the host
compiler: `--build-c3c DIR` builds it from the source tree demos/c3/setup.py
extracts. A batch that does not compile drops the cases its diagnostics name
and is retried until the rest compiles. The run stops when c3c accepts no
case of a first-round batch or under half the cases of a context, since a
reference that refuses them compares nothing. For each badc and context it
counts the cases both compute (same or different), both refuse, and one
alone refuses; the cases that differ are written to WORK/divergences<i>.txt.

    python3 demos/c3/ct_differential.py --c3c C3C --badc BADC... --work DIR
        [--jobs N] [--only REGEX] [--contexts global,const,assert,ctif]
    python3 demos/c3/ct_differential.py --build-c3c DIR
    python3 demos/c3/ct_differential.py --self-test
"""

from __future__ import annotations

import argparse
import concurrent.futures as cf
import itertools
import json
import os
import re
import subprocess
import sys
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import setup as c3_setup  # noqa: E402

SRC = HERE / "src"
C3C_STD = SRC / "lib" / "std"

INTS = {  # name: (bits, signed)
    "ichar": (8, True), "char": (8, False), "short": (16, True), "ushort": (16, False),
    "int": (32, True), "uint": (32, False), "long": (64, True), "ulong": (64, False),
    "int128": (128, True), "uint128": (128, False),
}
FLOATS = ["float", "double"]
OPS = ["+", "-", "*", "/", "%", "&", "|", "^"]
CMPS = ["==", "<", ">="]
UNTYPED = [0, 1, 2, 31, 32, 65536, 2147483647, 2147483648, 4294967295, 4294967296,
           9223372036854775807, -1, -2147483648]
FEDGES = ["0.0", "-0.0", "0.5", "-1.5", "2147483647.5", "1e19", "-1e19", "3.4028235e38",
          "1.7976931348623157e308", "1e-310"]


class RefusedReference(Exception):
    pass


def rng(ty):
    bits, signed = INTS[ty]
    return (-(1 << (bits - 1)), (1 << (bits - 1)) - 1) if signed else (0, (1 << bits) - 1)


def edges(ty):
    lo, hi = rng(ty)
    vals = {0, 1, 2, hi, hi - 1, lo, hi // 2 + 1}
    if INTS[ty][1]:
        vals |= {-1, lo + 1}
    return sorted(vals)


def lit(ty, v):
    """A literal of type `ty`: c3c 0.8 has no integer suffixes, so a cast."""
    if ty == "untyped":
        return f"({v})" if v < 0 else str(v)
    if ty in FLOATS:
        return f"(({ty}){v})"
    if INTS[ty][1] and v == rng(ty)[0]:
        return f"{ty}::min"
    # c3c takes a literal past the int128 range only with a `U` suffix.
    return f"(({ty})({v}{'U' if v >= 1 << 127 else ''}))"


def cases():
    for ty in INTS:
        vs = edges(ty)
        for op, x, y in itertools.product(OPS, vs, vs):
            yield ty, op, x, y, f"{lit(ty, x)} {op} {lit(ty, y)}"
        for op, x in itertools.product(["<<", ">>"], vs):
            for s in sorted({0, 1, INTS[ty][0] - 1, INTS[ty][0]}):
                yield ty, op, x, s, f"{lit(ty, x)} {op} {s}"
        sub = [vs[0], 0, 1, vs[-1]]
        for op, x, y in itertools.product(CMPS, sub, sub):
            yield ty, op, x, y, f"{lit(ty, x)} {op} {lit(ty, y)}"
        for op, x in itertools.product(["-", "~"], vs):
            yield ty, f"u{op}", x, 0, f"{op}{lit(ty, x)}"
    for op, x, y in itertools.product(OPS + ["<<", ">>"], UNTYPED, UNTYPED):
        if op in ("<<", ">>") and not 0 <= y < 200:
            continue
        yield "untyped", op, x, y, f"{lit('untyped', x)} {op} {lit('untyped', y)}"
    for src, dst in itertools.product(INTS, INTS):
        for x in edges(src):
            yield src, f"cast->{dst}", x, 0, f"({dst}){lit(src, x)}"
    for src, dst in itertools.product(FLOATS, list(INTS) + FLOATS):
        for x in FEDGES:
            yield src, f"cast->{dst}", x, 0, f"({dst})(({src}){x})"
    for ty in FLOATS:
        for op, x, y in itertools.product(["+", "-", "*", "/"], FEDGES[:6], FEDGES[:6]):
            yield ty, op, x, y, f"(({ty}){x}) {op} (({ty}){y})"


def render(ctx, batch, vals):
    head, body, lines = ["import std::io;"], [], {}

    def add(dst, text, cid):
        dst.append(text)
        lines[(dst is head, len(dst))] = cid

    for c in batch:
        i, e = c["id"], c["expr"]
        if ctx == "global":
            add(head, f"$Typeof({e}) g_{i} = {e};", i)
            add(body, f'    io::printfn("{i} %s %s", $Typeof(g_{i})::name, g_{i});', i)
        elif ctx == "const":
            add(head, f"const C_{i} = {e};", i)
            add(body, f'    io::printfn("{i} %s %s", $Typeof(C_{i})::name, C_{i});', i)
        elif ctx == "assert":
            add(head, f"$assert(({e}) == {vals[i]});", i)
        else:
            add(head, f"fn int f_{i}() {{ $if (({e}) == {vals[i]}): return 1; $else return 0; $endif }}", i)
            add(body, f'    io::printfn("{i} int %s", f_{i}());', i)
    text = head + ["fn int main() {"] + body + ["    return 0;", "}"]
    by_line = {n if is_head else len(head) + 1 + n: cid for (is_head, n), cid in lines.items()}
    return "\n".join(text) + "\n", by_line


def compile_run(cmd, d):
    try:
        p = subprocess.run(cmd, cwd=d, capture_output=True, text=True, errors="replace", timeout=600)
    except subprocess.TimeoutExpired:
        return None, "timeout"
    if p.returncode != 0:
        return None, p.stdout + p.stderr
    r = subprocess.run([str(d / "t")], cwd=d, capture_output=True, text=True, errors="replace", timeout=120)
    return r.stdout, None


def run_batch(args, kind, ctx, tag, batch, vals):
    d = args.work / kind / ctx / tag
    d.mkdir(parents=True, exist_ok=True)
    src, by_line = render(ctx, batch, vals)
    (d / "t.c3").write_text(src)
    if kind == "c3c":
        cmd = [args.c3c, "compile", "--stdlib", str(C3C_STD), "--backend=c", "-O0", "-o", "t", "t.c3"]
    else:
        cmd = [args.badc[int(kind[4:])], "t.c3", "-o", "t"]
    out, err = compile_run(cmd, d)
    res = {}
    if out is None:
        for m in re.finditer(r"t\.c3:(\d+):\d+:? (?:error|Error)?:?\s*(.*)", err or ""):
            cid = by_line.get(int(m.group(1)))
            if cid is not None and cid not in res:
                res[cid] = {"reject": m.group(2).strip()[:120]}
        return res, not res
    for line in out.splitlines():
        parts = line.split(" ", 2)
        if len(parts) == 3 and parts[0].isdigit():
            res[int(parts[0])] = {"ty": parts[1], "val": parts[2]}
    return res, False


def evaluate(args, kind, ctx, cases_, vals):
    results, pending, rnd = {}, list(cases_), 0
    while pending:
        size = args.batch if rnd < 4 else 1
        batches = [pending[i:i + size] for i in range(0, len(pending), size)]
        with cf.ThreadPoolExecutor(args.jobs) as ex:
            outs = list(ex.map(lambda ib: run_batch(args, kind, ctx, f"{rnd}_{ib[0]}", ib[1], vals),
                               enumerate(batches)))
        nxt = []
        for batch, (res, unmapped) in zip(batches, outs):
            rejected = any("reject" in r for r in res.values())
            for c in batch:
                r = res.get(c["id"])
                if r and "reject" in r:
                    results[c["id"]] = r
                elif unmapped and len(batch) == 1:
                    results[c["id"]] = {"reject": "unmapped"}
                elif rejected or unmapped:
                    nxt.append(c)
                else:
                    results[c["id"]] = r or {"missing": True}
        pending, rnd = nxt, rnd + 1
    return results


def accepted(r):
    return r is not None and "reject" not in r


def check_reference(refs, batch):
    """Raises when c3c accepts under half of `refs`, or none of a batch."""
    ok = sum(accepted(r) for r in refs)
    if not refs or 2 * ok < len(refs):
        raise RefusedReference(f"c3c accepts {ok} of {len(refs)} cases")
    for i in range(0, len(refs), batch):
        if not any(accepted(r) for r in refs[i:i + batch]):
            why = next((r["reject"] for r in refs[i:i + batch] if r), "no output")
            raise RefusedReference(f"c3c accepts no case of batch {i // batch}: {why}")


def tally(pairs):
    n = dict.fromkeys(["compared", "same", "differ", "both refuse", "c3c alone refuses",
                       "badc alone refuses"], 0)
    for a, b in pairs:
        if a is None and b is None:
            continue
        if accepted(a) and accepted(b):
            n["compared"] += 1
            n["same" if a == b else "differ"] += 1
        elif accepted(a) or accepted(b):
            n["badc alone refuses" if accepted(a) else "c3c alone refuses"] += 1
        else:
            n["both refuse"] += 1
    return n


def val_lit(r):
    ty, v = r["ty"], r["val"]
    if ty == "bool":
        return v
    return lit(ty, int(v)) if ty in INTS else None


def check_c3c(c3c):
    out = subprocess.run([c3c, "--version"], capture_output=True, text=True, errors="replace").stdout
    want = (c3_setup.VERSION, c3_setup.UPSTREAM_SHA)
    if not all(w in out for w in want):
        sys.exit(f"{c3c} is not c3c {want[0]} at {want[1]}: {out.strip()[:200]!r}")


def build_c3c(out_dir: Path) -> Path:
    """c3c with the C backend, built by the host compiler ($CC, else cc)."""
    import smoke
    if not (SRC / "src").is_dir():
        sys.exit("demos/c3/src is missing: run demos/c3/setup.py")
    cc = os.environ.get("CC", "cc")
    gen, objs = out_dir / "gen", out_dir / "obj"
    objs.mkdir(parents=True, exist_ok=True)
    smoke.generate_headers(gen, c3_setup.UPSTREAM_SHA)
    flags = ["-DLLVM_AVAILABLE=0", "-DC3_ENABLE_BENCHMARKS=0", "-DC3_USE_MIMALLOC=0",
             "-DC3_USE_TB=0", "-DC3_LINK_DYNAMIC=0", f"-I{SRC / 'src'}", f"-I{gen}",
             f"-I{SRC / 'dependencies' / 'miniz'}", f"-I{SRC / 'dependencies' / 'xz'}"]

    def one(rel):
        o = objs / (rel.replace("/", "__") + ".o")
        return rel, subprocess.run([cc, "-c", "-O1", *flags, str(SRC / rel), "-o", str(o)],
                                   capture_output=True, text=True, errors="replace")

    with cf.ThreadPoolExecutor(os.cpu_count()) as ex:
        bad = [(rel, p.stderr) for rel, p in ex.map(one, smoke.SOURCES) if p.returncode]
    if bad:
        sys.exit(f"{len(bad)} c3c sources failed with {cc}; first {bad[0][0]}:\n{bad[0][1][:800]}")
    exe = out_dir / "c3c"
    p = subprocess.run([cc, *sorted(str(o) for o in objs.glob("*.o")), "-o", str(exe), "-lm", "-lpthread"],
                       capture_output=True, text=True, errors="replace")
    if p.returncode:
        sys.exit(f"c3c link failed:\n{p.stderr[:800]}")
    return exe


def self_test() -> int:
    v, r = {"ty": "int", "val": "1"}, {"reject": "This doesn't seem to be a valid literal."}
    for refs, ok in (([], False), ([r] * 4, False), ([v] + [r] * 3, False),
                     ([v, r, v, r], True), ([v, v, v, r], True)):
        try:
            check_reference(refs, 2)
            raised = False
        except RefusedReference:
            raised = True
        assert raised != ok, (refs, ok)
    try:
        check_reference([v, v, v, r, r, r], 3)
        assert False, "a batch with no accepted case passed"
    except RefusedReference:
        pass
    n = tally([(v, v), (v, {"ty": "int", "val": "2"}), (r, r), (v, r), (r, v), (None, None)])
    assert list(n.values()) == [2, 1, 1, 1, 1, 1], n
    assert lit("ichar", -1) == "((ichar)(-1))" and lit("ichar", -128) == "ichar::min"
    assert lit("uint128", 1 << 127) == f"((uint128)({1 << 127}U))"
    src, by_line = render("global", [{"id": 7, "expr": "1 + 2"}], {})
    assert "$Typeof(1 + 2) g_7 = 1 + 2;" in src and set(by_line.values()) == {7}
    print("ct_differential.py: self-test passed")
    return 0


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--self-test", action="store_true")
    ap.add_argument("--build-c3c", type=Path, metavar="DIR")
    ap.add_argument("--c3c")
    ap.add_argument("--badc", action="append", default=[])
    ap.add_argument("--work", type=Path)
    ap.add_argument("--jobs", type=int, default=8)
    ap.add_argument("--batch", type=int, default=300)
    ap.add_argument("--only", help="regex over 'type op'")
    ap.add_argument("--contexts", default="global,const,assert,ctif")
    args = ap.parse_args()
    if args.self_test:
        return self_test()
    if args.build_c3c:
        print(build_c3c(args.build_c3c.resolve()))
        return 0
    if not (args.c3c and args.badc and args.work):
        ap.error("--c3c, --badc, and --work are required")
    check_c3c(args.c3c)
    allc = [dict(id=i, ty=ty, op=op, x=x, y=y, expr=e) for i, (ty, op, x, y, e) in
            enumerate(c for c in cases() if not args.only or re.search(args.only, f"{c[0]} {c[1]}"))]
    args.work.mkdir(parents=True, exist_ok=True)
    rows, vals = {c["id"]: dict(c) for c in allc}, {}
    ctxs = args.contexts.split(",")
    kinds = ["c3c"] + [f"badc{i}" for i in range(len(args.badc))]

    def run(ctx, subset, only_c3c=False):
        for kind in kinds[:1] if only_c3c else kinds:
            for cid, r in evaluate(args, kind, ctx, subset, vals).items():
                rows[cid][f"{ctx}.{kind}"] = r
            if kind == "c3c":
                try:
                    check_reference([rows[c["id"]].get(f"{ctx}.c3c") for c in subset], args.batch)
                except RefusedReference as e:
                    sys.exit(f"{ctx}: {e}")

    for ctx in ("global", "const"):
        if ctx in ctxs:
            run(ctx, allc)
    if {"assert", "ctif"} & set(ctxs):
        if "const" not in ctxs:
            run("const", allc, only_c3c=True)
        for c in allc:
            r = rows[c["id"]].get("const.c3c", {})
            if "val" in r and val_lit(r) is not None:
                vals[c["id"]] = val_lit(r)
        sub = [c for c in allc if c["id"] in vals]
        for ctx in ("assert", "ctif"):
            if ctx in ctxs:
                run(ctx, sub)
    out = list(rows.values())
    (args.work / "results.json").write_text(json.dumps(out, indent=0))
    for i, b in enumerate(args.badc):
        with open(args.work / f"divergences{i}.txt", "w") as f:
            for ctx in ctxs:
                pairs = [(r.get(f"{ctx}.c3c"), r.get(f"{ctx}.badc{i}")) for r in out]
                n = tally(pairs)
                print(f"{b} {ctx}: " + ", ".join(f"{k} {v}" for k, v in n.items()))
                for r, (a, bb) in zip(out, pairs):
                    if (a or bb) and a != bb and (accepted(a) or accepted(bb)):
                        f.write(json.dumps({"ctx": ctx, "ty": r["ty"], "op": r["op"], "x": r["x"],
                                            "y": r["y"], "c3c": a, "badc": bb}) + "\n")
    return 0


if __name__ == "__main__":
    sys.exit(main())
