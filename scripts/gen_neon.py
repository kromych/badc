#!/usr/bin/env python3
"""Makes `src/rust/sema/core_prelude/arch_neon.rs`: the functions of `core::arch::aarch64`.

    scripts/gen_neon.py generate LIBRARY [OUT]
    scripts/gen_neon.py check LIBRARY BADC [FLAG...]

The source is a reference rustc on an aarch64 macOS host, and LIBRARY the directory `library`
of its sources (the component `rust-src` has it). `generate` takes the stable functions
from the documentation data of `core`, compiles a wrapper around each function for each value of
its constants, and reads the instructions. A function that is one instruction on its parameters
gets it as an attribute, which the compiler puts in the place of a call; the others are `asm!`
statements. If the instructions differ between the values, the form that an assembler accepts for
all of them is taken; the functions in `by_hand` have none.

`check` compares programs that call the functions, compiled by badc with its library, with the
same programs of rustc, for every value of the constants, on random operands.
"""

import collections
import concurrent.futures
import itertools
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "src/rust/sema/core_prelude/arch_neon.rs"
TOOLCHAIN = "+1.101.0"
ROUNDS = 400
PARTS = 16
JOBS = 6
# The features that an instruction needs are the function's, not those of the host.
BASELINE = "-aes,-sha2,-sha3,-crc,-dotprod,-fp16,-fhm,-rdm,-jsconv,-fcma,-frintts,-lse,-flagm"

VECTOR = re.compile(r"(u?int|float|poly)(\d+)x(\d+)_t$")
LIST = re.compile(r"(u?int|float|poly)(\d+)x(\d+)x(\d)_t$")
REGISTER = re.compile(r"\b([vbhsdqwx])(\d+)\b")
NUMBER = re.compile(r"(?<![\w.])#?(-?\d+)\b|(?<=\[)(\d+)(?=\])")
NARROW = {"u8", "i8", "u16", "i16", "bool"}
# The ranges of constants that the reference does not check, or for which it lets values through
# that the instruction does not have.
RANGES = {
    "vcvts_n_f32_s32": (1, 32),
    "vfmsd_lane_f64": (0, 0),
    "vfmsd_laneq_f64": (0, 1),
    "vfmss_lane_f32": (0, 1),
    "vfmss_laneq_f32": (0, 3),
    "vgetq_lane_u64": (0, 1),
    "vld3q_lane_s16": (0, 7),
}


def run(args, **options):
    env = dict(os.environ, RUSTC_BOOTSTRAP="1")
    return subprocess.run(args, capture_output=True, text=True, env=env, **options)


def is_vector(ty):
    # A 128-bit polynomial is a `u128` in the interface.
    return bool(VECTOR.match(ty)) or ty in ("f32", "f64", "u128")


def in_register(ty):
    return "uint8x16_t" if ty == "u128" else ty


class Function:
    def __init__(self, item, text):
        signature = item["inner"]["function"]["sig"]
        self.name = item["name"]
        self.is_unsafe = item["inner"]["function"]["header"]["is_unsafe"]
        self.features = []
        for attr in item["attrs"]:
            if isinstance(attr, dict) and "target_feature" in attr:
                self.features += attr["target_feature"]["enable"]
        declared = re.search(r"fn " + re.escape(self.name) + r"\s*<([^(]*)>\s*\(", text)
        self.consts = re.findall(r"const (\w+): (\w+)", declared[1]) if declared else []
        names = {name for name, _ in self.consts}
        args = [(name, type_name(ty)) for name, ty in signature["inputs"]]
        is_const = [n in names or n.startswith("const ") for n, _ in args]
        # The constants that a call can also pass as arguments.
        self.legacy = [i for i, c in enumerate(is_const) if c]
        self.args = [a for a, c in zip(args, is_const) if not c]
        self.ret = type_name(signature["output"]) if signature["output"] else "()"
        self.ranges = [self.range_of(name, ty, text) for name, ty in self.consts]

    def range_of(self, const, ty, text):
        if self.name in RANGES:
            return RANGES[self.name]
        bits = re.search(r"static_assert_uimm_bits!\(\s*" + const + r",\s*(\d+)\)", text)
        if bits:
            return 0, 2 ** int(bits[1]) - 1
        both = const + r"\s*>=\s*(-?\d+)\s*&&\s*" + const + r"\s*<=\s*(-?\d+)"
        ends = re.search(r"static_assert!\(\s*" + both, text)
        if ends:
            return int(ends[1]), int(ends[2])
        one = re.search(r"static_assert!\(\s*" + const + r"\s*==\s*(-?\d+)", text)
        if one:
            return int(one[1]), int(one[1])
        assert ty == "bool", f"no range for {const} of {self.name}"
        return 0, 1

    def values(self):
        return itertools.product(*[range(low, high + 1) for low, high in self.ranges])

    def generics(self, values):
        texts = [
            ["false", "true"][v] if ty == "bool" else str(v)
            for v, (_, ty) in zip(values, self.consts)
        ]
        return f"::<{', '.join(texts)}>" if texts else ""

    def registers(self, vectors=0, generals=0):
        """The registers of each argument if this many are taken before them."""
        out = []
        for _, ty in self.args:
            parts = LIST.match(ty)
            if parts:
                count = int(parts[4])
                out.append([f"v{vectors + i}" for i in range(count)])
                vectors += count
            elif is_vector(ty):
                out.append([f"v{vectors}"])
                vectors += 1
            else:
                out.append([f"x{generals}"])
                generals += 1
        return out

    def results(self):
        parts = LIST.match(self.ret)
        if parts:
            return [f"v{i}" for i in range(int(parts[4]))]
        if self.ret == "()":
            return []
        return ["v0"] if is_vector(self.ret) else ["x0"]


