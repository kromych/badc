#!/usr/bin/env python3
"""Differential test of badc's Fortran formatted input against gfortran.

A case is one field read under one format into one variable. The fields are
generated from a seed: binary64 and binary32 values written in the decimal
forms F2018 13.7.2.3.2 admits (with and without a decimal point, with each
exponent letter or with a signed exponent alone, the exact decimal expansion of
a value or of a midpoint between two values, a midpoint with its last digit
changed), integers in base 10, 2, 8 and 16, and logical values, with leading,
trailing and embedded blanks under BN and BZ, the comma decimal symbol, scale
factors and rounding modes, and an occasional character no field admits.

Every case reads an internal file under a format held in a CHARACTER variable,
with IOSTAT=, and prints the bits it read or the IOSTAT= value. With `--list`
each field, without its blanks, is read list-directed (13.10.3), with the
DECIMAL= or ROUND= specifier of its format's DC or rounding mode. The cases are
split into programs of `--chunk` cases, built by gfortran and by badc, both run,
and the lines compared. Differences with a measured reason are counted apart
(`EXPECTED`); a rounding difference counts only when badc's result is the one
computed here from the exact value of the field. Exit status: 0 when every other
case agrees, 1 when one does not, 2 when gfortran or badc is missing.
`--self-test` checks the generator and the classification and needs neither
compiler.
"""

from __future__ import annotations

import argparse
import fractions
import os
import pathlib
import random
import re
import shutil
import struct
import subprocess
import sys
import tempfile

from fortran_format_diff import REPO, build_and_run

DECLS = {"r8": "real(8)", "r4": "real(4)", "i4": "integer(4)", "i8": "integer(8)", "l4": "logical"}
SHOW = {"r8": "Z16.16", "r4": "Z8.8", "i4": "I0", "i8": "I0", "l4": "L1"}
MODES = ["", "", "", "RU,", "RD,", "RZ,", "RN,", "RC,", "BZ,", "BN,", "DC,", "1P,", "-2P,", "3P,"]

LIST_SPEC = {"RU": "round='up', ", "RD": "round='down', ", "RZ": "round='zero', ",
             "RN": "round='nearest', ", "RC": "round='compatible', ", "DC": "decimal='comma', "}

EXPECTED = {
    "rc-tie": "RC on a tie: gfortran 16 rounds to even, F2018 13.7.2.3.8 away from zero",
    "exponent": "an exponent of 10000 or more: gfortran 16 refuses it (IOSTAT 5010)",
    "inexact": "gfortran 16 is not correctly rounded; badc matches the exact value",
    "blank-l": "a blank L field, F2018 13.7.3's T or F missing: gfortran 16 reads on past the field's end",
}


def f64(bits: int) -> float:
    return struct.unpack("<d", struct.pack("<Q", bits))[0]


def f32(x: float) -> float:
    return struct.unpack("<f", struct.pack("<f", max(min(x, 3.4e38), -3.4e38)))[0]


def midpoint(x: float, kind: str) -> str:
    """The exact decimal expansion of the midpoint between |x| and the next value up."""
    fmt, ifmt = ("<d", "<Q") if kind == "r8" else ("<f", "<I")
    up = struct.unpack(fmt, struct.pack(ifmt, struct.unpack(ifmt, struct.pack(fmt, abs(x)))[0] + 1))[0]
    m = (fractions.Fraction(abs(x)) + fractions.Fraction(up)) / 2
    k = m.denominator.bit_length() - 1
    s = str(m.numerator * 5**k).rjust(k + 1, "0")
    return s[:-k] + "." + s[-k:] if k else s


def real_text(rng: random.Random, x: float, kind: str) -> str:
    style = rng.randrange(7)
    finite = x == x and abs(x) < 1e300 and x != 0
    if style == 0:
        return repr(x)
    if style == 1:
        return "%.*e" % (rng.randint(0, 30), x)
    if style == 2:
        return ("%.*e" % (rng.randint(0, 20), x)).replace("e", rng.choice(["D", "d", "E", "Q", ""]))
    if style == 3 and abs(x) < 1e25:
        return "%.*f" % (rng.randint(0, 25), x)
    if style == 4:
        return str(rng.randint(-(10 ** rng.randint(1, 30)), 10 ** rng.randint(1, 30)))
    if not finite:
        return repr(x)
    t = midpoint(x, kind)
    return t[:-1] + rng.choice("0123456789") if style == 5 else t


