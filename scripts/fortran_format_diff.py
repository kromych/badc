#!/usr/bin/env python3
"""Differential test of badc's Fortran formatted output against gfortran.

A case is one value written under one format. The values are generated from a
seed: the edge cases of IEEE 754 binary64 and binary32 (signed zeros,
subnormals, the extremes, infinities and NaN, decimal ties) and of the integer
kinds, then random bit patterns and random decimal values. The formats are
generated from the F2018 13.7 edit descriptors with random widths, digit
counts, exponent widths, scale factors, sign modes, rounding modes and decimal
modes, so a field too narrow for its value, which prints asterisks, is common.

Every case writes to an internal file under a format held in a CHARACTER
variable, with IOSTAT=, and prints the record or the fact that the statement
failed: a format the processor refuses at run time is part of the comparison.
`--constant` writes the formats as constants instead, the compile-time path of
the same edit descriptors; a format gfortran refuses at compile time stays a
run-time one. `--list` writes lists of integers of each kind, reals, complex,
logical and character values list-directed instead, to standard output and to
an internal file too short for some of them, and compares the bytes.
`--namelist` writes namelist groups of the same values, as scalars, arrays
whose repeated values make repeat counts, and arrays of a derived type, to
standard output, to a 400-character internal file and to four 40-character
records, and compares the bytes; after an error only the IOSTAT is compared.

The cases are split into programs of `--chunk` cases. Each program is built by
gfortran and by badc (natively, unless `--jit`), both run, and the lines are
compared. A program badc fails to build is reported with its first error; one
gfortran fails to build is a defect of the generator and stops the run.

Some differences are expected and counted apart, each for a measured reason
(`EXPECTED`). Exit status: 0 when every other case agrees, 1 when one does
not, 2 when gfortran or badc is missing. `--self-test` checks the generator and the comparison and
needs neither compiler.
"""

from __future__ import annotations

import argparse
import fractions
import math
import os
import pathlib
import random
import re
import shutil
import struct
import subprocess
import sys
import tempfile

REPO = pathlib.Path(__file__).resolve().parent.parent

# Values (as bit patterns) every run includes.
EDGE_F64 = [
    0.0, -0.0, 1.0, -1.0, 0.1, 0.5, 1.5, 2.5, 0.125, 0.375, 0.625, 1e-5, 9.995,
    99.95, 999.5, 1234.5678, -0.000123456, 1e10, 1e15, 1e16, 1e22, 1e23,
    123456789012345678.0, 0.1 + 0.2, 1 / 3, 2 / 3, 3.141592653589793,
    2.718281828459045, 0.25, 0.75, 1.25, 2.675, 0.045, 5e-1, 9.5, 95.0, 0.95,
    1.7976931348623157e308, 2.2250738585072014e-308, 2.2250738585072009e-308,
    5e-324, 5e-310, 1e-300, 1e300, 4503599627370496.5, 9007199254740993.0,
]
SPECIAL_F64 = [0x7FF0000000000000, 0xFFF0000000000000, 0x7FF8000000000000]
EDGE_I64 = [0, 1, -1, 7, -7, 42, 255, 256, -256, 2**31 - 1, -(2**31), 2**63 - 1, -(2**63)]

SIGN_MODES = ["", "", "", "SP,", "SS,", "S,"]
ROUND_MODES = ["", "", "", "RU,", "RD,", "RZ,", "RN,", "RC,", "RP,"]
DECIMAL_MODES = ["", "", "", "", "DC,", "DP,"]


def f64_bits(x: float) -> int:
    return struct.unpack("<Q", struct.pack("<d", x))[0]


def f32_bits(x: float) -> int:
    return struct.unpack("<I", struct.pack("<f", x))[0]


def signed(bits: int, width: int) -> int:
    return bits - (1 << width) if bits >> (width - 1) else bits


def random_f64_bits(rng: random.Random) -> int:
    pick = rng.random()
    if pick < 0.4:
        return rng.getrandbits(63) | (rng.getrandbits(1) << 63)
    if pick < 0.5:
        # A subnormal.
        return rng.getrandbits(52) | (rng.getrandbits(1) << 63)
    # A decimal value of a few digits, the kind a program prints.
    digits = rng.randint(1, 17)
    mantissa = rng.randint(1, 10**digits - 1)
    exp = rng.randint(-30, 30)
    return f64_bits(float(f"{'-' if rng.random() < 0.3 else ''}{mantissa}e{exp}"))