def type_name(ty):
    ((kind, value),) = ty.items()
    if kind == "resolved_path":
        return value["path"].split("::")[-1]
    if kind == "raw_pointer":
        return ("*mut " if value["is_mutable"] else "*const ") + type_name(value["type"])
    if kind == "tuple" and not value:
        return "()"
    return value


def functions(work, library):
    """The stable functions, from the documentation data of `core`."""
    command = ["rustdoc", TOOLCHAIN, "-Zunstable-options", "--output-format", "json"]
    command += ["--edition", "2024", "--crate-type", "lib", "--crate-name", "core"]
    command += ["-A", "warnings", "-o", str(work), str(library / "core/src/lib.rs")]
    made = run(command)
    if made.returncode:
        sys.exit(made.stderr[:2000])
    index = json.loads((work / "core.json").read_text())["index"]
    texts, found = {}, {}
    for item in index.values():
        inner, span = item["inner"], item.get("span")
        if not isinstance(inner, dict) or "function" not in inner or not span:
            continue
        file = span["filename"]
        is_arch = "core_arch" in file and ("/aarch64/" in file or "/arm_shared/" in file)
        level = (item.get("stability") or {}).get("level")
        if not is_arch or not isinstance(level, dict):
            continue
        if file not in texts:
            texts[file] = pathlib.Path(library / "core" / file).read_text().split("\n")
        lines = texts[file][span["begin"][0] - 1 : span["end"][0]]
        found[item["name"]] = Function(item, "\n".join(lines))
    return [found[name] for name in sorted(found)]


class Compiler:
    """Compiles wrappers around the functions and gives their instructions."""

    def __init__(self, work, with_others):
        self.work = work
        # Two more arguments keep the result and the first arguments in different registers.
        self.with_others = with_others
        self.count = itertools.count()

    def wrapper(self, number, function, values):
        args = [f"a{i}: {in_register(ty)}" for i, (_, ty) in enumerate(function.args)]
        if self.with_others:
            args = ["other: uint8x16_t", "more: u64"] + args
        passed = [
            f"std::mem::transmute(a{i})" if ty == "u128" else f"a{i}"
            for i, (_, ty) in enumerate(function.args)
        ]
        call = f"{function.name}{function.generics(values)}({', '.join(passed)})"
        if function.ret == "u128":
            call = f"std::mem::transmute({call})"
        ret = "" if function.ret == "()" else f" -> {in_register(function.ret)}"
        features = ",".join(function.features)
        return (
            f'#[unsafe(no_mangle)] #[target_feature(enable = "{features}")] '
            f'pub unsafe extern "C" fn w{number}({", ".join(args)}){ret} {{ unsafe {{ {call} }} }}'
        )

    def compile(self, wrappers):
        """The instructions of each wrapper."""
        part = self.work / f"wrappers{self.with_others}{next(self.count)}"
        lines = ["#![allow(improper_ctypes_definitions, unused)]", "use std::arch::aarch64::*;"]
        lines += [self.wrapper(n, f, v) for n, (f, v) in wrappers]
        part.with_suffix(".rs").write_text("\n".join(lines))
        command = ["rustc", TOOLCHAIN, "--edition", "2024", "--crate-type", "lib", "-O"]
        command += ["--emit", "asm", "-A", "warnings", "-C", "target-cpu=generic"]
        command += ["-C", f"target-feature={BASELINE}", "-C", "codegen-units=1"]
        command += ["-Z", "merge-functions=disabled"]
        command += ["-C", "llvm-args=-aarch64-neon-syntax=generic"]
        output = part.with_suffix(".s")
        done = run(command + ["-o", str(output), str(part.with_suffix(".rs"))])
        if done.returncode:
            sys.exit(done.stderr[:2000])
        found = {}
        blocks = re.finditer(r"^_w(\d+):\n(.*?)(?=^_w\d+:|\Z)", output.read_text(), re.M | re.S)
        for block in blocks:
            lines = [line.split(";")[0].strip() for line in block[2].split("\n")]
            lines = [re.sub(r"\s+", " ", line) for line in lines]
            code = [i for i in lines if i and not i.startswith(".") and not i.endswith(":")]
            found[int(block[1])] = code[: code.index("ret")]
        return found

    def all(self, wrappers):
        numbered = list(enumerate(wrappers))
        parts = [numbered[i : i + 350] for i in range(0, len(numbered), 350)]
        found = {}
        with concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
            for part in pool.map(self.compile, parts):
                found.update(part)
        return [found[n] for n in range(len(wrappers))]