def random_real(rng: random.Random) -> float:
    k = rng.randrange(6)
    if k == 0:
        return f64(rng.getrandbits(63))
    if k == 1:
        return f64(rng.getrandbits(52))
    if k == 2:
        return 10.0 ** rng.randint(-30, 30) * rng.choice([1, 1.5, 0.1, 3])
    if k == 3:
        return rng.uniform(-1000, 1000)
    return f64(rng.getrandbits(52) | (rng.choice([0x7FE, rng.randint(1, 60)]) << 52))


def blanks(rng: random.Random, t: str) -> str:
    t = " " * rng.randint(0, 3) + t + " " * rng.randint(0, 2)
    if rng.random() < 0.1 and len(t) > 3:
        i = rng.randrange(1, len(t) - 1)
        t = t[:i] + " " + t[i:]
    return t


def cases(seed: int, count: int) -> list[tuple[str, str, str]]:
    rng = random.Random(seed)
    out = []
    for _ in range(count):
        kind = rng.choice(["r8", "r8", "r4", "i4", "i8", "l4"])
        mode = rng.choice(MODES)
        if kind[0] == "r":
            x = random_real(rng)
            x = f32(x) if kind == "r4" else x
            t = real_text(rng, x, kind)
            t = t if t.startswith("-") or rng.random() < 0.5 else "-" + t
            t = t.replace(".", ",") if "DC" in mode else t
            t = blanks(rng, t.replace(".", "") if rng.random() < 0.2 else t)
            t = t[:-1] + rng.choice("x.+eQ") if rng.random() < 0.02 else t
            desc = rng.choice(["F", "E", "D", "ES", "EN", "G"])
            fmt = f"({mode}{desc}{len(t)}.{rng.randint(0, 6)})"
        elif kind[0] == "i":
            bits = 32 if kind == "i4" else 64
            v = rng.randint(-(2 ** (bits - 1)), 2 ** (bits - 1) - 1) * (1000 if rng.random() < 0.1 else 1)
            desc = rng.choice(["I", "I", "G", "B", "O", "Z"])
            if desc in "BOZ":
                t = format(v % (1 << (bits + 4 * (rng.random() < 0.05))), {"B": "b", "O": "o", "Z": "X"}[desc])
            else:
                t = str(v) if rng.random() < 0.95 else "+" + str(abs(v))
            t = blanks(rng, t)
            t = t[:-1] + rng.choice("x.+-") if rng.random() < 0.03 else t
            mode = rng.choice(["", "BZ,", "BN,"])
            fmt = f"({mode}G{len(t)}.0)" if desc == "G" else f"({mode}{desc}{len(t)})"
        else:
            t = rng.choice(["T", "F", ".TRUE.", ".false.", "t", " .f", "x", "True", "   F", "  "])
            fmt = f"(L{len(t)})"
        out.append((kind, fmt, t))
    return out


def list_cases(seed: int, count: int) -> list[tuple[str, str, str]]:
    """The cases read list-directed: a field without its blanks, a blank one as one blank,
    and the format "(F0.0)" with the DC or rounding mode of the case's, for the READ's
    specifier and the classification of a difference."""
    out = []
    for kind, fmt, t in cases(seed, count):
        mode = fmt[1:4] if fmt[1:3] in LIST_SPEC else ""
        out.append((kind, f"({mode}F0.0)", t.replace(" ", "") or " "))
    return out


def program(chunk: list[tuple[str, str, str]], listed: bool = False) -> str:
    lines = ["program input_cases", "  implicit none", "  character(len=:), allocatable :: s",
             "  character(len=64) :: f", "  integer :: ios"]
    lines += [f"  {decl} :: {k}" for k, decl in DECLS.items()]
    for n, (k, fmt, t) in enumerate(chunk):
        lit = t.replace("'", "''")
        reset = ".false." if k == "l4" else "0"
        spec = f"*, {LIST_SPEC.get(fmt[1:3], '')}" if listed else "f, "
        lines += [f"  s = '{lit}'", f"  f = '{fmt}'", f"  {k} = {reset}",
                  f"  read(s, {spec}iostat=ios) {k}",
                  f"  if (ios /= 0) then", f"    print '(I0,A,I0)', {n}, ' ERR ', ios", "  else",
                  f"    print '(I0,1X,{SHOW[k]})', {n}, {k}", "  end if"]
    return "\n".join(lines + ["end program", ""])