def values(rng: random.Random, count: int) -> list[tuple[str, int]]:
    """(kind, bits) pairs: `r8` binary64, `r4` binary32, `i4` and `i8` integers."""
    out: list[tuple[str, int]] = [("r8", f64_bits(x)) for x in EDGE_F64]
    out += [("r8", b) for b in SPECIAL_F64]
    out += [("r4", f32_bits(x)) for x in EDGE_F64 if abs(x) < 3e38]
    out += [("i8", v & (2**64 - 1)) for v in EDGE_I64]
    out += [("i4", v & (2**32 - 1)) for v in EDGE_I64 if -(2**31) <= v < 2**31]
    while len(out) < count:
        pick = rng.random()
        if pick < 0.6:
            out.append(("r8", random_f64_bits(rng)))
        elif pick < 0.75:
            out.append(("r4", rng.getrandbits(32)))
        else:
            width = rng.choice([32, 64])
            v = rng.choice([rng.getrandbits(width), rng.randint(-1000, 1000) & (2**width - 1)])
            out.append(("i4" if width == 32 else "i8", v))
    return out


def real_descriptor(rng: random.Random) -> str:
    w = rng.randint(0, 30)
    d = rng.randint(0, 12)
    e = rng.randint(1, 4)
    kind = rng.choice(["F", "E", "ES", "EN", "D", "G", "G0", "Z", "B", "O"])
    if kind == "F":
        return f"F{w}.{d}"
    if kind == "G0":
        # G0.0 has no form for a real value (F2018 13.7.2.3.3 p5).
        return rng.choice(["G0", f"G0.{max(d, 1)}"])
    if kind in "ZBO":
        return f"{kind}{w}" if rng.random() < 0.5 else f"{kind}{w}.{d}"
    w = max(w, 1)
    exp = f"E{e}" if kind != "D" and rng.random() < 0.3 else ""
    return f"{kind}{w}.{d}{exp}"


def integer_descriptor(rng: random.Random) -> str:
    w = rng.randint(0, 70)
    kind = rng.choice(["I", "I", "B", "O", "Z", "G"])
    if kind == "G":
        return f"G{max(w, 1)}"
    if rng.random() < 0.4:
        return f"{kind}{w}.{rng.randint(0, w if w else 20)}"
    return f"{kind}{w}"


def format_for(rng: random.Random, kind: str) -> str:
    desc = integer_descriptor(rng) if kind[0] == "i" else real_descriptor(rng)
    scale = ""
    if kind[0] == "r" and rng.random() < 0.3:
        scale = f"{rng.randint(-3, 3)}P,"
    modes = rng.choice(SIGN_MODES) + rng.choice(ROUND_MODES) + rng.choice(DECIMAL_MODES)
    return f"({modes}{scale}{desc})"


def cases(seed: int, count: int) -> list[tuple[str, int, str]]:
    rng = random.Random(seed)
    return [(k, b, format_for(rng, k)) for k, b in values(rng, count)]


DECLS = {
    "r8": ("real(8)", "integer(8)"),
    "r4": ("real(4)", "integer(4)"),
    "i8": ("integer(8)", "integer(8)"),
    "i4": ("integer(4)", "integer(4)"),
}


def int_literal(bits: int, kind: str) -> str:
    width = 64 if kind.endswith("8") else 32
    v = signed(bits, width)
    suffix = "_8" if width == 64 else ""
    # The most negative value has no literal: write it as an expression.
    return f"({v + 1}{suffix} - 1{suffix})" if v == -(2 ** (width - 1)) else f"{v}{suffix}"


def program(chunk: list[tuple[str, int, str]], constant: bool, runtime: set[int] = frozenset()) -> str:
    """One program writing each case of `chunk` as `<index> [<record>]` or `<index> ERR`,
    under constant formats with `constant` but for the cases in `runtime`."""
    lines = [
        "program fmtdiff",
        "  implicit none",
        "  character(len=200) :: buf",
        "  character(len=40) :: f",
        "  integer :: ios",
        "  real(8) :: r8",
        "  real(4) :: r4",
        "  integer(8) :: i8, b8",
        "  integer(4) :: i4, b4",
    ]
    for n, (kind, bits, fmt) in enumerate(chunk):
        width = 64 if kind.endswith("8") else 32
        var = kind
        if kind[0] == "r":
            holder = "b8" if width == 64 else "b4"
            lines.append(f"  {holder} = {int_literal(bits, kind)}")
            lines.append(f"  {var} = transfer({holder}, {var})")
        else:
            lines.append(f"  {var} = {int_literal(bits, kind)}")
        if constant and n not in runtime:
            lines.append(f"  write(buf, '{fmt}', iostat=ios) {var}")
        else:
            lines.append(f"  f = '{fmt}'")
            lines.append(f"  write(buf, f, iostat=ios) {var}")
        lines.append(f"  call show({n}, buf, ios)")
    lines += [
        "contains",
        "  subroutine show(n, buf, ios)",
        "    integer, intent(in) :: n, ios",
        "    character(len=*), intent(in) :: buf",
        "    if (ios == 0) then",
        "      write(*, '(I0,A,A,A)') n, ' [', trim(buf), ']'",
        "    else",
        "      write(*, '(I0,A)') n, ' ERR'",
        "    end if",
        "  end subroutine show",
        "end program fmtdiff",
    ]
    return "\n".join(lines) + "\n"