def linear(function, samples, shown):
    """How a number depends on a constant: its index, the factor, and the offset."""
    order = sorted(range(len(function.consts)), key=lambda p: (p in shown, p))
    for p in order:
        points = sorted({(values[p], number) for values, number in samples})
        if len({x for x, _ in points}) != len(points):
            continue
        low, high = function.ranges[p]
        if len(points) == 1:
            x, y = points[0]
            if low != high and (y % x == 0 if x else y == 0):
                return p, y // x if x else 1, 0
            continue
        (x0, y0), (x1, y1) = points[:2]
        if y0 == y1 or (y1 - y0) % (x1 - x0):
            continue
        factor = (y1 - y0) // (x1 - x0)
        offset = y0 - factor * x0
        # rustc writes a shift by the whole width in another way.
        fits = [factor * x + offset == y for x, y in points]
        if all(fits) or len(fits) > 3 and all(fits[:-1]):
            return p, factor, offset
    return None


def forms(function, samples):
    """The forms of the code: instructions with `{n0}`, .. for the expressions of a list."""
    if not function.consts:
        return [(samples[0][1], [])] if samples else []
    groups = collections.defaultdict(list)
    for values, code in samples:
        shape = tuple(NUMBER.sub(lambda m: "#" * m[0].startswith("#") + "@", i) for i in code)
        numbers = [int(m[1] or m[2]) for i in code for m in NUMBER.finditer(i)]
        groups[shape].append((values, numbers, code))
    out = []
    for group in sorted(groups.values(), key=len, reverse=True):
        fits = []
        for j in range(len(group[0][1])):
            column = [(values, numbers[j]) for values, numbers, _ in group]
            fit = linear(function, column, [f[0] for f in fits if isinstance(f, tuple)])
            if fit is None and len({y for _, y in column}) > 1:
                break
            fits.append(column[0][1] if fit is None else fit)
        else:
            out.append(with_expressions(function, group[0][2], fits))
    return out


def with_expressions(function, code, fits):
    fits, used = iter(fits), []

    def put(number):
        fit, sign = next(fits), "#" * number[0].startswith("#")
        if not isinstance(fit, tuple):
            return f"{sign}{fit}"
        p, factor, offset = fit
        text = function.consts[p][0]
        if factor == -1:
            text = f"{offset} - {text}"
        elif (factor, offset) != (1, 0):
            text = f"{factor} * {text}" + (f" + {offset}" if offset else "")
        if text not in used:
            used.append(text)
        return sign + "{n" + str(used.index(text)) + "}"

    return [NUMBER.sub(put, i) for i in code], used


def expand(function, form, values):
    code, used = form
    names = {name: value for (name, _), value in zip(function.consts, values)}
    numbers = [eval(text, {}, names) for text in used]
    return [re.sub(r"\{n(\d)\}", lambda m: str(numbers[int(m[1])]), i) for i in code]


def rejected(work, cases):
    """The indices of the cases, lists of instructions, that the assembler rejects."""
    file, lines, owners = work / "forms.s", [".text"], [None]
    for n, code in enumerate(cases):
        lines += code
        owners += [n] * len(code)
    file.write_text("\n".join(lines) + "\n")
    command = ["xcrun", "clang", "-c", "-arch", "arm64", "-mcpu=apple-m4", "-ferror-limit=0"]
    done = run(command + ["-o", "/dev/null", str(file)])
    errors = re.finditer(r"forms\.s:(\d+):\d+: error", done.stderr)
    return {owners[int(e[1]) - 1] for e in errors}


