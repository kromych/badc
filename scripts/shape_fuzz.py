#!/usr/bin/env python3
"""Differential checks of `badc` over generated programs, one construct each.

`csmith_fuzz.py` covers what csmith emits. csmith emits no designated
initializer, no floating point, no `__int128`, no variable-length array, no
`switch`, and nothing that crosses a compiler boundary. Each generator here
writes small programs of one such construct from a seed; the reference
compiler and `badc -O0` / `badc -O` build them, and what the programs print is
compared. A generator avoids undefined behavior by construction where it can,
and otherwise the reference build carries the sanitizers and a program they
stop is skipped.

The generators:

  initializers  nested designated initializers that override one another
                (C17 6.7.9p19, p21), static, constant and at run time
                The reference spells char array strings as character lists
                so a later zero initializer replaces the corresponding byte.
  dropped       a relocated static declared in an operand that is parsed and
                not evaluated (`sizeof`, `_Generic`, `typeof`, ...)
  layout        the bytes and bits of structures: bit-fields, zero widths,
                `#pragma pack`, nesting
  calls         structures passed and returned by value, fixed and variadic,
                with the callee and the caller built by different compilers
  constexpr     integer constant expressions as a static initializer, an
                enumerator, an array bound and a case label, against the
                same expression evaluated at run time
  floats        floating-point and integer arithmetic and conversions,
                folded and at run time
  int128        the same for `__int128`
  switch        dense and sparse labels, ranges, nesting, eight controlling
                types
  vla           variable-length arrays, over-aligned locals, `alloca`
  permute       loops that permute many live variables, with calls between
  regions       loops, `if`s and `switch`es in sequence and nested, with many
                variables live across all of them and calls between: the
                regions the register allocator saves values around
  returns       structures returned by inline functions into frame slots,
                kept on one arm, copied, partly rewritten and read back
  masks         selects and branches on the low word, or a narrower part, of
                `x & m` for 64-bit masks with bits on both sides of bit 31,
                some of them sign-extended 32-bit immediates
  rotates       32- and 64-bit rotates whose count `w - c` a return, a switch
                or another operation also reads
  iterators     loops in loops, driven by the result of an inlined function, a
                flag, or a counter with a constant start, left by `break` and
                `continue`, with their values read afterwards
  steps         pointers and counts that take a step beside a load or a store
                through them, and are then tested, behind comparisons of other
                values
  counts        loops that count up or down in every integer type and test the
                count before or after the step against any bound, from starts
                at the ends of the type as well, where the step wraps
  pressure      more values live in a loop than there are registers, of every
                width and in floating point, with divisors and wide constants
                that recur, memory operands, selects, and calls
  pointers      functions that write and read through pointers that their loops
                step, up, down, in inner loops, by turns, and in the functions
                that they call, into an object that the caller reads and
                writes on both sides of the call
  lanes         lanes written into vectors of 8 to 32 bytes, copies whose lanes
                are replaced and partly or never read while the first one is
                stored, vectors that `if`s and loops change, constants, and lanes
                loaded from and stored to static objects
  offsets       an `int` from an operation, a conversion, a load, a call, or a
                parameter that can leave other bits above the low word of its
                register, as an offset, a start, or a bound of loops over
                arrays, in constant accesses, comparisons, and conversions
  far           constants of any size added to the integer value of an address.
                The functions that `main` calls reach an object once all are
                summed modulo 2^64. The others access memory or name a number
                of bytes that no object has: they are built, and never called
  alignment     objects at addresses that are only as aligned as a packed
                structure or a type name (`aligned(1)`) asks for: their
                members, elements, bit-fields, and copies. Built with
                `-mstrict-align`, and run in the interpreter, which reports
                an access that is wider than its place is aligned for
  vector_calls  functions in two units that call one another with vectors of 8
                to 32 bytes, floating-point numbers, integers, and structures
  names         functions with an asm label that other declarations have, too:
                at file scope, in a block, weak, an alias, or an object. Each
                call by the first name passes the same constants, the others
                call it, take its address, or initialize an object with it. The
                reference has one name for each function. Definitions leave out
                names of parameters, and what follows them declares new names
  arguments     internal functions that read through pointers: always, on one
                arm, after a store or a call, after a null test, or a byte of
                another object; called in cycles with addresses of globals,
                members, and locals, and with null
  copies        structures and arrays in them copied by assignment, `memcpy`,
                calls, and swaps while they have no value yet, or only a part of
                one, on branches and in loops; read where a value has been
                written on every path
  filled        the same with a mask that follows each object at run time and
                says which elements have a value, so that those are printed that
                got theirs on the path taken. The objects are also reached
                through pointers that may be equal or that a call has kept
  arms          functions of every scalar type whose arms end in calls of one
                another and of themselves, converted, added to, or behind other
                calls, and that have one `return`
  repeats       functions that are called again with equal arguments and only give a
                value, or on one path also write, print, read what changes, or
                leave by `longjmp`; recursions whose calls overlap
  orders        `(x > y) - (x < y)` of numbers of each type, tested, switched on,
                and used in sorts and searches, and `memcmp` of up to 40 bytes
                of which one differs, or one before or behind them
  elements      loops that take one step for each element of up to three arrays:
                stores on a condition, selects, the greatest and the least
                element, counts and sums on a condition, conversions, roots, and
                absolute values, for every type and count of elements, with
                arrays that overlap, that end at a page no access may touch, or
                that are local, and with NaN and both zeros
  positions     objects with a few elements and the positions of a walk over them,
                read at offsets that vary, by elements and by bytes; loops with
                small counts, `continue`, and checks that end in `longjmp`, in one
                another
  truths        comparisons of each scalar type, NaN among the operands, and masks
                that are conditions of choices and branches, and numbers in
                sums and stores as well
  tables        local objects with constant initializers, which are read by index
                and by pointer, copied, chosen between, and in some functions
                written, given to others, or compared with those of the caller
  mutated       another generator's program cut short or with tokens dropped,
                repeated, swapped and replaced: `badc` ends each with a diagnostic or
                an object, never a panic, an internal error, a signal or a
                timeout. No reference takes part.
  assembly      another generator's program as the reference compiler's `-S`
                output: `badc` assembles and links what the reference
                assembles and links, and the two programs print the same. A
                statement `badc` refuses as unsupported skips the program.
                ELF hosts only.
  sections      functions, tables, and objects in sections of their own, of
                which those that nothing reaches refer to names that no unit
                defines: `badc --gc-sections` links the units of each
                compiler and the program prints what the reference's does.
                ELF hosts only.

A mismatch saves the program under `--keep` and fails the run. The reference
is `--cc`, else the first of `clang`, `gcc`, `cc` on PATH. `calls` links every
pairing with `badc`, which reads the reference compiler's objects on each
host. On x86-64 Linux, where the reference is clang and gcc is on PATH, a
`calls` program gcc and clang pass differently, which badc passes as gcc
does in every pairing with gcc, is counted apart and fails nothing. TODO: a `cl`
reference for the Windows hosts.
"""

import argparse
import itertools
import operator
import os
import platform
import random
import re
import shutil
import subprocess
import sys
import tempfile
from unittest import mock

RUN_TIMEOUT = 20
# A module with a 64-bit memory and a 64-bit table, as wasm64 output declares
# them: limits flag 0x04 of the memory64 proposal, no maximum.
WASM64_PROBE = bytes([0, 0x61, 0x73, 0x6D, 1, 0, 0, 0, 4, 4, 1, 0x70, 4, 0, 5, 3, 1, 4, 0])


def node_runs_wasm64() -> bool:
    """Whether node validates WASM64_PROBE, so runs wasm64 output."""
    js = f"process.exit(WebAssembly.validate(new Uint8Array({list(WASM64_PROBE)})) ? 0 : 1)"
    return subprocess.run(["node", "-e", js], capture_output=True).returncode == 0


NODE_WASI_RUN_JS = (
    "const fs=require('node:fs');const {WASI}=require('node:wasi');"
    "const b=fs.readFileSync(process.argv[1]);"
    "if(!WebAssembly.validate(b)){new WebAssembly.Module(b);process.exit(2);}"
    "const m=new WebAssembly.Module(b);"
    "const w=new WASI({version:'preview1',returnOnExit:true,args:[process.argv[1]]});"
    "const i=new WebAssembly.Instance(m,w.getImportObject());"
    "process.exit((w.start(i)||0)&0xff);"
)
# The generators whose output depends on the data model: without a clang that
# builds for the Wasm target, their cases compare badc -O0 with -O.
WASM_SELF_CHECK_GENERATORS = {"layout", "constexpr", "calls", "int128", "vla", "permute"}


def setup_wasm_ref(badc, cc, target, root):
    """The include directory of badc's installed WASI headers, when `target`
    is WebAssembly and `cc --target=<target>` builds objects against them."""
    if not target.startswith("wasm") or not cc:
        return None
    hdr_root = os.path.join(root, "wasi-headers")
    inst = subprocess.run([badc, "--install", hdr_root], capture_output=True, text=True)
    if inst.returncode != 0:
        return None
    inc = os.path.join(hdr_root, "include")
    probe_c = os.path.join(root, "probe.c")
    probe_o = os.path.join(root, "probe.o")
    with open(probe_c, "w") as f:
        f.write("#include <stdio.h>\nint main(void) { return 0; }\n")
    chk = subprocess.run(
        [cc, f"--target={target}", "-O0", "-w", "-isystem", inc, "-c", probe_c, "-o", probe_o],
        capture_output=True,
        text=True,
    )
    if chk.returncode != 0 or not os.path.isfile(probe_o):
        return None
    return inc


class Case:
    """One generated program: its files and how the reference builds it."""

    def __init__(self, files, ref_flags=(), calls=False, mutated=False, assembly=False, flags=(), strict_align=False,
                 sections=False):
        self.files = files
        self.strict_align = strict_align
        self.ref_flags = list(ref_flags)
        self.flags = list(flags)
        self.calls = calls
        self.mutated = mutated
        self.assembly = assembly
        self.sections = sections


MATH_LIBRARY = ["-lm"] if os.name == "posix" else []
# Undefined behavior traps, which needs no sanitizer runtime on the host.
SANITIZE = ["-fsanitize=undefined", "-fsanitize-undefined-trap-on-error"]


# --- initializers ---------------------------------------------------------

INIT_PRELUDE = """#include <stdio.h>
int g0 = 10, g1 = 11, g2 = 12;
int f0(void) { return 20; } int f1(void) { return 21; }
struct bits { unsigned a : 3; int b : 5; unsigned c : 9; char tag; };
struct leaf { int *p; int (*f)(void); const char *s; char name[4]; struct bits bf; };
struct node { struct leaf l; struct leaf ls[2]; short w[3]; long tail; };
__attribute__((noinline)) int id(int v) { return v; }
static int pv(int *p) { return p == &g0 ? 0 : p == &g1 ? 1 : p == &g2 ? 2 : p ? 9 : -1; }
static int fv(int (*f)(void)) { return f ? f() : -1; }
static int sv(const char *s) { return s ? s[0] : -1; }
"""


def initializer_reference(src):
    # Clang can drop a zero store after copying a string into a large
    # automatic aggregate. Spell out the same char[4] (C17 6.7.9p14, p21)
    # for the reference only. Keep pointer initializers and overrides intact.
    def chars(match):
        values = [repr(c) for c in match[1]]
        return ".name = { " + ", ".join(values + ["0"] * (4 - len(values))) + " }"

    return re.sub(r'\.name = "([a-z]{1,3})"', chars, src)


def gen_initializers(rnd):
    counter = itertools.count(1)

    def num(rt, lim=7):
        v = next(counter) % lim
        return f"id({v})" if rt and rnd.random() < 0.6 else str(v)

    def ptr():
        return rnd.choice(["&g0", "&g1", "&g2", "0"])

    def fn():
        return rnd.choice(["f0", "f1", "0"])

    def bits(rt):
        items = []
        for _ in range(rnd.randint(0, 3)):
            items.append(
                rnd.choice(
                    [f".a = {num(rt)}", f".b = {num(rt)}", f".c = {num(rt, 300)}", f".tag = {num(rt)}"]
                )
            )
        return "{ " + ", ".join(items) + " }"

    def leaf(rt):
        items = []
        for _ in range(rnd.randint(0, 5)):
            k = rnd.randrange(9)
            if k == 0:
                items.append(f".p = {ptr()}")
            elif k == 1:
                items.append(f".f = {fn()}")
            elif k == 2:
                items.append(".s = " + rnd.choice(['"ab"', '"q"', "0"]))
            elif k == 3:
                items.append(".name = " + rnd.choice(['"xy"', '"z"', "{ 65, 66 }", "{ [2] = 67 }"]))
            elif k == 4:
                items.append(f".name[{rnd.randrange(4)}] = {num(rt)}")
            elif k == 5:
                items.append(f".bf = {bits(rt)}")
            elif k == 6:
                items.append(f".bf.{rnd.choice(['a', 'b', 'tag'])} = {num(rt)}")
            elif k == 7:
                items.append(f".bf.c = {num(rt, 300)}")
            else:
                items.append(f".p = {ptr()}, .f = {fn()}")
        return "{ " + ", ".join(items) + " }"

    def node(rt):
        items = []
        for _ in range(rnd.randint(2, 7)):
            k = rnd.randrange(10)
            if k == 0:
                items.append(f".l = {leaf(rt)}")
            elif k == 1:
                items.append(".l." + rnd.choice(["p = &g1", "f = f1", 's = "k"', "bf.a = 5", "name[1] = 70"]))
            elif k == 2:
                items.append(f".ls[{rnd.randrange(2)}] = {leaf(rt)}")
            elif k == 3:
                items.append(".ls = { " + ", ".join(leaf(rt) for _ in range(rnd.randint(0, 2))) + " }")
            elif k == 4:
                member = rnd.choice(
                    ["p = &g2", "f = f0", 's = "m"', "bf.b = 3", "bf = { .c = 257 }", 'name = "no"']
                )
                items.append(f".ls[{rnd.randrange(2)}].{member}")
            elif k == 5:
                items.append(".w = { " + ", ".join(num(rt) for _ in range(rnd.randint(0, 3))) + " }")
            elif k == 6:
                items.append(f".w[{rnd.randrange(3)}] = {num(rt)}")
            elif k == 7:
                items.append(f".tail = {num(rt)}")
            elif k == 8:
                items.append(f".ls = {{ [{rnd.randrange(2)}] = {leaf(rt)} }}")
            else:
                items.append(f".l.bf = {bits(rt)}")
        return "{ " + ", ".join(items) + " }"

    def leaf_reads(p):
        reads = [f"pv({p}.p)", f"fv({p}.f)", f"sv({p}.s)"]
        reads += [f"{p}.name[{k}]" for k in range(4)]
        return reads + [f"(int){p}.bf.a", f"(int){p}.bf.b", f"(int){p}.bf.c", f"{p}.bf.tag"]

    def node_reads(p):
        reads = leaf_reads(p + ".l") + leaf_reads(p + ".ls[0]") + leaf_reads(p + ".ls[1]")
        return reads + [f"{p}.w[{k}]" for k in range(3)] + [f"(int){p}.tail"]

    # Two at file scope, one static local, one automatic of constants, two
    # automatic with values computed at run time.
    objects = [node(i >= 4) for i in range(6)]
    src = INIT_PRELUDE
    src += "".join(f"static struct node t{i} = {objects[i]};\n" for i in range(2))
    src += "int main(void) {\n"
    src += f"    static struct node t2 = {objects[2]};\n"
    src += "".join(f"    struct node t{i} = {objects[i]};\n" for i in range(3, 6))
    for i in range(6):
        reads = node_reads(f"t{i}")
        src += f'    printf("t{i}:' + " %d" * len(reads) + '\\n", ' + ", ".join(reads) + ");\n"
    src += "    return 0;\n}\n"
    return Case({"main.c": src, "reference.c": initializer_reference(src)})


# --- dropped --------------------------------------------------------------

DROPPED_STATICS = [
    ("static int *q = &e;", "*q"),
    ("static int *q = &e2;", "*q"),
    ("static int (*q)(void) = fn2;", "q()"),
    ("static void *q = &&l; l:;", "(q != 0)"),
    ('static void *q[4] = {&e2, fn2, "s", &&l}; l:;', "(q[x & 3] != 0)"),
    ('static const char *q = "stale";', "q[0]"),
]
DROPPED_OPERANDS = [
    "_Generic(x, int: 1, default: ({ D U; }))",
    "_Generic(({ D U; }), int: 1, default: 2)",
    "(int)sizeof(({ D U; }))",
    "(int)_Alignof(__typeof__(({ D U; })))",
    "__builtin_types_compatible_p(__typeof__(({ D U; })), int)",
    "__builtin_choose_expr(1, 1, ({ D U; }))",
    "__builtin_constant_p(({ D U; })) + 1",
    "1 ? 1 : ({ D U; })",
    "!(0 && ({ D U; }))",
]


def gen_dropped(rnd):
    (decl, use), operand = rnd.choice(DROPPED_STATICS), rnd.choice(DROPPED_OPERANDS)
    operand = operand.replace("D", decl).replace("U", use)
    src = f"""#include <stdio.h>
int e = 7;
int e2 = 9;
int fn2(void) {{ return 4; }}
static long head[3] = {{11, 12, 13}};
int f(int x) {{ return {operand}; }}
static long tail[6] = {{1, 2, 3, 4, 5, 6}};
static const char *names[3] = {{"a", "b", "c"}};
int main(void) {{
    printf("%ld %ld %ld | %ld %ld %ld %ld %ld %ld %s%s%s %d\\n", head[0], head[1], head[2],
           tail[0], tail[1], tail[2], tail[3], tail[4], tail[5], names[0], names[1], names[2], f(0));
    return 0;
}}
"""
    # An object in a section of its own has no other at its offset.
    return Case({"main.c": src}, flags=["-fdata-sections"])


# --- layout ---------------------------------------------------------------

LAYOUT_SCALARS = [
    "char", "signed char", "unsigned char", "short", "unsigned short", "int", "unsigned",
    "long", "unsigned long", "long long", "unsigned long long", "float", "double", "void *",
    "_Bool", "enum E",
]
# The widest bit-field every data model takes for the type.
BITFIELD_BITS = {
    "char": 8, "signed char": 8, "unsigned char": 8, "short": 16, "unsigned short": 16,
    "int": 32, "unsigned": 32, "long": 32, "unsigned long": 32, "long long": 64,
    "unsigned long long": 64, "_Bool": 1,
}


def gen_layout(rnd):
    src = "#include <stdio.h>\n#include <string.h>\n#include <stddef.h>\nenum E { E0, E1, E2 = 100000 };\n"
    src += (
        "static void dump(const char *tag, const void *p, int n) {\n"
        "    const unsigned char *b = (const unsigned char *)p; int i;\n"
        '    printf("%s ", tag); for (i = 0; i < n; i++) printf("%02x", b[i]); printf("\\n"); }\n'
    )
    body, types = "", []
    for si in range(rnd.randint(6, 10)):
        name = f"S{si}"
        kw = "union" if rnd.random() < 0.1 else "struct"
        pack = rnd.choice([0, 0, 0, 0, 1, 2, 4, 8])
        members, probes, named = [], "", False
        fill = "    memset(&s, 0, sizeof s); memset(&s.{m}, 0xff, sizeof s.{m}); "
        for mi in range(rnd.randint(1, 8)):
            m = f"m{mi}"
            show = f'dump("{name}.{m}", &s, (int)sizeof s);\n'
            k = rnd.randrange(12)
            if k < 4:
                members.append(f"{rnd.choice(LAYOUT_SCALARS)} {m};")
                probes += fill.format(m=m) + show
            elif k == 4:
                members.append(f"{rnd.choice(LAYOUT_SCALARS)} {m}[{rnd.randint(1, 3)}];")
                probes += fill.format(m=m) + show
            elif k == 5 and types:
                inner_kw, inner = rnd.choice(types)
                members.append(f"{inner_kw} {inner} {m};")
                probes += fill.format(m=m) + show
            elif k == 6:
                members.append(f"{rnd.choice(list(BITFIELD_BITS))} : 0;")
                continue
            elif k == 7:
                t = rnd.choice(list(BITFIELD_BITS))
                members.append(f"{t} : {rnd.randint(1, BITFIELD_BITS[t])};")
                continue
            else:
                t = rnd.choice(list(BITFIELD_BITS))
                members.append(f"{t} {m} : {rnd.randint(1, BITFIELD_BITS[t])};")
                ones = "1" if t == "_Bool" else f"({t})-1"
                probes += f"    memset(&s, 0, sizeof s); s.{m} = {ones}; " + show
            named = True
        if not named:
            members.append("int tail;")
        if pack:
            src += f"#pragma pack(push, {pack})\n"
        src += f"{kw} {name} {{ " + " ".join(members) + " };\n"
        if pack:
            src += "#pragma pack(pop)\n"
        body += (
            f'  {{ {kw} {name} s; printf("{name}: size %d align %d\\n", (int)sizeof s, '
            f"(int)_Alignof({kw} {name}));\n{probes}  }}\n"
        )
        types.append((kw, name))
    return Case({"main.c": src + "int main(void) {\n" + body + "  return 0;\n}\n"})


# --- alignment ------------------------------------------------------------

ALIGNED_SCALARS = [
    "signed char", "unsigned char", "short", "unsigned short", "int", "unsigned", "int", "unsigned",
    "long long", "unsigned long long", "float", "double", "__int128", "v4",
]
ALIGNMENT_PRELUDE = """#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef int v4 __attribute__((vector_size(16)));
static unsigned long long s = 7;
static void add(const void *at, int n) {
    const unsigned char *b = at;
    for (int i = 0; i < n; i++) s = s * 31 + b[i];
}
"""


class PlacedType:
    """An aggregate of the `alignment` generator: its members are
    `(name, type, dimensions)`, where a type is a scalar's name, another
    aggregate, `"*"` for a pointer to an `int`, or a number of bits."""

    def __init__(self, name, members, union):
        self.name, self.members, self.union = name, members, union
        self.has_pointer = any(t == "*" or isinstance(t, PlacedType) and t.has_pointer for _, t, _ in members)

    def places(self, at):
        """Each place in the object `at` with its type."""
        for name, ty, dims in self.members:
            for index in itertools.product(*map(range, dims)):
                place = f"{at}.{name}" + "".join(f"[{i}]" for i in index)
                yield from ty.places(place) if isinstance(ty, PlacedType) else [(place, ty)]


def placed_types(rnd):
    """Declarations of aggregates, half of them packed, and the types."""
    src, types = "", []
    for i in range(rnd.randint(4, 6)):
        union = i > 0 and rnd.random() < 0.15
        members = []
        for m in range(rnd.randint(2, 6)):
            inner = [t for t in types if not (union and t.has_pointer)]
            kind = rnd.random()
            if kind < 0.3 and inner:
                ty = rnd.choice(inner)
            elif kind < 0.4 and not union:
                ty = "*"
            elif kind < 0.5:
                ty = rnd.randint(1, 31)
            else:
                ty = rnd.choice(ALIGNED_SCALARS)
            dims = [] if isinstance(ty, int) else rnd.choice([[], [], [3], [4], [3, 3]])
            if isinstance(ty, PlacedType) and len(dims) > 1:
                dims = [3]
            members.append((f"m{m}", ty, dims))
        t = PlacedType(f"{'union' if union else 'struct'} T{i}", members, union)
        text = ""
        for name, ty, dims in members:
            spelled = ty.name if isinstance(ty, PlacedType) else {"*": "int *"}.get(ty, ty)
            text += f" unsigned {name} : {ty};" if isinstance(ty, int) else f" {spelled} {name}{''.join(f'[{d}]' for d in dims)};"
        packed = rnd.choice(["", "", " __attribute__((packed))", " __attribute__((packed))", " __attribute__((packed, aligned(2)))",
                             " __attribute__((packed, aligned(4)))"])
        src += f"{t.name} {{{text} }}{packed};\n"
        types.append(t)
    return src, types


def gen_alignment(rnd):
    decls, types = placed_types(rnd)
    src = ALIGNMENT_PRELUDE + decls
    lowered = []
    for i, ty in enumerate(["int", "short", "long long", "double", "v4", "__int128", rnd.choice(types), types[-1]]):
        align = 1 if ty == "short" else rnd.choice([1, 1, 2])
        src += f"typedef {ty.name if isinstance(ty, PlacedType) else ty} low{i} __attribute__((aligned({align})));\n"
        lowered.append((f"low{i}", ty))
    for i, t in enumerate(types):
        src += f"__attribute__((noinline)) static {t.name} same{i}({t.name} v) {{ return v; }}\n"

    def index(n):
        return rnd.choice([str(rnd.randrange(n)), f"i{rnd.randrange(3)}"])

    def inside(place, ty, whole=0.3):
        """A random place in `place`, an aggregate of the type `ty`, with its type."""
        while isinstance(ty, PlacedType) and rnd.random() > whole:
            name, ty, dims = rnd.choice(ty.members)
            place += f".{name}"
            if dims and rnd.random() < 0.1:
                place, dims = f"(*{place})", dims[1:]
            place += "".join(f"[{index(d)}]" for d in dims)
        return place, ty

    i0_vector = "(v4){(int)s, i0, i1, 3}"

    def number(ty):
        return f"({ty})(int)(s & 1023)" if ty != "v4" else i0_vector

    def statement(roots):
        place, ty = inside(*rnd.choice(roots))
        k = rnd.random()
        if isinstance(ty, PlacedType):
            i, name = types.index(ty), ty.name
            read = "".join(f" {{ __typeof__({at}) x = {at}; add(&x, sizeof x); }}" if not isinstance(t, int) else f" s = s * 31 + {at};"
                           for at, t in list(ty.places("t"))[:6] if t != "*")
            some, inner = inside("t", ty, whole=0)
            head = f"{{ {name} t = {place};"
            if inner == "*" or isinstance(inner, PlacedType) or k < 0.2:
                return head + read + " }"
            change = f"{some} = {i0_vector if inner == 'v4' else rnd.randrange(1, 9)};"
            if k < 0.35:
                return f"{{ {name} t = same{i}({place});{read} }}"
            if k < 0.5:
                return head + f" {change} {place} = t; }}"
            if k < 0.6:
                return head + f" {change} {place} = same{i}(t); }}"
            if k < 0.7:
                return head + f" {change} __builtin_memcpy(&{place}, &t, sizeof t); }}"
            if k < 0.75 and not ty.has_pointer:
                return f"__builtin_memset(&{place}, i1 + 5, sizeof {place});"
            if "(*" in some:
                return head + read + " }"
            part = some[1:]
            value = rnd.choice([f"(c ? {place} : t)", f"({{ {place}; }})", f"({place} = t)", f"(s++, {place})"])
            read = f"s = s * 31 + {value}{part};" if isinstance(inner, int) else f"{{ __typeof__({some}) x = {value}{part}; add(&x, sizeof x); }}"
            return head + f" {change} {read} }}"
        if isinstance(ty, int):
            return rnd.choice([f"s = s * 31 + {place};", f"{place} = s;", f"{place}++;", f"{place} ^= i2;"])
        if ty == "*":
            return rnd.choice([f"s = s * 31 + *{place};", f"s += {place}[{index(3)}];", f"{place}[{index(3)}] ^= i1;"])
        if k < 0.45:
            return f"{{ {ty} x = {place}; add(&x, sizeof x); }}"
        if k < 0.7:
            return f"{place} = {number(ty)};"
        if ty == "v4":
            return rnd.choice([f"{place}[i1] = i2;", f"s = s * 31 + (unsigned){place}[i2];", f"{place} ^= (v4){{1, 2, i0, 4}};"])
        if ty in ("float", "double"):
            return f"{place} = {number(ty)}; {place} += 1;"
        if k < 0.8:
            return f"{place} ^= ({ty})s;"
        if k < 0.9 and ty.startswith("unsigned"):
            return f"{place}{rnd.choice(['++', '--'])};"
        return f"s += __builtin_add_overflow(({ty})i1, ({ty})3, &{place});"

    body, calls = "", ""
    sizes = []
    for f in range(rnd.randint(2, 3)):
        params, args, roots, setup = [], [], [], ""
        for n in range(rnd.randint(2, 4)):
            if rnd.random() < 0.65:
                ty = rnd.choice(types)
                spelled = ty.name
            else:
                spelled, ty = rnd.choice(lowered)
            at = f"p{n}[0]" if rnd.random() < 0.5 else f"(*p{n})"
            params.append(f"{spelled} *p{n}")
            args.append(f"q{n}")
            place = f"_Alignof({spelled}) * {rnd.choice([1, 3, 5])}"
            setup += f"  {spelled} *q{n} = ({spelled} *)(room + offset + {place}); offset += (sizeof *q{n} + {place} + 15) & ~15;\n"
            sizes.append(f"sizeof({spelled}) + {place} + 15")
            whole = ty.places(f"q{n}[0]") if isinstance(ty, PlacedType) else []
            setup += "".join(f"  {place} = store + {rnd.randrange(3)};\n" for place, t in whole if t == "*")
            roots.append((at, ty))
        if rnd.random() < 0.5:
            ty = rnd.choice([t for t in types if not t.has_pointer] or [None])
            if ty is not None:
                body += f"static {ty.name} g{f}[3];\n"
                roots.append((f"g{f}[i1]", ty))
        lines = "".join(f"  {statement(roots)}\n" for _ in range(rnd.randint(8, 16)))
        body += f"__attribute__((noinline)) static void f{f}({', '.join(params)}, int i0, int i1, int i2, int c) {{\n{lines}}}\n"
        calls += f" {{\n{setup}  for (int k = 0; k < 3; k++) f{f}({', '.join(args)}, k, 2 - k, (k + 1) % 3, k & 1);\n"
        calls += f'  printf("f{f} %llx\\n", s);\n }}\n'
    src += body + (
        "static int store[8] = {1, 2, 3, 4, 5, 6, 7, 8};\n"
        f"int main(void) {{\n int size = {' + '.join(sizes)};\n"
        " unsigned char *room = malloc(size); int offset = 0;\n"
        " for (int i = 0; i < size; i++) room[i] = (unsigned char)(i * 37 + 11);\n"
        f"{calls} for (int i = 0; i < 8; i++) s = s * 31 + (unsigned)store[i];\n"
        ' for (int i = 0; i < offset; i++) if (i % 16 == 0) s ^= 1;\n printf("%llx\\n", s);\n free(room);\n return 0;\n}\n'
    )
    return Case({"main.c": src}, ["-fno-strict-aliasing", "-fwrapv"], strict_align=True)


# --- calls ----------------------------------------------------------------

CALL_SCALARS = [
    "char", "signed char", "unsigned char", "short", "unsigned short", "int", "unsigned",
    "long", "unsigned long", "long long", "float", "double", "void *", "_Bool",
]
FLOATING = ("float", "double", "long double")
PROMOTED = {
    "char": "int", "signed char": "int", "unsigned char": "int", "short": "int",
    "unsigned short": "int", "_Bool": "int", "float": "double",
}


# A bit-field's type and its width in bits on every host; `long` is left at
# 32 bits for LLP64.
BITFIELD_WIDTHS = {
    "int": 32, "unsigned": 32, "unsigned char": 8, "short": 16, "unsigned short": 16,
    "unsigned long": 32, "long": 32, "long long": 64, "unsigned long long": 64, "_Bool": 1,
}