LIST_TEXTS = ["", "a", "xyz", "Hello, world", "it's", 'say "hi"']


def list_cases(seed: int, count: int) -> list[list[tuple[str, object]]]:
    """Item lists for list-directed output: (`i1`..`i8`, value), (`r4` or `r8`, bits),
    (`z4` or `z8`, (bits, bits)), (`l`, bool) or (`c`, text)."""
    rng = random.Random(seed)
    reals = {k: [b for kb, b in values(rng, count) if kb == k] for k in ("r4", "r8")}
    out = []
    for _ in range(count):
        items: list[tuple[str, object]] = []
        for _ in range(rng.choice([0, 1, 1, 2, 3, 4, 6])):
            pick, k = rng.random(), rng.choice("48")
            if pick < 0.25:
                bits = rng.choice([8, 16, 32, 64])
                lim = 2 ** (bits - 1)
                v = rng.choice([0, 1, -1, lim - 1, -lim, rng.randrange(-lim, lim), rng.randint(-999, 999)])
                items.append((f"i{bits // 8}", (v + lim) % (2 * lim) - lim))
            elif pick < 0.55:
                items.append((f"r{k}", rng.choice(reals[f"r{k}"])))
            elif pick < 0.7:
                items.append((f"z{k}", (rng.choice(reals[f"r{k}"]), rng.choice(reals[f"r{k}"]))))
            elif pick < 0.8:
                items.append(("l", rng.random() < 0.5))
            else:
                items.append(("c", rng.choice(LIST_TEXTS)))
        out.append(items)
    return out


def list_program(chunk: list[list[tuple[str, object]]]) -> str:
    """One program writing each item list to standard output, then to a 40-character
    internal file as `<index> [<record>]` or `<index> ERR <iostat>`."""
    lines = [
        "program listdiff",
        "  implicit none",
        "  character(len=40) :: buf",
        "  integer :: ios",
        "  real(4) :: x4(6), t4a, t4b",
        "  real(8) :: x8(6), t8a, t8b",
        "  complex(4) :: z4(6)",
        "  complex(8) :: z8(6)",
    ]
    for n, items in enumerate(chunk):
        exprs = []
        for slot, (kind, v) in enumerate(items, 1):
            if kind[0] == "i":
                exprs.append(f"int({int_literal(v % 2**64, 'i8')}, {kind[1]})")
            elif kind[0] == "r":
                lit = int_literal(v, f"i{kind[1]}")
                lines.append(f"  x{kind[1]}({slot}) = transfer({lit}, x{kind[1]}(1))")
                exprs.append(f"x{kind[1]}({slot})")
            elif kind[0] == "z":
                # Through variables: gfortran refuses an infinity in a constant CMPLX.
                for part, bits in zip("ab", v):
                    lines.append(f"  t{kind[1]}{part} = transfer({int_literal(bits, f'i{kind[1]}')}, t{kind[1]}a)")
                lines.append(f"  z{kind[1]}({slot}) = cmplx(t{kind[1]}a, t{kind[1]}b, {kind[1]})")
                exprs.append(f"z{kind[1]}({slot})")
            elif kind == "l":
                exprs.append(".true." if v else ".false.")
            else:
                exprs.append('"' + str(v).replace('"', '""') + '"')
        listed = ", ".join(exprs)
        lines.append(f"  write(*, *) {listed}" if exprs else "  write(*, *)")
        lines.append(f"  write(buf, *, iostat=ios) {listed}".rstrip(" ,"))
        lines.append(f"  call show({n}, buf, ios)")
    lines += [
        "contains",
        "  subroutine show(n, buf, ios)",
        "    integer, intent(in) :: n, ios",
        "    character(len=*), intent(in) :: buf",
        "    if (ios == 0) then",
        "      write(*, '(I0,A,A,A)') n, ' [', buf, ']'",
        "    else",
        "      write(*, '(I0,A,I0)') n, ' ERR ', ios",
        "    end if",
        "  end subroutine show",
        "end program listdiff",
    ]
    return "\n".join(lines) + "\n"


