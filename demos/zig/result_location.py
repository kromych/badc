#!/usr/bin/env python3
"""Compare badc with Zig 0.17.1 on the values of control flow in each
result position.

Each construct -- `if`, `switch`, a labeled block, a loop with or without
`else`, `catch`, `orelse`, and nestings of them -- takes each arm value
(`{}`, a run-time `u32`, an error, `null`, a comptime integer) in each
position: discarded, a statement, an inferred `const`, under `errdefer`,
and with a result type (`u32`, `?u32`, `E!u32`, `E!void`, `void`) as a
typed `const`, a returned value, and an argument. A case compares whether
it compiles, its first error, and the values it prints.

result_location.json holds Zig's result of every case and the cases where
badc's differs, with badc's result. The script exits 0 when badc matches
it: a new difference fails, and so does a listed case that now agrees with
Zig. `--update` rewrites the list from the run; `--zig` and `--zig-lib`
recompute Zig's column first. badc compiles the cases with its bundled std.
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
import tempfile
from pathlib import Path

ZIG_DIR = Path(__file__).resolve().parent
REPO_ROOT = ZIG_DIR.parents[1]
EXPECTED = ZIG_DIR / "result_location.json"

VALUES = {"void": "{}", "T": "rt_u", "err": "error.Bad", "null": "null", "ct": "7"}

# name -> (template, arms): 2 for arms A and B, 1 for A and an implicit `{}`.
CONSTRUCTS = {
    "direct": ("{A}", 1),
    "if_else": ("if (c) {A} else {B}", 2),
    "if_noelse": ("if (c) {A}", 1),
    "if_opt_else": ("if (opt(c)) |_| {A} else {B}", 2),
    "if_opt_noelse": ("if (opt(c)) |_| {A}", 1),
    "if_eu": ("if (eu(c)) |_| {A} else |_| {B}", 2),
    "switch": ("switch (@intFromBool(c)) { 0 => {A}, else => {B} }", 2),
    "block": ("blk: { if (c) break :blk {A}; break :blk {B}; }", 2),
    "block_end": ("blk: { if (c) break :blk {A}; }", 1),
    "while_else": ("while (n < 2) : (n += 1) { if (c) break {A}; } else {B}", 2),
    "while_noelse": ("while (n < 2) : (n += 1) { if (c) break {A}; }", 1),
    "for_else": ("for (0..2) |_| { if (c) break {A}; } else {B}", 2),
    "for_noelse": ("for (0..2) |_| { if (c) break {A}; }", 1),
    "paren_else": ("(if (c) {A} else {B})", 2),
    "paren_noelse": ("(if (c) {A})", 1),
    "nest_if_block": ("if (c) blk: { if (rt_u == 5) break :blk {A}; break :blk {B}; } else {B}", 2),
    "nest_block_if": ("blk: { if (c) break :blk (if (rt_u == 5) {A}); break :blk {B}; }", 2),
    "nest_switch_if": ("switch (@intFromBool(c)) { 0 => if (rt_u == 5) {A} else {B}, else => {B} }", 2),
}
# The left operand of `catch` and `orelse` by the kind of its payload.
HANDLERS = {
    "catch": ({"void": "euv(c)", "T": "eu(c)"}, "{L} catch {B}"),
    "orelse": ({"void": "optv(c)", "T": "opt(c)"}, "{L} orelse {B}"),
}
TYPES = {"u32": "u32", "opt": "?u32", "eu": "E!u32", "euv": "E!void", "void": "void"}
UNTYPED = ["discard", "stmt", "inferred", "errdefer"]
TYPED = ["typed", "returned", "arg"]

PRELUDE = """const std = @import("std");
const E = error{Bad};
var rt_u: u32 = 5;
fn opt(c: bool) ?u32 {
    if (c) return rt_u;
    return null;
}
fn optv(c: bool) ?void {
    if (c) return {};
    return null;
}
fn eu(c: bool) E!u32 {
    if (c) return rt_u;
    return error.Bad;
}
fn euv(c: bool) E!void {
    if (c) return;
    return error.Bad;
}
fn show(id: u32, comptime T: type, v: T) void {
    std.debug.print("{d} {s} {any}\\n", .{ id, @typeName(T), v });
}
"""
PRE = "    var c = cin;\n    _ = &c;\n    var n: u32 = 0;\n    _ = &n;\n"


def cases() -> list[dict]:
    exprs = []
    for name, (tpl, arms) in CONSTRUCTS.items():
        for a, b in itertools.product(VALUES, VALUES if arms == 2 else [None]):
            e = tpl.replace("{A}", VALUES[a]).replace("{B}", VALUES[b] if b else "")
            exprs.append((name, a, b, e))
    for name, (lhs, tpl) in HANDLERS.items():
        for a, b in itertools.product(lhs, VALUES):
            exprs.append((name, a, b, tpl.replace("{L}", lhs[a]).replace("{B}", VALUES[b])))
    out = []
    for construct, a, b, e in exprs:
        base = dict(construct=construct, a=a, b=b, expr=e)
        out += [base | dict(pos=pos, ty=None) for pos in UNTYPED]
        out += [base | dict(pos=pos, ty=ty) for pos, ty in itertools.product(TYPED, TYPES)]
    for i, c in enumerate(out):
        c["id"] = i
    return out


def render(c: dict) -> str:
    i, e, pos = c["id"], c["expr"], c["pos"]
    t = TYPES.get(c["ty"] or "", "")
    head = f"fn case{i}(cin: bool) void {{\n{PRE}"
    body = {
        "discard": f"    _ = {e};\n    show({i}, void, {{}});\n",
        "stmt": f"    ({e});\n    show({i}, void, {{}});\n",
        "inferred": f"    const x = {e};\n"
        f"    std.debug.print(\"{{d}} {{s}} {{any}}\\n\", .{{ {i}, @typeName(@TypeOf(x)), x }});\n",
        "typed": f"    const x: {t} = {e};\n    show({i}, {t}, x);\n",
        "arg": f"    show({i}, {t}, {e});\n",
        "errdefer": f"    show({i}, E!void, d{i}(c));\n",
        "returned": f"    show({i}, {t}, r{i}(c));\n",
    }[pos]
    helper = {
        "errdefer": f"fn d{i}(cin: bool) E!void {{\n{PRE}    errdefer ({e});\n"
        "    if (c or !c) return error.Bad;\n}\n",
        "returned": f"fn r{i}(cin: bool) {t} {{\n{PRE}    return {e};\n}}\n",
    }.get(pos, "")
    return f"{helper}{head}{body}}}\n"


def program(batch: list[dict]) -> tuple[str, dict[int, int]]:
    """The batch's source and the case each of its lines belongs to."""
    src, owner = PRELUDE, {}
    for c in batch:
        start = src.count("\n") + 1
        src += render(c)
        owner.update((ln, c["id"]) for ln in range(start, src.count("\n") + 1))
    calls = "".join(f"    case{c['id']}(true);\n    case{c['id']}(false);\n" for c in batch)
    return src + f"pub fn main() void {{\n{calls}}}\n", owner