def gen_calls(rnd):
    scalars = CALL_SCALARS + ["long double", "__int128"]

    def set_leaf(expr, ty, n):
        if ty == "void *":
            return f"    {expr} = (void *)(unsigned long)(k * 16 + {n} * 8);\n"
        if ty == "_Bool":
            return f"    {expr} = (k + {n}) & 1;\n"
        if ty == "long double":
            return f"    {expr} = ((k + {n}) & 1) ? {n}.25L : {n}.5L;\n"
        if ty in FLOATING:
            return f"    {expr} = ({ty})(k * 2 + {n}) / 4;\n"
        return f"    {expr} = ({ty})(k * 7 + {n} * 3 + 1);\n"

    def sum_leaf(expr, ty, mul=31):
        if ty == "void *":
            return f"    h = h * {mul} + (unsigned long){expr};\n"
        if ty == "long double":
            return f"    h = h * {mul} + ld_bits({expr});\n"
        if ty in FLOATING:
            return f"    h = h * {mul} + (unsigned long)(long)({expr} * 4);\n"
        return f"    h = h * {mul} + (unsigned long)(long){expr};\n"

    # A `long double` is set from constants and summed by its bytes, the
    # x87 format's ten: where the type is software floating point, the
    # reference compiler's arithmetic on it calls a library badc does not link.
    hdr = (
        "#include <float.h>\n#include <stdarg.h>\n#include <stddef.h>\n#include <stdio.h>\n"
        "#include <string.h>\n"
        "#define LD_BYTES (LDBL_MANT_DIG == 64 ? 10 : sizeof(long double))\n"
        "static inline unsigned long ld_bits(long double v) {\n"
        "    unsigned char b[sizeof v]; unsigned long h = 0; unsigned i;\n"
        "    memcpy(b, &v, sizeof v);\n"
        "    for (i = 0; i < LD_BYTES; i++) h = h * 257 + b[i];\n    return h;\n}\n"
    )
    makers, sums, layout = "", "", ""
    structs = []  # (name, keyword, passes through `...`)

    def member_packed():
        return " __attribute__((packed))" if rnd.random() < 0.1 else ""

    for si in range(rnd.randint(4, 8)):
        name = f"S{si}"
        union = rnd.random() < 0.12
        kw = "union" if union else "struct"
        attr = rnd.choice(["", "", "", "", "", " __attribute__((packed))", " __attribute__((aligned(16)))"])
        pack = rnd.choice([1, 2, 4]) if not attr and rnd.random() < 0.15 else 0
        members, sets, cks, offs, n = [], "", "", "", 0
        for mi in range(rnd.randint(1, 6)):
            m = f"m{mi}"
            at = f'    printf(" {name}.{m}@%d", (int)offsetof({kw} {name}, {m}));\n'
            k = rnd.randrange(10)
            n += 1
            if k == 5 and not union:
                ty, count = rnd.choice(scalars), rnd.randint(1, 3)
                members.append(f"{ty} {m}[{count}];")
                for e in range(count):
                    sets += set_leaf(f"s.{m}[{e}]", ty, n + e)
                    cks += sum_leaf(f"s.{m}[{e}]", ty)
                offs += at
            elif k == 6 and structs and not union:
                inner, inner_kw, _ = rnd.choice(structs)
                count = rnd.choice([1, 1, 2, 3])
                dims = f"[{count}]" if count > 1 else ""
                members.append(f"{inner_kw} {inner} {m}{dims}{member_packed()};")
                for e in range(count):
                    at_e = f"{m}[{e}]" if dims else m
                    sets += f"    s.{at_e} = mk_{inner}(k + {n + e});\n"
                    cks += f"    h = h * 31 + ck_{inner}(s.{at_e});\n"
                offs += at
            elif k in (7, 8) and not union:
                ty = rnd.choice(list(BITFIELD_WIDTHS))
                full = BITFIELD_WIDTHS[ty]
                # gcc lays out a field of an integer mode's width as that integer.
                modes = [w for w in (8, 16, 32, 64) if w <= full]
                width = rnd.choice(modes) if modes and rnd.random() < 0.3 else rnd.randint(1, full)
                if rnd.random() < 0.08:
                    members.append(f"{ty} : 0;")
                members.append(f"{ty} {m} : {width}{member_packed()};")
                mask = min((1 << (width - 1)) - 1, 1000) if width > 1 else 1
                sets += f"    s.{m} = ({ty})((k + {n}) & {mask});\n"
                cks += f"    h = h * 31 + (unsigned long)(long)s.{m};\n"
            else:
                ty = rnd.choice(scalars)
                members.append(f"{ty} {m}{member_packed()};")
                # A union is read through the member it was written through.
                if not union or mi == 0:
                    sets += set_leaf(f"s.{m}", ty, n)
                    cks += sum_leaf(f"s.{m}", ty)
                offs += at
        body = f"{kw} {name} {{ " + " ".join(members) + f" }}{attr};\n"
        hdr += f"#pragma pack(push, {pack})\n{body}#pragma pack(pop)\n" if pack else body
        makers += (
            f"static inline {kw} {name} mk_{name}(unsigned k) {{\n    {kw} {name} s;\n"
            f"    __builtin_memset(&s, 0, sizeof s);\n{sets}    return s;\n}}\n"
        )
        sums += (
            f"static inline unsigned long ck_{name}({kw} {name} s) {{\n"
            f"    unsigned long h = {si + 1};\n{cks}    return h;\n}}\n"
        )
        layout += (
            f'    printf("{name}: size %d align %d", (int)sizeof({kw} {name}), '
            f'(int)_Alignof({kw} {name}));\n{offs}    printf("\\n");\n'
        )
        # An over-aligned aggregate through `...` is left out: the reference
        # compilers place it differently from where their own `va_arg` reads.
        structs.append((name, kw, "aligned" not in attr))
    hdr += makers + sums
    protos, callee, caller, count = "", "", "", 8
    for j in range(count):
        variadic = j >= 6
        params = []
        for _ in range(rnd.randint(1, 9)):
            pool = [s for s in structs if s[2]] if variadic else structs
            if pool and rnd.random() < 0.55:
                name, kw, _ = rnd.choice(pool)
                params.append((f"{kw} {name}", name))
            else:
                params.append((rnd.choice(scalars + ["int", "double", "long"]), None))
        ret = rnd.choice(structs) if rnd.random() < 0.7 else None
        rty = f"{ret[1]} {ret[0]}" if ret else "unsigned long"
        if variadic:
            sig = f"{rty} callee{j}(int n, ...)"
            body = sig + " {\n    va_list ap; va_start(ap, n);\n    unsigned long h = (unsigned long)n;\n"
            for ty, name in params:
                if name:
                    body += f"    {{ {ty} a = va_arg(ap, {ty}); h = h * 131 + ck_{name}(a); }}\n"
                else:
                    body += f"    {{ {ty} a = ({ty})va_arg(ap, {PROMOTED.get(ty, ty)});\n"
                    body += sum_leaf("a", ty, 131) + "    }\n"
            body += "    va_end(ap);\n"
            args = ["3"]
        else:
            named = [f"{ty} a{i}" for i, (ty, _) in enumerate(params)]
            sig = f"{rty} callee{j}(" + ", ".join(named) + ")"
            body = sig + " {\n    unsigned long h = 5;\n"
            if rnd.random() < 0.2:
                # Declared without a prototype, so a call passes what it promotes its arguments to.
                sig = f"{rty} callee{j}()"
                names = ", ".join(f"a{i}" for i in range(len(params)))
                body = f"{rty} callee{j}({names}) {'; '.join(named)}; {{\n    unsigned long h = 5;\n"
            for i, (ty, name) in enumerate(params):
                body += f"    h = h * 131 + ck_{name}(a{i});\n" if name else sum_leaf(f"a{i}", ty, 131)
            args = []
        protos += sig + ";\n"
        body += f"    seen[{j}] = h;\n"
        callee += body + (f"    return mk_{ret[0]}({j + 40});\n" if ret else "    return h ^ 0x55;\n") + "}\n"
        for i, (ty, name) in enumerate(params):
            if name:
                args.append(f"mk_{name}({i + j})")
            elif ty == "void *":
                args.append(f"(void *)(unsigned long){i * 8 + 64}")
            elif ty in FLOATING:
                args.append(f"({ty}){i * 2 + j + 1} / 4")
            elif ty == "_Bool":
                args.append(f"(_Bool){(i + j) & 1}")
            else:
                args.append(f"({ty}){i * 5 + j + 3}")
        call = f"callee{j}(" + ", ".join(args) + ")"
        result = f"ck_{ret[0]}(r)" if ret else "r"
        caller += f'    {{ {rty} r = {call}; printf("f{j}: seen %lx ret %lx\\n", seen[{j}], {result}); }}\n'
    hdr += f"extern unsigned long seen[{count}];\n" + protos
    return Case(
        {
            "abi.h": hdr,
            "callee.c": f'#include "abi.h"\nunsigned long seen[{count}];\n' + callee,
            "caller.c": '#include "abi.h"\nint main(void) {\n' + layout + caller + "    return 0;\n}\n",
        },
        ["-std=gnu17"], flags=["-std=gnu17"],
        calls=True,
    )


# --- expressions ----------------------------------------------------------

INT_TYPES = [
    "_Bool", "char", "signed char", "unsigned char", "short", "unsigned short", "int", "unsigned",
    "long", "unsigned long", "long long", "unsigned long long",
]
INT_VALUES = [
    0, 1, 2, 3, 5, 7, 8, 15, 16, 31, 32, 63, 64, 100, 127, 128, 255, 256, 1000, 32767, 32768,
    65535, 65536, 0x7FFFFFFF, 0x80000000, 0xFFFFFFFF, 0x100000000, 0x7FFFFFFFFFFFFFFF,
    0xFFFFFFFFFFFFFFFF,
]


class Leaves:
    """The operands of a program's expressions: each a typed constant, and a
    volatile object holding it for the form evaluated at run time."""

    def __init__(self):
        self.decls = ""
        self.count = 0

    def add(self, ty, constant):
        name = f"v{self.count}"
        self.count += 1
        self.decls += f"volatile {ty} {name} = {constant};\n"
        return (constant, name)


def both(text, *operands):
    """`text` with `{0}`, `{1}`, ... filled from the constant forms and from
    the run-time forms of `operands`."""
    return tuple(text.format(*(o[i] for o in operands)) for i in range(2))


def gen_constexpr(rnd):
    leaves = Leaves()

    def expr(depth):
        if depth == 0 or rnd.random() < 0.15:
            ty, v = rnd.choice(INT_TYPES), rnd.choice(INT_VALUES)
            sign = "-" if rnd.random() < 0.3 else ""
            return leaves.add(ty, f"(({ty})({sign}{v}ULL))")
        k = rnd.randrange(20)
        a = expr(depth - 1)
        # Most arithmetic is unsigned, where it cannot overflow: a program
        # the sanitizer stops checks nothing.
        wrap = rnd.choice(["", "(unsigned)", "(unsigned long long)", "(unsigned long long)"])
        if k < 6:
            unary = ["((" + rnd.choice(INT_TYPES) + ")({0}))", "(~{0})", "(!{0})", f"(-{wrap}{{0}})", "(+{0})",
                     "((long long)sizeof({0}))"]
            return both(unary[k], a)
        b = expr(depth - 1)
        if k < 9:
            return both(f"({wrap}{{0}} " + "+-*"[k - 6] + " {1})", a, b)
        if k < 11:
            return both("({1} ? {0} " + "/%"[k - 9] + " {1} : {0})", a, b)
        if k < 13:
            return both("({0} " + ["<<", ">>"][k - 11] + " ({1} & 7))", a, b)
        if k < 16:
            return both("({0} " + "&|^"[k - 13] + " {1})", a, b)
        if k < 18:
            return both("({0} " + rnd.choice(["<", ">", "<=", ">=", "==", "!="]) + " {1})", a, b)
        if k == 18:
            return both("({0} " + rnd.choice(["&&", "||"]) + " {1})", a, b)
        return both("({0} ? {1} : {2})", a, b, expr(depth - 1))

    exprs = [expr(rnd.randint(2, 4)) for _ in range(12)]
    src = "#include <stdio.h>\n" + leaves.decls
    for i, (c, _) in enumerate(exprs):
        src += f"static const long long S{i} = (long long)({c});\n"
        src += f"enum {{ EN{i} = (int)(({c}) & 0x7fff) }};\n"
        src += f"static char A{i}[((({c}) & 7) + 1)];\n"
    src += "int main(void) {\n"
    for i, (c, r) in enumerate(exprs):
        src += (
            f"    {{ long long r = (long long)({r}); long long p = (long long)({c}); int sw = 0;\n"
            f"      switch ((int)(r & 0x7fff)) {{ case EN{i}: sw = 1; }}\n"
            f'      printf("{i}: %lld %lld %lld %d %d %d %d\\n", S{i}, p, r, EN{i}, (int)sizeof(A{i}),\n'
            f"             (int)sizeof({r}), sw); }}\n"
        )
    return Case({"main.c": src + "    return 0;\n}\n"}, SANITIZE)


def gen_int128(rnd):
    leaves = Leaves()
    types = ["int", "unsigned", "long", "unsigned long", "short", "unsigned char"]
    types += ["__int128", "unsigned __int128"] * 2
    values = [0, 1, 2, 3, 7, 10, 255, 65537, 0x7FFFFFFF, 0xFFFFFFFF, 0x100000000,
              0x7FFFFFFFFFFFFFFF, 0xFFFFFFFFFFFFFFFF, 1000000007, 0x123456789ABCDEF]
    wide = "(unsigned __int128)"

    def expr(depth):
        if depth == 0 or rnd.random() < 0.15:
            ty = rnd.choice(types)
            if "128" in ty and rnd.random() < 0.7:
                hi, lo = rnd.choice(values), rnd.choice(values)
                return leaves.add(ty, f"(({ty})(((({wide}{hi}ULL)) << 64) | {lo}ULL))")
            sign = "-" if rnd.random() < 0.3 else ""
            return leaves.add(ty, f"(({ty})({sign}{rnd.choice(values)}ULL))")
        k = rnd.randrange(22)
        a = expr(depth - 1)
        if k < 6:
            unary = ["((" + rnd.choice(types) + ")({0}))", "(~{0})", "(!{0})", f"(-{wide}{{0}})",
                     "((__int128){0})", f"({wide}{{0}})"]
            return both(unary[k], a)
        b = expr(depth - 1)
        if k < 9:
            return both(f"({wide}{{0}} " + "+-*"[k - 6] + " {1})", a, b)
        if k < 11:
            return both("({1} ? {0} " + "/%"[k - 9] + " {1} : {0})", a, b)
        if k < 13:
            op = "/%"[k - 11]
            return both("(({1} != 0 && {1} != -1) ? (__int128){0} " + op + " (__int128){1} : (__int128){0})", a, b)
        if k < 16:
            shift = [f"({wide}{{0}} << ({{1}} & 127))", f"({wide}{{0}} >> ({{1}} & 127))",
                     "((__int128){0} >> ({1} & 127))"]
            return both(shift[k - 13], a, b)
        if k < 19:
            return both("({0} " + "&|^"[k - 16] + " {1})", a, b)
        if k < 21:
            return both("({0} " + rnd.choice(["<", ">", "<=", ">=", "==", "!="]) + " {1})", a, b)
        return both("({0} ? {1} : {2})", a, b, expr(depth - 1))

    exprs = [expr(rnd.randint(2, 4)) for _ in range(12)]
    src = (
        "#include <stdio.h>\n"
        "static void show(const char *t, int i, unsigned __int128 v) {\n"
        '    printf("%s%d: %016llx%016llx\\n", t, i, (unsigned long long)(v >> 64), (unsigned long long)v); }\n'
    ) + leaves.decls
    for i, (c, _) in enumerate(exprs):
        src += f"static const unsigned __int128 S{i} = {wide}({c});\n"
    src += "int main(void) {\n"
    for i, (c, r) in enumerate(exprs):
        src += f'    show("s", {i}, S{i}); show("p", {i}, {wide}({c})); show("r", {i}, {wide}({r}));\n'
    return Case({"main.c": src + "    return 0;\n}\n"}, SANITIZE)


FP_DOUBLES = [
    "0.0", "1.0", "0.5", "3.0", "0.1", "1e10", "1e-10", "3.14159265358979", "16777216.0",
    "16777217.0", "9007199254740993.0", "1e308", "1e-308", "4.9e-324", "1.7976931348623157e308",
    "2147483648.0", "4294967296.0", "9223372036854775808.0", "0.3333333333333333", "123456.789",
]
FP_FLOATS = [
    "0.0f", "1.0f", "0.5f", "3.0f", "0.1f", "1e10f", "1e-10f", "16777216.0f", "3.4028235e38f",
    "1.4e-45f", "1e-38f", "2147483648.0f", "0.33333334f", "123456.79f",
]
FP_INTS = [
    ("int", ["0", "1", "-1", "7", "16777217", "2147483647", "(-2147483647 - 1)", "1000000"]),
    ("unsigned", ["0U", "1U", "4294967295U", "2147483648U", "16777217U"]),
    ("long long", ["0LL", "-1LL", "9007199254740993LL", "9223372036854775807LL", "4294967296LL"]),
    ("unsigned long long", ["0ULL", "18446744073709551615ULL", "9223372036854775808ULL",
                            "9007199254740993ULL"]),
    ("short", ["(short)-5", "(short)32767"]),
    ("unsigned char", ["(unsigned char)200"]),
]
# Each integer type with the binary64 bounds its values convert within.
FP_RANGES = [
    ("int", "-2147483648.0", "2147483647.0"),
    ("unsigned", "0.0", "4294967295.0"),
    ("long long", "-9223372036854775808.0", "9223372036854774784.0"),
    ("unsigned long long", "0.0", "18446744073709549568.0"),
    ("short", "-32768.0", "32767.0"),
    ("unsigned char", "0.0", "255.0"),
]


def gen_floats(rnd):
    leaves = Leaves()

    def expr(depth):
        if depth == 0 or rnd.random() < 0.15:
            k = rnd.randrange(10)
            if k < 4:
                ty, c = "double", rnd.choice(FP_DOUBLES)
            elif k < 7:
                ty, c = "float", rnd.choice(FP_FLOATS)
            else:
                ty, values = rnd.choice(FP_INTS)
                c = rnd.choice(values)
            if ty in FLOATING and rnd.random() < 0.25:
                c = "-" + c
            return leaves.add(ty, f"(({ty})({c}))")
        k = rnd.randrange(16)
        a = expr(depth - 1)
        if k == 3:
            ty, lo, hi = rnd.choice(FP_RANGES)
            return both(f"(((double){{0}} >= {lo} && (double){{0}} <= {hi}) ? ({ty}){{0}} : ({ty})3)", a)
        if k < 6:
            return both(["((float){0})", "((double){0})", "(-{0})", "", "((_Bool){0})", "(!{0})"][k], a)
        b = expr(depth - 1)
        if k == 9:
            return both("({0} / ((double){1} != 0.0 ? (double){1} : 1.5))", a, b)
        if k < 9:
            shape = rnd.choice(["((double){0} OP {1})", "((float){0} OP (float){1})", "({0} OP (double){1})"])
            return both(shape.replace("OP", "+-*"[k - 6]), a, b)
        if k < 12:
            return both("((double){0} " + rnd.choice(["<", ">", "<=", ">=", "==", "!="]) + " (double){1})", a, b)
        if k == 12:
            return both("((float){0} " + rnd.choice("+-*") + " (float){1})", a, b)
        if k == 13:
            return both("((double){0} != 0.0 && (double){1} != 0.0)", a, b)
        return both("((double){0} > 1.0 ? (double){1} : (double){2})", a, b, expr(depth - 1))

    exprs = [expr(rnd.randint(2, 4)) for _ in range(14)]
    src = (
        "#include <stdio.h>\n#include <string.h>\n"
        "static void show(const char *tag, int i, double d, float f) {\n"
        "    unsigned long long b; unsigned u; memcpy(&b, &d, 8); memcpy(&u, &f, 4);\n"
        '    if (d != d) printf("%s%d: nan\\n", tag, i); else printf("%s%d: %016llx %08x\\n", tag, i, b, u); }\n'
    ) + leaves.decls
    for i, (c, _) in enumerate(exprs):
        src += f"static const double SD{i} = (double)({c});\nstatic const float SF{i} = (float)(double)({c});\n"
    src += "int main(void) {\n"
    for i, (c, r) in enumerate(exprs):
        src += f'    show("s", {i}, SD{i}, SF{i});\n'
        src += f'    show("p", {i}, (double)({c}), (float)(double)({c}));\n'
        src += f'    show("r", {i}, (double)({r}), (float)(double)({r}));\n'
    return Case({"main.c": src + "    return 0;\n}\n"}, ["-O0", "-ffp-contract=off"])


# --- control flow and frames ----------------------------------------------

SWITCH_TYPES = {
    "signed char": (-128, 127), "unsigned char": (0, 255), "short": (-32768, 32767),
    "unsigned short": (0, 65535), "int": (-(2**31), 2**31 - 1), "unsigned": (0, 2**32 - 1),
    "long long": (-(2**63), 2**63 - 1), "unsigned long long": (0, 2**64 - 1),
}


def switch_literal(v, ty):
    if ty == "long long":
        return f"({v}LL)" if v != -(2**63) else "(-9223372036854775807LL - 1)"
    if ty == "unsigned long long":
        return f"{v}ULL"
    if ty == "unsigned":
        return f"{v}U"
    if ty == "int" and v == -(2**31):
        return "(-2147483647 - 1)"
    return f"({v})"