def list_compare(chunk, reference: str, got: str) -> list[str]:
    """One entry per item list whose two lines differ."""
    want, have = reference.splitlines(), got.splitlines()
    out = []
    for n, items in enumerate(chunk):
        a = want[2 * n : 2 * n + 2]
        b = have[2 * n : 2 * n + 2]
        if a != b:
            out.append(f"{n} {items}\n    gfortran: {a}\n    badc:     {b}")
    return out


def describe(case: tuple[str, int, str]) -> str:
    kind, bits, fmt = case
    width = 64 if kind.endswith("8") else 32
    if kind == "r8":
        shown = repr(struct.unpack("<d", struct.pack("<Q", bits))[0])
    elif kind == "r4":
        shown = repr(struct.unpack("<f", struct.pack("<I", bits))[0])
    else:
        shown = str(signed(bits, width))
    return f"{kind} {shown} (0x{bits:0{width // 4}x}) {fmt}"


# Differences with a known cause, measured with gfortran 16.
EXPECTED = {
    # F2018 12.11.2 ends the statement at an error. gfortran writes on after a
    # namelist value overflows an internal record and reports the end of file it
    # meets later: four 12-character records of `&G CS="ab","cd","ef", K8=5,-5 /`
    # hold ` &G`, ` CS="ab",,,`, ` K8=,,`, ` /` with IOSTAT -2, two of them -1.
    "nml-continue": "gfortran continues a namelist write after an overflow and reports the end of file",
    # F2018 13.7.2.3.8: RU and RD give the nearest representable value above or
    # below. gfortran first rounds to nearest 20 digits past the field's last
    # one for a real(8) value, 12 for a real(4) one, so it prints zero for a
    # smaller value: RU,F6.2 of 4.9d-23 is 0.00, RD,F19.1 of -1e-14 is -0.0.
    "far-below": "gfortran's RU and RD round a value far below the last digit to zero",
    # F2018 13.7.2.4: Zw.0 and Ow.0 print blanks only for a zero internal value.
    "m-zero": "gfortran prints blanks for Zw.0 and Ow.0 of every real(8) value",
    # The IR carries a real(4) value as binary64; widening quiets a signaling NaN.
    "snan32": "badc quiets a real(4) signaling NaN",
    # gfortran's EN takes the exponent e of the value printed to one digit and lowers
    # it when that digit is 1 and 1 - |x * 10**-e| > 0 in the value's kind. Just below
    # a power of ten the product rounds to 1: the digits are counted for e, then filled
    # or cut. EN26.14 of 999.99993896484375 is 999.99993896484400E+00.
    "en-exponent": "gfortran's EN keeps the exponent of a value just below a power of ten",
}

FORMAT_RE = re.compile(
    r"\((?P<modes>(?:[A-Z]+,)*)(?:(?P<k>-?\d)P,)?(?P<desc>[A-Z]+)(?P<w>\d+)(?:\.(?P<d>\d+))?(?:E\d+)?\)"
)


def significand(line: str) -> str | None:
    """The digits of the significand of the E-form field `line` prints."""
    m = re.search(r"\[\s*[-+]?([0-9.,]+)(?:[ED]|(?=[-+]))", line)
    return re.sub("[.,]", "", m.group(1)) if m else None


def gfortran_keeps_exponent(x: float, kind: str) -> bool:
    """Whether gfortran's EN keeps the exponent of x printed to one digit: the test of
    libgfortran's determine_en_precision, with 10**|e| formed by repeated products."""
    def rnd(t: float) -> float:
        try:
            return struct.unpack("<f", struct.pack("<f", t))[0] if kind == "r4" else t
        except OverflowError:
            return math.copysign(math.inf, t)

    probe = f"{x:.0e}"
    e, p = int(probe.split("e")[1]), 1.0
    for _ in range(abs(e)):
        p = rnd(p * 10)
    p = rnd(1 / p) if e > 0 else p
    return probe.lstrip("-")[0] != "1" or not rnd(1 - abs(rnd(x * p))) > 0