ERR = re.compile(r"^(?P<file>[^:]+\.zig):(?P<line>\d+):\d+: error: (?P<msg>.*)$")


def norm(msg: str) -> str:
    return re.sub(r"(\s*\[[A-Za-z0-9-]+\])+$", "", msg).replace("`", "'")


def compile_batch(args, kind: str, src: Path, exe: Path) -> tuple[int, str]:
    env = dict(os.environ)
    if kind == "zig":
        env |= dict(ZIG_LOCAL_CACHE_DIR=str(src.parent / "zc"), ZIG_GLOBAL_CACHE_DIR=str(src.parent / "zg"))
        argv = [args.zig, "build-exe", str(src), "--zig-lib-dir", args.zig_lib, f"-femit-bin={exe}"]
    else:
        argv = [args.badc, str(src), "-o", str(exe)]
    p = subprocess.run(argv, capture_output=True, text=True, env=env, timeout=600)
    return p.returncode, p.stdout + p.stderr


def run_batch(args, kind: str, tag: str, batch: list[dict], work: Path):
    """Each case's result, and an error reported outside the cases."""
    d = work / f"{kind}{tag}"
    d.mkdir(parents=True, exist_ok=True)
    src, exe = d / "cases.zig", d / "cases.out"
    text, owner = program(batch)
    src.write_text(text)
    rc, out = compile_batch(args, kind, src, exe)
    res: dict[int, dict] = {c["id"]: {} for c in batch}
    if rc != 0:
        errs: dict[int, str] = {}
        for line in out.splitlines():
            m = ERR.match(line)
            if m and Path(m["file"]).name == src.name:
                errs.setdefault(owner.get(int(m["line"]), -1), norm(m["msg"]))
            elif m:
                errs.setdefault(-1, f"{Path(m['file']).name}: {norm(m['msg'])}")
        for cid, msg in errs.items():
            if cid in res:
                res[cid]["reject"] = msg
        if not errs:
            for r in res.values():
                r["reject"] = f"compiler exit status {rc}"
        return res, errs.get(-1)
    p = subprocess.run([str(exe)], capture_output=True, text=True, timeout=120)
    for line in p.stderr.splitlines():
        parts = line.split(" ", 2)
        if parts[0].isdigit() and int(parts[0]) in res:
            res[int(parts[0])].setdefault("run", []).append(" ".join(parts[1:]))
    for r in res.values():
        r["status"] = p.returncode
    return res, None