def best_forms(work, wrappers, codes):
    """For each function and kind of wrapper, the form that is valid for the most values."""
    samples = collections.defaultdict(list)
    for kind, code in enumerate(codes):
        for (function, values), instructions in zip(wrappers, code):
            samples[function.name, kind].append((function, values, instructions))
    tries = []
    for (name, kind), found in samples.items():
        for form in forms(found[0][0], [(values, code) for _, values, code in found]):
            tries.append((name, kind, found[0][0], form, [values for _, values, _ in found]))
    cases = [(n, expand(t[2], t[3], v)) for n, t in enumerate(tries) for v in t[4]]
    bad = collections.Counter(cases[i][0] for i in rejected(work, [code for _, code in cases]))
    best = {}
    for n, (name, kind, function, form, _) in enumerate(tries):
        told = sum(any(re.search(rf"\b{c}\b", e) for e in form[1]) for c, _ in function.consts)
        key = (bad[n], -told, len(form[0]))
        if (name, kind) not in best or key < best[name, kind][0]:
            best[name, kind] = (key, form)
    return {key: form for key, (_, form) in best.items()}


def by_hand():
    """The bodies of the functions for which no instruction takes all values."""
    out = {}
    options = "options(pure, nomem, nostack, preserves_flags)"
    for sign, bits, high in itertools.product("su", (8, 16, 32), (False, True)):
        lanes, narrow = 64 // bits, {8: "b", 16: "h", 32: "s"}
        wide = f"{lanes}{ {8: 'h', 16: 's', 32: 'd'}[bits] }"
        source = f"{lanes * (1 + high)}{narrow[bits]}"
        operands = f"shll{'2' * high} {{r:v}}.{wide}, {{a:v}}.{source}, #"
        registers = "r = lateout(vreg) r, a = in(vreg) a"
        out[f"vshll_{'high_' * high}n_{sign}{bits}"] = [
            "let r;",
            f"if N == {bits} {{",
            f'    unsafe {{ asm!("{operands}{bits}", {registers}, {options}) }};',
            "} else {",
            f'    unsafe {{ asm!("{sign}{operands}{{n}}", {registers}, n = const N & {bits - 1}, {options}) }};',
            "}",
            "r",
        ]
    out["vshrd_n_s64"] = ["a >> if N == 64 { 63 } else { N }"]
    out["vshrd_n_u64"] = ["if N == 64 { 0 } else { a >> N }"]
    out["vsrad_n_s64"] = ["a.wrapping_add(vshrd_n_s64::<N>(b))"]
    out["vsrad_n_u64"] = ["a.wrapping_add(vshrd_n_u64::<N>(b))"]
    for sign in "su":
        call = f"vsri_n_{sign}64::<N>(transmute(a), transmute(b))"
        out[f"vsrid_n_{sign}64"] = [f"unsafe {{ transmute({call}) }}"]
    return out


def whole(register):
    """The name of the register of which a match of `REGISTER` names a part."""
    return ("v" if register[1] in "vbhsdq" else "x") + register[2]


def used_registers(code):
    operands = [instruction.partition(" ")[2] for instruction in code]
    return [whole(register) for text in operands for register in REGISTER.finditer(text)]


def class_of(name, is_general, code):
    """The class of the registers for an operand. An instruction takes a lane of 16 bits from the
    first sixteen vector registers."""
    is_low = any(f"{{{name}:v}}.h[" in line for line in code)
    return "reg" if is_general else "vreg_low16" if is_low else "vreg"


def quoted(code):
    return ", ".join('"' + i.replace("{ ", "{{ ").replace(" }", " }}") + '"' for i in code)