def correctly_rounded(kind: str, fmt: str, text: str) -> str | None:
    """The bits of a real field under BN and DP, rounded from its exact value; None for
    any other field."""
    m = re.match(r"\(((?:R[UDZNC],)?)((?:-?\d+P,)?)[A-Z]+\d+\.(\d+)\)$", fmt)
    x = re.match(r"([+-]?\d*\.?\d*)(?:[EeDdQq]?([+-]?\d+))?$", text.replace(" ", ""))
    if kind[0] != "r" or not m or not x or not x.group(1).strip("+-."):
        return None
    v = fractions.Fraction(x.group(1))
    v /= 1 if "." in x.group(1) else fractions.Fraction(10) ** int(m.group(3))
    v *= fractions.Fraction(10) ** (int(x.group(2)) if x.group(2) else -int(m.group(2)[:-2] or 0))
    mode = m.group(1)[:2] or "RN"
    p, emax, fmt, ifmt = (24, 127, "<f", "<I") if kind == "r4" else (53, 1023, "<d", "<Q")
    a = abs(v)
    if a == 0:
        return None
    e = a.numerator.bit_length() - a.denominator.bit_length()
    e += (fractions.Fraction(2) ** (e + 1) <= a) - (fractions.Fraction(2) ** e > a)
    ulp = fractions.Fraction(2) ** (max(e, 1 - emax) - p + 1)
    lo = a // ulp * ulp
    hi, rest = lo + ulp, a - lo
    up = {"RZ": False, "RU": v > 0, "RD": v < 0}.get(mode)
    if rest and up is None:
        half = rest * 2 - ulp
        up = half > 0 or (half == 0 and (mode == "RC" or (lo / ulp) % 2 == 1))
    r = hi if rest and up else lo
    if r >= fractions.Fraction(2) ** (emax + 1):
        return None
    bits = struct.unpack(ifmt, struct.pack(fmt, float(-r if v < 0 else r)))[0]
    return f"%0{2 * struct.calcsize(ifmt)}X" % bits


def expected(case: tuple[str, str, str], want: str, have: str) -> str | None:
    kind, fmt, text = case
    if kind == "l4" and not text.strip() and have.endswith("ERR 5010"):
        return "blank-l"
    t = text.lstrip(" ").replace(" ", "0") if "BZ" in fmt else text.replace(" ", "")
    big = re.search(r"[0-9.,]([EeDdQq][+-]?|[+-])0*(\d+)$", t)
    if want.endswith("ERR 5010") and big and int(big.group(2)) >= 10000:
        return "exponent"
    exact = correctly_rounded(kind, fmt, text)
    if exact is None or have.split(" ")[-1] != exact:
        return None
    return "rc-tie" if fmt.startswith("(RC,") else "inexact"


def run(args) -> int:
    gfortran = shutil.which(args.gfortran)
    badc = pathlib.Path(args.badc)
    if not gfortran or not badc.exists():
        print(f"missing: {'gfortran' if not gfortran else badc}", file=sys.stderr)
        return 2
    all_cases = (list_cases if args.list else cases)(args.seed, args.count)
    if args.work:
        os.makedirs(args.work, exist_ok=True)
    work = pathlib.Path(tempfile.mkdtemp(prefix="indiff-", dir=args.work))
    failures, counts = 0, {}
    for start in range(0, len(all_cases), args.chunk):
        chunk = all_cases[start : start + args.chunk]
        src, gexe, bexe = work / f"c{start}.f90", work / f"g{start}", work / f"b{start}"
        src.write_text(program(chunk, args.list))
        ok, ref = build_and_run([gfortran, "-o", str(gexe), str(src)], gexe, False)
        if not ok:
            print(f"gfortran rejects {src}: {ref.splitlines()[0]}", file=sys.stderr)
            return 1
        bcmd = [str(badc), str(src)] + (["--jit"] if args.jit else ["-o", str(bexe)])
        ok, got = build_and_run(bcmd, bexe, args.jit)
        if not ok:
            print(f"badc rejects {src}: {got.splitlines()[0]}")
            failures += len(chunk)
            continue
        want, have, shown = ref.splitlines(), got.splitlines(), 0
        for n, case in enumerate(chunk):
            a = want[n] if n < len(want) else "<missing>"
            b = have[n] if n < len(have) else "<missing>"
            reason = None if a == b else expected(case, a, b)
            if reason:
                counts[reason] = counts.get(reason, 0) + 1
            elif a != b:
                failures += 1
                shown += 1
                if shown <= args.show:
                    print(f"{case[0]} {case[1]} {case[2]!r}\n    gfortran: {a}\n    badc:     {b}")
    print(f"{len(all_cases)} cases, {failures} differ (seed {args.seed})")
    for key, n in sorted(counts.items()):
        print(f"  {n} expected: {EXPECTED[key]}")
    if args.keep:
        print(f"kept {work}")
    else:
        shutil.rmtree(work, ignore_errors=True)
    return 1 if failures else 0