def evaluate(args, kind: str, all_cases: list[dict], work: Path) -> dict[int, dict]:
    """Each case's result: a batch with a rejected case is compiled again
    without it until the rest compiles."""
    results: dict[int, dict] = {}
    pending, rnd = list(all_cases), 0
    while pending:
        batches = [pending[i:i + args.batch] for i in range(0, len(pending), args.batch)]
        with cf.ThreadPoolExecutor(args.jobs) as ex:
            outs = list(ex.map(lambda ib: run_batch(args, kind, f"{rnd}_{ib[0]}", ib[1], work), enumerate(batches)))
        nxt = []
        for batch, (res, stray) in zip(batches, outs):
            rejected = any("reject" in r for r in res.values())
            for c in batch:
                r = res[c["id"]]
                if "reject" in r:
                    results[c["id"]] = {"reject": r["reject"]}
                elif stray and not rejected:
                    results[c["id"]] = {"reject": f"outside the cases: {stray}"}
                elif rejected or stray:
                    nxt.append(c)
                else:
                    results[c["id"]] = r
        pending, rnd = nxt, rnd + 1
    return results


def key(r: dict) -> str:
    return json.dumps(r, sort_keys=True)


def observed(zig: dict, badc: dict) -> dict:
    """badc's result, where a program Zig rejects reads as compiled: what it
    prints is not defined."""
    return {"compiles": True} if "reject" in zig and "reject" not in badc else badc


def load_expected() -> tuple[dict[int, dict], dict[int, dict]]:
    data = json.loads(EXPECTED.read_text())
    table = data["results"]
    zig = {i: table[k] for i, k in enumerate(data["zig"])}
    badc = {int(i): table[k] for i, k in data["badc"].items()}
    return zig, badc


def store(all_cases: list[dict], zig: dict[int, dict], badc: dict[int, dict]) -> None:
    table: list[dict] = []
    index: dict[str, int] = {}

    def ref(r: dict) -> int:
        k = key(r)
        if k not in index:
            index[k] = len(table)
            table.append(r)
        return index[k]

    data = {
        "cases": len(all_cases),
        "zig": [ref(zig[c["id"]]) for c in all_cases],
        "badc": {str(i): ref(badc[i]) for i in (c["id"] for c in all_cases) if key(badc[i]) != key(zig[i])},
    }
    data["results"] = table
    EXPECTED.write_text(json.dumps(data, separators=(",", ":"), sort_keys=True) + "\n")


def describe(c: dict) -> str:
    ty = f" {TYPES[c['ty']]}" if c["ty"] else ""
    return f"{c['id']} {c['pos']}{ty}: {c['expr']}"


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--badc", default=os.environ.get("BADC") or str(REPO_ROOT / "target/release/badc"))
    ap.add_argument("--zig", help="recompute Zig's results with this compiler")
    ap.add_argument("--zig-lib", help="Zig 0.17.1's lib directory, for --zig")
    ap.add_argument("--update", action="store_true", help="rewrite the list of differences")
    ap.add_argument("--jobs", type=int, default=os.cpu_count() or 4)
    ap.add_argument("--batch", type=int, default=200)
    args = ap.parse_args()
    if args.zig and not args.zig_lib:
        ap.error("--zig needs --zig-lib")
    if not args.zig and not EXPECTED.exists():
        ap.error(f"{EXPECTED.name} is missing: compute it with --zig")
    all_cases = cases()
    with tempfile.TemporaryDirectory(prefix="badc-rl-") as tmp:
        work = Path(tmp)
        zig, listed = load_expected() if EXPECTED.exists() else ({}, {})
        if args.zig:
            zig = evaluate(args, "zig", all_cases, work)
        badc = evaluate(args, "badc", all_cases, work)
    badc = {i: observed(zig[i], r) for i, r in badc.items()}
    differ = {c["id"] for c in all_cases if key(badc[c["id"]]) != key(zig[c["id"]])}
    print(f"result location: {len(all_cases)} cases, {len(differ)} differ from Zig, {len(listed)} listed")
    if args.update or args.zig:
        store(all_cases, zig, badc)
        return 0
    failed = 0
    for c in all_cases:
        i = c["id"]
        want = listed.get(i, zig[i])
        if key(badc[i]) != key(want):
            failed += 1
            what = "now matches Zig" if i in listed and i not in differ else "differs"
            print(f"  {what}: {describe(c)}\n    zig:  {key(zig[i])}\n    badc: {key(badc[i])}")
    print(f"result location: {failed} unexpected")
    return 1 if failed else 0


if __name__ == "__main__":
    sys.exit(main())