class Body:
    """The statements of a function."""

    def __init__(self, function, plain, others):
        self.function, self.plain, self.others = function, plain, others
        self.is_attribute = False
        pointers = [ty for _, ty in function.args if ty.startswith("*")]
        self.options = ["pure", "nomem", "nostack", "preserves_flags"]
        if any(ty.startswith("*mut") for ty in pointers):
            self.options = ["nostack", "preserves_flags"]
        elif pointers:
            self.options = ["readonly", "nostack", "preserves_flags"]

    def instruction(self):
        """The function as one instruction on its parameters: an attribute of the compiler, which
        has the ranges of the constants. `None` for the others, which need statements."""
        f = self.function
        types = [ty for _, ty in f.args] + [f.ret]
        if any(ty == "u128" or LIST.match(ty) for ty in types):
            return None
        if self.plain and not self.plain[0] and len(f.args) == 1:
            name, ty = f.args[0]
            return f"{{{name}}}" if is_vector(ty) and is_vector(f.ret) else None
        self.is_attribute = True
        text = self.one_result() or self.updated() or self.stored()
        self.is_attribute = False
        return text

    def lines(self):
        f = self.function
        converted = [
            f"let {name}: uint8x16_t = unsafe {{ transmute({name}) }};"
            for name, ty in f.args
            if ty == "u128"
        ]
        lines = self.one_result() or self.updated() or self.stored() or self.fixed()
        return converted + lines

    def one_result(self):
        """One instruction whose result goes to a register of its own."""
        if not self.others or len(self.others[0]) != 1 or len(self.function.results()) != 1:
            return None
        given = self.function.registers(1, 1)
        names = {r[0]: i for i, r in enumerate(given)}
        used = used_registers(self.others[0])
        result = self.function.results()[0]
        is_plain = all(len(r) == 1 for r in given) and used[:1] == [result]
        # The attribute has no other name for the result.
        is_plain &= not self.is_attribute or all(n != "r" for n, _ in self.function.args)
        if not is_plain or result in used[1:] or any(r not in names for r in used[1:]):
            return None
        name = "ret" if any(n == "r" for n, _ in self.function.args) else "r"
        operand = f"{name} = lateout({self.kind(self.function.ret)}) {name}"
        return self.with_names(self.others, given, [operand], name, lambda r, n: n > 0)

    def updated(self):
        """One instruction whose result replaces an operand."""
        if not self.plain or len(self.plain[0]) != 1 or len(self.function.results()) != 1:
            return None
        given = self.function.registers()
        names = {r[0]: i for i, r in enumerate(given)}
        used, result = used_registers(self.plain[0]), self.function.results()[0]
        if any(len(r) != 1 for r in given) or used[:1] != [result] or result[0] != "v":
            return None
        if any(r not in names for r in used):
            return None
        before, after = self.function.args[names[result]][1], self.function.ret
        # The operand of a statement has one type.
        has_type = is_vector(before) if self.is_attribute else in_register(before) == in_register(after)
        if not has_type:
            return None
        name = "ret" if any(n == "r" for n, _ in self.function.args) else "r"
        return self.with_names(self.plain, given, [], name, lambda r, n: True)

    def stored(self):
        if not self.plain or len(self.plain[0]) != 1 or self.function.results():
            return None
        given = self.function.registers()
        names = {r[0] for r in given}
        if any(len(r) != 1 for r in given) or any(
            r not in names for r in used_registers(self.plain[0])
        ):
            return None
        return self.with_names(self.plain, given, [], None, lambda r, n: True)

    def kind(self, ty):
        return "vreg" if is_vector(ty) else "reg"

    def with_names(self, form, given, operands, result, is_operand):
        """`form` with the registers replaced by the names of the arguments."""
        f, (code, used) = self.function, form
        names = {r[0]: f.args[i][0] for i, r in enumerate(given)}
        count = itertools.count()

        def put(register):
            r = whole(register)
            name = names[r] if is_operand(r, next(count)) else result
            return "{" + f"{name}:{register[1]}" + "}"

        mnemonic, _, rest = code[0].partition(" ")
        text = f"{mnemonic} {REGISTER.sub(put, rest)}"
        replaced = f.results()[0] if result and not operands else None
        for i, (name, ty) in enumerate(f.args):
            if given[i][0] == replaced:
                operands.append(f"{name} = inlateout(vreg) {name} => {result}")
            elif given[i][0] in used_registers(code):
                value = f"{name} as u32" if ty in NARROW else name
                kind = class_of(name, not is_vector(ty), [text])
                operands.append(f"{name} = in({kind}) {value}")
        if self.is_attribute:
            return self.with_ranges(text, used)
        asm = self.asm([text], operands, used, self.options)
        return asm if not result else self.returned(asm, [result])

    def with_ranges(self, text, used):
        """`text` with the constants and their ranges instead of the numbers of the expressions."""
        f = self.function
        text = quoted([text])[1:-1]
        for i, u in enumerate(used):
            text = text.replace(f"{{n{i}}}", f"{{{u}}}")
        for (name, _), (low, high) in zip(f.consts, f.ranges):
            checked = f"{name}:{low}..={high}}}"
            if name not in text:
                # A comment of the assembler, with the constant for its check.
                text += f" // {{{name}}}"
            text = text.replace(f"{name}}}", checked)
        return text

    def asm(self, code, operands, used, options):
        consts = [f"n{i} = const {text}" for i, text in enumerate(used)]
        parts = [quoted(code), *operands, *consts, f"options({', '.join(options)})"]
        return [f"unsafe {{ asm!({', '.join(parts)}) }};"]

    def returned(self, asm, names):
        ret = self.function.ret
        parts = LIST.match(ret)
        ty = re.sub(r"x\d_t$", "_t", ret) if parts else in_register(ret)
        narrow = ret in NARROW
        declared = [f"let {n}: {'u32' if narrow else ty};" for n in names]
        value = names[0]
        if parts:
            value = f"{ret}({', '.join(names)})"
        elif narrow:
            value += f" as {ret}"
        elif ret == "u128":
            value = f"unsafe {{ transmute({value}) }}"
        return declared + asm + [value]

    def fixed(self):
        """Any other code. It has the registers that rustc chose if some are a list, or if one has
        an argument and a result of different types."""
        f, (code, used) = self.function, self.plain
        results, places, taken = f.results(), [], set()
        mentioned = used_registers(code)
        for (name, ty), registers in zip(f.args, f.registers()):
            for j, r in enumerate(registers):
                value = f"{name}.{j}" if len(registers) > 1 else name
                value += " as u32" if ty in NARROW else ""
                own = re.sub(r"x\d_t$", "_t", ty) if len(registers) > 1 else in_register(ty)
                made = re.sub(r"x\d_t$", "_t", f.ret) if len(results) > 1 else in_register(f.ret)
                if r in results and {own, made} in ({"i32", "u32"}, {"i64", "u64"}):
                    value, own = f"{value} as {made}", made
                if r in results and (own == made or {own, made} <= NARROW):
                    places.append((r, "inlateout", f"{value} => r{results.index(r)}"))
                elif r in results:
                    places.append((r, "in", value))
                    places.append((r, "lateout", f"r{results.index(r)}"))
                elif r in mentioned:
                    places.append((r, "inlateout", f"{value} => _"))
                else:
                    continue
                taken.add(r)
        places += [(r, "lateout", f"r{i}") for i, r in enumerate(results) if r not in taken]
        others = set(mentioned) - taken - set(results)
        places += [(r, "out", "_") for r in sorted(others)]
        if len({r for r, *_ in places}) < len(places) or any("{ " in line for line in code):
            operands = [f'{way}("{r}") {value}' for r, way, value in places]
        else:
            code = [REGISTER.sub(lambda r: f"{{{whole(r)}:{r[1]}}}", line) for line in code]
            operands = [
                f"{r} = {way}({class_of(r, r[0] == 'x', code)}) {value}" for r, way, value in places
            ]
        sets_flags = any(i.split(" ")[0] in ("cmp", "fcmp", "tst") for i in code)
        options = [o for o in self.options if not (sets_flags and o == "preserves_flags")]
        asm = self.asm(code, operands, used, options)
        return self.returned(asm, [f"r{i}" for i in range(len(results))]) if results else asm