def en_digits(a: fractions.Fraction, d: int) -> tuple[str, str]:
    """The significand digits of ENw.d of a > 0 rounded to nearest, and those gfortran
    prints when it counts them for the exponent one above a's."""
    q = a.numerator // a.denominator
    k = len(str(q)) - 1 if q else -len(str(a.denominator // a.numerator))
    k += (a >= fractions.Fraction(10) ** (k + 1)) - (a < fractions.Fraction(10) ** k)
    nb, nb_up = k % 3 + 1, (k + 1) % 3 + 1
    r = round(a / fractions.Fraction(10) ** (k + 1 - d - nb))
    exact = ("1" + "0" * (d if nb == 3 else d + nb)) if r == 10 ** (d + nb) else str(r)
    r = round(a / fractions.Fraction(10) ** (k + 1 - d - nb_up))
    shifted = "1" + "0" * d if r == 10 ** (d + nb_up) else str(r).ljust(d + nb, "0")[: d + nb]
    return exact, shifted


def expected(case: tuple[str, int, str], want: str, have: str) -> str | None:
    """The `EXPECTED` key for a difference, or None."""
    kind, bits, fmt = case
    m = FORMAT_RE.fullmatch(fmt)
    if not m:
        return None
    desc, d = m["desc"], m["d"]
    if kind == "r8" and desc in ("Z", "O") and d == "0":
        return "m-zero"
    snan32 = (bits >> 23) & 0xFF == 0xFF and not bits >> 22 & 1 and bits & 0x3FFFFF
    if kind == "r4" and desc in ("B", "O", "Z") and snan32:
        return "snan32"
    raw = struct.pack("<Q", bits) if kind == "r8" else struct.pack("<I", bits)
    x = struct.unpack("<d" if kind == "r8" else "<f", raw)[0] if kind[0] == "r" else 0.0
    if desc == "EN" and not re.search(r"\bR[UDZC],", m["modes"]) and x and math.isfinite(x):
        a, e = abs(fractions.Fraction(x)), int(f"{x:.0e}".split("e")[1])
        exact, shifted = en_digits(a, int(d or 0))
        shown = significand(want) == shifted != exact == significand(have)
        if a < fractions.Fraction(10) ** e and shown and gfortran_keeps_exponent(x, kind):
            return "en-exponent"
    if desc == "F" and re.search(r"\bR[UD],", m["modes"]) and kind[0] == "r":
        v = fractions.Fraction(x)
        scaled = abs(v) * fractions.Fraction(10) ** (int(d) + int(m["k"] or 0))
        zero = not re.search(r"[1-9]", want.split("[", 1)[-1])
        one_up = have[::-1].replace("1", "0", 1)[::-1] == want
        guard = 20 if kind == "r8" else 12
        if v and scaled < fractions.Fraction(1, 2 * 10**guard) and zero and one_up:
            return "far-below"
    return None


def compare(chunk, reference: str, got: str, counts: dict[str, int], skip=frozenset()) -> list[str]:
    """One line per case but `skip` whose output differs, but for those `expected`, which
    `counts` tallies."""
    want = reference.splitlines()
    have = got.splitlines()
    out = []
    for n, case in enumerate(chunk):
        a = want[n] if n < len(want) else "<missing>"
        b = have[n] if n < len(have) else "<missing>"
        if a == b or n in skip:
            continue
        reason = expected(case, a, b)
        if reason:
            counts[reason] = counts.get(reason, 0) + 1
        else:
            out.append(f"{describe(case)}\n    gfortran: {a}\n    badc:     {b}")
    return out


def constant_refused(src: pathlib.Path, chunk, errors: str) -> set[int]:
    """The cases whose constant format one of gfortran's `errors` names."""
    lines = src.read_text().splitlines()
    named = {lines[int(m) - 1] for m in re.findall(rf"^{re.escape(str(src))}:(\d+):", errors, re.M)}
    return {n for n, (_, _, fmt) in enumerate(chunk) if any(f"'{fmt}'" in line for line in named)}


def build_and_run(cmd: list[str], exe: pathlib.Path, run_jit: bool) -> tuple[bool, str]:
    r = subprocess.run(cmd, capture_output=True, text=True, errors="backslashreplace", timeout=600)
    if r.returncode != 0:
        return False, (r.stderr or r.stdout).strip() or f"rc={r.returncode}"
    if run_jit:
        return True, r.stdout
    r = subprocess.run([str(exe)], capture_output=True, text=True, errors="backslashreplace", timeout=600)
    return True, r.stdout


NML_DERIVED = ["  type d", "    integer :: i", "    real(8) :: r(2)", "    character(len=3) :: s", "  end type d"]


def nml_cases(seed: int, count: int) -> list[list[tuple[str, list, int | None]]]:
    """Namelist groups: objects (type, values, lower bound or None for a scalar) of the
    `list_cases` types, and `d`, the derived type `NML_DERIVED`, whose value is
    (integer, real(8) bits, real(8) bits, text). An array takes its values from a
    few drawn ones, so repeats occur."""
    rng = random.Random(seed)
    by_type: dict[str, list] = {}
    for items in list_cases(seed, count):
        for k, v in items:
            by_type.setdefault(k, []).append(v)
    out = []
    for _ in range(count):
        objs = []
        for _ in range(rng.choice([1, 1, 2, 3])):
            k = rng.choice(sorted(by_type) + ["d"])
            if k == "d":
                r8 = by_type["r8"]
                pool = [(rng.randint(-99, 99), rng.choice(r8), rng.choice(r8), rng.choice(LIST_TEXTS)[:3])
                        for _ in range(2)]
            else:
                pool = [rng.choice(by_type[k]) for _ in range(rng.choice([1, 2, 3]))]
            n = rng.choice([1, 1, 2, 3, 4, 7])
            lb = None if n == 1 and rng.random() < 0.5 else rng.choice([1, 1, 0, -2])
            objs.append((k, [rng.choice(pool) for _ in range(n)], lb))
        out.append(objs)
    return out


def nml_program(chunk: list[list[tuple[str, list, int | None]]]) -> str:
    """One program writing each group to standard output after a `#<index>` line, then
    to a 400-character internal file and to four 40-character records, each as
    `[<record>]` or `ERR <iostat>`."""
    decls, groups, body = [], [], []
    for n, objs in enumerate(chunk):
        names = []
        for j, (k, vals, lb) in enumerate(objs):
            name = f"o{n}_{j}"
            names.append(name)
            shape = "" if lb is None else f"({lb}:{lb + len(vals) - 1})"
            if k == "c":
                ty = f"character(len={max([1] + [len(v) for v in vals])})"
            else:
                ty = {"i": f"integer({k[1:]})", "r": f"real({k[1:]})", "z": f"complex({k[1:]})",
                      "l": "logical", "d": "type(d)"}[k[0]]
            decls.append(f"  {ty} :: {name}{shape}")
            for e, v in enumerate(vals):
                at = name if lb is None else f"{name}({lb + e})"
                if k[0] == "i":
                    body.append(f"  {at} = int({int_literal(v % 2**64, 'i8')}, {k[1:]})")
                elif k[0] == "r":
                    body.append(f"  {at} = transfer({int_literal(v, f'i{k[1]}')}, {at})")
                elif k[0] == "z":
                    for part, bits in zip("ab", v):
                        body.append(f"  t{k[1]}{part} = transfer({int_literal(bits, f'i{k[1]}')}, t{k[1]}a)")
                    body.append(f"  {at} = cmplx(t{k[1]}a, t{k[1]}b, {k[1]})")
                elif k == "l":
                    body.append(f"  {at} = {'.true.' if v else '.false.'}")
                elif k == "c":
                    body.append(f"  {at} = \"" + v.replace('"', '""') + '"')
                else:
                    i, r1, r2, t = v
                    body.append(f"  {at}%i = {i}")
                    body.append(f"  {at}%r(1) = transfer({int_literal(r1, 'i8')}, t8a)")
                    body.append(f"  {at}%r(2) = transfer({int_literal(r2, 'i8')}, t8a)")
                    body.append(f"  {at}%s = \"" + t.replace('"', '""') + '"')
        groups.append(f"  namelist /g{n}/ " + ", ".join(names))
        body += [
            f"  print '(A,I0)', '#', {n}",
            f"  write(*, nml=g{n})",
            f"  write(line, nml=g{n}, iostat=ios)",
            "  call show(ios, [line])",
            "  recs = ''",
            f"  write(recs, nml=g{n}, iostat=ios)",
            "  call show(ios, recs)",
        ]
    lines = ["program nmldiff", "  implicit none", *NML_DERIVED, "  character(len=400) :: line",
             "  character(len=40) :: recs(4)", "  integer :: ios", "  real(4) :: t4a, t4b",
             "  real(8) :: t8a, t8b", *decls, *groups, *body, "contains",
             "  subroutine show(ios, r)", "    integer, intent(in) :: ios",
             "    character(len=*), intent(in) :: r(:)", "    integer :: i",
             "    if (ios /= 0) then", "      write(*, '(A,I0)') 'ERR ', ios", "      return",
             "    end if", "    do i = 1, size(r)", "      write(*, '(A,A,A)') '[', r(i), ']'",
             "    end do", "  end subroutine show", "end program nmldiff"]
    return "\n".join(lines) + "\n"


def nml_compare(chunk, reference: str, got: str, counts: dict[str, int]) -> list[str]:
    """One entry per group whose output differs, after the expected difference
    `nml-continue`: gfortran -1 where badc stops at the first error, -2."""
    def blocks(text: str) -> dict[str, list[str]]:
        out: dict[str, list[str]] = {}
        key = ""
        for line in text.splitlines():
            if line.startswith("#"):
                key = line
            out.setdefault(key, []).append(line)
        return out
    want, have = blocks(reference), blocks(got)
    diffs = []
    for n, objs in enumerate(chunk):
        a, b = want.get(f"#{n}"), have.get(f"#{n}")
        if a == b:
            continue
        if a and b and a[-1] == "ERR -1" and b[-1] == "ERR -2" and a[:-1] == b[:-1]:
            counts["nml-continue"] = counts.get("nml-continue", 0) + 1
            continue
        pairs = [(x, y) for x, y in zip(a or [], b or []) if x != y][:2] or [(a, b)]
        diffs.append(f"{n} {objs}" + "".join(f"\n    gfortran: {x!r}\n    badc:     {y!r}" for x, y in pairs))
    return diffs


def run(args) -> int:
    gfortran = shutil.which(args.gfortran)
    badc = pathlib.Path(args.badc)
    if not gfortran or not badc.exists():
        print(f"missing: {'gfortran' if not gfortran else badc}", file=sys.stderr)
        return 2
    if args.namelist:
        all_cases = nml_cases(args.seed, args.count)
    else:
        all_cases = list_cases(args.seed, args.count) if args.list else cases(args.seed, args.count)
    if args.work:
        os.makedirs(args.work, exist_ok=True)
    work = pathlib.Path(tempfile.mkdtemp(prefix="fmtdiff-", dir=args.work))
    failures = 0
    counts: dict[str, int] = {}
    for start in range(0, len(all_cases), args.chunk):
        chunk = all_cases[start : start + args.chunk]
        src = work / f"c{start}.f90"
        gexe = work / f"g{start}"
        runtime: set[int] = set()
        shown: set[int] = set()
        bcmd = [str(badc), str(src)] + (["--jit"] if args.jit else ["-o", str(work / f"b{start}")])
        while True:
            if args.namelist:
                src.write_text(nml_program(chunk))
            else:
                src.write_text(list_program(chunk) if args.list else program(chunk, args.constant, runtime))
            ok, ref = build_and_run([gfortran, "-o", str(gexe), str(src)], gexe, False)
            refused = constant_refused(src, chunk, ref) - runtime if not ok and args.constant else set()
            if refused:
                runtime |= refused
                continue
            if not ok:
                print(f"gfortran rejects {src}: {ref.splitlines()[0]}", file=sys.stderr)
                return 1
            ok, got = build_and_run(bcmd, work / f"b{start}", args.jit)
            refused = constant_refused(src, chunk, got) - runtime if not ok and args.constant else set()
            if not refused:
                break
            # A constant badc refuses at compile time agrees with one gfortran
            # refuses at run time.
            want = ref.splitlines()
            for n in sorted(refused):
                if n >= len(want) or want[n] != f"{n} ERR":
                    print(f"{describe(chunk[n])}\n    gfortran: {want[n] if n < len(want) else '<missing>'}")
                    print("    badc:     refused at compile time")
                    shown.add(n)
            runtime |= refused
        failures += len(shown)
        if not ok:
            print(f"badc rejects {src}: {got.splitlines()[0]}")
            failures += len(chunk)
            continue
        if args.namelist:
            diffs = nml_compare(chunk, ref, got, counts)
        else:
            diffs = list_compare(chunk, ref, got) if args.list else compare(chunk, ref, got, counts, shown)
        failures += len(diffs)
        for d in diffs[: args.show]:
            print(d)
    print(f"{len(all_cases)} cases, {failures} differ (seed {args.seed})")
    for key, n in sorted(counts.items()):
        print(f"  {n} expected: {EXPECTED[key]}")
    if not args.keep:
        shutil.rmtree(work, ignore_errors=True)
    else:
        print(f"kept {work}")
    return 1 if failures else 0


def self_test() -> int:
    a = cases(7, 300)
    assert a == cases(7, 300), "generation is not deterministic"
    assert len(a) == 300 and {k for k, _, _ in a} == {"r8", "r4", "i8", "i4"}
    assert int_literal(2**63, "i8") == "(-9223372036854775807_8 - 1_8)"
    assert int_literal(5, "i4") == "5"
    src = program(a[:3], False)
    assert src.count("call show(") == 3 and "write(buf, f, iostat=ios)" in src
    assert "write(buf, '(" in program(a[:1], True)
    counts: dict[str, int] = {}
    diffs = compare(a[:2], "0 [x]\n1 [y]\n", "0 [x]\n1 [z]\n", counts)
    assert len(diffs) == 1 and "badc:     1 [z]" in diffs[0]
    assert len(compare(a[:2], "0 [x]\n1 [y]\n", "0 [x]\n", counts)) == 1 and not counts
    tiny = ("r8", f64_bits(4.9e-23), "(RU,F6.2)")
    assert expected(tiny, "0 [  0.00]", "0 [  0.01]") == "far-below"
    assert expected(("r8", f64_bits(9e-23), "(RU,F6.2)"), "0 [  0.01]", "0 [  0.02]") is None
    assert expected(("r4", f32_bits(-1e-14), "(RD,F5.1)"), "0 [ -0.0]", "0 [ -0.1]") == "far-below"
    assert expected(("r4", f32_bits(-1e-13), "(RD,F5.1)"), "0 [ -0.0]", "0 [ -0.1]") is None
    assert expected(("r8", f64_bits(1.5), "(SP,Z8.0)"), "0 []", "0 [********]") == "m-zero"
    assert expected(("r4", 0xFF8E176F, "(Z9)"), "0 [ FF8E176F]", "0 [ FFCE176F]") == "snan32"
    below = ("r4", f32_bits(999.99993896484375), "(EN26.14)")
    assert expected(below, "0 [999.99993896484400E+00]", "0 [999.99993896484375E+00]") == "en-exponent"
    assert expected(below, "0 [999.99993896484400E+00]", "0 [999.99993896484376E+00]") is None
    lowered = ("r4", f32_bits(999.99957275390625), "(EN26.14)")
    assert expected(lowered, "0 [999.99957275390600E+00]", "0 [999.99957275390625E+00]") is None
    four = ("r4", f32_bits(999.99993896484375), "(EN16.4)")
    assert expected(four, "0 [1.0000E+03]", "0 [999.9999E+00]") == "en-exponent"
    cut = ("r4", f32_bits(1e11), "(EN19.7)")
    assert expected(cut, "0 [99.9999979E+09]", "0 [99.9999980E+09]") == "en-exponent"
    tiny = ("r8", 0x01A56E1FC2F8F358, "(EN34.25)")
    tiny_gf, tiny_exact = "0 [999.9999999999998592781706700-303]", "0 [999.9999999999998592781706660-303]"
    assert expected(tiny, tiny_gf, tiny_exact) == "en-exponent"
    b = list_cases(7, 200)
    assert b == list_cases(7, 200) and [] in b
    assert {k[0] for items in b for k, _ in items} == {"i", "r", "z", "l", "c"}
    src = list_program([[("i1", -128), ("r4", f32_bits(1.5)), ("z8", (0, 1)), ("c", 'a"b')], []])
    assert "int(-128_8, 1)" in src and "transfer(1069547520, x4(1))" in src
    assert '"a""b"' in src and "\n  write(*, *)\n" in src and "write(buf, *, iostat=ios)\n" in src
    assert len(list_compare([[], []], "\n0 [ ]\n\n1 [ ]\n", "\n0 [ ]\n\n1 [x]\n")) == 1
    c = nml_cases(7, 200)
    assert c == nml_cases(7, 200)
    assert {k[0] for objs in c for k, _, _ in objs} == {"i", "r", "z", "l", "c", "d"}
    assert any(lb is None for objs in c for _, _, lb in objs)
    src = nml_program([[("i4", [3, 3], 0), ("c", ['a"b'], None)], [("d", [(1, 0, 0, "x")], -2)]])
    assert "integer(4) :: o0_0(0:1)" in src and "  namelist /g0/ o0_0, o0_1" in src
    assert 'o0_1 = "a""b"' in src and "type(d) :: o1_0(-2:-2)" in src and "o1_0(-2)%s = \"x\"" in src
    counts = {}
    ref, got = "#0\n&G0\nERR -1\n#1\nx\n", "#0\n&G0\nERR -2\n#1\ny\n"
    assert len(nml_compare([[], []], ref, got, counts)) == 1 and counts == {"nml-continue": 1}
    print("fortran_format_diff self-test: ok")
    return 0


def main() -> int:
    ap = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    ap.add_argument("--badc", default=str(REPO / "target/release/badc"))
    ap.add_argument("--gfortran", default=os.environ.get("GFORTRAN", "gfortran"))
    ap.add_argument("--seed", type=int, default=1)
    ap.add_argument("--count", type=int, default=2000)
    ap.add_argument("--chunk", type=int, default=400)
    ap.add_argument("--show", type=int, default=20, help="differences printed per program")
    ap.add_argument("--constant", action="store_true", help="constant formats instead of run-time ones")
    ap.add_argument("--jit", action="store_true", help="run badc's programs under --jit")
    ap.add_argument("--list", action="store_true", help="list-directed output instead")
    ap.add_argument("--namelist", action="store_true", help="namelist output instead")
    ap.add_argument("--work", default=None, help="directory for the generated programs")
    ap.add_argument("--keep", action="store_true", help="keep the generated programs")
    ap.add_argument("--self-test", action="store_true")
    args = ap.parse_args()
    return self_test() if args.self_test else run(args)


if __name__ == "__main__":
    sys.exit(main())