def self_test() -> int:
    a = cases(7, 300)
    assert a == cases(7, 300), "generation is not deterministic"
    assert {k for k, _, _ in a} == set(DECLS)
    assert all(len(t) == int(re.search(r"[A-Z](\d+)", f[f.rfind(",") + 1 :]).group(1)) for k, f, t in a if k != "l4")
    assert program(a[:2]).count("read(s, f, iostat=ios)") == 2
    b = list_cases(7, 300)
    assert [(k, t.replace(" ", "") or " ") for k, _, t in a] == [(k, t) for k, _, t in b]
    assert all(f == "(F0.0)" or f[1:3] in LIST_SPEC for _, f, _ in b)
    assert program([("r4", "(RU,F0.0)", "0.1")], True).count("read(s, *, round='up', iostat=ios)") == 1
    assert midpoint(1.0, "r8") == "1.00000000000000011102230246251565404236316680908203125"
    assert correctly_rounded("r8", "(F3.1)", "0.1") == "3FB999999999999A"
    assert correctly_rounded("r8", "(RD,F3.1)", "0.1") == "3FB9999999999999"
    assert correctly_rounded("r4", "(RU,F3.1)", "0.1") == "3DCCCCCD"
    assert correctly_rounded("r8", "(F30.0)", "2.4703282292062328e-324") == "0000000000000001"
    assert correctly_rounded("r8", "(RC,F30.0)", "1.00000000000000011102230246251565404236316680908203125") == "3FF0000000000001"
    assert correctly_rounded("r8", "(F30.0)", "1.00000000000000011102230246251565404236316680908203125") == "3FF0000000000000"
    assert correctly_rounded("r8", "(-2P,F6.1)", "1.5") == "4062C00000000000"
    assert correctly_rounded("r8", "(BZ,F4.1)", "1.5") is None
    assert correctly_rounded("r8", "(2P,F5.2)", "12345") == "3FF3C083126E978D"
    assert correctly_rounded("r8", "(F5.2)", "123E1") == "402899999999999A"
    tie = "340000005355641226733567625772989939712"
    assert correctly_rounded("r4", "(RC,D42.0)", tie) == "7F7FC99F"
    tie = ("r8", "(RC,F60.0)", "1.00000000000000011102230246251565404236316680908203125")
    assert expected(tie, "0 3FF0000000000000", "0 3FF0000000000001") == "rc-tie"
    assert expected(tie, "0 3FF0000000000000", "0 3FF0000000000002") is None
    assert expected(("r8", "(BZ,F12.1)", "9.321e+307  "), "0 ERR 5010", "0 7FF0000000000000") == "exponent"
    assert expected(("r8", "(F12.1)", "9.321e+307  "), "0 ERR 5010", "0 7FF0000000000000") is None
    assert expected(("l4", "(L2)", "  "), "0 F", "0 ERR 5010") == "blank-l"
    assert expected(("l4", "(L2)", "  "), "0 ERR 5010", "0 F") is None
    print("fortran_input_diff self-test: ok")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--badc", default=str(REPO / "target/release/badc"))
    ap.add_argument("--gfortran", default=os.environ.get("GFORTRAN", "gfortran"))
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--count", type=int, default=2000)
    ap.add_argument("--chunk", type=int, default=400)
    ap.add_argument("--show", type=int, default=20, help="differences printed per program")
    ap.add_argument("--jit", action="store_true", help="run badc's programs under --jit")
    ap.add_argument("--list", action="store_true", help="read each field list-directed")
    ap.add_argument("--work", default=None, help="directory for the generated programs")
    ap.add_argument("--keep", action="store_true", help="keep the generated programs")
    ap.add_argument("--self-test", action="store_true")
    args = ap.parse_args()
    return self_test() if args.self_test else run(args)


if __name__ == "__main__":
    sys.exit(main())