def unnoticed(work, all_functions, best):
    """The constants for which the assembler accepts a value outside of the range."""
    cases, owners = [], []
    for f in all_functions:
        form = best.get((f.name, 0))
        for p, (low, high) in enumerate(f.ranges):
            for x in (low - 1, high + 1):
                values = [r[0] for r in f.ranges]
                values[p] = x
                cases.append(expand(f, form, values))
                owners.append((f.name, p))
    bad = rejected(work, cases)
    return {owner for n, owner in enumerate(owners) if n not in bad}


TYPES = """\
// Made by `scripts/gen_neon.py` from the instructions that rustc emits for each function. A blank
// line ends an item: the compiler leaves out the functions that a program does not name.

use crate::arch::asm;
use crate::fmt;
use crate::mem::transmute;

macro_rules! vectors {
    ($($name:ident $len:literal $t:ty;)*) => { $(
        #[repr(simd)]
        #[derive(Copy, Clone)]
        pub struct $name([$t; $len]);

        impl fmt::Debug for $name {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                let mut tuple = f.debug_tuple(stringify!($name));
                self.0.iter().for_each(|e| {
                    tuple.field(e);
                });
                tuple.finish()
            }
        }
    )* };
}
vectors! {
@VECTORS@
}

macro_rules! lists {
    ($($name:ident $($part:ident)*;)*) => { $(
        #[repr(C)]
        #[derive(Copy, Clone, Debug)]
        pub struct $name($(pub $part),*);
    )* };
}
lists! {
@LISTS@
}
"""


def types():
    vectors, lists = [], []
    for width, bits in itertools.product((64, 128), (8, 16, 32, 64)):
        kinds = {"int": "i", "uint": "u"}
        kinds |= {"poly": "u"} if bits != 32 else {}
        kinds |= {"float": "f"} if bits != 8 else {}
        for kind, letter in kinds.items():
            name = f"{kind}{bits}x{width // bits}"
            vectors.append(f"    {name}_t {width // bits} {letter}{bits};")
            for count in (2, 3, 4):
                parts = " ".join([f"{name}_t"] * count)
                lists.append(f"    {name}x{count}_t {parts};")
    text = TYPES.replace("@VECTORS@", "\n".join(vectors))
    return text.replace("@LISTS@", "\n".join(lists))