def gen_switch(rnd):
    def switch(ty, depth, operand):
        lo, hi = SWITCH_TYPES[ty]
        style, n = rnd.randrange(4), rnd.choice([1, 2, 3, 5, 8, 12, 20, 40])

        def pick():
            k = rnd.randrange(8)
            if k == 0:
                return rnd.choice([lo, hi, lo + 1, hi - 1])
            if k == 1 and lo < 0:
                return rnd.randrange(-20, 20)
            if style == 0:
                return max(lo, min(hi, rnd.randrange(0, 2 * n + 2)))
            if style == 1:
                return max(lo, min(hi, rnd.randrange(-3 * n, 3 * n) * rnd.choice([1, 7, 1000])))
            if style == 2 or hi <= 1 << 20:
                return rnd.randrange(lo, hi + 1)
            return max(lo, min(hi, 1 << rnd.randrange(0, 62)))

        used, body = [], ""
        default_at = rnd.randrange(n + 1) if rnd.random() < 0.8 else -1
        for i in range(n + 1):
            if i == default_at:
                body += "    default: r = r * 31 + 7;" + rnd.choice([" break;", " break;", "", " return r + 1;"]) + "\n"
            if i == n:
                break
            a = pick()
            b = min(hi, a + rnd.choice([1, 2, 5, 100, 70000])) if rnd.random() < 0.2 else a
            if any(not (b < x or a > y) for x, y in used):
                continue
            used.append((a, b))
            label = f"case {switch_literal(a, ty)}"
            label += f" ... {switch_literal(b, ty)}:" if b != a else ":"
            stmt = f" r = r * 31 + {i + 11};"
            if rnd.randrange(8) == 0 and depth < 2:
                inner = rnd.choice(list(SWITCH_TYPES))
                stmt += " {\n" + switch(inner, depth + 1, f"({inner})(r + {operand})")[0] + "    }"
            tail = rnd.choice([" break;", " break;", " break;", "", " return r;", " goto out;", " continue;"])
            body += f"    {label}{stmt}{tail}\n"
        return f"    switch ({operand}) {{\n{body}    }}\n", used

    src, calls = "#include <stdio.h>\n", ""
    for k in range(6):
        ty = rnd.choice(list(SWITCH_TYPES))
        text, used = switch(ty, 0, "x")
        src += (
            f"__attribute__((noinline)) unsigned long long f{k}({ty} x) {{\n"
            f"    unsigned long long r = 1;\n    for (int i = 0; i < 2; i++) {{\n{text}    r += 3;\n    }}\n"
            "out:\n    return r * 2;\n}\n"
        )
        lo, hi = SWITCH_TYPES[ty]
        probes = {lo, hi, max(lo, 0), 1, 2, 5}
        for a, b in used:
            probes.update(v for v in (a - 1, a, a + 1, b - 1, b, b + 1, (a + b) // 2) if lo <= v <= hi)
        probes.update(rnd.randrange(lo, hi + 1) for _ in range(8))
        for v in sorted(probes):
            calls += f'    printf("f{k}({v}) = %llu\\n", f{k}({switch_literal(v, ty)}));\n'
    return Case({"main.c": src + "int main(void) {\n" + calls + "    return 0;\n}\n"}, ["-O1"])


def gen_vla(rnd):
    elements = ["char", "short", "int", "long", "unsigned char", "double", "struct pt"]

    def function(k):
        out = [f"__attribute__((noinline)) unsigned long f{k}(int n, int m, unsigned long s) {{\n    unsigned long h = s;\n"]
        names = []  # (name, element type, dimensions, read)

        def use(ind, since=0):
            for name, _, dims, read in names[since:]:
                if dims == 2:
                    out.append(f"{ind}for (int j = 0; j < n; j++) for (int l = 0; l <= m; l++) {{ {read(f'{name}[j][l]')} }}\n")
                else:
                    bound = "n" if dims == 1 else "5"
                    out.append(f"{ind}for (int j = 0; j < {bound}; j++) {{ {read(f'{name}[j]')} }}\n")

        def declare(ind, depth):
            c, i, t = rnd.randrange(9), len(names) + depth * 100 + len(out), rnd.choice(elements)

            def put(e, idx):
                if t == "struct pt":
                    return f"{e} = (struct pt){{ (int)({idx} + s) }};"
                return f"{e} = ({t})({idx} * 3 + s);"

            def read(e, mul=31):
                member = ".x" if t == "struct pt" else ""
                return f"h = h * {mul} + (unsigned long)(long){e}{member};"

            a = f"a{i}"
            if c == 0:
                out.append(f"{ind}{t} {a}[n + {rnd.randrange(1, 4)}];\n")
                out.append(f"{ind}for (int j = 0; j < n; j++) {{ {put(f'{a}[j]', 'j')} }}\n")
                out.append(f"{ind}h = h * 31 + sizeof({a});\n")
                names.append((a, t, 1, read))
            elif c == 1:
                out.append(f"{ind}{t} {a}[n][m + 1];\n")
                out.append(f"{ind}for (int j = 0; j < n; j++) for (int l = 0; l <= m; l++) {{ {put(f'{a}[j][l]', '(j * 7 + l)')} }}\n")
                out.append(f"{ind}h = h * 31 + sizeof({a}) + sizeof({a}[0]);\n")
                names.append((a, t, 2, read))
            elif c == 2:
                align = rnd.choice([16, 32, 64, 128])
                out.append(f"{ind}_Alignas({align}) {t} {a}[5];\n")
                out.append(f"{ind}for (int j = 0; j < 5; j++) {{ {put(f'{a}[j]', 'j')} }}\n")
                out.append(f"{ind}h = h * 31 + (((unsigned long){a} & {align - 1}) == 0);\n")
                names.append((a, t, 0, read))
            elif c == 3:
                out.append(f"{ind}{t} *{a} = __builtin_alloca(sizeof({t}) * (n + 2));\n")
                out.append(f"{ind}for (int j = 0; j < n; j++) {{ {put(f'{a}[j]', 'j')} }}\n")
                names.append((a, t, 1, read))
            elif c == 4:
                out.append(f"{ind}h = many(h, n, m, 4, 5, 6, 7, 8, 9, 10, 11.5, h);\n")
            elif c in (5, 6) and depth < 2:
                head = "for (int r = 0; r < 3; r++)" if c == 5 else f"if (n > {rnd.randrange(0, 6)})"
                out.append(f"{ind}{head} {{\n")
                mark = len(names)
                for _ in range(rnd.randint(1, 3)):
                    declare(ind + "    ", depth + 1)
                use(ind + "    ", mark)
                if c == 5 and rnd.random() < 0.3:
                    out.append(f"{ind}    if (h & 1) continue;\n")
                if c == 5 and rnd.random() < 0.2:
                    out.append(f"{ind}    if ((h & 7) == 3) break;\n")
                out.append(f"{ind}}}\n")
                del names[mark:]
            elif c == 7 and names:
                name, of, dims, other = rnd.choice(names)
                if dims == 2:
                    out.append(f"{ind}{{ {of} (*p)[m + 1] = {name}; {other('p[n - 1][m]', 37)} h += sizeof(*p); }}\n")
                elif dims == 1:
                    out.append(f"{ind}{{ {of} *p = &{name}[n - 1]; {other('(*p)', 37)} }}\n")
            else:
                out.append(f"{ind}h = rec(h, n & 3);\n")

        for _ in range(rnd.randint(3, 8)):
            declare("    ", 0)
        use("    ")
        return "".join(out) + "    return h;\n}\n"

    src = (
        "#include <stdio.h>\nstruct pt { int x; };\n"
        "__attribute__((noinline)) unsigned long many(unsigned long a, int b, int c, long d, long e, long f,\n"
        "    long g, long h, long i, long j, double k, unsigned long l)\n"
        "{ return a * 3 + b + c + d + e + f + g + h + i + j + (long)k + l; }\n"
        "__attribute__((noinline)) unsigned long rec(unsigned long h, int d) {\n"
        "    int v[d + 1]; for (int i = 0; i <= d; i++) v[i] = (int)h + i;\n"
        "    return d ? rec(h * 5 + v[d], d - 1) + v[0] : h + sizeof(v); }\n"
    )
    src += "".join(function(i) for i in range(5)) + "int main(void) {\n"
    for i in range(5):
        for n, m in ((1, 0), (3, 2), (8, 5), (40, 17)):
            src += f'    printf("f{i}({n},{m}) = %lx\\n", f{i}({n}, {m}, {i + 3}UL));\n'
    return Case({"main.c": src + "    return 0;\n}\n"}, ["-O1"] + SANITIZE)


def gen_permute(rnd):
    def function(k):
        n = rnd.choice([6, 9, 12, 14, 15, 16, 18, 22, 28, 40])
        v = [f"a{i}" for i in range(n)]
        types = [rnd.choice(["unsigned long", "unsigned long", "unsigned int", "unsigned short", "unsigned char"])
                 for _ in range(n)]
        out = f"__attribute__((noinline)) unsigned long f{k}(unsigned long n, unsigned long s) {{\n"
        for i in range(n):
            out += f"    {types[i]} {v[i]} = ({types[i]})(s * {rnd.randrange(3, 99)} + {rnd.randrange(1000)});\n"

        def permutation(ind):
            # Written through temporaries: one parallel copy on the edge.
            m = rnd.randint(2, n)
            idx = rnd.sample(range(n), m)
            kind = rnd.randrange(3)
            dst = idx[1:] + idx[:1]
            if kind == 1:
                dst = idx[:]
                rnd.shuffle(dst)
            elif kind == 2:
                dst = idx[:]
                for j in range(0, m - 1, 2):
                    dst[j], dst[j + 1] = dst[j + 1], dst[j]
            text = ind + "{ " + " ".join(f"unsigned long t{j} = {v[idx[j]]};" for j in range(m)) + "\n"
            return text + ind + "  " + " ".join(f"{v[dst[j]]} = ({types[dst[j]]})t{j};" for j in range(m)) + " }\n"

        def stmt(ind, depth):
            c = rnd.randrange(12)
            i, j, l = rnd.sample(range(n), 3)
            if c == 4:
                return f"{ind}{v[i]} = ({types[i]})({v[i]} + ({v[j]} ^ i));\n"
            if c == 5:
                return f"{ind}{v[i]} = ({types[i]})ext({v[i]});\n"
            if c == 6:
                return f"{ind}{v[i]} = ({types[i]})({v[i]} * 31 + ({v[j]} >> {rnd.randrange(1, 9)}));\n"
            if c == 7 and depth < 2:
                arms = ["".join(stmt(ind + "    ", depth + 1) for _ in range(rnd.randint(lo, 2))) for lo in (1, 0)]
                return f"{ind}if ({v[i]} & {1 << rnd.randrange(4)}) {{\n{arms[0]}{ind}}} else {{\n{arms[1]}{ind}}}\n"
            if c == 8 and depth < 2:
                text = f"{ind}switch ({v[i]} & 3) {{\n"
                for case in range(rnd.randint(2, 4)):
                    text += f"{ind}case {case}:\n" + stmt(ind + "    ", depth + 1)
                    text += f"{ind}    break;\n" if rnd.random() < 0.8 else ""
                return text + f"{ind}}}\n"
            if c == 9 and depth < 1:
                inner = "".join(stmt(ind + "    ", depth + 2) for _ in range(rnd.randint(1, 2)))
                return f"{ind}for (unsigned j = 0; j < ({v[i]} & 3); j++) {{\n{inner}{ind}}}\n"
            if c == 10 and depth == 0:
                return f"{ind}if (({v[i]} & 255) == {rnd.randrange(256)}) break;\n"
            if c == 11:
                return f"{ind}{v[i]} = ({types[i]})(({v[j]} < {v[l]}) ? {v[j]} - {v[l]} : {v[l]} + 7);\n"
            return permutation(ind)

        out += "    for (unsigned long i = 0; i < n; i++) {\n"
        out += "".join(stmt("        ", 0) for _ in range(rnd.randint(2, 6)))
        out += "    }\n    unsigned long long h = 0;\n"
        out += "".join(f"    h = h * 1099511628211ULL + {x};\n" for x in v)
        return out + "    return (unsigned long)h;\n}\n"

    src = "#include <stdio.h>\n__attribute__((noinline)) unsigned long ext(unsigned long x) { return x * 3 + 1; }\n"
    src += "".join(function(i) for i in range(6)) + "int main(void) {\n"
    for i in range(6):
        for n, s in ((0, 1), (1, 2), (7, 3), (100, 5)):
            src += f'    printf("f{i}({n},{s}) = %lx\\n", f{i}({n}UL, {s}UL));\n'
    return Case({"main.c": src + "    return 0;\n}\n"}, ["-O1"])


def gen_regions(rnd):
    n = rnd.choice([12, 20, 24, 28, 32, 40])
    v = [f"a{i}" for i in range(n)]

    def stmt(ind, depth, top=False):
        c = rnd.randrange(10 if not top else 6)
        i, j = rnd.sample(range(n), 2)
        if c <= 1 and depth < 3:
            body = "".join(stmt(ind + "    ", depth + 1) for _ in range(rnd.randint(1, 3)))
            out = f"({v[i]} & 15) == {rnd.randrange(16)}"
            exit = f"{ind}    if ({out}) break;\n" if rnd.random() < 0.5 else ""
            k = f"i{depth}"
            return f"{ind}for (unsigned {k} = 0; {k} < {rnd.randint(1, 5)}; {k}++) {{\n{body}{exit}{ind}}}\n"
        if c == 2 and depth < 3:
            arms = ["".join(stmt(ind + "    ", depth + 1) for _ in range(rnd.randint(lo, 2))) for lo in (1, 0)]
            return f"{ind}if ({v[i]} & {1 << rnd.randrange(5)}) {{\n{arms[0]}{ind}}} else {{\n{arms[1]}{ind}}}\n"
        if c == 3 and depth < 3:
            text = f"{ind}switch ({v[i]} & 7) {{\n"
            for case in rnd.sample(range(8), rnd.randint(2, 5)):
                text += f"{ind}case {case}:\n" + stmt(ind + "    ", depth + 1)
                text += f"{ind}    break;\n" if rnd.random() < 0.8 else ""
            return text + f"{ind}default:\n{ind}    {v[j]} ^= {rnd.randrange(1, 255)};\n{ind}}}\n"
        if c == 4:
            return f"{ind}{v[i]} += ext({v[j]});\n"
        if c == 5:
            return f"{ind}{v[i]} = {v[i]} * 31 + ({v[j]} >> {rnd.randrange(1, 9)});\n"
        return f"{ind}{v[i]} ^= {v[j]} + {rnd.randrange(1000)};\n"

    src = "#include <stdio.h>\n__attribute__((noinline)) unsigned long ext(unsigned long x) { return x * 3 + 1; }\n"
    src += "__attribute__((noinline)) unsigned long f(unsigned long s) {\n"
    src += "".join(f"    unsigned long {x} = s * {rnd.randrange(3, 99)} + {rnd.randrange(1000)};\n" for x in v)
    src += "".join(stmt("    ", 0, True) for _ in range(rnd.randint(20, 90)))
    src += "    unsigned long long h = 0;\n" + "".join(f"    h = h * 1099511628211ULL + {x};\n" for x in v)
    src += "    return (unsigned long)h;\n}\nint main(void) {\n"
    src += "".join(f'    printf("f({k}) = %lx\\n", f({k}UL));\n' for k in (0, 1, 2, 7, 100))
    return Case({"main.c": src + "    return 0;\n}\n"}, ["-O1"])


def gen_returns(rnd):
    widths = ["unsigned char", "unsigned short", "unsigned int", "unsigned long", "double"]
    fields = [rnd.choice(widths) for _ in range(rnd.randint(1, 4))]
    m = rnd.randint(2, 5)

    def value(t, x):
        return f"(double)(({x}) & 1023) / 4" if t == "double" else f"({t})({x})"

    def read(e, t):
        return f"(unsigned long)(long)({e} * 4)" if t == "double" else f"(unsigned long){e}"

    def args():
        i, j = rnd.randrange(m), rnd.randrange(m)
        k, l = rnd.randrange(len(fields)), rnd.randrange(len(fields))
        return f"{read(f'r{i}.f{k}', fields[k])} + u", f"{read(f'r{j}.f{l}', fields[l])} ^ {rnd.randrange(999)}"

    def stmt(ind, depth):
        c = rnd.randrange(10)
        i, j = rnd.sample(range(m), 2)
        k = rnd.randrange(len(fields))
        mk = rnd.choice(["mk", "mk", "mk_call", "mk_on", "mk_at"])
        if c <= 2:
            keep = f"r{i} = t;" if rnd.random() < 0.7 else f"r{i}.f{k} = t.f{k};"
            other = f"r{j}.f{k} = {value(fields[k], read(f't.f{k}', fields[k]) + ' + 3')};"
            return f"{ind}{{ struct S t = {mk}({', '.join(args())}); if (u & {1 << rnd.randrange(4)}) {{ {keep} }} else {{ {other} }} }}\n"
        if c == 3:
            return f"{ind}r{i} = r{j};\n"
        if c == 4:
            return f"{ind}r{i}.f{k} = {value(fields[k], 'u * 7 + ' + str(rnd.randrange(99)))};\n"
        if c == 5:
            return f"{ind}u = u * 31 + {read(f'r{i}.f{k}', fields[k])};\n"
        if c == 6:
            return f"{ind}r{i} = pick(r{i}, r{j}, u);\n"
        if c == 7 and rnd.random() < 0.3:
            return f"{ind}u += sink(&r{i});\n"
        if c == 8 and depth < 2:
            body = "".join(stmt(ind + "    ", depth + 1) for _ in range(rnd.randint(1, 3)))
            return f"{ind}for (unsigned j = 0; j < (u & 3); j++) {{\n{body}{ind}}}\n"
        if c == 9 and depth < 2:
            arms = ["".join(stmt(ind + "    ", depth + 1) for _ in range(rnd.randint(lo, 2))) for lo in (1, 0)]
            return f"{ind}if (u & {1 << rnd.randrange(5)}) {{\n{arms[0]}{ind}}} else {{\n{arms[1]}{ind}}}\n"
        return f"{ind}r{i} = {mk}({', '.join(args())});\n"

    src = "#include <stdio.h>\nstruct S { " + " ".join(f"{t} f{k};" for k, t in enumerate(fields)) + " };\n"
    body = "".join(f"    s.f{k} = {value(t, f'x * {rnd.randrange(3, 99)} + y + {k}')};\n" for k, t in enumerate(fields))
    for name, attr in (("mk", "static inline __attribute__((always_inline))"), ("mk_call", "__attribute__((noinline))")):
        src += f"{attr} struct S {name}(unsigned long x, unsigned long y) {{\n    struct S s;\n{body}    return s;\n}}\n"
    # Functions that return what a call does, by its name and through a pointer.
    src += "static inline struct S mk_on(unsigned long x, unsigned long y) { return mk_call(y, x + 1); }\n"
    src += "static struct S (*volatile maker)(unsigned long, unsigned long) = mk_on;\n"
    src += "static inline struct S mk_at(unsigned long x, unsigned long y) { return maker(x ^ y, x); }\n"
    src += "static inline struct S pick(struct S a, struct S b, unsigned long u) { return u & 8 ? a : b; }\n"
    src += "__attribute__((noinline)) unsigned long sink(struct S *p) {\n    unsigned long h = 0;\n"
    src += "".join(f"    h = h * 31 + {read(f'p->f{k}', t)};\n" for k, t in enumerate(fields))
    src += f"    p->f0 = {value(fields[0], 'h')};\n    return h;\n}}\n"
    src += "__attribute__((noinline)) unsigned long f(unsigned long s) {\n    unsigned long u = s;\n"
    src += "".join(f"    struct S r{i} = mk(s + {i}, s ^ {rnd.randrange(99)});\n" for i in range(m))
    src += "".join(stmt("    ", 0) for _ in range(rnd.randint(8, 40)))
    src += "".join(f"    u = u * 1099511628211UL + {read(f'r{i}.f{k}', t)};\n" for i in range(m) for k, t in enumerate(fields))
    src += "    return u;\n}\nint main(void) {\n"
    src += "".join(f'    printf("f({k}) = %lx\\n", f({k}UL));\n' for k in (0, 1, 2, 7, 100))
    return Case({"main.c": src + "    return 0;\n}\n"}, ["-O1"] + SANITIZE)



def mask_constant(rnd):
    """A 64-bit mask: random bits, one bit, a run, one word, bits in both words,
    or what a sign-extended 32-bit immediate holds."""
    kind = rnd.randrange(7)
    if kind == 0:
        return rnd.getrandbits(64)
    if kind == 1:
        return 1 << rnd.randrange(64)
    if kind == 2:
        lo = rnd.randrange(64)
        return (2 << rnd.randrange(lo, 64)) - (1 << lo)
    if kind == 3:
        return rnd.getrandbits(32) << rnd.choice([0, 32])
    if kind == 4:
        return rnd.getrandbits(32) << 32 | 1 << rnd.randrange(32)
    if kind == 5:
        return 0xFFFFFFFF80000000 | rnd.getrandbits(31)
    bit = 1 << rnd.randrange(32)
    return bit | bit << 32


def gen_masks(rnd):
    def function(k):
        m = f"0x{mask_constant(rnd):x}ULL"
        cast = rnd.choice(["int", "unsigned", "short", "unsigned char", "long long"])
        test = rnd.choice(["", " != 0", " == 0"])
        part = f"({cast})(x & {m})"
        shape = rnd.randrange(4)
        if shape == 0:
            body = f"return {part}{test} ? a : b;"
        elif shape == 1:
            body = f"{cast} t = {part}; long r = t{test} ? a : b; return r ^ (long)(t & 1);"
        elif shape == 2:
            body = f"if ({part}{test}) return a; return b;"
        else:
            body = f"long p = {part}{test} ? a : b; long q = {part}{test} ? b : a; return p * 3 + q;"
        return f"__attribute__((noinline)) long f{k}(unsigned long long x, long a, long b) {{ {body} }}\n"

    edges = [0, 1, 0x80000000, 0xFFFFFFFF, 0x100000000, 0x8000000000000000, (1 << 64) - 1, 0x7FFFFFFF80000001]
    xs = edges + [rnd.getrandbits(64) for _ in range(8)]
    src = "#include <stdio.h>\n" + "".join(function(k) for k in range(8))
    src += "static volatile unsigned long long xs[] = {" + ", ".join(f"0x{x:x}ULL" for x in xs) + "};\n"
    src += "int main(void) {\n    for (unsigned i = 0; i < sizeof xs / sizeof xs[0]; i++) {\n"
    src += "".join(f'        printf("f{k}(%llx) = %ld\\n", xs[i], f{k}(xs[i], 3, -5));\n' for k in range(8))
    return Case({"main.c": src + "    }\n    return 0;\n}\n"}, ["-O1"] + SANITIZE)


def gen_rotates(rnd):
    def function(k):
        w = rnd.choice([32, 64])
        t = "unsigned" if w == 32 else "unsigned long long"
        # The count is in 1..w-1, so neither shift reaches the width.
        out = f"__attribute__((noinline)) unsigned long long f{k}(unsigned long long x, unsigned long long n) {{\n"
        out += f"    unsigned long long c = n % {w - 1} + 1, s = {w} - c;\n    {t} v = ({t})x;\n"
        left, right = f"({t})(v << c)", f"({t})(v >> s)"
        if rnd.random() < 0.3:
            left, right = f"({t})(v >> c)", f"({t})(v << s)"
        terms = [left, right]
        rnd.shuffle(terms)
        out += f"    sink ^= {terms[0]} {rnd.choice(['|', '^'])} {terms[1]};\n"
        r = rnd.randrange(1, w - 1)
        reader = rnd.randrange(4)
        if reader == 0:
            out += "    return s;\n"
        elif reader == 1:
            out += f"    if (s == {r}) return 7;\n    return s;\n"
        elif reader == 2:
            out += f"    switch (s) {{\n    case {r}: return 1;\n    case {w - 1}: return 2;\n    default: return s;\n    }}\n"
        else:
            out += f"    return s * {rnd.randrange(2, 9)} + c;\n"
        return out + "}\n"

    xs = [0, 1, 0x80000000, 0x12345678, 0x8000000000000001] + [rnd.getrandbits(64) for _ in range(3)]
    src = "#include <stdio.h>\nunsigned long long sink;\n" + "".join(function(k) for k in range(8))
    src += "static volatile unsigned long long xs[] = {" + ", ".join(f"0x{x:x}ULL" for x in xs) + "};\n"
    src += "int main(void) {\n    for (unsigned i = 0; i < sizeof xs / sizeof xs[0]; i++)\n"
    src += "        for (unsigned long long n = 0; n < 70; n += 3) {\n"
    src += "".join(f'            printf("f{k}(%llx, %llu) = %llu\\n", xs[i], n, f{k}(xs[i], n));\n' for k in range(8))
    src += '        }\n    printf("sink = %llx\\n", sink);\n'
    return Case({"main.c": src + "    return 0;\n}\n"}, ["-O1"] + SANITIZE)

# --- iterators -----------------------------------------------------------------


ITERATORS = """#include <stdio.h>
typedef unsigned long long U;
typedef struct { U at, end; } Range;
enum { END, GAP, VALUE };
static inline int next(Range *r, U *x) {
    if (r->at < r->end) { *x = r->at++; return 1; }
    return 0;
}
static inline int step(Range *r, U *x) {
    if (r->at >= r->end) return END;
    *x = r->at++;
    return *x % 3 == 1 ? GAP : VALUE;
}
"""


def gen_iterators(rnd):
    serial = itertools.count()

    def value(names):
        return rnd.choice([*names, "n", str(rnd.randrange(8))])

    def test(names):
        return f"({value(names)} + h) % {rnd.randrange(2, 6)} == {rnd.randrange(2)}"

    def block(depth, names, pad, in_loop):
        return "".join(statement(depth, names, pad, in_loop) for _ in range(rnd.randrange(1, 4)))

    def statement(depth, names, pad, in_loop):
        k = next(serial)
        inner = pad + "    "
        shape = rnd.randrange(9) if depth else rnd.randrange(2)
        if shape == 0 and in_loop:
            return f"{pad}if ({test(names)}) {rnd.choice(['break', 'continue'])};\n"
        if shape <= 1:
            return f"{pad}h = h * 31 + ({value(names)} ^ {value(names)});\n"
        ends = f"{{ {rnd.choice(['0', '1', value(names) + ' % 4'])}, {rnd.choice(['n', '5', value(names) + ' % 6'])} }}"
        new = [*names, f"x{k}", f"r{k}.at"]
        head = f"{pad}{{\n{inner}Range r{k} = {ends};\n{inner}U x{k} = {rnd.randrange(9)};\n"
        tail = f"{inner}h += x{k} * 3 + r{k}.at;\n{pad}}}\n"
        if shape == 2:
            return f"{head}{inner}while (next(&r{k}, &x{k})) {{\n{block(depth - 1, new, inner + '    ', True)}{inner}}}\n{tail}"
        if shape == 3:
            gap = block(0, new, inner + "        ", True)
            body = block(depth - 1, new, inner + "    ", True)
            return (f"{head}{inner}int kind{k};\n{inner}while ((kind{k} = step(&r{k}, &x{k})) != END) {{\n"
                    f"{inner}    if (kind{k} == GAP) {{\n{gap}{inner}        continue;\n{inner}    }}\n{body}{inner}}}\n"
                    f"{inner}h ^= (U)kind{k};\n{tail}")
        if shape == 4:
            return f"{head}{inner}do {{\n{block(depth - 1, new, inner + '    ', True)}{inner}}} while (next(&r{k}, &x{k}));\n{tail}"
        if shape == 5:
            return f"{pad}for (int done{k} = 0; !done{k}; done{k} = 1) {{\n{block(depth - 1, names, inner, True)}{pad}}}\n"
        if shape == 6:
            start = f"{test(names)} ? {rnd.randrange(3)} : {value(names)} % 8"
            body = block(depth - 1, [*names, f"i{k}"], inner + "    ", True)
            return (f"{pad}{{\n{inner}U i{k} = {start};\n{inner}while (i{k} < {rnd.randrange(2, 6)}) {{\n"
                    f"{inner}    i{k}++;\n{body}{inner}}}\n{inner}h += i{k};\n{pad}}}\n")
        if shape == 7:
            body = block(depth - 1, [*names, f"left{k}"], inner + "    ", True)
            return (f"{pad}{{\n{inner}int go{k} = {rnd.choice(['1', f'(int)({value(names)} & 1)'])};\n"
                    f"{inner}U left{k} = {rnd.randrange(1, 6)};\n{inner}while (go{k}) {{\n"
                    f"{inner}    if (left{k}-- == 0) {{ go{k} = 0; continue; }}\n{body}"
                    f"{inner}    if ({test(names)}) go{k} = 0;\n{inner}}}\n{inner}h += left{k};\n{pad}}}\n")
        arms = "".join(f"{inner}{word}if (kind{k} == {c}) {{\n{block(depth - 1, names, inner + '    ', in_loop)}{inner}}}\n"
                       for word, c in (("", 1), ("else ", 2)))
        return (f"{pad}{{\n{inner}int kind{k} = {test(names)} ? 1 : {test(names)} ? 2 : 0;\n{arms}"
                f"{inner}h += (U)kind{k};\n{pad}}}\n")

    src = ITERATORS
    for k in range(6):
        src += f"__attribute__((noinline)) U f{k}(U n, U h) {{\n{block(3, [], '    ', False)}    return h;\n}}\n"
    src += "int main(void) {\n    static volatile U ns[] = { 0, 1, 2, 3, 5, 7 };\n"
    src += "    for (int i = 0; i < 6; i++)\n        for (U h = 1; h < 40; h = h * 3 + 1) {\n"
    src += "".join(f'            printf("f{k}(%llu, %llu) = %llu\\n", ns[i], h, f{k}(ns[i], h));\n' for k in range(6))
    return Case({"main.c": src + "        }\n    return 0;\n}\n"}, ["-O1"] + SANITIZE)


# --- steps ---------------------------------------------------------------------


STEPS = """#include <stdio.h>
typedef unsigned long long U;
"""


def gen_steps(rnd):
    src, calls = STEPS, ""
    types = ["U", "U", "long long", "int", "unsigned", "short", "unsigned short", "signed char", "unsigned char", "double", "float"]

    def other(names):
        return f"{rnd.choice(names)} {rnd.choice(['==', '!=', '<', '>', '<=', '>='])} {rnd.randrange(4)}"

    for k in range(rnd.randrange(6, 11)):
        t, at, body, names = rnd.choice(types), 8, "", ["x", "y"]
        for j in range(rnd.randrange(2, 6)):
            by = rnd.choice([1, 1, 1, 2, 3, -1, -1, -2])
            by = by if 0 <= at + by <= 15 else -by
            # The element that the step leaves, or else the one that it reaches.
            spot, held, number = -by if rnd.random() < 0.8 else 0, f"e{j}", f"(U){rnd.choice(names)}"
            access = rnd.choice([f"{t} {held} = q[{spot}];", f"{t} {held} = q[{spot}];", f"{t} {held} = 3; q[{spot}] = ({t})({number} & 63);", f"{t} {held} = 1; q[{spot}] = 0;"])
            read = f"h = h * 31 + (U)(long long){held};"
            ahead = rnd.choice([f"if ({other(names)}) return h + {j};", f"if ({other(names)}) return h + {j};", f"if ({other(names)}) h ^= {j + 9};", ""])
            test = rnd.choice(["if (q)", "if (q)", "if (!q) h += 100; else", "if (q != 0)", "if (q == 0) return 7;", f"if (q && {other(names)})", "h += q ? 5 : 50;", f"if ({other(names)})"])
            steps = f"q = q {'+' if by > 0 else '-'} {abs(by)};"
            if rnd.random() < 0.3:
                count = rnd.choice(names)
                steps, test = f"{steps} {count} -= 1;", rnd.choice([f"if ({count})", f"if ({count} != 0)", f"if ({count} == 0)", test])
            body += f"    {ahead}\n    {steps} {access}\n    {test} {{ {read} h ^= (U)(long long)q[0]; }}\n"
            at += by
        src += f"__attribute__((noinline)) static U f{k}({t} *q, {rnd.choice(['U', 'int', 'long long'])} x, {rnd.choice(['U', 'unsigned', 'long long'])} y, U h) {{\n{body}    return h + (U)(q != 0);\n}}\n"
        calls += (f"        {{ {t} a[16]; for (int i = 0; i < 16; i++) a[i] = ({t})((i * 37 + {k}) & 127);\n"
                  f"          printf(\"%llu \", f{k}(a + 8, n % 4, n / 4, {k})); U s = 0; for (int i = 0; i < 16; i++) s = s * 5 + (U)(long long)a[i]; printf(\"%llu\\n\", s); }}\n")
    return Case({"main.c": f"{src}int main(void) {{\n    for (volatile int v = 0; v < 16; v++) {{\n        int n = v;\n{calls}    }}\n    return 0;\n}}\n"}, ["-O1"] + SANITIZE)


# --- counts --------------------------------------------------------------------

COUNT_TYPES = [
    ("signed char", 8, True), ("unsigned char", 8, False), ("short", 16, True), ("int", 32, True), ("int", 32, True),
    ("unsigned", 32, False), ("long long", 64, True), ("unsigned long long", 64, False),
]
COUNT_TESTS = {">": operator.gt, ">=": operator.ge, "<": operator.lt, "<=": operator.le,
               "!=": operator.ne, "==": operator.eq}
USUAL_COUNTS = [*((-1, op, bound) for op, bound in ((">", 0), (">=", 1), (">=", 0), (">", -1), ("!=", 0), ("!=", -1))),
                *((1, op, bound) for op, bound in (("<", 0), ("<=", -1), ("!=", 0)))]
MOST_TRIPS = 100


class CountLoop:
    """A loop of a function, and what it does for a start: the trips, and whether its step leaves the type."""

    def __init__(self, rnd):
        self.ty, bits, signed = rnd.choice(COUNT_TYPES)
        self.size = 1 << bits
        self.low = -self.size // 2 if signed else 0
        self.step = rnd.choice([-1, 1, -2, 2, -3, 5, -8])
        self.op = rnd.choice([*COUNT_TESTS])
        ends = [self.low, self.low + self.size - 1]
        self.bound = self.fit(rnd.choice([0, 1, -1, 2, self.step, -self.step, rnd.randrange(-9, 10), *ends]))
        # Most loops are of the forms that one instruction can step and test.
        if rnd.random() < 0.7:
            self.step, self.op, bound = rnd.choice(USUAL_COUNTS)
            self.bound = self.fit(bound)
        self.form = rnd.randrange(6)
        near = [0, 1, 2, 3, 7, 40, -1, -2, -40, *(e + d for e in [*ends, self.bound] for d in range(-2, 3))]
        starts = sorted({self.fit(v) for v in near})
        ran = [(v, *self.run(v)) for v in rnd.sample(starts, len(starts))]
        ran = [(v, wraps) for v, ends, wraps in ran if ends][:10]
        self.starts = [v for v, _ in ran]
        # C leaves the overflow of a step undefined in `int` and wider signed types only.
        self.is_defined = not signed or bits < 32 or not any(wraps for _, wraps in ran)

    def fit(self, v):
        return (v - self.low) % self.size + self.low

    def run(self, n):
        """Whether the loop ends within `MOST_TRIPS` from `n`, and whether a step left the type."""
        holds, wraps = COUNT_TESTS[self.op], False
        if self.form == 2 and not holds(n, self.bound):
            return True, False
        for _ in range(MOST_TRIPS):
            old, n = n, n + self.step
            wraps |= self.fit(n) != n
            n = self.fit(n)
            if not holds(old if self.form in (0, 1, 5) else n, self.bound):
                return True, wraps
        return False, wraps

    def constant(self, v):
        return f"({self.ty}){v}" if abs(v) < 1 << 31 else f"({self.ty}){v % (1 << 64):#x}ull"

    def source(self, rnd):
        ty, bound = self.ty, self.constant(self.bound)
        step = f"n = ({ty})((U)n + {self.step % (1 << 64):#x}ull)"
        if self.is_defined and rnd.random() < 0.7:
            step = rnd.choice([f"n += {self.step}", f"n -= {-self.step}"])
        reads = ["7", "*p++", "(U)n", "(U)i", *(["(U)x"] if self.form in (0, 1, 5) else [])]
        body = f"h = h * 31 + {rnd.choice(reads)}; " + rnd.choice(["", "s += *p++; ", "s += (U)n; ", "i++; "])
        old, new = f"x {self.op} {bound}", f"n {self.op} {bound}"
        if self.form == 0 and abs(self.step) == 1 and self.is_defined and "x" not in body:
            head = f"while (n{'--' if self.step < 0 else '++'} {self.op} {bound}) {{ {body}}}"
        else:
            head = [f"while (x = n, {step}, {old}) {{ {body}}}",
                    f"do {{ {body}x = n; {step}; }} while ({old});",
                    f"while ({new}) {{ {body}{step}; }}",
                    f"do {{ {body}{step}; }} while ({new});",
                    f"while ({step}, {new}) {{ {body}}}",
                    f"for (;;) {{ x = n; {step}; if (!({old})) break; {body}}}"][self.form]
        if rnd.random() < 0.3:
            head = f"for (int r = 0; r < 3; r++) {{ n = start; {head} s ^= (U)n; }}"
        return (f"({ty} start, const unsigned char *p) {{\n    U h = 1, s = 0;\n    {ty} n = start, x = n;\n"
                f"    unsigned i = 0;\n    {head}\n"
                f"    return h ^ s * 5 ^ {rnd.choice(['0', '(U)n', '(U)x', '(U)n * 3'])} ^ i;\n}}\n")


def gen_counts(rnd):
    src = "#include <stdio.h>\ntypedef unsigned long long U;\n"
    src += f"static const unsigned char data[1024] = {{ {', '.join(str(rnd.randrange(256)) for _ in range(64))} }};\n"
    calls, starts = "", []
    for k in range(12):
        loop = CountLoop(rnd)
        while len(loop.starts) < 3:
            loop = CountLoop(rnd)
        src += f"{rnd.choice(['', 'static '])}__attribute__((noinline)) U f{k}{loop.source(rnd)}"
        first, starts = len(starts), starts + [f"{v % (1 << 64):#x}ull" for v in loop.starts]
        calls += (f"    for (int i = {first}; i < {len(starts)}; i++)\n"
                  f'        printf("f{k}(%llx) = %llu\\n", starts[i], f{k}(({loop.ty})starts[i], data));\n')
    # The compiler cannot know a start, or it would run the calls itself.
    src += f"static volatile U starts[] = {{ {', '.join(starts)} }};\n"
    return Case({"main.c": f"{src}int main(void) {{\n{calls}    return 0;\n}}\n"}, ["-O1"] + SANITIZE)


# --- pointers ----------------------------------------------------------------


def gen_pointers(rnd):
    serial = itertools.count()
    ty = rnd.choice(["unsigned char", "unsigned short", "unsigned", "unsigned long long", "double"])
    fields = rnd.random() < 0.3
    # How far from its parameter each function reaches, in elements.
    reach = {}

    def of(element):
        return f"({element}){rnd.choice(['.a', '.b'])}" if fields else element

    def value(names):
        return rnd.choice([*names, "n", str(rnd.randrange(1, 200))])

    def access(at):
        return of(rnd.choice([f"*{at}", f"{at}[{rnd.randrange(-2, 3)}]"]))

    # A statement of a loop's body, how far it moves a pointer, and how far from
    # one it reaches.
    def store(depth, ptrs, names, pad):
        at, other = rnd.choice(ptrs), rnd.choice(ptrs)
        shape = rnd.randrange(6)
        if shape == 0:
            return f"{pad}{of(f'*{at}' + rnd.choice(['++', '--']))} = (T)({value(names)});\n", 1, 0
        if shape == 1:
            return f"{pad}{access(at)} = (T)((U){access(other)} + {value(names)});\n", 0, 2
        if shape == 2 and depth:
            count = rnd.randrange(1, 4)
            k = f"k{next(serial)}"
            head = rnd.choice([f"for (long {k} = 0; {k} < {count}; {k}++)", f"for (long {k} = {count}; {k}--;)"])
            body, move, out = block(depth - 1, ptrs, [*names, k], pad + "    ")
            return f"{pad}{head} {{\n{body}{pad}}}\n", move * count, out
        if shape == 3 and rnd.random() < 0.5:
            count = rnd.randrange(1, 3)
            return f"{pad}memset({at}, 0, {count} * sizeof *{at});\n", 0, count
        return f"{pad}{access(at)} = (T)({value(names)} + {value(names)});\n", 0, 2

    def step(depth, ptrs, names, pad):
        at, other = rnd.choice(ptrs), rnd.choice(ptrs)
        by, sign = rnd.randrange(1, 4), rnd.choice("+-")
        text = rnd.choice([
            f"{at} {sign}= {by};", f"{at} {sign}= {by};", f"if ({rnd.choice([*names, 'n'])} & 1) {at} {sign}= {by};",
            f"{at} = {rnd.choice([*names, 'n'])} & 1 ? {at} {sign} {by} : {other};",
            f"{{ E *t = {at}; {at} = {other}; {other} = t {sign} {by}; }}",
        ])
        return f"{pad}{text}\n", by, 0

    def read(depth, ptrs, names, pad):
        at = rnd.choice(ptrs)
        if reach and rnd.random() < 0.5:
            name = rnd.choice([*reach])
            return f"{pad}sum += {name}({at} + 1, n - 1);\n", 0, reach[name] + 1
        return f"{pad}sum = sum * 7 + (U){access(at)};\n", 0, 2

    def block(depth, ptrs, names, pad):
        parts = [make(depth, ptrs, names, pad) for make in (store, step, rnd.choice([store, step, read]))]
        rnd.shuffle(parts)
        return "".join(p[0] for p in parts), sum(p[1] for p in parts), max(p[2] for p in parts)

    def callee(name):
        """A function whose loop runs at most three times."""
        starts = [rnd.randrange(-2, 3) for _ in range(rnd.randrange(1, 3))]
        body, move, out = block(1, ["p", "q"][:len(starts)], ["i"], "        ")
        head = rnd.choice(["for (long i = 0; i < n; i++)", "for (long i = n; i-- > 0;)"])
        text = f"static __attribute__((noinline)) U {name}(E *p, long n) {{\n    U sum = 1;\n"
        text += "".join(f"    E *q = p + {c};\n" for c in starts[1:]) + (f"    p += {starts[0]};\n" if starts[0] else "")
        if rnd.random() < 0.2:
            text += f"    if (n > 1) sum += {name}(p + 1, n - 1);\n"
            out += 3 * (abs(starts[0]) + 1)
        reach[name] = 2 + 3 * move + out
        return f"{text}    {head} {{\n{body}    }}\n    return sum;\n}}\n"

    def caller(name, at):
        callees = [rnd.choice([*reach]) for _ in range(2)]
        z = [of(f"z[{at + rnd.randrange(-4, 5)}]") for _ in range(6)]
        first = "".join(f"    {e} = {rnd.randrange(1, 250)};\n" for e in z[:4])
        again = "".join(f"    {e} = {rnd.randrange(1, 250)};\n" for e in z[:4])
        call = f"sum += {callees[0]}(z + {at + rnd.randrange(-1, 2)}, n);"
        reads = "".join(f"    sum = sum * 31 + (U){e};\n" for e in z)
        body = first + rnd.choice([
            f"    {call}\n{reads}",
            f"    for (int i = 0; i < 3; i++) {{\n        {call}\n        sum = sum * 31 + (U){z[0]};\n    }}\n",
            f"    {call}\n{again}    sum += {callees[1]}(z + {at}, n);\n{reads}",
            f"    U old = (U){z[0]} + (U){z[5]};\n    {call}\n    sum += old * 3;\n{reads}",
            f"    for (int i = 0; i < 4; i++) {{\n        {z[1]} += 1;\n        if (i & 1) {call}\n"
            f"        sum += (U){z[1]} * i;\n    }}\n{reads}",
        ])
        all_of = "    for (int i = 0; i < SIZE; i++) sum = sum * 31 + (U)" + of("z[i]") + ";\n"
        where = rnd.randrange(3)
        if where == 0:
            return f"__attribute__((noinline)) U {name}(long n) {{\n    E z[SIZE];\n    U sum = 0;\n    fill(z);\n{body}    return sum;\n}}\n"
        if where == 1:
            text = f"    U sum = 0;\n    fill(z);\n{body}{all_of}    return sum;\n"
            return f"static E z_{name}[SIZE];\n__attribute__((noinline)) U {name}(long n) {{\n" + re.sub(r"\bz\b", f"z_{name}", text) + "}\n"
        return (f"static __attribute__((noinline)) U {name}_of(E *z, long n) {{\n    U sum = 0;\n{body}    return sum;\n}}\n"
                f"U {name}(long n) {{\n    E z[SIZE];\n    fill(z);\n    U sum = {name}_of(z, n);\n{all_of}    return sum;\n}}\n")

    callees = "".join(callee(f"f{k}") for k in range(4))
    middle = max(reach.values()) + 8
    callers = "".join(caller(f"g{k}", middle) for k in range(6))
    src = f"#include <stdio.h>\n#include <string.h>\ntypedef unsigned long long U;\ntypedef {ty} T;\n"
    src += f"typedef {'struct { T a, b; }' if fields else 'T'} E;\nenum {{ SIZE = {2 * middle} }};\n"
    each = ("z[i].a = (T)(i * 3 + 1); z[i].b = (T)(i * 5 + 2);" if fields else "z[i] = (T)(i * 3 + 1);")
    src += f"static void fill(E *z) {{\n    for (int i = 0; i < SIZE; i++) {{ {each} }}\n}}\n"
    src += callees + callers + "int main(void) {\n    static volatile long ns[] = { 0, 1, 2, 3 };\n    for (int i = 0; i < 4; i++) {\n"
    src += "".join(f'        printf("g{k}(%ld) = %llu\\n", ns[i], g{k}(ns[i]));\n' for k in range(6))
    return Case({"main.c": src + "    }\n    return 0;\n}\n"}, ["-O1"] + SANITIZE)


# --- far --------------------------------------------------------------------


FAR = """#include <stdio.h>
#include <string.h>
typedef unsigned long long U;
typedef struct { long long a, b, c; } F;
static const U table[8] = { 3, 5, 7, 11, 13, 17, 19, 23 };
static U data[8] = { 2, 4, 6, 8, 10, 12, 14, 16 };
static _Thread_local U own[8] = { 9, 8, 7, 6, 5, 4, 3, 2 };
static U ends(U *p) { return p[0] + p[2]; }
static void both(U *p, U v) { p[0] = v; p[2] = v * 3; }
static F made(U v) { F f = { v, v + 1, v + 2 }; return f; }
static U sum(F f) { return f.a + f.b * 3 + f.c * 5; }
"""
# The objects of eight words that an address is made of: how a function has
# one, the start of it, and whether it can be written.
FAR_OBJECTS = [
    ("    U z[8] = { x, x + 1, x + 2, x + 3, 4, 5, 6, 7 };\n", "z", True),
    ("    struct { U a; F f; U b[4]; } z = { x, { 1, x, 2 }, { x, 3, x, 4 } };\n", "&z", True),
    ("    U *z = data;\n", "z", True),
    ("    U z[8];\n    memcpy(z, table, sizeof z);\n", "z", True),
    ("", "table", False),
    ("", "data", True),
    ("", "own", True),
]


def far_constant(rnd):
    """A number of bytes at or near a bound of a width, a displacement, or an
    object."""
    near = rnd.choice([0, 0, 0, 1, 8, 16, rnd.randrange(64)]) * rnd.choice([1, -1])
    return (rnd.choice([1 << 63, 1 << 63, (1 << 63) - 1, 0, 1 << 60, 1 << 47, 1 << 31, 1 << 30, 1 << 28, 1 << 32]) + near) % (1 << 64)


def gen_far(rnd):
    def hexed(c):
        return f"{c:#x}ull"

    def added(at, constants):
        """`at` with each of `constants` added, and the sum of them."""
        text, total = at, 0
        for c in constants:
            minus = rnd.random() < 0.4
            text = f"({text} {'-' if minus else '+'} {hexed(-c % (1 << 64) if minus else c)})"
            total += c
        return text, total % (1 << 64)

    def reached(at, offset):
        """The address `offset` bytes from `at` by way of constants that leave
        the object, and what has to be done ahead of it."""
        constants = [far_constant(rnd) for _ in range(rnd.randrange(1, 3))]
        text, total = added(at, constants)
        rest = (offset - total) % (1 << 64)
        shape = rnd.randrange(5)
        if shape == 0:
            return "", f"({text} + {hexed(rest)})"
        name = f"t{next(serial)}"
        if shape == 4:
            c = far_constant(rnd)
            return f"    U {name} = {hexed((offset - c) % (1 << 64))} + zero;\n", f"((unsigned char *){at} + ({name} + {hexed(c)}))"
        if shape == 1:
            return f"    U {name} = {text};\n    {name} += {hexed(rest)};\n", name
        # The rest is the value of a variable, which a constant of the same
        # size brings back.
        scale = rnd.choice([1, 8]) if rest % 8 == 0 else 1
        index = f"({name} + {hexed(-(rest // scale) % (1 << 64))}) * {scale}"
        if shape == 2:
            return f"    U {name} = {hexed(2 * (rest // scale) % (1 << 64))} + zero;\n", f"({text} + {index})"
        return f"    U {name} = {hexed(rest // scale)} + zero;\n", f"({text} + {name} * {scale})"

    def access(at, writes, inside):
        """Statements that access up to 32 bytes at `at`."""
        kinds = ["load", "bytes", "copy", "call", "float", "loop"] + ["store", "fill", "into", "both", "struct"] * writes
        kind = rnd.choice(kinds)
        ty = rnd.choice(["U", "U", "unsigned", "unsigned short", "unsigned char"])
        size = rnd.choice([8, 16, 24, 32]) if inside else rnd.choice([24, 32, *[hexed(far_constant(rnd)) for _ in range(3)]])
        return {
            "load": f"r = r * 5 + *({ty} *){at} + (({ty} *){at})[{rnd.randrange(3)}];",
            "bytes": "r = r * 5 + (" + " | ".join(f"(U)((unsigned char *){at})[{i}] << {8 * i}" for i in range(4)) + ");",
            "copy": f"{{ U v[4] = {{ r, r }}; memcpy(v, (void *){at}, {size}); r = r * 5 + v[0] + v[3]; }}",
            "call": f"r = r * 5 + ends((U *){at});",
            "float": f"{{ double v; memcpy(&v, (void *){at}, 8); U w; memcpy(&w, &v, 8); r += w ^ x; }}",
            "loop": f"for (int i = 0; i < 4; i++) r = r * 5 + (({ty} *){at})[i];",
            "store": f"*({ty} *){at} = ({ty})(x * 7); r += *({ty} *){at};",
            "fill": f"memset((void *){at}, {rnd.randrange(3)}, {size});",
            "into": f"{{ U v[4] = {{ x, r, 3, x }}; memcpy((void *){at}, v, {size}); }}",
            "both": f"both((U *){at}, x + r);",
            "struct": f"*(F *){at} = made(x + r); r += sum(*(F *){at});",
        }[kind]

    serial = itertools.count()
    inside, outside = [], []
    for k in range(8):
        decl, start, writes = rnd.choice(FAR_OBJECTS)
        body = decl + f"    U r = x, at = (U){start};\n"
        for _ in range(rnd.randrange(1, 4)):
            ahead, at = reached("at", 8 * rnd.randrange(5))
            body += ahead + f"    {access(at, writes, True)}\n"
        last = f"    for (int i = 0; i < 8; i++) r = r * 31 + ((U *){start})[i];\n"
        inside.append(f"__attribute__((noinline)) U f{k}(U x, U zero) {{\n{body}{last}    return r;\n}}\n")
    for k in range(12):
        decl, start, writes = rnd.choice(FAR_OBJECTS)
        at = added("at", [far_constant(rnd) for _ in range(rnd.randrange(1, 4))])[0]
        body = decl + f"    U r = x, at = (U){start};\n    if (way) {{ {access(at, writes, False)} }}\n"
        if rnd.random() < 0.5:
            body += f"    else {{ {access('at', writes, False)} }}\n"
        outside.append(f"U g{k}(int way, U x) {{\n{body}    return r + ((U *){start})[1];\n}}\n")
    calls = "".join(f'    printf("f{k} %llu\\n", f{k}({rnd.randrange(1, 1000)} + zero, zero));\n' for k in range(len(inside)))
    src = FAR + "".join(inside + outside)
    src += f"int main(void) {{\n    volatile U none = 0;\n    U zero = none;\n{calls}    return 0;\n}}\n"
    return Case({"main.c": src}, ["-O1", "-fno-strict-aliasing"])


# --- pressure ----------------------------------------------------------------


PRESSURE = """#include <stdio.h>
typedef unsigned long long U;
typedef long long S;
static U q[16];
static unsigned w[32];
static unsigned char b[64];
static double d[8];
__attribute__((noinline)) U mix(U x, U y) { return (x ^ y >> 7) * 0x9e3779b97f4a7c15u; }
static inline U turn(U x, U k) { return x << (k & 63) | x >> (-k & 63); }
"""


def gen_pressure(rnd):
    widths = [("U", 63)] * 5 + [("unsigned", 31)] * 3 + [("unsigned short", 15), ("unsigned char", 7), ("S", 63), ("int", 31)]

    def function(k):
        kinds = [rnd.choice(widths) for _ in range(rnd.randrange(8, 22))]
        names = [f"v{i}" for i in range(len(kinds))]
        reals = [f"r{i}" for i in range(rnd.randrange(0, 7))]
        # Few of each, so that they recur.
        divisors = rnd.sample([3, 5, 6, 7, 9, 10, 11, 12, 25, 60, 100, 641, 1000, 65537, 1000000007], 3)
        wide = [rnd.getrandbits(64) | 1 << 40 for _ in range(2)]
        constants = [*divisors, *wide, rnd.randrange(256), rnd.randrange(1 << 31)]

        def value(depth=0):  # of type U, which wraps and takes any shift below 64
            pick = rnd.randrange(10)
            if pick < 6 or depth > 1:
                return f"(U){rnd.choice(names)}"
            if pick == 6:
                return f"(U){rnd.choice(constants)}u"
            if pick == 7:
                return f"(U){rnd.choice(['q', 'w', 'b'])}[{value(2)} % 16]"
            return f"(U)({number(depth + 1)})"

        def number(depth=0):
            x, y = value(depth), value(depth)
            divisor = rnd.choice(divisors)
            return rnd.choice([
                f"{x} {rnd.choice('+-*&|^')} {y}",
                f"{x} {rnd.choice('+-*&|^')} {y}",
                f"(unsigned)({x}) {rnd.choice('+-*&|^')} (unsigned)({y})",
                f"{x} {rnd.choice('*+^&')} {rnd.choice(constants)}u",
                f"{x} / {divisor}",
                f"{x} % {divisor}",
                f"(unsigned)({x}) {rnd.choice('/%')} {divisor}u",
                f"(U)((S)({x}) {rnd.choice('/%')} {divisor})",
                f"(U)((int)({x}) {rnd.choice('/%')} {rnd.randrange(2, 9)})",
                f"{x} {rnd.choice('/%')} ({y} | 1)",
                f"{x} {rnd.choice(['<<', '>>'])} ({y} & 63)",
                f"{x} {rnd.choice(['<<', '>>'])} {rnd.randrange(1, 64)}",
                f"(U)((S)({x}) >> ({y} & 63))",
                f"turn({x}, {rnd.choice([y, str(rnd.randrange(1, 64))])})",
                f"{x} {rnd.choice(['<', '>=', '==', '!='])} {y} ? {value(2)} : {value(2)}",
                f"(S)({x}) {rnd.choice(['<', '>'])} {rnd.choice([f'(S)({y})', str(rnd.randrange(-9, 1000))])} ? {value(2)} : {value(2)}",
                f"mix({x}, {y})",
            ])

        def statement(depth, pad):
            pick = rnd.randrange(16)
            i = rnd.randrange(len(names))
            if pick < 8:
                return f"{pad}{names[i]} = ({kinds[i][0]})({number()});\n"
            if pick == 8:
                return f"{pad}{names[i]} {rnd.choice(['+=', '^=', '|='])} ({kinds[i][0]})({value()} & {(1 << kinds[i][1] >> 9) + 63});\n" \
                    if kinds[i][0] in ("U", "unsigned") else f"{pad}{names[i]} = ({kinds[i][0]})({value()} >> 3);\n"
            if pick == 9:
                array, kind = rnd.choice([("q", "U"), ("w", "unsigned"), ("b", "unsigned char")])
                return f"{pad}{array}[{value(2)} % 16] {rnd.choice(['=', '=', '+=', '^='])} ({kind})({number()});\n"
            if pick == 10 and reals:
                r = rnd.choice(reals)
                return f"{pad}{r} = {rnd.choice([r, *reals])} * 0.25 + (double)({value()} & 1023);\n"
            if pick == 11 and reals:
                return f"{pad}{names[i]} = ({kinds[i][0]})({value()} + (U)(S)({rnd.choice(reals)} * 8));\n"
            if pick == 12 and reals:
                return f"{pad}d[{value(2)} % 8] = {rnd.choice(reals)}; {rnd.choice(reals)} = d[{value(2)} % 8] * 0.5;\n"
            if depth and pick == 13:
                return f"{pad}if ({number()} & {1 << rnd.randrange(4)}) {{\n{block(depth - 1, pad + '    ')}{pad}}} else {{\n{block(depth - 1, pad + '    ')}{pad}}}\n"
            if depth and pick == 14:
                j = f"j{depth}"
                return f"{pad}for (U {j} = 0; {j} < {value()} % {rnd.choice([3, 5, rnd.choice(divisors) % 7 + 1])}; {j}++) {{\n{block(depth - 1, pad + '    ')}{pad}}}\n"
            return f"{pad}{names[i]} = ({kinds[i][0]})({value()} ^ {number()});\n"

        def block(depth, pad):
            return "".join(statement(depth, pad) for _ in range(rnd.randrange(2, 7)))

        text = f"__attribute__((noinline)) U f{k}(const U *p, U n) {{\n"
        text += "".join(f"    {t} {name} = ({t})p[{i}];\n" for i, (name, (t, _)) in enumerate(zip(names, kinds)))
        text += "".join(f"    double {r} = (double)(p[{i}] & 255);\n" for i, r in enumerate(reals))
        text += f"    for (U i = 0; i < n; i++) {{\n{block(2, ' ' * 8)}{block(1, ' ' * 8)}        {names[0]} += ({kinds[0][0]})(i & 1);\n    }}\n" \
            if kinds[0][0] in ("U", "unsigned") else f"    for (U i = 0; i < n; i++) {{\n{block(2, ' ' * 8)}{block(1, ' ' * 8)}    }}\n"
        text += "    U h = 0;\n" + "".join(f"    h = h * 31 + (U){name};\n" for name in names)
        text += "".join(f"    h = h * 31 + (U)(S)({r} * 16);\n" for r in reals)
        return text + "    return h;\n}\n"

    count = 5
    src = PRESSURE + "".join(function(k) for k in range(count))
    src += """int main(void) {
    static U p[24];
    U x = 88172645463325252u;
    for (int round = 0; round < 6; round++) {
        for (int i = 0; i < 24; i++) x ^= x << 13, x ^= x >> 7, x ^= x << 17, p[i] = round ? x >> (i * round & 63) : (U)i;
        for (int i = 0; i < 16; i++) q[i] = p[i] ^ x, w[i] = (unsigned)(p[i] * 3), b[i] = (unsigned char)p[i];
        for (int i = 0; i < 8; i++) d[i] = i;
"""
    src += "".join(f'        printf("f{k} %d = %llu\\n", round, f{k}(p, (U)round * 3));\n' for k in range(count))
    return Case({"main.c": src + "    }\n    return 0;\n}\n"}, ["-O1"] + SANITIZE)


# --- lanes -------------------------------------------------------------------


# name: (lanes, element, bytes of an element)
VECTORS = {
    "v2f": (2, "float", 4), "v2i": (2, "int", 4), "v4i": (4, "int", 4), "v4f": (4, "float", 4),
    "v2l": (2, "long long", 8), "v2d": (2, "double", 8), "v8s": (8, "short", 2), "v16c": (16, "signed char", 1),
    "v8i": (8, "int", 4), "v8f": (8, "float", 4), "v4l": (4, "long long", 8), "v4d": (4, "double", 8),
}


def vector_function(rnd, f):
    """Function `f` over one vector type. Whole numbers, kept small, make the floating lanes exact."""
    name = rnd.choice(list(VECTORS))
    lanes, element, width = VECTORS[name]
    size, floating = lanes * width, element in ("float", "double")
    others = [o for o, (n, _, w) in VECTORS.items() if o != name and n * w == size]
    names = [f"v{i}" for i in range(rnd.randint(2, 4))]
    serial = itertools.count()

    def var():
        return rnd.choice(names)

    def scalar(depth=0):
        pick = rnd.random()
        if pick < .5:
            return f"{var()}[{rnd.randrange(lanes)}]"
        if pick < .75 or depth > 1:
            return rnd.choice(["x", "x", f"({element})c", f"given{f}[0]", f"kept{f}"])
        if pick < .85:
            return str(rnd.randrange(-30, 30))
        return f"({element})({scalar(depth + 1)} {rnd.choice('+-')} {scalar(depth + 1)})"

    def of(values):
        return f"({name}){{{', '.join(values)}}}"

    def vector():
        shape = rnd.randrange(8)
        if shape == 0:
            return of(f"({element})({scalar()})" for _ in range(lanes))
        if shape == 1:
            order, source = rnd.sample(range(lanes), lanes), var()
            return of(f"{source}[{i}]" for i in order)
        if shape == 2:
            return of([str(rnd.randrange(-9, 9))] * lanes)
        if shape == 3:
            return of(str(rnd.randrange(-40, 40)) for _ in range(lanes))
        if shape == 4:
            return f"in[{rnd.randrange(3)}]"
        if shape == 5:
            return var()
        return f"{var()} {rnd.choice('+-')} {var()}" + ("" if floating else f" {rnd.choice('^&|')} {var()}")

    def bounded(v):
        if not floating:
            return []
        return [f"for (int i = 0; i < {lanes}; i++) if ({v}[i] > 1000 || {v}[i] < -1000) {v}[i] = i;"]

    def replaced_copy():
        first, copy = var(), f"w{next(serial)}"
        lines = [f"{name} {copy} = {first};"]
        if rnd.random() < .7:
            lines.insert(rnd.randrange(2), f"out[{rnd.randrange(4)}] = {first};")
        written = rnd.sample(range(lanes), rnd.choice([1, lanes - 1, lanes, lanes]))
        lines += [f"{copy}[{i}] = ({element})({scalar()});" for i in written]
        if rnd.random() < .35:
            lines.append(f"h += (u64)(long long){copy}[{rnd.randrange(lanes)}];")
        if rnd.random() < .3:
            v = var()
            lines += [f"{v} = {copy};", *bounded(v)]
        return lines

    def statement(depth):
        pick, v = rnd.random(), var()
        if pick < .2:
            return [f"{v}[{rnd.randrange(lanes)}] = ({element})({scalar()});", *bounded(v)]
        if pick < .32:
            return replaced_copy()
        if pick < .37:
            return [f"{rnd.choice([f'given{f}[0]', f'kept{f}'])} = {v}[{rnd.randrange(lanes)}];"]
        if pick < .42:
            return [f"{v} = {vector()};", *bounded(v)]
        if pick < .5:
            return [f"out[{rnd.randrange(4)}] = {v};"]
        if pick < .56:
            return [f"h = hash(h, &{v}, {size});"]
        if pick < .62:
            return [f"if (c & {1 << rnd.randrange(3)}) {v} = {var()};"]
        if pick < .67 and others:
            other = rnd.choice(others)
            write = f"q[{rnd.randrange(VECTORS[other][0])}] = {rnd.randrange(1, 60)};"
            return [f"{{ {other} q; memcpy(&q, &{v}, sizeof q); {write} h = hash(h, &q, sizeof q); }}"]
        if pick < .72:
            half = size // 2
            to, start = rnd.choice([0, half]), rnd.choice([0, half]) + rnd.randrange(2) * size
            return [f"memcpy((char *)&{v} + {to}, (const char *)in + {start}, {half});"]
        if pick < .77:
            return [f"{v}[(c + {rnd.randrange(8)}) & {lanes - 1}] = ({element}){rnd.randrange(-9, 9)};"]
        if pick < .81:
            return [f"x = ({element}){scalar()};", "if (x > 1000 || x < -1000) x = 3;"]
        if depth > 1:
            return [f"h = h * 33 + (u64)(long long){v}[{rnd.randrange(lanes)}];"]
        body = block(depth + 1, rnd.randint(1, 4))
        if pick < .91:
            test = rnd.choice([f"c & {1 << rnd.randrange(3)}", f"{scalar()} > 0"])
            return [f"if ({test}) {{", *body, "} else {", *block(depth + 1, rnd.randint(0, 3)), "}"]
        i, trips = f"j{next(serial)}", rnd.choice(["c", "3", "(c & 3)", "4"])
        if rnd.random() < .3:
            body.append(f"if (h & {1 << rnd.randrange(4)}) {rnd.choice(['break', 'continue'])};")
        return [f"for (int {i} = 0; {i} < {trips}; {i}++) {{", *body, "}"]

    def block(depth, count):
        return [line for _ in range(count) for line in statement(depth)]

    starts = [f"{name} {v} = {rnd.choice([f'in[{i % 3}]', 'a', f'make_{name}(c + {i})'])};" for i, v in enumerate(names)]
    lines = ["u64 h = 1;", *starts, *block(0, rnd.randint(3, 9)), f"h = hash(h, &{var()}, {size});", "return h;"]
    head = f"__attribute__((noinline)) static u64 f{f}({name} *out, const {name} *in, {name} a, {element} x, int c) {{\n"
    return name, element, head + "".join(f"    {line}\n" for line in lines) + "}\n"


def gen_lanes(rnd):
    src = "#include <stdio.h>\n#include <string.h>\ntypedef unsigned long long u64;\nstatic volatile int one = 1;\n"
    src += ("static u64 hash(u64 h, const void *p, int n) {\n    const unsigned char *b = p;\n"
            "    for (int i = 0; i < n; i++) h = (h ^ b[i]) * 0x100000001B3ULL;\n    return h;\n}\n")
    for name, (lanes, element, width) in VECTORS.items():
        src += f"typedef {element} {name} __attribute__((vector_size({lanes * width})));\n"
        src += (f"static {name} make_{name}(int k) {{\n    {name} v;\n    for (int i = 0; i < {lanes}; i++) "
                f"v[i] = ({element})((k + i * 5) * 11 % 97 - 40);\n    return v;\n}}\n")
    calls = ""
    for f in range(6):
        name, element, text = vector_function(rnd, f)
        # Two objects, as one of them can be at the start of a page.
        src += f"{element} given{f}[1], kept{f};\n" + text
        calls += (f"        {{\n            {name} out[4], in[3];\n            given{f}[0] = 11 - k; kept{f} = k * one;\n"
                  f"            for (int i = 0; i < 4; i++) out[i] = make_{name}(i + 50 * one);\n"
                  f"            for (int i = 0; i < 3; i++) in[i] = make_{name}(k * 7 + i * one);\n"
                  f"            s = hash(s * 31 + f{f}(out, in, make_{name}(k + 20), ({element})(k - 4), k), out, sizeof out);\n"
                  f'            printf("f{f} %d: %llx\\n", k, s);\n        }}\n')
    src += f"int main(void) {{\n    u64 s = 1;\n    for (int k = 0; k < 9; k++) {{\n{calls}    }}\n    return 0;\n}}\n"
    return Case({"main.c": src}, ["-O1", "-fwrapv"])


# --- offsets -------------------------------------------------------------------

WORD = 1 << 32


def rotated(value, by):
    return (value << by | value >> (32 - by)) % WORD


def wrapped_int(rnd):
    """The types of two operands, an `int` expression of them, and the operands for a value of it. The register that holds the
    result has, or can have, other bits above its low word than its sign: after a wrap, a conversion, a 32-bit operation, a
    load, or a call, and in a parameter."""
    odd, other, down = rnd.randrange(3, WORD, 2), rnd.randrange(WORD), rnd.randint(2, 9)
    high, by, count = rnd.randrange(1, 1 << 30), rnd.randint(1, 31), rnd.randint(0, 31)
    few = rnd.randint(1, 20)
    sign = lambda v: -1 if v < 0 else 1
    swapped = lambda v: int.from_bytes((v % WORD).to_bytes(4, "little"), "big")
    inverse = lambda v: v * pow(odd, -1, WORD) % WORD
    product = lambda v: (f"(int)(word({odd}u) * word({inverse(v)}u))", 0)
    pair = lambda v: (odd, inverse(v))
    return rnd.choice([
        ("unsigned", "unsigned", "(int)(X * Y)", pair),
        ("unsigned", "unsigned", "(int)(X + Y)", lambda v: (other, (v - other) % WORD)),
        ("unsigned", "unsigned", "(int)(X - Y)", lambda v: (other, (other - v) % WORD)),
        ("unsigned", "unsigned", "(int)(X ^ Y)", lambda v: (other, other ^ v % WORD)),
        ("unsigned", "unsigned", "(int)~(X + Y)", lambda v: (other, (~v - other) % WORD)),
        ("unsigned", "unsigned", "(short)(X * Y)", lambda v: (odd, v * pow(odd, -1, 1 << 16) % (1 << 16))),
        ("unsigned", "unsigned", "(signed char)(X * Y)", lambda v: (odd, v * pow(odd, -1, 1 << 8) % (1 << 8))),
        ("long long", "int", "(int)(X + Y)", lambda v: (high * WORD + v % WORD, 0)),
        ("long long", "int", "(int)(X - Y)", lambda v: (-high * WORD + v % WORD, 0)),
        ("unsigned long long", "int", "(int)(X >> Y)", lambda v: (v % WORD << 32 | high, 32)),
        # 32-bit shifts, rotates, byte swaps, and bit counts.
        ("int", "int", "X >> Y", lambda v: ((v << few) + high % (1 << few), few)),
        ("unsigned", "int", "(int)(X << Y) >> Y", lambda v: (v % (1 << 32 - few) | other << 32 - few & 0xFFFFFFFF, few)),
        ("unsigned", "int", "(int)(X << Y | X >> (32 - Y))", lambda v: (rotated(v % WORD, 32 - by), by)),
        ("unsigned", "int", "(int)(X >> Y | X << (32 - Y))", lambda v: (rotated(v % WORD, by), by)),
        ("unsigned", "int", "(int)__builtin_bswap32(X) + Y", lambda v: (swapped(v), 0)),
        ("unsigned", "int", "(short)__builtin_bswap16((unsigned short)X) + Y", lambda v: (swapped(v) >> 16, 0)),
        ("unsigned", "int", "__builtin_popcount(X) - Y", lambda v: ((1 << count) - 1, count - v)),
        ("unsigned", "int", "__builtin_clz(X) - Y", lambda v: (1 << 31 - count, count - v)),
        ("unsigned long long", "int", "__builtin_ctzll(X) - Y", lambda v: (high * 2 + 1 << count, count - v)),
        ("int", "int", "X / Y", lambda v: (v * down + sign(v) * (abs(v) % down), down)),
        ("int", "int", "X % Y", lambda v: (sign(v) * (abs(v) + 3 * (abs(v) + down)), abs(v) + down)),
        # Selects, comparisons, and conversions.
        ("unsigned", "unsigned", "(int)(Y & 1 ? X : X ^ Y)", lambda v: ((v % WORD) if other & 1 else v % WORD ^ other, other)),
        ("int", "int", "(X > Y ? X : Y)", lambda v: (v, v - down)),
        ("int", "int", "(X > Y) - (X < Y) + X - 1", lambda v: (v, v - down)),
        ("double", "double", "(int)(X * Y)", lambda v: (v * 2, 0.5)),
        ("float", "int", "(int)X + Y", lambda v: (v, 0)),
        ("double", "int", "(int)(long long)X + Y", lambda v: (high % (1 << 20) * WORD + v % WORD, 0)),
        ("double", "int", "(int)(unsigned)X + Y", lambda v: (v % WORD, 0)),
        ("double", "int", "(short)(long long)X + Y", lambda v: ((other >> 16) * (1 << 16) + v % (1 << 16), 0)),
        ("double", "int", "(signed char)(unsigned)X + Y", lambda v: ((other >> 8) * (1 << 8) + v % (1 << 8), 0)),
        # Loads, bit-fields, atomic operations, vector lanes, and asm outputs.
        ("unsigned *", "int", "(int)*X + Y", lambda v: (f"&(unsigned){{ {v % WORD}u }}", 0)),
        ("short *", "int", "*X + Y", lambda v: (f"&(short){{ {v} }}", 0)),
        ("signed char *", "int", "*X + Y", lambda v: (f"&(signed char){{ {v} }}", 0)),
        ("unsigned char *", "int", "(signed char)*X + Y", lambda v: (f"&(unsigned char){{ {v % 256} }}", 0)),
        ("struct B *", "int", "X->b + Y", lambda v: (f"&(struct B){{ 3, {v} }}", 0)),
        ("int *", "int", "__atomic_fetch_add(X, Y, __ATOMIC_SEQ_CST)", lambda v: (f"&(int){{ {v} }}", 5)),
        ("int *", "int", "__atomic_exchange_n(X, Y, __ATOMIC_SEQ_CST)", lambda v: (f"&(int){{ {v} }}", 5)),
        ("int *", "int", "__atomic_load_n(X, __ATOMIC_ACQUIRE) - Y", lambda v: (f"&(int){{ {v + 5} }}", 5)),
        ("int", "int", "((I4){ Y, X, 7, 9 } + (I4){ 0, 1, 2, 3 })[1] - 1", lambda v: (v, 3)),
        ("unsigned", "unsigned", "through((int)(X * Y))", pair),
        ("unsigned", "unsigned", "second((int)(X * Y))", pair),
        # The results of calls, and parameters.
        ("int", "int", "sum(X, Y)", lambda v: (v - 7, 7)),
        ("unsigned", "unsigned", "wrap(X, Y)", pair),
        ("unsigned", "unsigned", "(int)uwrap(X, Y)", pair),
        ("unsigned", "unsigned", "swrap(X, Y)", lambda v: (odd, v * pow(odd, -1, 1 << 16) % (1 << 16))),
        ("unsigned", "unsigned", "(*indirect)(X, Y)", pair),
        ("unsigned", "unsigned", "varied(1, (int)(X * Y))", pair),
        ("int", "int", "X", product),
        ("int", "int", "X + Y", product),
        ("short", "int", "X + Y", lambda v: (f"(short)(word({odd}u) * word({inverse(v)}u))", 0)),
    ])


OFFSET_PRELUDE = """#include <stdarg.h>
#include <stdio.h>
#define N __attribute__((noinline))
typedef unsigned long long u64;
typedef int I4 __attribute__((vector_size(16)));
struct B { signed a : 4; signed b : 9; };
static unsigned char bytes[64];
N unsigned word(unsigned x) { return x; }
N int sum(int a, int b) { return a + b; }
N int wrap(unsigned a, unsigned b) { return (int)(a * b); }
N unsigned uwrap(unsigned a, unsigned b) { return a * b; }
N short swrap(unsigned a, unsigned b) { return (short)(a * b); }
N int varied(int n, ...) { va_list l; va_start(l, n); int r = va_arg(l, int); va_end(l); return r; }
int (*volatile indirect)(unsigned, unsigned) = wrap;
#ifdef __wasm__
static inline int through(int x) { return x; }
static inline int second(int x) { return x; }
#else
static inline int through(int x) { int r; __asm__("" : "=r"(r) : "0"(x)); return r; }
static inline int second(int x) { int r, s; __asm__("" : "=r"(r), "=r"(s) : "0"(1), "1"(x)); return r == 1 ? s : 0; }
#endif
"""


def constant(ty, value):
    suffix = {"unsigned": "u", "long long": "LL", "unsigned long long": "ULL"}.get(ty, "")
    return value if isinstance(value, str) else repr(float(value)) if ty in ("float", "double") else f"({value}{suffix})"


def offset_statement(rnd, names, element):
    """A loop over the arrays around `p` and `q`, an access of them, or another use, with one of `names`: each is at most 40 from
    zero, and each index within 400 of the pointer."""
    trip, step = rnd.choice([3, 16, 32, 61, 64, 64, 64, 100]), rnd.randint(1, 9)
    n, m = rnd.choice(names), rnd.choice(names)
    head, i = rnd.choice([(f"int i = 0; i < {trip}; i++", "i")] * 5 + [
        ("int i = 0; i < c; i++", "i"), (f"long i = 0; i < {trip}; i++", "i"), (f"int i = {trip} - 1; i >= 0; i--", "i"),
        (f"int i = 0; i < {trip}; i += 2", "i"), (f"unsigned i = 0; i < {trip}; i++", "(int)i")])

    def at(v):
        return rnd.choice([f"{v} + {i}"] * 4 + [
            f"{i} + {v}", f"{i} - {v}", f"2 * {v} + {i}", f"{v} + 1 + {i}", f"{v} + 2 * {i}", f"{v} - {i}",
            f"({v} & 63) + {i}", f"{v} * 3 + {i}", f"{v} - {m} + {i}"])

    place, value = at(n), f"({element})(q[{at(n)}] + {step})"
    body = rnd.choice([
        f"p[{place}] = {value};", f"p[{place}] = {value};", f"p[{at(m)}] = {value};", f"p[{place}] += {value};",
        f"p[{place}] = ({element})(i + {step});", f"t += q[{place}];", f"t += {n} + (int)i;",
        f"h = (h ^ (u64)(long long)q[{place}]) * 0x100000001B3ULL;", f"{{ p[{place}] = {value}; t += q[{at(m)}]; }}"])
    return rnd.choice([f"    for ({head}) {body}\n"] * 7 + [
        f"    for (int i = {n}; i < {rnd.randint(41, 90)}; i++) p[i] = ({element})(q[i] + {step});\n",
        f"    for (int i = {-rnd.randint(41, 90)}; i < {n}; i++) p[i] = ({element})(q[i] + {step});\n",
        f"    for (int j = 0; j < 3; j++)\n        for (int i = 0; i < 32; i++) p[{n} + 40 * j + i] = ({element})(q[{m} + i] + j);\n",
        f"    h += (u64)(long long)({n} {rnd.choice('+-')} {step}){rnd.choice(['', ' + 1', ' - 7'])};\n"
        f"    for (int i = 0; i < 64; i++) h = (h ^ bytes[i]) * 0x100000001B3ULL;\n",
        f"    p[{n} + 1] = {step};\n    p[{n} + c] = {step + 1};\n    t += p[{n} + 1];\n    p[{m} + 2] = p[{n} + 1];\n",
        f"    h = h * 31 + (u64){n} + (u64)({n} {rnd.choice(['<', '>=', '==', '!='])} {rnd.choice([m, -step])});\n",
        f"    h += (u64)(long long)((double){n} * 3) ^ (u64)((long long){n} * {1 << step});\n",
        f"    switch ({n}) {{ case -3: h += 5; break; case -2: h ^= 9; break; case -1: h *= 7; break; case 0: h--; break; "
        f"case {step}: h += 3; }}\n",
        f"    if (p + {n} < p + {m}) h ^= (u64)(q + {n} - q);\n",
        f"    h ^= (u64)(long long)(({n} - 100) / {step} + ({n} - 100) % {step + 1}) + (u64)(long long)sum({n}, {step});\n"])


def gen_offsets(rnd):
    src, calls = OFFSET_PRELUDE, ""
    for f in range(8):
        element = rnd.choice(["int", "int", "unsigned", "short", "signed char", "long long", "float", "double"])
        ints = [wrapped_int(rnd) for _ in range(rnd.randint(1, 3))]
        params = "".join(f", {a} x{k}, {b} y{k}" for k, (a, b, *_) in enumerate(ints))
        names = [f"n{k}" for k in range(len(ints))]
        named = lambda k, text: re.sub(r"\b[XY]\b", lambda operand: operand[0].lower() + str(k), text)
        lines = "".join(f"    int n{k} = {named(k, text)};\n" for k, (_, _, text, _) in enumerate(ints))
        if len(names) > 1 and rnd.random() < 0.4:
            lines += f"    int j = c > 2 ? {names[0]} : {names[1]};\n"
            names.append("j")
        lines += "".join(offset_statement(rnd, names, element) for _ in range(rnd.randint(1, 3)))
        total = "double" if element in ("float", "double") else "long long"
        src += (f"N u64 f{f}({element} *p, const {element} *q, int c{params}) {{\n    u64 h = 1;\n"
                f"    {total} t = 0;\n{lines}    return h * 31 + (u64)(long long)t;\n}}\n")
        for value in (rnd.randint(-40, -1), rnd.randint(0, 40), rnd.randint(-40, 40)):
            args = "".join(f", {constant(a, x)}, {constant(b, y)}" for a, b, _, of in ints
                           for x, y in [of(rnd.choice([value, value, rnd.randint(-40, 40)]))])
            calls += (f"    {{\n        static {element} to[1024], from[1024];\n"
                      f"        for (int i = 0; i < 1024; i++) from[i] = ({element})(i * 7 % 101 - 50);\n"
                      f"        u64 r = f{f}(to + 512, from + 512, {rnd.randint(1, 5)}{args});\n"
                      f"        for (unsigned i = 0; i < sizeof to; i++) r = (r ^ ((const unsigned char *)to)[i]) * 0x100000001B3ULL;\n"
                      f'        printf("f{f}: %llx\\n", r);\n        fflush(stdout);\n    }}\n')
    src += f"int main(void) {{\n    for (int i = 0; i < 64; i++) bytes[i] = (unsigned char)(i * 37);\n{calls}    return 0;\n}}\n"
    return Case({"main.c": src}, ["-O1", *SANITIZE])


# --- vector calls --------------------------------------------------------------

# The element type and the lanes of the vectors that go through calls, and the
# members of the structures.
CALL_VECTORS = {
    "v2f": ("float", 2),
    "v4i": ("int", 4),
    "v4f": ("float", 4),
    "v2d": ("double", 2),
    "v16c": ("signed char", 16),
    "v8i": ("int", 8),
    "v8f": ("float", 8),
    "v4d": ("double", 4),
}
CALL_RECORDS = {
    "S2v": [("a", "v4f"), ("b", "v4f")],
    "S1v": [("v", "v4i")],
    "S1w": [("v", "v8i")],
    "Sdd": [("x", "double"), ("y", "double")],
    "Sfff": [("x", "float"), ("y", "float"), ("z", "float")],
    "Sld": [("n", "i64"), ("x", "double")],
    "Svl": [("v", "v2d"), ("n", "i64")],
}
CALL_NUMBERS = ["int", "i64", "float", "double"]


def vector_calls_header():
    """The types, a maker of a value from a number, and a sum for each. Small
    whole numbers keep the sums exact."""
    size = {"float": 4, "int": 4, "double": 8, "signed char": 1}
    out = ["#pragma once", "int printf(const char *, ...);", "typedef long long i64;", "typedef unsigned long long u64;"]
    for t in CALL_NUMBERS:
        out.append(f"static inline {t} mk_{t}(u64 k) {{ return ({t})(int)(k * 7 % 1021) - 500; }}")
        out.append(f"static inline u64 sum_{t}({t} x) {{ return (u64)(i64)x * 0x9E3779B97F4A7C15ULL; }}")
    for t, (e, n) in CALL_VECTORS.items():
        lanes = f"for (int i = 0; i < {n}; i++)"
        out.append(f"typedef {e} {t} __attribute__((vector_size({n * size[e]})));")
        out.append(f"static inline {t} mk_{t}(u64 k)\n{{\n    {t} v;\n"
                   f"    {lanes} v[i] = ({e})((int)((k + i * 3) * 11 % 251) - 120);\n    return v;\n}}")
        out.append(f"static inline u64 sum_{t}({t} v)\n{{\n    u64 h = {n};\n"
                   f"    {lanes} h = h * 31 + (u64)(i64)v[i];\n    return h;\n}}")
    for t, members in CALL_RECORDS.items():
        sets = " ".join(f"s.{m} = mk_{ty}(k + {i});" for i, (m, ty) in enumerate(members))
        adds = " ".join(f"h = h * 131 + sum_{ty}(s.{m});" for m, ty in members)
        out.append(f"typedef struct {{ {' '.join(f'{ty} {m};' for m, ty in members)} }} {t};")
        out.append(f"static inline {t} mk_{t}(u64 k) {{ {t} s; {sets} return s; }}")
        out.append(f"static inline u64 sum_{t}({t} s) {{ u64 h = 7; {adds} return h; }}")
    return out + ["extern v4i gi[4]; extern v8f gf[4]; extern v2d gd[4];"]


def vector_calls_body(rnd, i, functions, types):
    """Statements over the parameters of function `i`: calls of the functions
    before it, copies, lanes, arrays, and joins."""
    result, params = functions[i][:2]
    lines, held, named = [], {}, itertools.count(1)
    for k, t in enumerate(params):
        held.setdefault(t, []).append(f"p{k}")

    def value(t):
        roll = rnd.random()
        if t in held and roll < 0.75:
            return rnd.choice(held[t])
        vectors = [v for v in held if v in CALL_VECTORS and (CALL_VECTORS[v][0] in FLOATING) == (t in FLOATING)]
        if t in CALL_NUMBERS and vectors and roll < 0.93:
            v = rnd.choice(vectors)
            return f"{rnd.choice(held[v])}[{rnd.randrange(CALL_VECTORS[v][1])}]"
        records = [r for r in held if r in CALL_RECORDS]
        members = [f"{e}.{m}" for r in records for m, ty in CALL_RECORDS[r] if ty == t for e in held[r]]
        if t in CALL_VECTORS and members and roll < 0.9:
            return rnd.choice(members)
        shared = {"v4i": "gi", "v8f": "gf", "v2d": "gd"}.get(t)
        if shared and roll < 0.96:
            return f"{shared}[{rnd.randrange(4)}]"
        return f"mk_{t}({rnd.randrange(1000)})"

    for _ in range(rnd.randint(1, 5)):
        roll, t, v = rnd.random(), rnd.choice(types), f"t{next(named)}"
        if roll < 0.45 and i:
            called = rnd.randrange(i)
            t, wanted = functions[called][:2]
            lines.append(f"{t} {v} = f{called}({', '.join(map(value, wanted))});")
        elif roll < 0.6:
            sets = [f"{v}.{m} = {value(ty)};" for m, ty in CALL_RECORDS.get(t, []) if rnd.random() < 0.5]
            lines.append(" ".join([f"{t} {v} = {value(t)};", *sets]))
        elif roll < 0.8 and t in CALL_VECTORS:
            e, n = CALL_VECTORS[t]
            lines.append(f"{t} {v} = {value(t)} {rnd.choice('+-')} {value(t)};")
            if rnd.random() < 0.4:
                number = value("float" if e in FLOATING else "int")
                lines.append(f"{v}[{rnd.randrange(n)}] = ({e})({number});")
            if e in FLOATING:
                lines.append(f"if ({v}[0] > 100000 || {v}[0] < -100000) {v} = mk_{t}(3);")
        elif roll < 0.9:
            t = rnd.choice([v for v in CALL_VECTORS if v != "v2f"])
            many = rnd.randint(2, 4)
            lines.append(f"{t} {v}[{many}] = {{ {', '.join(value(t) for _ in range(many))} }};")
            lines.append(f"{v}[{rnd.randrange(many)}][{rnd.randrange(CALL_VECTORS[t][1])}] = {value('int')};")
            held.setdefault(t, []).extend(f"{v}[{k}]" for k in range(many))
            continue
        else:
            t = rnd.choice(list(held))
            chosen = f"sum_{t}({value(t)}) & {1 << rnd.randrange(4)}"
            lines.append(f"{t} {v}; if ({chosen}) {v} = {value(t)}; else {v} = {value(t)};")
        held.setdefault(t, []).append(v)
    if held.get(result) and rnd.random() < 0.35:
        return lines + [f"return {rnd.choice(held[result])};"]
    live = [(t, e) for t in held for e in held[t]]
    rnd.shuffle(live)
    sums = [f"h = h * 33 + sum_{t}({e});" for t, e in live[: rnd.randint(1, 8)]]
    return lines + ["u64 h = 1;", *sums, f"return mk_{result}(h >> 5);"]


def gen_vector_calls(rnd):
    """Functions in two units that call one another with vectors, numbers, and
    structures."""
    types = CALL_NUMBERS * 3 + [v for v in CALL_VECTORS if v != "v2f"] * 3 + ["v2f"] * 2 + list(CALL_RECORDS)
    functions = []
    for _ in range(rnd.randint(6, 10)):
        params = [rnd.choice(types) for _ in range(rnd.choice([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 12]))]
        functions.append((rnd.choice(types), params, rnd.choice(["callee", "caller"])))
    declared = [f"{result} f{i}({', '.join(f'{t} p{k}' for k, t in enumerate(params))})"
                for i, (result, params, _) in enumerate(functions)]
    units = {"callee": ['#include "vectors.h"'],
             "caller": ['#include "vectors.h"', "v4i gi[4]; v8f gf[4]; v2d gd[4]; volatile int one = 1;"]}
    calls = ""
    for i, (result, params, unit) in enumerate(functions):
        body = "\n    ".join(vector_calls_body(rnd, i, functions, types))
        units[unit].append(f"{declared[i]}\n{{\n    {body}\n}}")
        args = ", ".join(f"mk_{t}(k * {rnd.randrange(1, 99)} + {rnd.randrange(99)} * one)" for t in params)
        calls += f'        s = s * 1000003 + sum_{result}(f{i}({args}));\n        printf("%d:%llx ", {i}, s);\n'
    fills = "gi[i] = mk_v4i(i * one); gf[i] = mk_v8f(i + one); gd[i] = mk_v2d(i + 2 * one);"
    units["caller"].append(f"int main(void)\n{{\n    u64 s = 0;\n    for (int i = 0; i < 4; i++) {{ {fills} }}\n"
                           f"    for (int k = 0; k < 5; k++) {{\n{calls}    }}\n"
                           '    printf("\\n");\n    return 0;\n}')
    files = {f"{unit}.c": "\n\n".join(text) + "\n" for unit, text in units.items()}
    files["vectors.h"] = "\n".join(vector_calls_header() + [d + ";" for d in declared]) + "\n"
    # Without AVX a compiler passes a 32-byte vector by a convention of its own.
    return Case(files, calls=True, flags=["-mavx2"] if platform.machine() in ("x86_64", "AMD64") else [])
# --- arguments ---------------------------------------------------------------


ARGUMENTS = """#include <stdio.h>
typedef unsigned long long U;
typedef long long S;
typedef struct { signed char a; double d; unsigned short b; float f; int c; U e; } R;
"""


def gen_arguments(rnd):
    integers = ["signed char", "unsigned char", "short", "unsigned short", "int", "unsigned", "S", "U"]
    types = [*integers, "float", "double"]
    members = {"signed char": "a", "double": "d", "unsigned short": "b", "float": "f", "int": "c", "U": "e"}
    serial = itertools.count()
    # A pointer that is only read, tested for null first, written through, or the only
    # way to its object; or a view of an object's bytes.
    kinds = ["read"] * 5 + ["tested", "tested", "written", "alone", "alone", "bytes"]

    def parameter(i):
        kind = rnd.choice(kinds)
        ty = "unsigned char" if kind == "bytes" else rnd.choice([*types, "int", "double", "R"])
        if ty == "R" and kind == "written":
            ty = "int"
        return (f"p{i}", ty, kind, rnd.choice([0, 0, 0, 1]) if kind == "read" and ty != "R" else 0)

    functions = [[parameter(i) for i in range(rnd.randrange(1, 6))] for _ in range(5)]
    # A result by the value of `h`, in a floating type for some.
    results = [rnd.choice(["U", "U", "int", "double"]) for _ in functions]

    def head(k):
        text = f"static {rnd.choice(['', '', '__attribute__((noinline)) '])}{results[k]} f{k}(int n, U h"
        for name, ty, kind, _ in functions[k]:
            const = "" if kind == "written" else "const "
            text += f", {const}{ty} *{'restrict ' if kind == 'alone' else ''}{name}"
        return text + ")"

    heads = [head(k) for k in range(len(functions))]

    def number(x, ty):  # `x` of type `ty` as a U
        return f"(U)(S)({x} * 2)" if ty in ("float", "double") else f"(U){x}"

    def made(ty):  # a value of type `ty`
        return f"({ty})(h & 255)" if ty in ("float", "double") else f"({ty})(h >> {rnd.randrange(9)})"

    def argument(own, param, before, pad):
        """An address for `param`; `before` takes the declarations it needs."""
        _, ty, kind, at = param
        table = f"g_{ty.replace(' ', '_')}"
        if at:  # two elements
            return rnd.choice([f"&{table}[0]", *(name for name, t, _, other in own if t == ty and other)])
        k = next(serial)
        if kind == "alone" or rnd.randrange(6) == 0:
            before.append(f"{pad}{ty} t{k} = {'g_R[h % 2]' if ty == 'R' else made(ty)};\n")
            return f"&t{k}"
        if kind == "tested" and rnd.randrange(3) == 0:
            return "0"
        if kind == "bytes":
            return f"(const unsigned char *)&g_{rnd.choice(['int', 'U', 'double'])}[h % 2] + {rnd.randrange(4)}"
        fitting = {"written": {"written"}, "read": {"read", "written"}, "tested": {"read", "written", "tested"}}[kind]
        ready = [name for name, t, other, _ in own if t == ty and other in fitting]
        if ready and rnd.randrange(3):
            return rnd.choice(ready)
        if ty in members and rnd.randrange(3) == 0:
            return f"&g_R[h % 2].{members[ty]}"
        return f"&{table}[{rnd.choice(['0', '1', 'h % 2'])}]"

    def read(own):
        name, ty, kind, at = rnd.choice(own)
        if ty == "R":
            member = rnd.choice(list(members)[:rnd.choice([1, 2, 6])])
            text, ty = f"{name}->{members[member]}", member
        else:
            text = f"{name}[{at}]" if at else f"*{name}"
        return f"({name} ? {number(text, ty)} : 7)" if kind == "tested" else number(text, ty)

    def call(own, pad):
        k = rnd.randrange(len(functions))
        before = []
        args = "".join(", " + argument(own, param, before, pad) for param in functions[k])
        value = number(f"f{k}(n - 1, h{rnd.choice(['', ' ^ 5', ' + 1'])}{args})", results[k])
        return "".join(before) + f"{pad}h = h * 7 + {value};\n"

    def statement(own, depth, pad):
        shape = rnd.randrange(12)
        inner = pad + "    "
        if shape < 4:
            return f"{pad}h = h * 31 + {read(own)};\n"
        if shape == 4:
            written = [(name, ty) for name, ty, kind, _ in own if kind == "written"]
            if written:
                name, ty = rnd.choice(written)
                return f"{pad}*{name} = {made(ty)};\n"
        if shape <= 5:
            ty = rnd.choice(types)
            return f"{pad}g_{ty.replace(' ', '_')}[h % 2] = {made(ty)};\n"
        if shape == 6:
            return f"{pad}if (h % 3 == {rnd.randrange(3)}) return {result};\n"
        if shape == 7:
            return f"{pad}if (n <= {rnd.randrange(3)}) return {result};\n"
        if depth and shape == 8:
            i = f"i{next(serial)}"
            return f"{pad}for (int {i} = 0; {i} < {rnd.choice(['2', '3', '(int)(h % 3)'])}; {i}++) {{\n{block(own, depth - 1, inner)}{pad}}}\n"
        if depth and shape == 9:
            return f"{pad}if (h & {1 << rnd.randrange(4)}) {{\n{block(own, depth - 1, inner)}{pad}}} else {{\n{block(own, 0, inner)}{pad}}}\n"
        return f"{pad}if (n > 0) {{\n{call(own, inner)}{pad}}}\n"

    def block(own, depth, pad):
        return "".join(statement(own, depth, pad) for _ in range(rnd.randrange(1, 5)))

    src = ARGUMENTS
    for ty in types:
        src += f"static {ty} g_{ty.replace(' ', '_')}[2] = {{ {rnd.randrange(1, 100)}, {rnd.randrange(1, 100)} }};\n"
    src += "static R g_R[2] = { { 1, 2.5, 3, 4.5f, 5, 6 }, { -7, 8, 9, 10, -11, 12 } };\n"
    src += "".join(f"{h};\n" for h in heads)
    for k, own in enumerate(functions):
        result = {"U": "h", "int": "(int)h", "double": "(double)(h & 1023)"}[results[k]]
        src += f"{heads[k]} {{\n{block(own, 2, '    ')}{block(own, 1, '    ')}    return {result};\n}}\n"
    src += "int main(void) {\n    for (int n = 0; n < 4; n++)\n        for (U h = 1; h < 90; h = h * 3 + 1) {\n"
    for k in range(len(functions)):
        before = []
        args = "".join(", " + argument([], param, before, " " * 12) for param in functions[k])
        src += "".join(before) + f'            printf("f{k}(%d, %llu) = %llu\\n", n, h, {number(f"f{k}(n, h{args})", results[k])});\n'
    src += "        }\n    for (int i = 0; i < 2; i++) {\n"
    for ty in types:
        src += f'        printf("{ty} %llu\\n", {number(f"g_{ty.replace(chr(32), chr(95))}[i]", ty)});\n'
    src += "".join(f'        printf("{m} %llu\\n", {number(f"g_R[i].{m}", ty)});\n' for ty, m in members.items())
    return Case({"main.c": src + "    }\n    return 0;\n}\n"}, ["-O1"] + SANITIZE)


# --- names -------------------------------------------------------------------


NAMES = """#include <stdio.h>
typedef unsigned long long U;
typedef struct { long long at; } S;
static volatile int zero;
"""
# What a declaration of another name for the label L says, by its kind. An alias
# and a weak reference are for ELF.
SECOND_NAMES = {
    "file": "extern {head} __asm__({label});\n",
    "object": "extern char {name}[] __asm__({label});\n",
    "weak": "#ifdef __ELF__\nextern {head} __asm__({label}) __attribute__((weak));\n"
            "#else\nextern {head} __asm__({label});\n#endif\n",
    "alias": "#ifdef __ELF__\n{head} __attribute__((alias({label})));\n"
             "#else\nextern {head} __asm__({label});\n#endif\n",
}
# The types of a parameter: how the function reads one, and an argument of the
# value `{}`.
NAMED_PARAMETERS = {
    "int": ("{}", "{}"), "unsigned": ("{}", "{}"), "long long": ("{}", "{}"), "unsigned char": ("{}", "{} & 255"),
    "const int *": ("*{}", "&(int){{ {} }}"), "const S *": ("{}->at", "&(S){{ {} }}"), "S": ("{}.at", "(S){{ {} }}"),
}


def gen_names(rnd):
    # Of each function: its parameters, what each call by its first name passes,
    # its other names with the kind of each, and those that an object holds.
    functions = []

    def head(name, types, unnamed=()):
        parameters = (t if i in unnamed else f"{t} p{i}" for i, t in enumerate(types))
        return f"U {name}({', '.join(parameters)})".replace("* ", "*")

    def arguments(types, values):
        return ", ".join(NAMED_PARAMETERS[t][1].format(v) for t, v in zip(types, values))

    def call(k, others=0.6):
        """A call of function `k`, and the declaration that its block has."""
        types, fixed, names, held = functions[k]
        if rnd.random() >= others or not names:
            return f"f{k}({arguments(types, fixed)})", ""
        name = rnd.choice(list(names))
        values = [rnd.choice([str(rnd.randrange(300)), f"zero + {rnd.randrange(300)}"]) for _ in types]
        given, signature = arguments(types, values), ", ".join(types)
        block = f'U {name}({signature}) LABEL("name_{k}"); ' if names[name] == "block" else ""
        way = rnd.random()
        if names[name] == "object":
            return f"((U (*)({signature}))(void *){name})({given})", ""
        if way < 0.2:
            return f"({{ {block}U (*volatile to)({signature}) = {name}; to({given}); }})", ""
        if name in held and way < 0.6:
            return f"t_{name}[zero]({given})", ""
        if way < 0.3:
            return f"({name} ? {name}({given}) : 1)", block
        return f"{name}({given})", block

    def function(k):
        types = [rnd.choice(list(NAMED_PARAMETERS)) for _ in range(rnd.randrange(1, 4))]
        fixed = [rnd.randrange(1, 40) for _ in types]
        kinds = ["file", "file", "block", "block", "weak", "alias", "object"]
        names = {f"f{k}_{n}": rnd.choice(kinds) for n in range(rnd.choice([0, 1, 1, 1, 2]))}
        held = [name for name, kind in names.items() if kind not in ("block", "object") and rnd.random() < 0.3]
        # A definition can leave out the name of a parameter (C23 6.9.2).
        unnamed = [i for i in range(len(types)) if rnd.random() < 0.1]
        body = "    U sum = 1;\n"
        for i, t in enumerate(types):
            if i in unnamed:
                continue
            value = NAMED_PARAMETERS[t][0].format(f"p{i}")
            body += rnd.choice([
                f"    sum = sum * 31 + (U){value};\n",
                f"    if ({value} {rnd.choice(['<', '==', '!=', '>'])} {rnd.randrange(1, 60)}) sum = sum * 7 + {rnd.randrange(9)};\n",
                f"    for (int i = 0; i < ({value} & 7); i++) sum = sum * 5 + (U)i;\n",
                f"    sum += (U){value} / {rnd.randrange(2, 9)};\n",
            ])
        if k and rnd.random() < 0.5:
            text, block = call(rnd.randrange(k), 0.3)
            body += f"    {{ {block}sum = sum * 3 + {text}; }}\n"
        functions.append((types, fixed, names, held))
        kind = rnd.choice(["static ", "static ", "static ", ""])
        where = rnd.choice(["__attribute__((noinline)) ", "__attribute__((noinline)) ", ""])
        label = f' LABEL("name_{k}")'
        text = f"{kind}{head(f'f{k}', types)}{label};\n{kind}{where}{head(f'f{k}', types, unnamed)} {{\n{body}    return sum;\n}}\n"
        plain = text.replace(label, "")
        for name, how in names.items():
            table = f"static U (*const t_{name}[])({', '.join(types)}) = {{ {name} }};\n" if name in held else ""
            plain += f"#define {name} f{k}\n{table}"
            if how != "block":
                text += SECOND_NAMES[how].format(name=name, head=head(name, types), label=f'"name_{k}"') + table
        return text, plain

    texts = [function(k) for k in range(rnd.randrange(3, 6))]
    body = "int main(void) {\n"
    for _ in range(12):
        text, block = call(rnd.randrange(len(functions)))
        body += f'    {{ {block}printf("%llu\\n", {text}); }}\n'
    body += "    return 0;\n}\n"
    # A declaration in a block is of the function itself for the reference.
    plain = body + "\0" + "".join(p for _, p in texts)
    plain_body, plain_functions = re.sub(r'U f\d+_\d+\([^)]*\) LABEL\("name_\d+"\); ', "", plain).split("\0")
    label = "#define LABEL(name) __asm__(name)\n"
    return Case({"main.c": NAMES + label + "".join(t for t, _ in texts) + body, "reference.c": NAMES + plain_functions + plain_body})


# --- blocks ------------------------------------------------------------------


BLOCKS = """#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef unsigned long long U;
typedef long long S;
typedef struct { double x; int a; short b; signed char c; } R;
static void *kept;
__attribute__((noinline)) static U opaque(const void *p, int n) {
    U h = 5;
    for (int i = 0; i < n; i++) h = h * 33 + ((const unsigned char *)p)[i];
    return h;
}
"""


def gen_blocks(rnd):
    """Heap blocks of a constant size, most of which stay in their function."""
    types = ["unsigned char", "short", "int", "unsigned", "S", "U", "float", "double", "R"]
    serial = itertools.count()

    def value(ty, text):  # of type `ty`, from the U `text`
        return f"({ty})(({text}) & 1023)" if ty in ("float", "double") else f"({ty})({text})"

    def read(ty, place):
        if ty == "R":
            return f"((U)(S){place}.x + (U){place}.a * 3 + (U){place}.b * 5 + (U){place}.c)"
        return f"(U)(S){place}" if ty in ("float", "double") else f"(U){place}"

    def write(ty, place, text):
        if ty == "R":
            return f"{place}.x = (double)(({text}) & 255), {place}.a = (int)({text}), {place}.b = (short)({text}), {place}.c = 7;"
        return f"{place} = {value(ty, text)};"

    def element(block):
        name, _, n = block
        shape = rnd.randrange(4)
        if shape == 0:
            return f"{name}[h % {n}]"
        at = rnd.randrange(n)
        return f"(*({name} + {at}))" if shape == 1 else f"{name}[{at}]"

    def allocate(ty, n, pad):
        """A block with a value in each element: its declaration and its name."""
        k = next(serial)
        i, each = f"i{k}", f"for (int i{k} = 0; i{k} < {n}; i{k}++)"
        if rnd.randrange(3) == 0:
            size = rnd.choice([f"{n}, sizeof({ty})", f"sizeof({ty}), {n}", f"1, {n} * sizeof({ty})"])
            text = f"{pad}{ty} *p{k} = calloc({size});\n"
        else:
            text = f"{pad}{ty} *p{k} = malloc({rnd.choice([f'{n} * sizeof({ty})', f'sizeof({ty}[{n}])'])});\n"
            fill = write(ty, f"p{k}[{i}]", f"h + {i} * {rnd.randrange(1, 9)}")
            if ty == "R" and rnd.randrange(2):  # the padding, too, where bytes are read
                fill = f"memset(&p{k}[{i}], (int)(h & 3), sizeof(R));"
            elif rnd.randrange(3) == 0:
                each, fill = f"for ({ty} *q{k} = p{k}; q{k} != p{k} + {n}; q{k}++)", write(ty, f"(*q{k})", f"h ^ {k}")
            text += f"{pad}{each} {{ {fill} }}\n"
        if rnd.randrange(4) == 0:
            text = text.replace(";\n", f";\n{pad}if (!p{k}) abort();\n", 1)
        return text, (f"p{k}", ty, n)

    def statement(own, depth, pad):
        shape, inner = rnd.randrange(16), pad + "    "
        block = name, ty, n = rnd.choice(own)
        k = next(serial)
        same = [b for b in own if b[1] == ty and b[0] != name]
        if shape < 3:
            return f"{pad}h = h * 31 + {read(ty, element(block))};\n"
        if shape < 5:
            return f"{pad}{write(ty, element(block), f'h * {rnd.randrange(3, 30)}')}\n"
        if shape == 5:
            return f"{pad}for (int i{k} = 0; i{k} < {n}; i{k}++) h = h * 5 + {read(ty, f'{name}[i{k}]')};\n"
        if shape == 6:  # a pointer that steps
            return f"{pad}for ({ty} *q{k} = {name} + {n}; q{k} != {name};) {{ q{k}--; h += {read(ty, f'(*q{k})')} * 3; }}\n"
        if shape == 7 and same:
            other, _, m = rnd.choice(same)
            size = f"{min(n, m)} * sizeof({ty})"
            return f"{pad}{rnd.choice([f'memcpy({name}, {other}, {size})', f'*{name} = *{other}'])};\n"
        if shape == 8 and same:  # one of two blocks
            other, _, m = rnd.choice(same)
            place = f"q{k}[{rnd.randrange(min(n, m))}]"
            return (f"{pad}{ty} *q{k} = h & {1 << rnd.randrange(3)} ? {name} : {other};\n"
                    f"{pad}h ^= {read(ty, place)};\n{pad}{write(ty, place, 'h')}\n")
        if shape == 9 and same:
            other, _, m = rnd.choice(same)
            if n == m:
                return f"{pad}if (h % 3) {{ {ty} *t{k} = {name}; {name} = {other}; {other} = t{k}; }}\n"
            return f"{pad}h += {name} == {other};\n"
        if shape == 10 and rnd.randrange(3) == 0 and ty not in ("R",):  # the address leaves
            return f"{pad}{rnd.choice([f'h ^= opaque({name}, {n});', f'kept = {name};'])}\n"
        if shape == 11:
            leave = "".join(f"free({b[0]}); " for b in own if rnd.randrange(8))
            return f"{pad}if (h % {rnd.randrange(5, 9)} == 1) {{ {leave}return h; }}\n"
        if depth and shape == 12:
            return (f"{pad}for (int i{k} = 0; i{k} < {rnd.choice(['2', '3', '(int)(h % 4)'])}; i{k}++) {{\n"
                    f"{scope(own, depth - 1, inner)}{pad}}}\n")
        if depth and shape == 13:
            return (f"{pad}if (h & {1 << rnd.randrange(4)}) {{\n{scope(own, depth - 1, inner)}{pad}}}"
                    f" else {{\n{scope(own, 0, inner)}{pad}}}\n")
        if shape == 14:  # a block that the next iteration reads
            return (f"{pad}{{ {ty} *last = 0;\n{pad}  for (int i{k} = 0; i{k} < 3; i{k}++) {{\n"
                    f"{inner}{ty} *next = calloc(2, sizeof({ty}));\n{inner}{write(ty, 'next[1]', f'h + i{k}')}\n"
                    f"{inner}if (last) {{ h += {read(ty, 'last[1]')}; free(last); }}\n{inner}last = next;\n"
                    f"{pad}  }}\n{pad}  free(last); }}\n")
        return f"{pad}h += {name} != 0;\n"

    def scope(own, depth, pad):
        """Statements, with blocks of their own that they free."""
        text, mine = "", []
        for _ in range(rnd.choice([0, 1, 1, 2]) if own else rnd.choice([1, 2, 3])):
            ty = rnd.choice([*types, *(b[1] for b in own)])
            made, block = allocate(ty, rnd.choice([1, 2, 3, 4, 5, 8, 16, 70]), pad)
            text, mine = text + made, [*mine, block]
        inside = [*own, *mine]
        text += "".join(statement(inside, depth, pad) for _ in range(rnd.randrange(2, 7)))
        frees = [f"free({b[0]});" for b in mine]
        rnd.shuffle(frees)
        return text + "".join(f"{pad}{f}\n" for f in frees)

    src = BLOCKS
    for k in range(4):
        src += f"static U f{k}(U h) {{\n{scope([], 2, '    ')}    return h;\n}}\n"
    src += "int main(void) {\n    for (U h = 1; h < 3000; h = h * 3 + 1) {\n"
    src += "".join(f'        printf("f{k}(%llu) = %llu\\n", h, f{k}(h));\n' for k in range(4))
    return Case({"main.c": src + "    }\n    return kept == &kept;\n}\n"}, ["-O1"] + SANITIZE)


# --- copies ------------------------------------------------------------------


COPIES = """#include <stddef.h>
#include <stdio.h>
#include <string.h>
typedef unsigned long long U;
typedef long long S;
typedef struct {
"""


def gen_copies(rnd):
    """Structures that are copied while they have no value, or a part of one. A model of the program
    knows which members have a value on each path, and what a block prints at its end has one on all
    of them. `x` and the counters decide the paths and the subscripts."""
    kinds, lengths = ["unsigned char", "short", "int", "S", "U", "double"], [0, 0, 0, 2, 3, 8, 40, 300]
    members = [(f"m{i}", rnd.choice(kinds), rnd.choice(lengths)) for i in range(rnd.randrange(1, 7))]
    everything = {(m, i) for m, _, n in members for i in range(n or 1)}
    serial, functions = itertools.count(), []

    def number(counters):
        return rnd.choice(["x", "x", *counters, *counters])

    def condition(counters):
        n = number(counters)
        return rnd.choice([f"{n} & {1 << rnd.randrange(3)}", f"{n} % 3 == {rnd.randrange(3)}", f"{n} > {rnd.randrange(4)}"])

    def block(objects, depth, counters=()):
        """Its own objects, its statements, and the places with a value at the end of each execution."""
        mine = [f"o{next(serial)}" for _ in range(rnd.choice([0, 1, 2]) if objects else rnd.choice([2, 3]))]
        names = [*objects, *mine]
        return mine, [statement(names, depth, counters) for _ in range(rnd.randrange(3, 8))], {}

    def statement(names, depth, counters):
        shape, a, b = rnd.randrange(24), rnd.choice(names), rnd.choice(names)
        if shape < 8:
            name, _, n = rnd.choice(members)
            return "write", a, name, n and rnd.choice([str(rnd.randrange(n)), f"({number(counters)} + {rnd.randrange(9)}) % {n}"])
        if shape == 8:
            return "head", a, b, rnd.randrange(len(members))
        if shape == 9:
            return "swap", a, b
        if shape == 10:
            return "pick", a, condition(counters), b, rnd.choice(names)
        if shape == 11:
            return "zero", a
        if shape < 14 and functions:
            return "call", a, rnd.choice(functions), b, f"({number(counters)} + {rnd.randrange(5)})"
        if depth and shape < 17:
            i = f"i{next(serial)}"
            return "for", i, rnd.choice(["2", "3", f"{number(counters)} % 4"]), block(names, depth - 1, (*counters, i))
        if depth and shape < 20:
            return "if", condition(counters), block(names, depth - 1, counters), block(names, 0, counters)
        forms = ["{0} = {1};", "*at(&{0}) = *at(&{1});", "memcpy(&{0}, &{1}, sizeof(T));"]
        return "copy", a, b, rnd.choice(forms[:2] if a == b else forms)

    def run(body, held, env):
        """Follows an execution of a block. `held` has the places with a value of each object."""
        held = {**held, **{name: set() for name in body[0]}}

        def assign(name, places):
            places = set(places)
            held[name].clear()
            held[name].update(places)

        def value(text):
            return eval(str(text), {}, env)

        for kind, a, *s in body[1]:
            if kind == "write":
                held[a].add((s[0], value(s[1])))
            elif kind == "copy":
                assign(a, held[s[0]])
            elif kind == "head":
                first = [m for m, _, _ in members[:s[1]]]
                assign(a, {p for p in held[a] if p[0] not in first} | {p for p in held[s[0]] if p[0] in first})
            elif kind == "swap":
                other = set(held[s[0]])
                assign(s[0], held[a])
                assign(a, other)
            elif kind == "pick":
                assign(a, held[s[1] if value(s[0]) else s[2]])
            elif kind == "zero":
                assign(a, everything)
            elif kind == "call":
                inside = {"p": set(held[s[1]]), "r": set()}
                run(s[0]["body"], inside, {"x": value(s[2])})
                assign(a, inside["r"])
            elif kind == "for":
                for i in range(value(s[0])):
                    run(s[1], held, {**env, a: i})
            else:
                run(s[0] if value(a) else s[1], held, env)
        for name, places in held.items():
            body[2][name] = places & body[2].get(name, everything)

    def text(body, pad):
        inner = pad + "    "
        out = "".join(f"{pad}T {o};\n{pad}(void)&{o};\n" for o in body[0])
        for kind, a, *s in body[1]:
            if kind == "write":
                k, ty = rnd.randrange(3, 99), next(ty for m, ty, _ in members if m == s[0])
                number = f"(h * {k} + {k})" if ty != "double" else f"((h ^ {k}) & 1023)"
                out += f"{pad}{a}.{s[0]}{f'[{s[1]}]' if s[1] else ''} = ({ty}){number};\n"
            elif kind == "copy":
                out += f"{pad}{s[1].format(a, s[0])}\n"
            elif kind == "head":
                out += f"{pad}memmove(&{a}, &{s[0]}, offsetof(T, {members[s[1]][0]}));\n"
            elif kind == "swap":
                out += f"{pad}swap(&{a}, &{s[0]});\n"
            elif kind == "pick":
                out += f"{pad}{a} = {s[0]} ? {s[1]} : {s[2]};\n"
            elif kind == "zero":
                out += f"{pad}memset(&{a}, 0, sizeof(T));\n"
            elif kind == "call":
                out += f"{pad}{a} = {s[0]['name']}({s[1]}, {s[2]});\n"
            elif kind == "for":
                out += f"{pad}for (U {a} = 0; {a} < {s[0]}; {a}++) {{\n{text(s[1], inner)}{pad}}}\n"
            else:
                out += f"{pad}if ({a}) {{\n{text(s[0], inner)}{pad}}} else {{\n{text(s[1], inner)}{pad}}}\n"
        for name, places in body[2].items():
            for m, i in rnd.sample(sorted(places), min(len(places), rnd.randrange(4))):
                _, ty, n = next(member for member in members if member[0] == m)
                read = f"{'(S)' if ty == 'double' else ''}{name}.{m}{f'[{i}]' if n else ''}"
                out += f"{pad}h = h * 31 + (U){read};\n"
        return out

    for k in range(rnd.randrange(3)):
        functions.append({"name": f"f{k}", "body": block(["p", "r"], rnd.randrange(2))})
    tests, inputs = [block([], 2) for _ in range(3)], [0, 1, 2, 3, 5, 6, 7, 9, 12, 14, 27, 250]
    for x, body in itertools.product(inputs, tests):
        run(body, {}, {"x": x})
    src = COPIES + "".join(f"    {ty} {m}{f'[{n}]' if n else ''};\n" for m, ty, n in members)
    src += "} T;\nstatic U h = 1;\nstatic inline T *at(T *p) { return p; }\n"
    src += "static inline void swap(T *a, T *b) { T t = *a; *a = *b; *b = t; }\n"
    for f in functions:
        where = rnd.choice(["static", "static", "static __attribute__((noinline))"])
        src += f"{where} T {f['name']}(T p, U x) {{\n    T r;\n    (void)&r;\n{text(f['body'], '    ')}    return r;\n}}\n"
    for k, body in enumerate(tests):
        src += f"static void test{k}(U x) {{\n{text(body, '    ')}}}\n"
    src += f"int main(void) {{\n    static volatile U inputs[] = {{ {', '.join(map(str, inputs))} }};\n"
    src += f"    for (int i = 0; i < {len(inputs)}; i++) {{\n"
    src += "".join(f'        test{k}(inputs[i]);\n        printf("%d %llu\\n", i, h);\n' for k in range(len(tests)))
    return Case({"main.c": src + "    }\n    return 0;\n}\n"})


# --- arms --------------------------------------------------------------------


ARMS = """#include <stdio.h>
typedef unsigned long long U;
static U steps;
__attribute__((noinline)) static void look(void *p) { steps += *(unsigned char *)p; }
"""


def gen_filled(rnd):
    n = rnd.choice([2, 3, 4, 6, 9, 17])
    elem = rnd.choice(["int", "long long", "short", "char", "double", "float"])
    names = itertools.count()

    def bit():
        return rnd.choice([1, 2, 4])

    # An expression, and the mask of the elements of it that have a value.
    def expr(objects, depth=0):
        v, w = rnd.choice(objects), rnd.choice(objects)
        c = rnd.randrange(9 if depth < 2 else 4)
        if c <= 1:
            return v, f"m{v}"
        if c == 2:
            return f"make(x + {rnd.randrange(9)})", "ALL"
        if c == 3:
            i = f"(x + {rnd.randrange(4)}) & 3"
            return f"tab[{i}]", f"mtab[{i}]"
        if c == 4:
            return f"*pick(&{v}, &{w}, x)", f"(x & 1 ? m{v} : m{w})"
        if c == 5:
            b = bit()
            return f"(x & {b} ? {v} : {w})", f"(x & {b} ? m{v} : m{w})"
        if c == 6:
            return rnd.choice([(f"swap((struct P){{ {v}, {w} }}).u", f"m{w}"), (f"swap((struct P){{ {v}, {w} }}).v", f"m{v}")])
        inner, mask = expr(objects, depth + 1)
        return (f"same({inner}, x)" if c == 7 else f"nested({inner}, {rnd.randrange(5)})"), mask

    def stmts(ind, objects, depth, count):
        return "".join(stmt(ind, objects, depth) for _ in range(count))

    def stmt(ind, objects, depth=0):
        v, w = rnd.sample(objects, 2)
        i = rnd.randrange(n)
        inner = ind + "    "
        c = rnd.randrange(18 if depth < 3 else 10)
        if c <= 1:
            return f"{ind}{v} = {w};\n{ind}m{v} = m{w};\n"
        if c <= 3:
            value, mask = expr(objects)
            return f"{ind}{v} = {value};\n{ind}m{v} = {mask};\n"
        if c == 4:
            return f"{ind}{v}.a[{i}] = ({elem})(x + {rnd.randrange(50)});\n{ind}m{v} |= {1 << i};\n"
        if c == 5:
            return f"{ind}if (m{v} & {1 << i}) {v}.a[{i}] += 3;\n"
        if c == 6:
            return f'{ind}show("{v}", &{v}, m{v});\n'
        if c == 7:
            return f"{ind}memcpy(&{v}, &{w}, sizeof {v});\n{ind}m{v} = m{w};\n"
        if c == 8:
            return f"{ind}m{v} |= fill(&{v}, x + {rnd.randrange(9)});\n"
        if c == 9:
            i = f"(x + {rnd.randrange(4)}) & 3"
            value, mask = expr(objects)
            return f"{ind}tab[{i}] = {value};\n{ind}mtab[{i}] = {mask};\n"
        if c <= 12:
            t = f"t{next(names)}"
            more = objects + [t, t]
            body = f"{inner}struct S {t};\n{inner}unsigned m{t} = 0;\n" + stmts(inner, more, depth + 1, rnd.randint(1, 4))
            return f"{ind}{{\n{body}{inner}{v} = {t};\n{inner}m{v} = m{t};\n{ind}}}\n"
        if c == 13:
            return f"{ind}held = &{v};\n{stmt(ind, objects, depth + 1)}{ind}if (held) m{v} |= touch(x);\n{ind}held = 0;\n"
        if c <= 15:
            other = f" else {{\n{stmts(inner, objects, depth + 1, 1)}{ind}}}\n" if rnd.random() < 0.5 else "\n"
            return f"{ind}if (x & {bit()}) {{\n{stmts(inner, objects, depth + 1, 2)}{ind}}}{other}"
        t = f"i{next(names)}"
        leave = f"{inner}if (({t} + x) & {bit()}) {rnd.choice(['continue', 'break'])};\n" if rnd.random() < 0.5 else ""
        body = stmts(inner, objects, depth + 1, 1) + leave + stmts(inner, objects, depth + 1, 2)
        return f"{ind}for (int {t} = 0; {t} < {rnd.randrange(1, 5)}; {t}++) {{\n{body}{ind}}}\n"

    noinline = "__attribute__((noinline)) static"
    src = f"#include <stdio.h>\n#include <string.h>\n#define ALL {(1 << n) - 1}u\n"
    src += f"struct S {{ {elem} a[{n}]; }};\nstruct P {{ struct S u; struct S v; }};\n"
    src += "static struct S g, tab[4], *held;\nstatic unsigned mg, mtab[4], returned, sum = 17;\n"
    src += f"{noinline} void show(const char *name, const struct S *s, unsigned mask) {{\n    unsigned h = mask;\n"
    src += f"    for (int i = 0; i < {n}; i++) if (mask >> i & 1) h = h * 31 + (unsigned)(int)s->a[i];\n"
    src += '    sum = sum * 33 + h;\n    printf("%s %x %u\\n", name, mask, h);\n}\n'
    src += f"{noinline} struct S make(int x) {{\n    struct S s;\n    for (int i = 0; i < {n}; i++) s.a[i] = ({elem})(x * (i + 1) % 100);\n    return s;\n}}\n"
    src += f"{noinline} unsigned fill(struct S *s, int x) {{ s->a[x % {n}] = ({elem})x; return 1u << x % {n}; }}\n"
    src += f"{noinline} unsigned touch(int x) {{ return fill(held, x + 1); }}\n"
    src += f"{noinline} struct S *pick(struct S *p, struct S *q, int x) {{ return x & 1 ? p : q; }}\n"
    src += "static struct S same(struct S s, int x) { struct S t = s; if (x & 2) return t; return s; }\n"
    src += "static struct P swap(struct P p) { struct P q; q.u = p.v; q.v = p.u; return q; }\n"
    src += "static struct S nested(struct S s, int n) { if (n <= 0) return s; return nested(s, n - 1); }\n"
    for f in range(3):
        src += f"{noinline} struct S f{f}(struct S a, unsigned ma, int x) {{\n    struct S b, c = a, d;\n    unsigned mb = 0, mc = ma, md = 0;\n"
        src += stmts("    ", ["a", "b", "c", "d", "g"], 0, rnd.randint(5, 12))
        last = rnd.choice("abcd")
        src += "".join(f'    show("{v}", &{v}, m{v});\n' for v in "bd") + f"    returned = m{last};\n    return {last};\n}}\n"
    src += "int main(void) {\n    g = make(3);\n    mg = ALL;\n    for (int i = 0; i < 4; i++) {\n        tab[i] = make(i + 5);\n        mtab[i] = ALL;\n    }\n"
    src += "    for (int x = 0; x < 8; x++) {\n        struct S s = make(x + 1);\n        unsigned ms = ALL;\n"
    src += "".join(f'        s = f{f}(s, ms, x);\n        ms = returned;\n        show("f{f}", &s, ms);\n' for f in range(3))
    src += '    }\n    for (int i = 0; i < 4; i++) show("tab", &tab[i], mtab[i]);\n    show("g", &g, mg);\n'
    return Case({"main.c": src + '    printf("%u\\n", sum);\n    return 0;\n}\n'}, ["-O1"] + SANITIZE)


def gen_arms(rnd):
    integers = ["signed char", "unsigned char", "short", "unsigned short", "int", "unsigned", "long long", "U", "_Bool"]
    floats = ["float", "double"]
    types = [rnd.choice(integers if rnd.random() < 0.75 else floats) for _ in range(rnd.randrange(4, 8))]

    def leaf(ty):
        value = rnd.choice(["x", "x + d", f"x * {rnd.randrange(2, 200)}", str(rnd.randrange(300)), f"(U)d << {rnd.randrange(3, 40)}"])
        return f"({ty})(({value}) & 1023)" if ty in floats else f"({ty})({value})"

    def call(ty):
        """A call of a function that the type can take the result of; `d` ends the recursion."""
        callees = [k for k, other in enumerate(types) if ty in floats or other in integers]
        alike = [k for k in callees if types[k] == ty]
        k = rnd.choice(alike if alike and rnd.random() < 0.7 else callees or [None])
        if k is None:
            return leaf(ty)
        return f"f{k}(d - {rnd.randrange(1, 4)}, {rnd.choice(['x', 'x + 1', 'x ^ d', f'x * {rnd.randrange(3, 9)}'])})"

    def result(ty):
        shape = rnd.randrange(8)
        if shape == 0:
            return leaf(ty)
        if shape == 1:
            sum_ = f"{leaf(ty)} + {call(ty)}" if ty in floats else f"(U){leaf(ty)} {rnd.choice('+^|')} (U){call(ty)}"
            return f"({ty})({sum_})"
        return call(ty)

    def body(ty):
        test = lambda: rnd.choice(["d & 1", "d & 2", "x & 1", "x % 3 == 1", "d > 4", "x > 100"])
        text = f"    if (d <= 0) return {leaf(ty)};\n"
        extra = rnd.randrange(6)
        if extra == 0:
            text += "    U kept = x;\n    look(&kept);\n    x += kept & 3;\n"
        elif extra == 1:
            text += f"    U got = (U){call(rnd.choice(integers))};\n    steps += got;\n"
        shape = rnd.randrange(4)
        if shape == 0:
            return text + f"    return {test()} ? {result(ty)} : {test()} ? {result(ty)} : {result(ty)};\n"
        if shape == 1:
            behind = rnd.choice(["", "", " steps++;"])
            return text + (f"    {ty} r = {leaf(ty)};\n    if ({test()}) {{ r = {result(ty)};{behind} }}\n"
                           f"    else if ({test()}) r = {result(ty)};\n    return r;\n")
        if shape == 2:
            arms = "".join(f"    case {k}: r = {result(ty)}; break;\n" for k in range(rnd.randrange(2, 5)))
            return text + f"    {ty} r = {leaf(ty)};\n    switch (d % 5) {{\n{arms}    }}\n    return r;\n"
        return text + f"    for (int i = 0; i < (d & 3); i++) x += (U)i;\n    return {test()} ? {result(ty)} : {result(ty)};\n"

    heads = [f"static {rnd.choice(['', '__attribute__((noinline)) '])}{ty} f{k}(int d, U x)" for k, ty in enumerate(types)]
    src = ARMS + "".join(f"{h};\n" for h in heads)
    src += "".join(f"{h} {{\n{body(ty)}}}\n" for h, ty in zip(heads, types))
    src += "int main(void) {\n    static volatile U inputs[] = { 0, 1, 7, 100, 4000000000, 1234567890123 };\n"
    src += "    for (int i = 0; i < 6; i++) for (int d = 0; d < 11; d++) {\n"
    for k, ty in enumerate(types):
        shown = '"%.9g ", (double)' if ty in floats else '"%lld ", (long long)'
        src += f"        printf({shown}f{k}(d, inputs[i]));\n"
    return Case({"main.c": src + '        printf("%llu\\n", steps);\n    }\n    return 0;\n}\n'})


# --- repeats -----------------------------------------------------------------

REPEATS = """#include <setjmp.h>
#include <stdio.h>
typedef unsigned long long U;
static U state = 1, table[8] = { 3, 1, 4, 1, 5, 9, 2, 6 };
static volatile U seen = 2;
static const U fixed[16] = { 2, 7, 1, 8, 2, 8, 1, 8, 2, 8, 4, 5, 9, 0, 4, 5 };
static jmp_buf out;
"""


def gen_repeats(rnd):
    integers = ["signed char", "unsigned char", "short", "int", "unsigned", "long long", "U"]
    # Per function: its result, and the types of its two numbers. The first one ends a recursion.
    signatures = [(rnd.choice([*integers, "double"]), rnd.choice(["int", "long long", "short", "unsigned"]), rnd.choice(integers))
                  for _ in range(rnd.randrange(3, 7))]
    reads_pointer = [rnd.random() < 0.2 for _ in signatures]
    is_quiet = []

    def value(k, d, x):
        """The result of a call as a U."""
        return f"(U)(long long)f{k}({d}, {x}{', at' if reads_pointer[k] else ''})"

    def special(k):
        """What makes a call more than its value, or only looks as if it did."""
        test = lambda: rnd.choice(["x & 1", "d & 1", "(x & 7) == 3", "d == 2"])
        effects = [f"if ({test()}) state += x;", f"if ({test()}) seen = x;", f'if ({test()}) printf("p{k} ");',
                   f"if ({test()} && (x & 48) == 32) {{ table[0] = {k}; longjmp(out, 1); }}", f"if ({test()}) r ^= seen;"]
        others = [f"if ({test()}) r += state;", f"if ({test()}) r += table[x & 7];", f"r += fixed[(x + {k}) & 15];",
                  "{ U own[4] = { x, d }; own[x & 3] += 5; r += own[(x + 1) & 3]; }", "for (U i = 0; i < (x & 3); i++) r = r * 3 + i;",
                  f"r += x / (d | {rnd.choice([1, 3, 9])});", "r += *at;" if reads_pointer[k] else "r += 9;"]
        is_plain = rnd.random() < 0.5
        taken = [] if is_plain else rnd.sample(others, rnd.choice([0, 1, 1, 2]))
        is_quiet.append(is_plain or rnd.random() < 0.6)
        if not is_quiet[k]:
            taken.insert(rnd.randrange(len(taken) + 1), rnd.choice(effects))
        return "".join(f"    {text}\n" for text in taken)

    def body(k):
        text = f"    U r = {rnd.randrange(9)};\n" + special(k)
        steps = rnd.choices([(1, 0), (2, 0), (1, 1), (2, 1), (3, 0), (1, -1)], [4, 4, 2, 2, 1, 1], k=rnd.choice([1, 2, 2, 2, 2, 3]))
        kept = lambda x: x if rnd.random() < 0.85 else f"({rnd.choice(['unsigned char', 'signed char', 'short', 'unsigned'])})({x})"
        calls = [value(k, f"d - {by}", kept(f"x + {add}" if add else "x")) for by, add in steps]
        callees = [j for j in range(k) if reads_pointer[k] or not reads_pointer[j]]
        if callees and rnd.random() < 0.4:
            other = rnd.choice(callees)
            is_quiet[k] &= is_quiet[other]
            calls.insert(rnd.randrange(len(calls) + 1), value(other, rnd.randrange(3), rnd.choice(["x", "x + d"])))
        # The order of the operands of `+` is open, so calls that do more have a statement each.
        if not is_quiet[k] or rnd.random() < 0.3:
            made = "".join(f"U t{i} = {call}; " for i, call in enumerate(calls))
            calls = [f"t{i}" for i in range(len(calls))]
        else:
            made = ""
        sum_ = "r"
        for call in calls:
            sum_ += f" {rnd.choice('++^-')} {rnd.choice(['', '', '3 * '])}{call}"
        last, end = rnd.randrange(3), rnd.choice(["r + x", "r + d", "r", "r + 1"])
        shape = rnd.randrange(4 if not made else 2)
        if shape == 0:
            text += f"    if ((int)d <= {last}) return {end};\n    {made}return {sum_};\n"
        elif shape == 1:
            text += f"    if ((int)d > {last}) {{ {made}r = {sum_}; }}\n    return r;\n"
        elif shape == 2:
            text += f"    return (int)d <= {last} ? {end} : {sum_};\n"
        else:
            text += f"    if ((int)d <= {last}) return {end};\n    if (d % 2) return {sum_};\n    return r + {calls[0]} * {rnd.randrange(2, 6)};\n"
        if signatures[k][0] == "double":
            text = re.sub(r"return ([^;]*);", lambda m: f"return (double)(({m[1]}) & 0xfffffff);", text)
        return text

    def user(j):
        """Calls that are equal or nearly, on ways that lead from one to the other or do not."""
        k = rnd.randrange(len(signatures))
        call = lambda: value(k, *rnd.choice([("d", "x")] * 4 + [("d + 0", "x"), ("d", "x + 1"), ("d - 1", "x"), ("d", "x + 256"), ("d", "x + 4294967296")]))
        between = lambda: rnd.choice(["", "", "", "state++; ", "table[x & 7] ^= 5; ", "at_[0]++; ", "seen = r; "])
        lines = [f"r += {value(k, 'd', 'x')};"]
        for _ in range(rnd.randrange(1, 4)):
            what = f"{between()}r = r * 5 + {call()};"
            lines.append(rnd.choice([what, f"if (x & {rnd.randrange(1, 8)}) {{ {what} }}", f"for (int i = 0; i < {rnd.randrange(1, 4)}; i++) {{ {what} }}",
                                     f"if (x % 3) {{ {what} }} else {{ {between()}r ^= {call()}; }}"]))
        if rnd.random() < 0.3:
            lines[0] = f"if (x & 2) {lines[0]}"
        return (f"__attribute__((noinline)) U u{j}(int d, U x) {{\n    U r = 0, at_[1] = {{ x * 3 }};\n    const U *at = at_;\n    (void)at;\n"
                + "".join(f"    {line}\n" for line in lines) + "    return r + state;\n}\n")

    heads = [f"static {rnd.choice(['', '', '__attribute__((noinline)) '])}{result} f{k}({first} d, {second} x{', const U *at' if reads_pointer[k] else ''})"
             for k, (result, first, second) in enumerate(signatures)]
    src = REPEATS + "".join(f"{head};\n" for head in heads) + "".join(f"{head} {{\n{body(k)}}}\n" for k, head in enumerate(heads))
    users = range(rnd.randrange(2, 5))
    src += "".join(user(j) for j in users)
    src += "int main(void) {\n    static volatile U inputs[] = { 0, 1, 2, 3, 35, 100, 200, 4294967295, 1234567890123 };\n"
    src += "    for (volatile int i = 0; i < 9; i++) for (volatile int d = 0; d < 9; d++) {\n"
    src += '        if (setjmp(out)) { printf("left by %llu, %llu\\n", table[0], state); continue; }\n'
    src += "".join(f'        printf("%llu ", u{j}(d, inputs[i]));\n' for j in users)
    return Case({"main.c": src + '        printf("%llu\\n", state);\n    }\n    return 0;\n}\n'})


# --- positions ---------------------------------------------------------------

POSITIONS = """#include <setjmp.h>
#include <stdio.h>
#include <string.h>
typedef unsigned long long U;
static jmp_buf out;
static U left;
__attribute__((noinline, noreturn)) static void leave(U with) { left = left * 5 + with; longjmp(out, 1); }
"""


def gen_positions(rnd):
    n = rnd.choice([1, 2, 3, 3, 4, 5, 8])
    elem = rnd.choice(["U", "U", "int", "unsigned short", "unsigned char", "long long"])
    kind = rnd.choice(["U", "U", "unsigned", "unsigned char", "unsigned short"])
    ahead = rnd.random() < 0.3
    fields = [f"{elem} at[{n}];", f"{kind} start;", f"{kind} end;"]
    walk = "typedef struct { " + " ".join(fields[1:] + fields[:1] if ahead else fields) + " } W;\n"
    walk += f"static inline int next(W *w, U *x) {{ if (w->start == w->end) return 0; *x = (U)w->at[w->start++]; return 1; }}\n"
    walk += f"static inline int last(W *w, U *x) {{ if (w->start == w->end) return 0; *x = (U)w->at[--w->end]; return 1; }}\n"
    # The bytes of an object, where padding has none of its own.
    walk += "static inline U bytes(const W *w, U k) { return ((const unsigned char *)w)[k % sizeof *w]; }\n"
    serial = itertools.count()

    def value(names, depth=0):
        c = rnd.randrange(6 if depth < 2 else 3)
        if c <= 1:
            return rnd.choice(names)
        if c == 2:
            return f"{rnd.randrange(6)}ull"
        return f"({value(names, depth + 1)} {rnd.choice('+^*-')} {value(names, depth + 1)})"

    def test(names):
        a = rnd.choice(names)
        return rnd.choice([f"{a} == {rnd.randrange(3)}", f"{a} % 3 == {rnd.randrange(3)}", f"{value(names)} % 4 == 1", f"{a} == 0 && {rnd.choice(names)} == 0"])

    def block(names, walks, pad, depth, in_loop):
        return "".join(statement(names, walks, pad, depth, in_loop) for _ in range(rnd.randrange(1, 4)))

    def statement(names, walks, pad, depth, in_loop):
        k, inner = next(serial), pad + "    "
        c = rnd.randrange(16 if depth else 9)
        if c <= 1 or c in (4, 5, 6, 7) and not walks:
            return f"{pad}h = h * 31 + {value(names)};\n"
        if c == 2 and in_loop:
            return f"{pad}if ({test(names)}) {rnd.choice(['continue', 'continue', 'break'])};\n"
        if c <= 3:
            return f"{pad}if ({value(names)} % {rnd.choice([5, 11, 23])} == 3) leave({rnd.choice([value(names), 'h', '1'])});\n"
        w = rnd.choice(walks) if walks else ""
        if c == 4:
            return f"{pad}h ^= (U){w}.at[{value(names)} % {n}];\n"
        if c == 5:
            return f"{pad}h = h * 7 + bytes(&{w}, {value(names)});\n"
        if c == 6:
            return rnd.choice([f"{pad}h += (U){w}.start * 3 + (U){w}.end;\n", f"{pad}if ({w}.start != {w}.end) {w}.end = (({kind}){w}.end - 1);\n",
                               f"{pad}{w}.start = {w}.end;\n"])
        if c == 7:
            return rnd.choice([f"{pad}{w}.at[{value(names)} % {n}] = ({elem}){value(names)};\n", f"{pad}{w}.at[{rnd.randrange(n)}] = ({elem}){value(names)};\n",
                               f"{pad}{{ {elem} t; memcpy(&t, (char *)&{w} + offsetof(W, at) + {value(names)} % {n} * sizeof t, sizeof t); h ^= (U)t; }}\n"])
        if c == 8:
            return f"{pad}h += {value(names)} / ({rnd.choice(names)} % 7 + 1);\n"
        if c <= 12:
            items = ", ".join(f"({elem}){value(names)}" for _ in range(n))
            order = f"0, {n}"
            init = f"{{ {order}, {{ {items} }} }}" if ahead else f"{{ {{ {items} }}, {order} }}"
            body = block([*names, f"x{k}"], [*walks, f"w{k}"], inner + "    ", depth - 1, True)
            step = rnd.choice(["next", "next", "next", "last"])
            return (f"{pad}{{\n{inner}W w{k};\n{inner}memset(&w{k}, 0, sizeof w{k});\n{inner}w{k} = (W){init};\n{inner}U x{k};\n"
                    f"{inner}while ({step}(&w{k}, &x{k})) {{\n{body}{inner}}}\n{inner}h = h * 3 + (U)w{k}.start;\n{pad}}}\n")
        loop = rnd.choice([f"for (U i{k} = 0; i{k} < {rnd.randrange(1, 5)}; i{k}++)", f"for (U i{k} = {rnd.randrange(1, 5)}; i{k} != 0; i{k}--)",
                           f"for (U i{k} = {rnd.choice(names)} % 3; i{k} < 4; i{k}++)"])
        return f"{pad}{loop} {{\n{block([*names, f'i{k}'], walks, inner, depth - 1, True)}{pad}}}\n"

    src = POSITIONS.replace("#include <stdio.h>\n", "#include <stddef.h>\n#include <stdio.h>\n") + walk
    count = rnd.randrange(3, 6)
    for k in range(count):
        body = "".join(statement(["a", "b"], [], "    ", 3, False) for _ in range(3))
        src += f"__attribute__((noinline)) static U f{k}(U a, U b, U h) {{\n{body}    return h;\n}}\n"
    src += "int main(void) {\n    static volatile U ns[] = { 0, 1, 2, 3, 7, 100 };\n    for (volatile int i = 0; i < 36; i++) {\n        U a = ns[i % 6], b = ns[i / 6];\n"
    for k in range(count):
        src += f'        if (setjmp(out) == 0) printf("%llu ", f{k}(a, b, {k})); else printf("left ");\n'.replace("a, b", "ns[i % 6], ns[i / 6]")
    return Case({"main.c": src.replace("        U a = ns[i % 6], b = ns[i / 6];\n", "") + '        printf("%llu\\n", left);\n    }\n    return 0;\n}\n'}, ["-O1"] + SANITIZE)


# --- truths ------------------------------------------------------------------

TRUTHS = """#include <math.h>
#include <stdio.h>
typedef unsigned long long U;
#define N 24
"""
TRUTH_VALUES = {
    "int": ["0", "1", "-1", "7", "-2147483647 - 1", "2147483647", "5", "-9"],
    "unsigned": ["0", "1", "0xffffffffu", "7", "0x80000000u", "0x7fffffffu", "5", "9"],
    "long long": ["0", "1", "-1", "7", "0x7fffffffffffffffll", "-0x7fffffffffffffffll - 1", "0x80000000ll", "-9"],
    "U": ["0", "1", "~0ull", "7", "1ull << 63", "0xffffffffull", "5", "9"],
    "short": ["0", "1", "-1", "7", "32767", "-32768", "5", "-9"],
    "unsigned char": ["0", "1", "255", "7", "128", "127", "5", "9"],
    "double": ["0.0", "-0.0", "NAN", "7.5", "INFINITY", "-INFINITY", "5", "-9"],
    "float": ["0.0f", "-0.0f", "NAN", "7.5f", "INFINITY", "-INFINITY", "5", "-9"],
}


def gen_truths(rnd):
    src, calls = TRUTHS, ""
    for t, values in TRUTH_VALUES.items():
        src += f"static const {t} of_{t.replace(' ', '_')}[N] = {{ {', '.join(rnd.choice(values) for _ in range(24))} }};\n"
    for k in range(rnd.randrange(3, 6)):
        t = rnd.choice(list(TRUTH_VALUES))
        serial = itertools.count()
        truths, numbers = ["(v[i] < p)"], ["a", "b", "h", "n", "(U)i"]

        def truth():
            shape = rnd.randrange(9)
            if shape <= 3:
                return rnd.choice(truths)
            if shape == 8:
                return f"(int)({rnd.choice(numbers)} & {rnd.choice([1, 2, 4, 6])})"
            op = rnd.choice(["<", "<=", ">", ">=", "==", "!="])
            if shape <= 5:
                return f"(v[{rnd.choice(['i', 'i', '(i * 7 + 3) % N'])}] {op} {rnd.choice(['p', 'p', 'v[0]', 'q'])})"
            if shape == 6:
                return f"({rnd.choice(numbers)} {op} {rnd.choice([*numbers, '3'])})"
            return f"({rnd.choice(truths)} {rnd.choice(['&&', '||', '^', '&', '=='])} {rnd.choice(truths)})"

        def number():
            return rnd.choice([rnd.choice(numbers), f"{rnd.randrange(4)}ull", f"({truth()} ? {rnd.choice(numbers)} : {rnd.choice(numbers)})", f"({rnd.choice(numbers)} + {truth()})"])

        body = ""
        for _ in range(rnd.randrange(4, 10)):
            j, shape = next(serial), rnd.randrange(13)
            if shape <= 1:
                body += f"        int c{j} = {truth()};\n"
                truths.append(f"c{j}")
            elif shape == 2:
                body += f"        U x{j} = {truth()} ? {number()} : {number()};\n"
                numbers.append(f"x{j}")
            elif shape <= 4:
                body += f"        {rnd.choice(['n', 'h', 'a'])} += {truth()};\n"
            elif shape == 5:
                body += f"        n -= {truth()};\n"
            elif shape == 6:
                body += f"        U y{j}; if ({truth()}) {{ y{j} = {number()}; n += {truth()}; }} else {{ y{j} = {number()}; {rnd.choice(['', 'h++;', f'n += {truth()};'])} }}\n"
                numbers.append(f"y{j}")
            elif shape == 7:
                body += f"        out[{number()} % 4] = {rnd.choice([truth(), number()])};\n"
            elif shape == 8:
                body += f"        ({truth()} ? out : out + 4)[{number()} % 4] = (U)i + {number()};\n"
            elif shape == 9:
                body += f"        int d{j} = {truth()} ? {rnd.choice(['1 : 0', '0 : 1', '1 : ' + truth(), truth() + ' : 0'])};\n"
                truths.append(f"d{j}")
            elif shape == 10:
                body += f"        if ({truth()}) {rnd.choice(['continue', 'continue', 'break'])};\n"
            elif shape == 11:
                body += f"        h = h * 31 + ({truth()} + {truth()}) * {number()};\n"
            else:
                body += f"        h ^= {number()} + {number()};\n"
        name = f"of_{t.replace(' ', '_')}"
        src += (f"__attribute__((noinline)) static U f{k}(const {t} *v, {t} p, {t} q, U a, U b, U *out) {{\n    U n = 0, h = {k};\n"
                f"    for (int i = 0; i < N; i++) {{\n{body}        h = h * 3 + n;\n    }}\n    return h * 5 + n;\n}}\n")
        calls += (f"        for (int j = 0; j < 8; j++) {{\n            U out[8] = {{ 0 }}, r = f{k}({name}, {name}[j], {name}[j + 8], ns[i], ns[(i + j) % 6], out);\n"
                  f"            for (int m = 0; m < 8; m++) r = r * 7 + out[m];\n            printf(\"%llu \", r);\n        }}\n")
    src += f"int main(void) {{\n    static volatile U ns[] = {{ 0, 1, 2, 3, 7, ~0ull }};\n    for (int i = 0; i < 6; i++) {{\n{calls}        printf(\"\\n\");\n    }}\n    return 0;\n}}\n"
    return Case({"main.c": src}, ["-O1"] + SANITIZE)


# --- tables ------------------------------------------------------------------

TABLES = """#include <stdio.h>
#include <string.h>
typedef unsigned long long U;
struct pair { short key; long long value; const char *name; };
static const void *seen;
__attribute__((noinline)) static U total(const void *p, U size) { U h = 7; for (U i = 0; i < size; i++) h = h * 31 + ((const unsigned char *)p)[i]; return h; }
__attribute__((noinline)) static int is_other(const void *p, const void *q) { return p != q; }
static int apart(const void *outer, int n, U at) { const int t[3] = { 1, 2, 3 }; if (outer == (const void *)t) return 7; return n ? apart(t, n - 1, at) : t[at % 3]; }
struct row { int at[6]; };
__attribute__((noinline)) static void set(void *p, U at, int to) { ((unsigned char *)p)[at] = (unsigned char)to; }
"""


def gen_tables(rnd):
    src, calls = TABLES, ""
    for k in range(rnd.randrange(3, 6)):
        serial, tables = itertools.count(), []
        # Each table: its name, the type of an element, how many, whether it may be written.
        body = ""

        def declare(pad):
            nonlocal body
            j, t = next(serial), rnd.choice(["int", "int", "unsigned char", "short", "U", "double", "struct pair", "char", "struct row"])
            n, is_const = rnd.randrange(2, 20), rnd.random() < 0.6
            given = n if t == "struct pair" or rnd.random() < 0.7 else rnd.randrange(1, n + 1)
            if t == "struct row":
                body += f"{pad}{'const ' if is_const else ''}struct row t{j} = {row()};\n"
                tables.append((f"t{j}", t, 6, is_const))
                return
            if t == "char":
                items = '"' + "".join(rnd.choice("0123456789abcdef") for _ in range(n - 1)) + '"'
            elif t == "struct pair":
                items = "{ " + ", ".join(f'{{ {rnd.randrange(9)}, {rnd.randrange(99)}, "{rnd.choice("xyz") * rnd.randrange(1, 4)}" }}' for _ in range(given)) + " }"
            else:
                items = "{ " + ", ".join(str(rnd.randrange(100)) for _ in range(given)) + " }"
            body += f"{pad}{'const ' if is_const else ''}{t} t{j}[{n}] = {items};\n"
            tables.append((f"t{j}", t, n, is_const))

        def row():
            return "{ { " + ", ".join(str(rnd.randrange(100)) for _ in range(6)) + " } }"

        def at(n):
            return rnd.choice([f"(a + {rnd.randrange(9)}) % {n}", f"b % {n}", f"h % {n}", str(rnd.randrange(n)), f"i % {n}"])

        def read():
            name, t, n, _ = rnd.choice(tables)
            if t == "struct pair":
                return rnd.choice([f"(U){name}[{at(n)}].value", f"(U){name}[{at(n)}].key", f"(U){name}[{at(n)}].name[0]"])
            return f"(U){name}{'.at' if t == 'struct row' else ''}[{at(n)}]"

        def statement(pad, depth):
            nonlocal body
            name, t, n, is_const = rnd.choice(tables)
            j, shape = next(serial), rnd.randrange(16)
            plain = t not in ("struct pair", "struct row")
            start = f"{name}.at" if t == "struct row" else name
            if shape <= 4:
                body += f"{pad}h = h * 31 + {read()};\n"
            elif shape == 5 and plain:
                body += f"{pad}for (const {t} *p = {name}, *e = {name} + {rnd.randrange(1, n + 1)}; p != e; p++) {{ if ((U)*p == b) break; h = h * 3 + (U)*p; }}\n"
            elif shape == 6 and plain:
                body += f"{pad}{{ {t} c[{n}]; memcpy(c, {name}, sizeof c); {rnd.choice(['', f'c[{at(n)}] = 3;'])} h ^= (U)c[{at(n)}]; }}\n"
            elif shape == 7 and plain:
                same = [x for x in tables if x[1] == t]
                other = rnd.choice(same)
                body += f"{pad}{{ const {t} *q = {rnd.choice(['a', 'h', 'b'])} % 3 ? {name} : {other[0]}; h += (U)q[{at(min(n, other[2]))}]; }}\n"
            elif shape == 8 and plain:
                body += f"{pad}h = h * 5 + total({name}, sizeof {name});\n"
            elif shape == 9 and not is_const and plain:
                body += f"{pad}{rnd.choice([f'if (a % 3 == {rnd.randrange(3)}) ', ''])}{name}[{at(n)}] = {rnd.randrange(50)};\n"
            elif shape == 10 and not is_const and t in ("unsigned char", "char"):
                body += f"{pad}set({name}, {at(n)}, {rnd.randrange(1, 50)});\n"
            elif shape == 9 and not is_const and t == "struct row":
                body += f"{pad}{rnd.choice([f'if (a % 3 == {rnd.randrange(3)}) ', ''])}{name} = (struct row){row()};\n"
            elif shape == 10 and t == "struct row":
                body += f"{pad}{{ struct row c = {name}; {rnd.choice(['', f'c.at[{at(n)}] = 3;'])} h ^= (U)c.at[{at(n)}]; }}\n"
            elif shape == 9:
                body += f"{pad}h = h * 3 + (U)apart(0, {rnd.randrange(3)}, a);\n"
            elif shape == 11:
                body += f"{pad}h = h * 2 + (seen == (const void *){start});\n{pad}seen = {start};\n"
            elif shape == 12:
                body += f"{pad}h = h * 2 + is_other({start}, outer);\n"
            elif shape == 13:
                body += f"{pad}if (n) h += f{k}({start}, a + 1, b, n - 1);\n"
            elif depth and shape == 14:
                body += f"{pad}for (U i = 0; i < {rnd.randrange(2, 7)}; i++) {{\n"
                if rnd.random() < 0.5:
                    declare(pad + "    ")
                    inner = tables[-1]
                else:
                    inner = None
                for _ in range(rnd.randrange(1, 4)):
                    statement(pad + "    ", depth - 1)
                body += f"{pad}}}\n"
                if inner:
                    tables.remove(inner)
            else:
                body += f"{pad}h = h * 7 + {read()} + (a < {read()});\n"

        for _ in range(rnd.randrange(1, 4)):
            declare("    ")
        for _ in range(rnd.randrange(3, 9)):
            statement("    ", 2)
        src += f"__attribute__((noinline)) static U f{k}(const void *outer, U a, U b, int n) {{\n    U h = {k}, i = b;\n    if (outer == (const void *)&h) h++;\n{body}    return h + i;\n}}\n"
        calls += f'        printf("%llu ", f{k}(0, ns[i % 6], ns[i / 6], i % 3));\n        seen = 0;\n'
    src += f"int main(void) {{\n    static volatile U ns[] = {{ 0, 1, 2, 5, 48, 1000 }};\n    for (volatile int i = 0; i < 36; i++) {{\n{calls}        printf(\"\\n\");\n    }}\n    return 0;\n}}\n"
    return Case({"main.c": src}, ["-O1"] + SANITIZE)


# --- elements ----------------------------------------------------------------

ELEMENTS_HEAD = """#include <math.h>
#include <stdio.h>
#include <stdlib.h>
#include <string.h>
typedef unsigned long long U;
#if defined(__unix__) || defined(__APPLE__)
#include <sys/mman.h>
#endif
enum { PAGE = 65536 };
static U seed = 1, h = 14695981039346656037u;
static U next(void) { seed = seed * 6364136223846793005u + 1442695040888963407u; return seed >> 33; }
static void add(U x) { h = (h ^ x) * 1099511628211u; }
/* The last of two pages that programs may access, in front of one that they may not. */
static char *ending(void) {
#if defined(__unix__) || defined(__APPLE__)
    char *p = mmap(0, 4 * PAGE, PROT_READ | PROT_WRITE, MAP_PRIVATE | MAP_ANON, -1, 0);
    if (p != MAP_FAILED && !mprotect(p + 2 * PAGE, 2 * PAGE, PROT_NONE)) return p + 2 * PAGE;
#endif
    return (char *)malloc(2 * PAGE) + 2 * PAGE;
}
"""
ELEMENT_TYPES = ["signed char", "unsigned char", "short", "unsigned short", "int", "unsigned", "long long", "U",
                 "float", "double", "int", "unsigned", "float", "double", "long long"]
FLOATING = ("float", "double")
MOST_ELEMENTS = 70


def element_operand(rnd, ty, arrays, apart_from):
    """An operand of a comparison of numbers of `ty`, or a number to store. The array `apart_from` is a rare one."""
    same = [f"{a}[i]" for a, other in arrays if other == ty and (a != apart_from or rnd.random() < 0.1)]
    number = rnd.choice(ORDERED[ty] + ["3", "5"]) if ty in FLOATING else rnd.choice(["0", "1", "3", "7", "100"])
    k = "k" if ty == arrays[0][1] else f"({ty})k" if arrays[0][1] not in FLOATING else f"({ty})1"
    return rnd.choice([*same, *same, *same, k, f"({ty})({number})"])


def element_test(rnd, arrays):
    ty = rnd.choice([t for _, t in arrays])
    first = rnd.choice([a for a, other in arrays if other == ty])
    order = rnd.choice(["<", ">", "<", ">", "<=", ">=", "==", "!="])
    test = f"{first}[i] {order} {element_operand(rnd, ty, arrays, first)}"
    return f"!({test})" if rnd.random() < 0.15 else test


def element_body(rnd, arrays):
    """The body of a loop over `arrays`, and the variable that it changes, if any, with its type and start."""
    (a, ty), (b, other) = arrays[:2]
    shape = rnd.randrange(15)
    value = lambda: element_operand(rnd, ty, arrays, a)
    test = element_test(rnd, arrays)
    if shape < 4:
        text = f"if ({test}) {a}[i] = {value()};"
        extra = rnd.randrange(8)
        if extra == 0:
            text += f" else {a}[i] = {value()};"
        elif extra == 1:
            text = f"{a}[i] = {value()}; {text}"
        elif extra == 2:
            text += f" else {{ {b}[i] = ({other}){rnd.randrange(9)}; }}"
        elif extra == 3:
            text = f"if ({test}) {{ {a}[i] = {value()}; {b}[i] = ({other}){rnd.randrange(9)}; }}"
        elif extra == 4:
            text += f" {b}[i] = {element_operand(rnd, other, arrays, b)};"
        return text, None
    if shape < 6:
        chosen = f"{test} ? {value()} : {value()}"
        return rnd.choice([f"{a}[i] = {chosen};", f"{ty} v = {value()}; if ({test}) v = {value()}; {a}[i] = v;"]), None
    if shape < 8:
        order = rnd.choice("<>") + rnd.choice(["", "", "="])
        start = rnd.choice(["k", "k", f"({ty})({rnd.choice(ORDERED[ty])})"])
        x = f"{a}[i]"
        return rnd.choice([f"if ({x} {order} m) m = {x};", f"m = {x} {order} m ? {x} : m;", f"m = m {order} {x} ? m : {x};",
                           f"{x} {order} m ? m = {x} : 0;"]), (ty, start)
    if shape < 10:
        count = rnd.choice(["int", "unsigned", "long long", "U", "unsigned char", "short"])
        step = rnd.choice(["1", "1", "3", f"(unsigned){a}[i]" if ty not in FLOATING else "2"])
        count = "unsigned" if "[" in step else count
        return rnd.choice([f"m += {test};", f"if ({test}) m++;", f"if ({test}) m += {step};", f"m -= {test};",
                           f"m += {test} ? {step} : 0;"]), (count, str(rnd.randrange(100)))
    if shape in (10, 13, 14):
        x = f"{b}[{rnd.choice(['2 * i', '2 * i + 1', 'i * 2'])}]"
        op = "+" if ty in FLOATING else "^"
        if other != ty or rnd.random() < 0.4:
            return f"{a}[i] = ({ty}){x};", None
        if ty not in FLOATING and rnd.random() < 0.3:
            return f"m ^= {x};", (ty, "k")
        return f"{a}[i] = {x} {op} {rnd.choice([f'{b}[2 * i + 1]', f'{b}[2 * i]', f'{a}[i]', f'{b}[i]', 'k'])};", None
    if shape == 11 and ty in FLOATING:
        root, size = ("sqrtf", "fabsf") if ty == "float" else ("sqrt", "fabs")
        x = f"{rnd.choice([a, b]) if other == ty else a}[i]"
        return f"{a}[i] = {rnd.choice([f'{root}({x})', f'{size}({x})', f'{root}({size}({x}))', f'{x} < 0 ? -{x} : {x}', f'-{x}'])};", None
    if shape == 11 and ty in ("int", "long long"):
        size = "abs" if ty == "int" else "llabs"
        x = f"{rnd.choice([a, b]) if other == ty else a}[i] / 2"
        return f"{a}[i] = {rnd.choice([f'{size}({x})', f'{x} < 0 ? -({x}) : {x}'])};", None
    return f"{a}[i] = ({ty}){b}[i];", None


def gen_elements(rnd):
    """Each function is called for every count of elements up to a few vectors. Its arrays are parts of one object, where they
    may overlap, or end at a page without access. A conversion of a floating-point number to an integer is defined for the
    numbers of a small type alone, so the arrays of such a program hold those."""
    text, calls = ELEMENTS_HEAD, []
    for ty in dict.fromkeys(ELEMENT_TYPES):
        name = ty.replace(" ", "_")
        numbers = ", ".join(ORDERED[ty])
        show = "if (x != x) { add(7); continue; } " if ty in FLOATING else ""
        text += (f"static const {ty} s_{name}[] = {{ {numbers} }};\n"
                 f"static void fill_{name}({ty} *p, int n, int small) {{\n"
                 f"    for (int i = 0; i < n; i++) p[i] = small || next() % 3 ? ({ty})(next() % 12) : s_{name}[next() % {len(ORDERED[ty])}];\n}}\n"
                 f"static void add_{name}(const {ty} *p, int n) {{\n"
                 f"    for (int i = 0; i < n; i++) {{ {ty} x = p[i]; {show}U u = 0; memcpy(&u, &x, sizeof x); add(u); }}\n}}\n")
    for f in range(rnd.randrange(3, 7)):
        ty = rnd.choice(ELEMENT_TYPES)
        types = [ty, ty if rnd.random() < 0.6 else rnd.choice(ELEMENT_TYPES), ty if rnd.random() < 0.6 else rnd.choice(ELEMENT_TYPES)]
        arrays = list(zip("abc", types))
        body, variable = element_body(rnd, arrays)
        names = [t.replace(" ", "_") for t in types]
        is_strided = "2" in body and ("2 * i" in body or "i * 2" in body)
        is_small = ty not in FLOATING and types[1] in FLOATING and f"({ty})b[" in body
        result, start = variable or ("int", "0")
        counter = rnd.choice(["int", "int", "unsigned", "long", "size_t"])
        bound = rnd.choice(["n", "n", "n", "n", str(rnd.randrange(1, 34 if is_strided else 40))])
        restrict = rnd.choice(["", "", "restrict "])
        loop = f"for ({counter} i = 0; i < ({counter}){bound}; i++) {{ {body} }}"
        if rnd.random() < 0.15:
            loop = f"{{ {counter} i = 0; while (i < ({counter}){bound}) {{ {body} i++; }} }}"
        heads = ", ".join(f"{t} *{restrict}{a}" for a, t in arrays)
        text += f"__attribute__((noinline)) static {result} f{f}(int n, {heads}, {ty} k) {{\n    {result} m = {start};\n    (void)k; (void)c;\n"
        is_local = not is_strided and rnd.random() < 0.3
        if is_local:
            text += (f"    {ty} v[{MOST_ELEMENTS}];\n    memcpy(v, a, sizeof v);\n"
                     f"    {{ {ty} *{rnd.choice(['', 'const '])}a = v;\n    {loop} }}\n    memcpy(a, v, sizeof v);\n")
        else:
            text += f"    {loop}\n"
        text += "    return m;\n}\n"
        # The arrays: `room` elements each, at an offset that lets them overlap where that is defined, or at the end of a page.
        room = MOST_ELEMENTS
        most = 33 if is_strided else 67
        for end in rnd.sample([0, 1, 2], 2):
            placed = []
            for at, (a, t) in enumerate(arrays):
                size = f"(int)sizeof({t})"
                if end == 0:
                    placed.append(f"({t} *)(page[{at}] - {room} * {size})")
                elif end == 1 and not is_local and not restrict and t == ty:
                    placed.append(f"({t} *)(page[0] - 4096 + {rnd.choice([0, 0, 1, 2, 3, 4, 5, 8, 9])} * 8)")
                else:
                    placed.append(f"({t} *)(page[{at}] - 2048 + {rnd.randrange(4)} * {size})")
            shift = f"{room} - " if end == 0 and not is_strided and not is_local and bound == "n" else ""
            heads = ", ".join(f"{a} + {shift}n" if shift else a for a, _ in arrays)
            if end == 0 and is_strided and bound == "n":
                # The last element that the loop reads is the last of the page.
                heads = f"a + {room} - n, b + {room} - (n ? 2 * n - {int('+ 1]' not in body)} : 0), c"
            filled = "".join(f"            fill_{name}({a}, {room}, {int(is_small)});\n" for (a, _), name in zip(arrays, names))
            if is_small and end == 1:
                continue
            added = "".join(f"            add_{name}({a}, {room});\n" for (a, _), name in zip(arrays, names))
            pointers = "".join(f"            {t} *{a} = {where};\n" for (a, t), where in zip(arrays, placed))
            calls.append(f"    for (int n = 0; n < {most}; n++)\n        for (int j = 0; j < 2; j++) {{\n{pointers}{filled}"
                         f"            {ty} k; fill_{names[0]}(&k, 1, {int(is_small)});\n"
                         f"            {result} m = f{f}(n, {heads}, k);\n"
                         f"            add_{result.replace(' ', '_')}(&m, 1);\n{added}        }}\n"
                         f"    printf(\"f{f} %llx\\n\", h);\n")
    body = "".join(calls)
    text += f"int main(void) {{\n    char *page[3] = {{ ending(), ending(), ending() }};\n{body}    return 0;\n}}\n"
    # `0.0f > k ? k : 0.0f` is -0.0 for a `k` of -0.0 with the optimizer of Apple clang 21.
    return Case({"main.c": text}, ["-O0", "-fno-strict-aliasing", "-ffp-contract=off"])


# --- mutated -----------------------------------------------------------------

TOKEN = re.compile(
    r'''"(?:\\.|[^"\\\n])*"|'(?:\\.|[^'\\\n])*'|[A-Za-z_]\w*|\d[\w.]*|->|<<=|>>=|\.\.\.|[-+*/%&|^=!<>]='''
    r"""|&&|\|\||<<|>>|\+\+|--|##|\s+|."""
)
SPLICED = (
    "{ } ( ) [ ] ; , * & = + - -> . : ? ... # ## < > << ! ~ / % "
    "int char long unsigned struct union enum typedef static extern const volatile void float double "
    "if else while for do switch case default break continue return goto sizeof _Generic _Alignof _Alignas "
    "_Static_assert __attribute__ __typeof__ _Atomic _Thread_local inline __asm__ _Bool _Complex __int128 "
    "0 1 -1 0x7fffffffffffffff 1e400 1.0f 'a' \"s\" L\"w\" x main __func__ __VA_ARGS__"
).split() + ["\n#if 0\n", "\n#endif\n", "\n#define M(x) x\n", "M("]


# The generators that rewrite another's program.
DERIVED = ("mutated", "assembly")
# A callee and a caller, each a unit of its own.
TWO_UNITS = ("calls", "vector_calls", "sections")


# --- sections ----------------------------------------------------------------

def gen_sections(rnd):
    """A graph of functions and objects over two units. An edge goes to a node with a higher
    number, so that every call ends."""
    count = rnd.randint(6, 14)
    kinds = [rnd.choice(["function", "function", "function", "object", "table", "thread"]) for _ in range(count)]
    functions = [i for i, kind in enumerate(kinds) if kind == "function"] or [0]
    kinds[functions[0]] = "function"
    edges = {i: rnd.sample(range(i + 1, count), min(count - i - 1, rnd.randint(0, 3))) for i in range(count)}
    for i, kind in enumerate(kinds):
        if kind in ("object", "thread"):
            edges[i] = []
        elif kind == "table":
            edges[i] = [j for j in functions if j > i][:3]
    starts = rnd.sample(functions, rnd.randint(1, min(3, len(functions))))
    constructed = starts.pop() if len(starts) > 1 else None
    bounded = rnd.choice([None, *(i for i, kind in enumerate(kinds) if kind == "object")])
    reached, todo = set(), [*starts, *([constructed] if constructed is not None else [])]
    todo += [bounded] if bounded is not None else []
    while todo:
        i = todo.pop()
        if i not in reached:
            reached.add(i)
            todo += edges[i]
    declared = {
        "function": "U n{i}(U x);", "object": "extern U n{i}[4];", "table": "extern U (*const n{i}[])(U);",
        "thread": "extern _Thread_local U n{i};",
    }
    head = "typedef unsigned long long U;\nU absent(U x);\nextern U absent_object;\nextern U total;\n"
    head += "".join(declared[kind].format(i=i) + "\n" for i, kind in enumerate(kinds))
    units = ["#include <stdio.h>\n#include \"nodes.h\"\nU total;\n", "#include \"nodes.h\"\n"]
    for i, kind in enumerate(kinds):
        lost = i not in reached and rnd.random() < 0.7
        unit = rnd.randrange(2)
        text = ""
        if kind == "object":
            section = '__attribute__((section("bounded"))) ' if i == bounded else ""
            text = f"{section}U n{i}[4] = {{ {', '.join(str(rnd.randint(1, 99)) for _ in range(4))} }};\n"
        elif kind == "thread":
            text = f"_Thread_local U n{i}{rnd.choice(['', f' = {rnd.randint(1, 99)}'])};\n"
        elif kind == "table":
            entries = [f"n{j}" for j in edges[i]] + (["absent"] if lost else [])
            text = f"U (*const n{i}[])(U) = {{ {', '.join([*entries, '0'])} }};\n"
        else:
            body = [f"x = x * {rnd.randrange(3, 99, 2)} + {i};"]
            for j in edges[i]:
                body.append({
                    "function": f"x += n{j}(x);", "object": f"x ^= n{j}[x % 4];", "thread": f"n{j} += x; x ^= n{j};",
                    "table": f"for (int k = 0; n{j}[k]; k++) x += n{j}[k](x);",
                }[kinds[j]])
            if lost:
                body.append(rnd.choice(["x += absent(x);", "x += absent_object;"]))
            text = f"U n{i}(U x) {{ {' '.join(body)} return x; }}\n"
        units[unit] += text
    if constructed is not None:
        units[1] += f"__attribute__((constructor)) static void construct(void) {{ total = n{constructed}(5); }}\n"
    if bounded is not None:
        units[0] += "extern U __start_bounded[], __stop_bounded[];\n"
    units[0] += "int main(void) {\n"
    if bounded is not None:
        units[0] += "    for (U *p = __start_bounded; p < __stop_bounded; p++) total = total * 31 + *p;\n"
    units[0] += "".join(f"    total += n{i}({rnd.randint(0, 99)});\n" for i in starts)
    units[0] += "    printf(\"%llu\\n\", total);\n}\n"
    return Case({"nodes.h": head, "main.c": units[0], "other.c": units[1]}, sections=True)


# --- orders ------------------------------------------------------------------

# Numbers of each type, next to its limits and to those of narrower types.
ORDERED = {
    "signed char": ["-128", "-1", "0", "1", "127"],
    "unsigned char": ["0", "1", "127", "128", "255"],
    "short": ["-32768", "-129", "-1", "0", "1", "128", "32767"],
    "unsigned short": ["0", "1", "255", "32768", "65535"],
    "int": ["-2147483647 - 1", "-65536", "-1", "0", "1", "65536", "2147483647"],
    "unsigned": ["0", "1", "65535", "2147483648u", "4294967295u"],
    "long long": ["-9223372036854775807LL - 1", "-4294967296LL", "-1", "0", "1", "4294967295LL", "9223372036854775807LL"],
    "U": ["0", "1", "4294967295u", "4294967296u", "9223372036854775808u", "18446744073709551615u"],
    "float": ["-INFINITY", "-1.5f", "-0.0f", "0.0f", "1e-45f", "1.5f", "16777216.0f", "INFINITY", "NAN"],
    "double": ["-INFINITY", "-1.5", "-0.0", "0.0", "1.5", "1.5000000001", "1e300", "INFINITY", "NAN"],
}
ORDERS_HEAD = """#include <math.h>
#include <stdio.h>
#include <string.h>
typedef unsigned long long U;
static U h = 14695981039346656037u;
static void add(U x) { h = (h ^ x) * 1099511628211u; }
static unsigned char a[96], b[96];
"""


def order_expression(rnd, x, y):
    """The order of `x` and `y` as -1, 0, or 1, or a difference that is none for some numbers."""
    greater, less = rnd.choice([(f"{x} > {y}", f"{x} < {y}"), (f"{x} > {y}", f"{y} > {x}"), (f"{x} >= {y}", f"{x} <= {y}")])
    if rnd.random() < 0.15:
        greater, less = rnd.choice([(greater, f"{x} != {y}"), (f"{x} >= {y}", f"{x} < {y}"), (less, greater), (greater, greater)])
    return rnd.choice([f"({greater}) - ({less})", f"-({less}) + ({greater})", f"({greater} ? 1 : 0) - ({less} ? 1 : 0)"])


def order_uses(rnd, o):
    """Statements that ask about the order `o` and change `r`."""
    uses = []
    for _ in range(rnd.choice([1, 1, 2, 3])):
        test = f"{o} {rnd.choice(['==', '!=', '<', '<=', '>', '>='])} {rnd.choice([-1, 0, 0, 0, 1, 1, 2, -2])}"
        uses.append(rnd.choice([
            f"if ({test}) r += {rnd.randrange(1, 9)}; else r *= 3;", f"r = r * 5 + ({test});", f"r += {test} ? x_ : y_;",
            f"if ({o}) r += 7;", f"if (!{o}) r ^= 21;",
            f"switch ({o}) {{ case -1: r += 5; break; case 0: r += 7; break; case 1: r += 11; break; default: r += 13; }}",
            f"r = r * 9 + (U)(long long){o};", f"r += table[((int){o} + 1) & 3];"]))
    return "".join(f"    {use}\n" for use in uses)


def gen_orders(rnd):
    text, calls = ORDERS_HEAD + "static const U table[4] = { 3, 14, 15, 92 };\n", []
    for k in range(rnd.randrange(3, 7)):
        ty = rnd.choice(list(ORDERED))
        numbers = ORDERED[ty]
        result = rnd.choice(["int", "int", "signed char", "long long", "short", "unsigned char", "unsigned"])
        with_constant = rnd.random() < 0.3
        other = f"({ty})({rnd.choice(numbers)})" if with_constant else "y"
        kept = "" if rnd.random() < 0.7 else "__attribute__((noinline)) "
        text += f"{kept}static {result} o{k}({ty} x, {ty} y) {{ (void)y; return {order_expression(rnd, 'x', other)}; }}\n"
        text += f"__attribute__((noinline)) static U t{k}({ty} x, {ty} y) {{\n    U r = {rnd.randrange(9)}, x_ = 17, y_ = 40;\n"
        text += f"    {result} o = o{k}(x, y);\n" + order_uses(rnd, "o")
        text += "    return r + x_ - y_;\n}\n"
        text += f"static const {ty} n{k}[] = {{ {', '.join(numbers)} }};\n"
        calls.append(f"for (int i = 0; i < {len(numbers)}; i++) for (int j = 0; j < {len(numbers)}; j++) add(t{k}(n{k}[i], n{k}[j]));")
        if rnd.random() < 0.5 and result != "unsigned char" and result != "unsigned":
            # Sorted by the order of the first two, then searched for each. The numbers without an order stay out.
            count = len(numbers) - (ty in ("float", "double"))
            text += (f"__attribute__((noinline)) static void s{k}(void) {{\n    {ty} v[{count}];\n"
                     f"    for (int i = 0; i < {count}; i++) v[i] = n{k}[(i * {rnd.choice([5, 7, 11]) if count not in (5, 7) else 3} + 1) % {count}];\n"
                     f"    for (int i = 1; i < {count}; i++)\n        for (int j = i; j > 0 && (v[j - 1] > v[j]) - (v[j - 1] < v[j]) > 0; j--) {{ {ty} m = v[j]; v[j] = v[j - 1]; v[j - 1] = m; }}\n"
                     f"    for (int i = 0; i < {count}; i++) {{\n        int low = 0, high = {count};\n"
                     f"        while (low < high) {{ int at = (low + high) / 2, o = (v[at] > n{k}[i]) - (v[at] < n{k}[i]); if (o < 0) low = at + 1; else high = at; }}\n"
                     f"        add(low); add((U)(long long)(v[i] / 4));\n    }}\n}}\n").replace("(U)(long long)(v[i] / 4)", "v[i] < 0" if ty in ("float", "double") else "(U)v[i]")
            calls.append(f"s{k}();")
    for k in range(rnd.randrange(2, 6)):
        size = rnd.choice([*range(0, 18), 24, 31, 32, 33, 40])
        at_a, at_b = rnd.choice([0, 0, 1, 3, 8]), rnd.choice([0, 0, 1, 5, 8])
        is_text = rnd.random() < 0.25 and size
        second = '"' + "".join(chr(97 + (i + at_a) % 26) for i in range(size)) + '"' if is_text else f"q + {at_b}"
        compared = f"memcmp(p + {at_a}, {second}, {size})"
        text += f"__attribute__((noinline)) static U m{k}(const unsigned char *p, const unsigned char *q) {{\n    U r = {rnd.randrange(9)};\n    (void)q;\n"
        for _ in range(rnd.choice([1, 1, 2])):
            text += "    " + rnd.choice([
                f"if ({compared} == 0) r += 3;", f"if ({compared}) r += 5; else r *= 7;", f"r = r * 3 + !{compared};",
                f"r = r * 3 + ({compared} != 0);", f"r = r * 3 + ({compared} < 0);", f"r += {compared} > 0 ? 9 : 2;",
                f"{{ int c = {compared}; r = r * 4 + (c > 0) - (c < 0); }}", f"while ({compared} && r < 40) r += 9;"]) + "\n"
        text += "    return r;\n}\n"
        # A byte that differs in, before, or behind the part that is compared, or none.
        calls.append(f"for (int i = 0; i < {size + 12}; i++) for (int j = 0; j < 3; j++) {{\n"
                     f"        for (int n = 0; n < 96; n++) a[n] = b[n] = 0;\n"
                     f"        for (int n = 0; n < 60; n++) {{ a[n] = 97 + n % 26; b[n + {at_b}] = 97 + (n + {at_a}) % 26; }}\n"
                     f"        if (j) b[i] ^= j == 1 ? 1 : 128;\n        add(m{k}(a, b)); add(m{k}(b, a)); add(m{k}(a, a));\n    }}")
    body = "".join(f"    {call}\n    printf(\"%llx\\n\", h);\n" for call in calls)
    return Case({"main.c": f"{text}int main(void) {{\n{body}    return 0;\n}}\n"}, ["-O1"])


def gen_mutated(rnd):
    name = rnd.choice([n for n in GENERATORS if n not in DERIVED])
    files = generate(name, rnd.randrange(1 << 16)).files
    units = sorted(f for f in files if f.endswith(".c") and f != "reference.c")
    tokens = TOKEN.findall(files[rnd.choice(units)])
    for _ in range(rnd.randint(1, 3)):
        solid = [i for i, t in enumerate(tokens) if not t.isspace()]
        if not solid:
            break
        i, j = rnd.choice(solid), rnd.choice(solid)
        how = rnd.randrange(7)
        if how == 6:
            del tokens[i:]
        elif how == 0:
            tokens[i] = ""
        elif how == 1:
            tokens[i] += " " + tokens[i]
        elif how == 2:
            tokens[i], tokens[j] = tokens[j], tokens[i]
        elif how == 3:
            tokens[i] = rnd.choice(SPLICED)
        elif how == 4:
            tokens[i] += " " + rnd.choice(SPLICED)
        elif abs(i - j) < 400:
            a, b = min(i, j), max(i, j)
            tokens[a:b] = tokens[a:b] * 2
    files = dict(files)
    files["main.c"] = "".join(tokens)
    return Case({k: v for k, v in files.items() if k == "main.c" or k.endswith(".h")}, mutated=True)


def gen_assembly(rnd):
    name = rnd.choice([n for n in GENERATORS if n not in DERIVED and n not in TWO_UNITS])
    case = generate(name, rnd.randrange(1 << 16))
    case.files.pop("reference.c", None)
    return Case(case.files, case.ref_flags, assembly=True)


GENERATORS = {
    "initializers": gen_initializers,
    "dropped": gen_dropped,
    "layout": gen_layout,
    "calls": gen_calls,
    "constexpr": gen_constexpr,
    "floats": gen_floats,
    "int128": gen_int128,
    "switch": gen_switch,
    "vla": gen_vla,
    "permute": gen_permute,
    "regions": gen_regions,
    "returns": gen_returns,
    "masks": gen_masks,
    "rotates": gen_rotates,
    "iterators": gen_iterators,
    "steps": gen_steps,
    "counts": gen_counts,
    "pressure": gen_pressure,
    "pointers": gen_pointers,
    "lanes": gen_lanes,
    "offsets": gen_offsets,
    "far": gen_far,
    "alignment": gen_alignment,
    "vector_calls": gen_vector_calls,
    "names": gen_names,
    "arguments": gen_arguments,
    "blocks": gen_blocks,
    "copies": gen_copies,
    "filled": gen_filled,
    "arms": gen_arms,
    "repeats": gen_repeats,
    "orders": gen_orders,
    "elements": gen_elements,
    "positions": gen_positions,
    "truths": gen_truths,
    "tables": gen_tables,
    "mutated": gen_mutated,
    "assembly": gen_assembly,
    "sections": gen_sections,
}


def generate(name, seed):
    """Generator `name`'s program for `seed`: the same for every host and run."""
    return GENERATORS[name](random.Random(f"{name}:{seed}"))


# --- building and comparing -----------------------------------------------

# badc checks the rules of its SSA behind each pass, as a debug build of it does.
BADC_FLAGS = ["-q", "--verify-ssa"]


def run(argv, cwd):
    return subprocess.run(argv, cwd=cwd, capture_output=True, text=True, errors="replace")


def first_error(result):
    lines = [line for line in result.stderr.splitlines() if "error" in line]
    return (lines or [result.stderr.strip()[-160:] or "no message"])[0][:200]


class RunFailure(str):
    """How a program that was built failed to end, as against a failure to
    build or link it."""


def output_of(exe, cwd, wasm=False):
    """What `exe` prints, or the RunFailure of how it failed to end."""
    argv = ["node", "--no-warnings", "-e", NODE_WASI_RUN_JS, exe] if wasm else [exe]
    try:
        done = subprocess.run(argv, cwd=cwd, capture_output=True, text=True, errors="replace", timeout=RUN_TIMEOUT)
    except subprocess.TimeoutExpired:
        return None, RunFailure("timed out")
    if done.returncode != 0:
        return None, RunFailure(f"exit status {done.returncode}")
    return done.stdout, None


def check_run(case, cc, badc, cwd, target="", self_check=False, wasm_ref_inc=None):
    """`(verdict, detail)` for a single-unit case: "ok", "skip" or "differ"."""
    wasm = target.startswith("wasm")
    tflags = [f"--target={target}"] if target else []
    ref_src = "reference.c" if "reference.c" in case.files else "main.c"
    want = None
    if wasm and wasm_ref_inc is not None:
        ref_flags = [f for f in case.ref_flags if not f.startswith("-fsanitize")]
        built = run([cc, f"--target={target}", "-O0", "-w", *ref_flags, "-isystem", wasm_ref_inc, "-c", ref_src, "-o", "ref.o"], cwd)
        if built.returncode != 0:
            return "skip", "reference: " + first_error(built)
        linked = run([badc, "-q", *tflags, "--entry=__main_void", "ref.o", "-o", "ref.wasm"], cwd)
        if linked.returncode != 0:
            return "skip", "reference link: " + first_error(linked)
        want, failure = output_of("ref.wasm", cwd, wasm=True)
        if want is None:
            return "skip", "reference: " + failure
    elif not self_check:
        built = run([cc, "-w", *case.ref_flags, ref_src, "-o", "ref", *MATH_LIBRARY], cwd)
        if built.returncode != 0:
            return "skip", "reference: " + first_error(built)
        want, failure = output_of("./ref", cwd)
        if want is None:
            return "skip", "reference: " + failure
    # A contracted multiply-add rounds once (C17 6.5p8). A bitwise
    # comparison needs the same contraction setting on both sides.
    contract = [f for f in case.ref_flags if f.startswith("-ffp-contract=")]
    if case.strict_align:
        contract.append("-mstrict-align")
        if not target:
            ran = subprocess.run([badc, "-q", "--interp", "-mstrict-align", "main.c"], cwd=cwd, capture_output=True,
                                 text=True, errors="replace", timeout=RUN_TIMEOUT)
            if ran.returncode != 0:
                return "differ", "badc --interp: " + first_error(ran)
            if ran.stdout != want:
                return "differ", "badc --interp: " + first_difference(want, ran.stdout)
    out_name = "out.wasm" if wasm else "out"
    for opt in ([], ["-O"]):
        level = "-O" if opt else "-O0"
        built = run([badc, *BADC_FLAGS, *tflags, *opt, *contract, *case.flags, "main.c", "-o", out_name], cwd)
        if built.returncode != 0:
            return "differ", f"badc {level}: " + first_error(built)
        got, failure = output_of(out_name if wasm else "./out", cwd, wasm=wasm)
        if got is None:
            return "differ", f"badc {level}: {failure}"
        if want is None:
            want = got
        elif got != want:
            return "differ", f"badc {level}: " + first_difference(want, got)
    return "ok", ""


def first_difference(want, got):
    for a, b in zip(want.splitlines(), got.splitlines()):
        if a != b:
            return f"reference `{a[:90]}`, badc `{b[:90]}`"
    return "the outputs differ in length"


def compiler_family(cc):
    """"clang" or "gcc", by what `cc --version` prints, else None."""
    try:
        text = run([cc, "--version"], None).stdout.lower()
    except OSError:
        return None
    return "clang" if "clang" in text else "gcc" if "free software foundation" in text else None


def followed_reference(cc):
    """gcc, where `cc` is clang on x86-64 Linux: where the two pass an
    aggregate differently there, badc passes it as gcc does. None elsewhere:
    on aarch64 Linux, 300 seeds showed no program gcc 16 and clang 23 pass
    differently."""
    if not sys.platform.startswith("linux") or platform.machine() != "x86_64" or compiler_family(cc) != "clang":
        return None
    gcc = shutil.which("gcc")
    return gcc if gcc and compiler_family(gcc) == "gcc" else None


def judge_calls(pairing, reference, plain, optimized, followed=None):
    """The verdict on a calls program from `pairing(callee, caller)`, which
    gives what the pairing prints, or None and how it failed. A failure of a
    badc pairing is "differ". A value difference is "disagree" only where
    `followed` is given, builds and runs alone, links with the reference
    either way, one of the three pairings prints differently from the
    reference alone or fails at run time, and every badc pairing with
    `followed` prints what `followed` alone does."""
    want, failure = pairing(reference, reference)
    if want is None:
        return "skip", "reference: " + failure

    def fault(ref, expect):
        for name, callee, caller in (
            ("badc callee", plain, ref),
            ("badc caller", ref, plain),
            ("badc -O callee", optimized, ref),
            ("badc -O caller", ref, optimized),
            ("badc both", plain, optimized),
        ):
            got, failure = pairing(callee, caller)
            if got is None:
                return f"{name}: {failure}", True
            if got != expect:
                return f"{name}: " + first_difference(expect, got), False
        return None, False

    found, failed = fault(reference, want)
    if found is None:
        return "ok", ""
    if failed or followed is None:
        return "differ", found
    alone, _ = pairing(followed, followed)
    mixed = [pairing(followed, reference), pairing(reference, followed)]
    if alone is None or any(got is None and not isinstance(why, RunFailure) for got, why in mixed):
        return "differ", found
    if alone == want and all(got == want for got, _ in mixed):
        return "differ", found
    also, _ = fault(followed, alone)
    if also is not None:
        return "differ", f"{found}; with {os.path.basename(followed[0])}, {also}"
    names = os.path.basename(followed[0]), os.path.basename(reference[0])
    return "disagree", "{} and {} pass it differently, and badc passes it as {}".format(*names, names[0])


def check_calls(case, cc, badc, cwd, target="", wasm_ref_inc=None, followed=None):
    """`check_run` for a callee and a caller built by each compiler in turn,
    every pairing linked by badc, judged by `judge_calls`."""
    wasm = target.startswith("wasm")
    tflags = [f"--target={target}"] if target else []
    if wasm:
        plain, optimized = [badc, *BADC_FLAGS, *tflags], [badc, *BADC_FLAGS, *tflags, "-O"]
        ref_cc = (
            [cc, f"--target={target}", "-w", "-O1", "-isystem", wasm_ref_inc]
            if wasm_ref_inc is not None
            else None
        )

        def pairing(callee, caller, caller_is_ref=False):
            for compiler, unit in ((callee, "callee"), (caller, "caller")):
                built = run([*compiler, "-c", unit + ".c", "-o", unit + ".o"], cwd)
                if built.returncode != 0:
                    return None, f"{os.path.basename(compiler[0])} {unit}: " + first_error(built)
            entry_flag = ["--entry=__main_void"] if caller_is_ref else []
            linked = run([badc, "-q", *tflags, *entry_flag, "callee.o", "caller.o", "-o", "out.wasm"], cwd)
            if linked.returncode != 0:
                return None, "link: " + first_error(linked)
            return output_of("out.wasm", cwd, wasm=True)

        if ref_cc is not None:
            want, failure = pairing(ref_cc, ref_cc, caller_is_ref=True)
            if want is None:
                return "skip", "reference: " + failure
            pairings = (
                ("badc callee", plain, ref_cc, True),
                ("badc caller", ref_cc, plain, False),
                ("badc -O callee", optimized, ref_cc, True),
                ("badc -O caller", ref_cc, optimized, False),
                ("badc both", plain, optimized, False),
            )
            for name, callee, caller, cref in pairings:
                got, failure = pairing(callee, caller, caller_is_ref=cref)
                if got is None:
                    return "differ", f"{name}: {failure}"
                if got != want:
                    return "differ", f"{name}: " + first_difference(want, got)
            return "ok", ""

        want, failure = pairing(plain, plain)
        if want is None:
            return "differ", f"badc -O0 both: {failure}"
        for name, callee, caller in (
            ("badc -O callee", optimized, plain),
            ("badc -O caller", plain, optimized),
            ("badc -O both", optimized, optimized),
        ):
            got, failure = pairing(callee, caller)
            if got is None:
                return "differ", f"{name}: {failure}"
            if got != want:
                return "differ", f"{name}: " + first_difference(want, got)
        return "ok", ""

    # badc links a position-independent executable; not every host compiler
    # emits code for one by default.
    reference = [cc, "-w", "-O1", "-fPIE", *case.flags]
    plain, optimized = [badc, *BADC_FLAGS, *case.flags], [badc, *BADC_FLAGS, "-O", *case.flags]

    def pairing(callee, caller):
        for compiler, unit in ((callee, "callee"), (caller, "caller")):
            built = run([*compiler, "-c", unit + ".c", "-o", unit + ".o"], cwd)
            if built.returncode != 0:
                return None, f"{os.path.basename(compiler[0])} {unit}: " + first_error(built)
        linked = run([badc, "-q", "callee.o", "caller.o", "-o", "out"], cwd)
        if linked.returncode != 0:
            return None, "link: " + first_error(linked)
        return output_of("./out", cwd)

    other = [followed, "-w", "-O1", "-fPIE", *case.flags] if followed else None
    return judge_calls(pairing, reference, plain, optimized, other)


def check_ends(case, _cc, badc, cwd, target=""):
    """`check_run` for a program that need not be valid: `badc` ends with a
    diagnostic or an object."""
    tflags = [f"--target={target}"] if target else []
    for opt in ([], ["-O"]):
        level = "-O" if opt else "-O0"
        try:
            argv = [badc, *BADC_FLAGS, "-w", *tflags, *opt, "-c", "main.c", "-o", "main.o"]
            done = subprocess.run(argv, cwd=cwd, capture_output=True, text=True, errors="replace", timeout=RUN_TIMEOUT)
        except subprocess.TimeoutExpired:
            return "differ", f"badc {level}: timed out"
        broke = [line for line in done.stderr.splitlines() if "panicked at" in line or "internal compiler error" in line]
        if broke or done.returncode < 0:
            return "differ", f"badc {level}: " + (broke[0][:200] if broke else f"signal {-done.returncode}")
    return "ok", ""


def check_assembly(case, cc, badc, cwd):
    """`check_run` over the reference compiler's assembly of the program,
    assembled and linked by the reference and by `badc`."""
    # clang's address-significance table and its preferred alignment are
    # directives GNU as has not; a set alignment is written as `.p2align`.
    clang = "clang" in run([cc, "--version"], cwd).stdout
    flavor = ["-fno-addrsig", "-falign-functions=16"] if clang else []
    # badc links a position-independent executable, as in `check_calls`.
    written = run([cc, "-w", "-O1", "-fPIE", *case.ref_flags, *flavor, "-S", "main.c", "-o", "main.s"], cwd)
    if written.returncode != 0:
        return "skip", "reference: " + first_error(written)
    built = run([cc, *case.ref_flags, "main.s", "-o", "ref"], cwd)
    if built.returncode != 0:
        return "skip", "reference: " + first_error(built)
    want, failure = output_of("./ref", cwd)
    if want is None:
        return "skip", "reference: " + failure
    built = run([badc, "-q", "main.s", "-o", "out"], cwd)
    if built.returncode != 0:
        refused = first_error(built)
        # A statement the assembler does not read is refused, not misread.
        return ("skip" if "[assembler]" in refused else "differ"), "badc: " + refused
    got, failure = output_of("./out", cwd)
    if got is None:
        return "differ", f"badc: {failure}"
    if got != want:
        return "differ", "badc: " + first_difference(want, got)
    return "ok", ""


def check_sections(case, cc, badc, cwd):
    """The two units by each compiler, linked by `badc --gc-sections`."""
    apart = ["-w", "-ffunction-sections", "-fdata-sections"]
    for compiler, flags in (("ref", [cc, "-O1", "-fPIE"]), ("badc", [badc, "-q"]), ("badc-O", [badc, "-q", "-O"])):
        for unit in ("main", "other"):
            built = run([*flags, *apart, "-c", f"{unit}.c", "-o", f"{unit}-{compiler}.o"], cwd)
            if built.returncode != 0:
                return ("skip" if compiler == "ref" else "differ"), f"{compiler}: " + first_error(built)
    linked = run([cc, "-Wl,--gc-sections", "main-ref.o", "other-ref.o", "-o", "ref"], cwd)
    if linked.returncode != 0:
        return "skip", "reference: " + first_error(linked)
    want, failure = output_of("./ref", cwd)
    if want is None:
        return "skip", "reference: " + failure
    for one, other in itertools.product(("ref", "badc", "badc-O"), repeat=2):
        pair = f"main by {one}, other by {other}"
        built = run([badc, "-q", "--gc-sections", f"main-{one}.o", f"other-{other}.o", "-o", "out"], cwd)
        if built.returncode != 0:
            return "differ", f"{pair}: " + first_error(built)
        got, failure = output_of("./out", cwd)
        if got != want:
            return "differ", f"{pair}: " + (failure or first_difference(want, got))
    return "ok", ""


def reference_compiler(named):
    for cc in [named] if named else ["clang", "gcc", "cc"]:
        if shutil.which(cc):
            return cc
    return None


def fuzz(args):
    cc = reference_compiler(args.cc)
    if cc is None:
        print("shape_fuzz: no reference compiler", file=sys.stderr)
        return 2
    badc = os.path.abspath(args.badc)
    target = args.target
    wasm = target.startswith("wasm")
    if wasm and shutil.which("node") is None:
        print("shape_fuzz: node not found; required for --target=wasm*", file=sys.stderr)
        return 2
    if target.startswith("wasm64") and not node_runs_wasm64():
        print("shape_fuzz: node rejects 64-bit memories or tables; required for --target=wasm64*",
              file=sys.stderr)
        return 2
    names = args.only or list(GENERATORS)
    followed = None if wasm else followed_reference(cc)
    failed = False
    wasm_ref_root = tempfile.mkdtemp(prefix="shape-fuzz-wasmref-") if wasm else None
    wasm_ref_inc = setup_wasm_ref(badc, cc, target, wasm_ref_root) if wasm_ref_root else None
    try:
      for name in names:
        if name in ("assembly", "sections") and (wasm or not sys.platform.startswith("linux")):
            print(f"shape_fuzz: {name}: not run, target is not native ELF")
            continue
        if name == "vector_calls" and wasm:
            print("shape_fuzz: vector_calls: not run, no convention for all of its vectors")
            continue
        tally = {"ok": 0, "skip": 0, "differ": 0, "disagree": 0}
        for seed in range(args.seed, args.seed + args.count):
            case = generate(name, seed)
            with tempfile.TemporaryDirectory(prefix="shape-fuzz-") as cwd:
                for path, text in case.files.items():
                    with open(os.path.join(cwd, path), "w") as f:
                        f.write(text)
                if case.mutated:
                    verdict, detail = check_ends(case, cc, badc, cwd, target=target)
                elif case.sections:
                    verdict, detail = check_sections(case, cc, badc, cwd)
                elif case.assembly:
                    verdict, detail = check_assembly(case, cc, badc, cwd)
                elif case.calls:
                    verdict, detail = check_calls(
                        case, cc, badc, cwd, target=target, wasm_ref_inc=wasm_ref_inc, followed=followed
                    )
                else:
                    verdict, detail = check_run(
                        case,
                        cc,
                        badc,
                        cwd,
                        target=target,
                        self_check=wasm and wasm_ref_inc is None and name in WASM_SELF_CHECK_GENERATORS,
                        wasm_ref_inc=wasm_ref_inc,
                    )
                tally[verdict] += 1
                if verdict == "differ":
                    print(f"shape_fuzz: {name} seed {seed}: {detail}")
                    if args.keep:
                        kept = os.path.join(args.keep, f"{name}-{seed}")
                        os.makedirs(kept, exist_ok=True)
                        for path in case.files:
                            shutil.copy(os.path.join(cwd, path), kept)
                elif verdict == "disagree" and args.verbose:
                    print(f"shape_fuzz: {name} seed {seed}: {detail}")
                elif verdict == "skip" and args.verbose:
                    print(f"shape_fuzz: {name} seed {seed}: skipped, {detail}")
        counts = f"{tally['ok']} agree, {tally['differ']} differ, {tally['skip']} skipped"
        if tally["disagree"]:
            counts += f", {tally['disagree']} that {cc} and {followed} pass differently"
        print(f"shape_fuzz: {name}: {counts}")
        failed |= tally["differ"] > 0
        # A reference disagreement includes a comparison with GCC.
        if not (tally["ok"] or tally["differ"] or tally["disagree"]):
            print(f"shape_fuzz: {name}: no programs were checked", file=sys.stderr)
            failed = True
    finally:
        if wasm_ref_root:
            shutil.rmtree(wasm_ref_root, ignore_errors=True)
    return 1 if failed else 0


def calls_model(changes=None):
    """Pairings for `judge_calls` without a compiler: the reference alone
    prints "a", badc and gcc in any pairing "b", the reference with either of
    them "c"; `changes` replaces some."""
    names = ("ref", "badc", "badc-O", "gcc")
    table = {}
    for callee in names:
        for caller in names:
            refs = {callee == "ref", caller == "ref"}
            table[(callee, caller)] = ("a" if refs == {True} else "b" if refs == {False} else "c"), None
    table.update(changes or {})
    return table


def self_test():
    failures = []

    def check(what, got, want=True):
        if got != want:
            failures.append(f"{what}: got {got!r}, want {want!r}")

    def builds_for(case):
        compile_unit = mock.Mock(return_value=subprocess.CompletedProcess([], 0))
        with mock.patch.dict(globals(), run=compile_unit, output_of=mock.Mock(return_value=("", None))):
            check_run(case, "cc", "badc", ".")
        return [call.args[0] for call in compile_unit.call_args_list]

    check("a designated zero overrides a byte of the char array",
          initializer_reference('.name = "xy", .s = "q", .name[0] = 0'),
          ".name = { 'x', 'y', 0, 0 }, .s = \"q\", .name[0] = 0")
    init = generate("initializers", 90194)
    check("badc sees the string initializer", '.name = "xy"' in init.files["main.c"])
    check("the reference sees the same bytes", init.files["reference.c"], initializer_reference(init.files["main.c"]))
    check("only the reference compiles the character list",
          [arg for argv in builds_for(init) for arg in argv if arg.endswith(".c")],
          ["reference.c", "main.c", "main.c"])
    for name in GENERATORS:
        first, again, other = generate(name, 3), generate(name, 3), generate(name, 4)
        check(f"{name} is a function of its seed", first.files, again.files)
        check(f"{name} is plain ASCII", all(text.isascii() for text in first.files.values()))
        entry = "caller.c" if first.calls else "main.c"
        if not first.mutated:
            check(f"{name} has a main", "int main(void)" in first.files[entry])
            check(f"{name} balances its braces", all(t.count("{") == t.count("}") for t in first.files.values()))
        if name != "dropped":
            check(f"{name} varies with its seed", first.files != other.files)
    builds = builds_for(generate("floats", 94149))
    check("floats disables contraction for the reference and both badc builds",
          [argv[0] for argv in builds if "-ffp-contract=off" in argv], ["cc", "badc", "badc"])
    calls = generate("calls", 1)
    check("calls writes its three units", sorted(calls.files), ["abi.h", "callee.c", "caller.c"])
    check("calls declares what it defines", calls.files["abi.h"].count("callee"), 8)
    check("calls keeps an over-aligned aggregate out of `...`",
          all("aligned" not in line or "va_arg" not in line for line in calls.files["callee.c"].splitlines()))
    shapes = "".join(generate("calls", seed).files["abi.h"] for seed in range(60))
    check("calls packs a structure by #pragma pack", "#pragma pack(push, " in shapes)
    check("calls packs a member", re.search(r"m\d+(\[\d\])?( : \d+)? __attribute__\(\(packed\)\);", shapes) is not None)
    check("calls nests an array of structures", re.search(r"(struct|union) S\d+ m\d+\[\d\]", shapes) is not None)
    check("calls has a bit-field of an integer mode's width", re.search(r" m\d+ : (16|32|64)[ ;]", shapes) is not None)
    check("a missing compiler is followed by none", followed_reference("/nonexistent/cc"), None)
    for machine, want in (("x86_64", "/usr/bin/gcc"), ("aarch64", None)):
        with mock.patch.object(sys, "platform", "linux"), mock.patch("platform.machine", return_value=machine), \
                mock.patch("shutil.which", return_value="/usr/bin/gcc"), \
                mock.patch.dict(globals(), compiler_family=os.path.basename):
            check(f"clang on {machine} Linux is followed by {want}", followed_reference("clang"), want)
    gcc_apart = {("gcc", "gcc"): ("a", None), ("gcc", "ref"): ("a", None), ("ref", "gcc"): ("a", None)}
    crash = (None, RunFailure("exit status -11"))
    # gcc prints what the reference does, but the reference's callee with
    # gcc's caller fails at run time, and badc differs from the reference.
    crash_apart = {key: ("a", None) for key in calls_model()}
    with_badc = ({"ref", "badc"}, {"ref", "badc-O"})
    crash_apart.update({(e, r): ("b", None) for e, r in calls_model() if {e, r} in with_badc})
    crash_apart[("ref", "gcc")] = crash
    for what, table, followed, verdict in (
        ("a program gcc and clang pass differently, badc as gcc", calls_model(), ["gcc"], "disagree"),
        ("a badc pairing that fails", calls_model({("badc", "ref"): crash}), ["gcc"], "differ"),
        ("gcc alone that fails at run time", calls_model({("gcc", "gcc"): crash}), ["gcc"], "differ"),
        ("a cross pairing that fails at run time, badc as gcc", crash_apart, ["gcc"], "disagree"),
        ("a cross pairing that fails to link",
         {**crash_apart, ("ref", "gcc"): (None, "link: undefined `f`")}, ["gcc"], "differ"),
        ("a cross pairing that fails at run time, a badc pairing with gcc that differs",
         {**crash_apart, ("gcc", "badc-O"): ("d", None)}, ["gcc"], "differ"),
        ("a badc pairing with gcc that differs", calls_model({("gcc", "badc-O"): ("d", None)}), ["gcc"], "differ"),
        ("no compiler to follow", calls_model(), None, "differ"),
        ("references that agree", calls_model(gcc_apart), ["gcc"], "differ"),
        ("every pairing alike", {key: ("a", None) for key in calls_model()}, ["gcc"], "ok"),
    ):
        got = judge_calls(lambda callee, caller, t=table: t[(callee[0], caller[0])], ["ref"], ["badc"], ["badc-O"], followed)
        check(f"calls judges {what}", got[0], verdict)
    args = argparse.Namespace(cc="clang", badc="badc", target="", only=["calls"],
                              seed=1, count=1, keep=None, verbose=False)
    for verdict, status in (("disagree", 0), ("differ", 1), ("skip", 1)):
        with mock.patch.dict(globals(), reference_compiler=lambda cc: cc, followed_reference=lambda _: "gcc",
                             check_calls=mock.Mock(return_value=(verdict, "")), print=mock.Mock()):
            check(f"a single calls verdict of {verdict}", fuzz(args), status)
    dropped = {generate("dropped", seed).files["main.c"] for seed in range(400)}
    check("dropped reaches every static in every operand", len(dropped), len(DROPPED_STATICS) * len(DROPPED_OPERANDS))
    check("the first difference names both sides", first_difference("a\nb\n", "a\nc\n"), "reference `b`, badc `c`")
    far = [generate("far", seed).files["main.c"] for seed in range(60)]
    check("far calls no function that leaves its object", any(re.search(r"\bg\d+\(", m.split("int main")[1]) for m in far), False)
    check("far adds the constant that has no opposite", any("0x8000000000000000ull" in m for m in far))
    mutants = [generate("mutated", seed).files["main.c"] for seed in range(40)]
    check("mutated cuts some programs short", any(m.count("{") > m.count("}") for m in mutants))
    check("mutated keeps most of a program", sum(len(m) > 200 for m in mutants) > 30)
    for failure in failures:
        print("shape_fuzz self-test:", failure, file=sys.stderr)
    print(f"shape_fuzz self-test: {'FAILED' if failures else 'ok'}")
    return 1 if failures else 0


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    parser.add_argument("--badc", default="target/release/badc")
    parser.add_argument("--target", default="", help="the target badc builds for, such as wasm32-wasi")
    parser.add_argument("--cc", help="the reference compiler (default: clang, gcc or cc)")
    parser.add_argument("--seed", type=int, default=1, help="the first seed (default 1)")
    parser.add_argument("--count", type=int, default=10, help="seeds per generator (default 10)")
    parser.add_argument("--only", action="append", choices=list(GENERATORS), help="run this generator")
    parser.add_argument("--keep", help="directory that takes the programs that differ")
    parser.add_argument("--verbose", action="store_true", help="report skipped programs and reference disagreements")
    parser.add_argument("--self-test", action="store_true")
    args = parser.parse_args()
    return self_test() if args.self_test else fuzz(args)


if __name__ == "__main__":
    sys.exit(main())