def generate(library, out):
    with tempfile.TemporaryDirectory() as directory:
        work = pathlib.Path(directory)
        all_functions = functions(work, library)
        wrappers = [(f, v) for f in all_functions for v in f.values()]
        codes = [Compiler(work, others).all(wrappers) for others in (0, 1)]
        print(f"{len(all_functions)} functions, {len(wrappers)} calls")
        best = best_forms(work, wrappers, codes)
        silent, hand = unnoticed(work, all_functions, best), by_hand()
    text = types()
    for f in all_functions:
        generics = f"<{', '.join(f'const {c}: {ty}' for c, ty in f.consts)}>" if f.consts else ""
        args = ", ".join(f"{name}: {ty}" for name, ty in f.args)
        ret = "" if f.ret == "()" else f" -> {f.ret}"
        text += "\n"
        if f.legacy:
            legacy = ", ".join(map(str, f.legacy))
            text += f"#[rustc_legacy_const_generics({legacy})]\n"
        text += f'#[target_feature(enable = "{",".join(f.features)}")]\n'
        body = Body(f, best.get((f.name, 0)), best.get((f.name, 1)))
        instruction = None if f.name in hand else body.instruction()
        if instruction:
            text += f'#[rustc_intrinsic = "{instruction}"]\n'
        text += f"pub {'unsafe ' * f.is_unsafe}fn {f.name}{generics}({args}){ret}"
        if instruction:
            text += ";\n"
            continue
        text += " {\n"
        lines = []
        for p, ((const, _), (low, high)) in enumerate(zip(f.consts, f.ranges)):
            if (f.name, p) in silent or f.name.startswith("vshrd_n_"):
                message = f'"{const} must be in {low}..={high}"'
                test = f"{const} >= {low} && {const} <= {high}"
                lines.append(f"const {{ assert!({test}, {message}) }};")
        own = hand.get(f.name)
        lines += own or body.lines()
        text += "".join(f"    {line}\n" for line in lines) + "}\n"
    out.write_text(text)
    print(f"wrote {out}")


TEST = """\
#![allow(unused, non_snake_case, unused_unsafe)]
use std::arch::aarch64::*;

struct Rng(u64);

impl Rng {
    fn next(&mut self) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0.wrapping_mul(0x2545F4914F6CDD1D)
    }

    /// Elements of `size` bytes: any bits, or numbers at the limits.
    fn fill(&mut self, out: &mut [u8], size: usize, is_float: bool) {
        let bits = size as u32 * 8;
        let mode = self.next() % 4;
        for e in out.chunks_mut(size) {
            let k = (self.next() % 12) as usize;
            let (one, inf) = match size {
                2 => (0x3c00, 0x7c00),
                4 => (0x3f80_0000, 0x7f80_0000),
                _ => (0x3ff0 << 48, 0x7ff0 << 48),
            };
            let (sign, all) = (1 << (bits - 1), u64::MAX >> (64 - bits));
            let special = match is_float {
                true => [0, sign, inf, inf | sign, one, one | sign, 1, inf - 1, inf | 1, one + 1, one / 2, inf / 2][k],
                false => {
                    let n = u64::from(bits);
                    [0, 1, all, sign, sign - 1, 2, 3, all - 1, n, n - 1, n.wrapping_neg(), 0x55][k]
                }
            };
            let is_special = mode == 0 || self.next() % 3 == 0;
            let small = f64::from(self.next() as i32 >> 20) / 4.0;
            let v = match size {
                _ if is_special => special,
                8 if is_float && mode == 1 => small.to_bits(),
                4 if is_float && mode == 1 => (small as f32).to_bits().into(),
                2 if is_float && mode == 1 => 0x4000 | self.next() & 0x7ff,
                _ => self.next(),
            };
            e.copy_from_slice(&v.to_le_bytes()[..e.len()]);
        }
    }

    fn make<T: Copy>(&mut self, size: usize, is_float: bool) -> T {
        let mut bytes = [0u8; 80];
        self.fill(&mut bytes[..size_of::<T>()], size, is_float);
        unsafe { bytes.as_ptr().cast::<T>().read_unaligned() }
    }
}

/// The bits of a NaN are not specified.
fn add<T>(hash: &mut u64, v: &T, size: usize, is_float: bool) {
    let bytes = unsafe { std::slice::from_raw_parts((&raw const *v).cast::<u8>(), size_of::<T>()) };
    for e in bytes.chunks(size) {
        let mut b = [0u8; 8];
        b[..e.len()].copy_from_slice(e);
        let mut x = u64::from_le_bytes(b);
        let inf = [0, 0x7c00, 0x7f80_0000, 0, 0x7ff0 << 48][size / 2];
        if is_float && x & (u64::MAX >> (65 - size * 8)) > inf {
            x = u64::MAX;
        }
        for b in x.to_le_bytes() {
            *hash = (*hash ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
        }
    }
}
"""


def element(ty):
    """The size of an element, and whether it is a floating-point number."""
    parts = VECTOR.match(ty) or LIST.match(ty)
    if parts:
        return int(parts[2]) // 8, parts[1] == "float"
    bits = re.match(r"[iuf](\d+)$", ty)
    return (min(8, int(bits[1]) // 8) if bits else 1), ty.startswith("f")


def test_program(wrappers):
    """A program that prints a hash of the results of each call."""
    lines, calls = [], []
    for n, (f, values) in wrappers:
        setup, args, memory = [], [], []
        for i, (_, ty) in enumerate(f.args):
            size, is_float = element(ty.split(" ")[-1])
            flags = f"{size}, {str(is_float).lower()}"
            if ty.startswith("*"):
                setup.append(f"let mut m{i} = [0u8; 80]; r.fill(&mut m{i}, {flags});")
                memory.append(f"m{i}")
                args.append(f"m{i}.as{'_mut' * ('mut' in ty)}_ptr().cast()")
            else:
                setup.append(f"let a{i}: {ty} = r.make({flags});")
                args.append(f"a{i}")

        size, is_float = element(f.ret) if f.ret != "()" else (1, False)
        adds = [f"add(h, &{m}, 1, false);" for m in memory]
        adds.append(f"add(h, &v, {size}, {str(is_float).lower()});")
        call = f"let v = {f.name}{f.generics(values)}({', '.join(args)});"
        features = ",".join(f.features)
        lines.append(
            f'#[target_feature(enable = "{features}")] unsafe fn c{n}(r: &mut Rng, h: &mut u64) '
            f"{{ unsafe {{ {' '.join([*setup, call, *adds])} }} }}"
        )
        calls.append(f"(c{n}, {n})")
    lines.append(
        "fn main() {\n"
        f"    let all: &[(unsafe fn(&mut Rng, &mut u64), u32)] = &[{', '.join(calls)}];\n"
        "    for (f, n) in all {\n"
        "        let mut r = Rng(0x9e37_79b9_7f4a_7c15 ^ u64::from(*n));\n"
        "        let mut h = 0;\n"
        f"        (0..{ROUNDS}).for_each(|_| unsafe {{ f(&mut r, &mut h) }});\n"
        '        println!("{n} {h:x}");\n    }\n}'
    )
    return "\n".join(lines)


def compile_and_run(command, program, output):
    done = run(command + ["-o", str(output), str(program)])
    if done.returncode:
        return f"{command[0]}: {(done.stdout + done.stderr)[:1500]}", {}
    done = run([str(output)])
    results = dict(line.split() for line in done.stdout.split("\n") if line)
    return (f"exit code {done.returncode}" if done.returncode else None), results


def check(library, badc, flags):
    """Compares the calls of all functions with those of the reference."""
    rustc = ["rustc", TOOLCHAIN, "--edition", "2024", "-O", "-A", "warnings"]
    differ, count = [], 0
    with tempfile.TemporaryDirectory() as directory:
        work = pathlib.Path(directory)
        wrappers = list(enumerate((f, v) for f in functions(work, library) for v in f.values()))

        def part(k):
            program = work / f"part{k}.rs"
            program.write_text(TEST + test_program(wrappers[k::PARTS]))
            error, expected = compile_and_run(rustc, program, work / f"rustc{k}")
            if error:
                return error, []
            error, found = compile_and_run([badc, *flags], program, work / f"badc{k}")
            return error, [n for n in expected if found.get(n) != expected[n]]

        with concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
            for error, numbers in pool.map(part, range(PARTS)):
                count += error is not None
                if error:
                    print(error)
                differ += numbers
        calls = [wrappers[int(n)][1] for n in differ]
    print(f"{len(wrappers)} calls with {ROUNDS} rounds each, {len(differ)} differ, {count} errors")
    for f, values in calls[:40]:
        print(f"  {f.name}{f.generics(values)}")
    return 1 if differ or count else 0


def main(args):
    match args:
        case ["generate", library, *out] if len(out) < 2:
            return generate(pathlib.Path(library).resolve(), pathlib.Path(*out) if out else OUT)
        case ["check", library, badc, *flags]:
            return check(pathlib.Path(library), badc, flags)
    sys.exit(__doc__)


if __name__ == "__main__":
    sys.exit(main(sys.argv[1:]))
