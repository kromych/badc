"""Finds the assembly of functions of `core::arch::x86_64` in the code that rustc makes for them.

`derive` compiles a wrapper around each function for some values of its constants, and follows the
operands through the registers. A function that is one instruction gets a template, in the notation
of `code` in `gen_x86.py`: `vpaddd $0{$1}, $2, $3`. The others have to be defined by hand.
"""

import collections
import concurrent.futures
import itertools
import os
import re
import subprocess

JOBS = 3
WRAPPERS = 400
GENERAL = [
    *(tuple(f"{p}{n}{s}" for p, s in (("r", "x"), ("e", "x"), ("", "x"), ("", "l"))) for n in "acdb"),
    *((f"r{n}i", f"e{n}i", f"{n}i", f"{n}il") for n in "sd"),
    *((f"r{n}", f"r{n}d", f"r{n}w", f"r{n}b") for n in range(8, 16)),
]
# A name of a general register: the register, and the modifier for this part of it.
PARTS = {name: (names[0], m) for names in GENERAL for name, m in zip(names, ("", ":e", ":x", ":l"))}
ARGUMENTS = ("rdi", "rsi", "rdx", "rcx", "r8", "r9")
VIEWS = {128: ":x", 256: ":y", 512: ":z"}
NAMES = "|".join(sorted(PARTS, key=len, reverse=True))
REGISTER = re.compile(rf"\b([xyz]mm\d+|k[0-7]|{NAMES})\b")
# These read the register that they write to.
UPDATES = re.compile(
    r"vf(n?m|c?m)\w*\d*(add|sub)|vfc?maddc|vpternlog|vpdp|vpmadd52|vperm[ti]2|vpsh[lr]dv|vfixupimm"
    r"|vdpbf16|vpcompress|vpexpand|vp?gather"
)
MODES = {8: "{rn-sae}", 9: "{rd-sae}", 10: "{ru-sae}", 11: "{rz-sae}"}
SAMPLES = {
    "round_mode": (0, 1, 3),
    "rounding": (4, 8),
    "sae": (4, 8),
    "mantissas_sae": (4, 8),
    "extended_rounding": (4, 8),
    "imm8_scale": (1, 8),
}


def width(ty):
    """The bits of the vector register for a value of the type, or 0 for another register."""
    found = re.match(r"__m(128|256|512)", ty)
    return int(found[1]) if found else 128 if ty in ("f16", "f32", "f64") else 0


def samples(function):
    """Values that the constants can have. Most numbers differ from others in an instruction."""
    lists = []
    for kind, bits in function.checks:
        numbers = [n for n in (0, 1, 3, 5, 0x1B, 0x31, 0x53) if n < 1 << bits]
        lists.append(SAMPLES.get(kind, numbers))
    return list(itertools.product(*lists))


class Compiler:
    """Compiles wrappers with the reference rustc, for all features of each function."""

    def __init__(self, toolchain, target, directory):
        options = ["--edition", "2024", "--crate-type", "lib", "-O", "--emit", "asm", "-A", "warnings"]
        options += ["-C", "codegen-units=1", "-C", "llvm-args=-x86-asm-syntax=intel"]
        self.command = ["rustc", toolchain, "--target", target, *options, "-Zmerge-functions=disabled"]
        self.directory = directory

    def wrapper(self, number, function, values):
        args = ", ".join(f"a{i}: {ty}" for i, (_, ty) in enumerate(function.args))
        given = ", ".join(f"a{i}" for i in range(len(function.args)))
        constants = f"::<{', '.join(map(str, values))}>" if values else ""
        ret = "" if function.ret == "()" else f" -> {function.ret}"
        features = ",".join(dict.fromkeys([*function.features, "avx"]))
        return (
            f'#[unsafe(no_mangle)] #[target_feature(enable = "{features}")] pub unsafe extern "C" '
            f"fn w{number}({args}){ret} {{ unsafe {{ {function.name}{constants}({given}) }} }}"
        )

    def part(self, number, wrappers):
        source = self.directory / f"w{number}.rs"
        head = "#![feature(f16, stdarch_x86_avx512_f16)]\nuse std::arch::x86_64::*;\n"
        source.write_text(head + "\n".join(self.wrapper(*w) for w in wrappers))
        out = source.with_suffix(".s")
        env = dict(os.environ, RUSTC_BOOTSTRAP="1")
        made = subprocess.run([*self.command, "-o", out, source], capture_output=True, text=True, env=env)
        if made.returncode:
            raise SystemExit(made.stderr[:3000])
        code = {}
        for found in re.finditer(r"^w(\d+):\n(.*?)(?=^\.Lfunc_end)", out.read_text(), re.M | re.S):
            lines = [re.sub(r"\s+", " ", line.split("#")[0].strip()) for line in found[2].split("\n")]
            lines = [line for line in lines if line and line[0] != "." and line[-1] != ":"]
            code[int(found[1])] = lines
        return code

    def all(self, calls):
        """The instructions for each function and its constants."""
        calls = [(i, *call) for i, call in enumerate(calls)]
        parts = [calls[i : i + WRAPPERS] for i in range(0, len(calls), WRAPPERS)]
        code = {}
        with concurrent.futures.ThreadPoolExecutor(JOBS) as pool:
            for made in pool.map(lambda part: self.part(*part), enumerate(parts)):
                code.update(made)
        return [code[i] for i in range(len(calls))]


def split(operands):
    """The operands of an instruction."""
    return [o.strip() for o in re.split(r",(?![^\[{(]*[\]})])", operands) if o.strip()]


class Trace:
    """The values in the registers of a wrapper: parameters `$0`, results of instructions `%1`."""

    def __init__(self, function):
        self.function = function
        self.values, self.widths = {}, {}
        vectors, general = itertools.count(), iter(ARGUMENTS)
        for i, (_, ty) in enumerate(function.args):
            register = f"mm{next(vectors)}" if width(ty) else next(general)
            self.values[register], self.widths[f"${i}"] = f"${i}", width(ty)
        self.lines = []

    def register(self, name):
        """The register, and the bits of a vector register or the modifier of a general one."""
        if name[0] in "xyz":
            return name[1:], {"x": 128, "y": 256, "z": 512}[name[0]]
        return PARTS.get(name, (name, 0))

    def operand(self, text):
        """An operand that is read, with values instead of registers."""

        def value(found):
            register, part = self.register(found[1])
            value = self.values[register]
            if register[:2] == "mm":
                return value + self.view(value, part)
            is_address = "[" in text
            return value + (part if part and not is_address else "")

        return REGISTER.sub(value, text)

    def view(self, value, bits):
        return "" if self.widths[value] == bits else VIEWS[bits]

    def step(self, line):
        found = re.match(r"((?:\{vex\} )?\S+) ?(.*)", line)
        name, operands = found[1], split(found[2])
        registers = [REGISTER.fullmatch(re.sub(r" ?\{.*", "", o)) for o in operands]
        registers = [self.register(r[1]) if r else None for r in registers]
        is_move = re.fullmatch(r"kmov\w|movzx|mov|vmov(dqa|aps|apd|dqa64|dqa32)", name)
        if is_move and all(registers) and "{" not in line:
            self.values[registers[0][0]] = self.values[registers[1][0]]
            return
        sources = [self.operand(o) for o in operands[1:]]
        target = registers[0]
        if target is None:
            self.lines.append(f"{name} {', '.join([self.operand(operands[0]), *sources])}")
            return
        register, part = target
        mask = re.search(r"\{(k[0-7])\}", operands[0])
        clears = "{z}" in operands[0]
        mark = f"{{{self.values[mask[1]]}}}" + "{z}" * clears if mask else ""
        if mask and not clears and register[0] != "k" or UPDATES.match(name):
            value = self.values[register]
        else:
            value = f"%{len(self.lines) + 1}"
            self.widths[value] = part if register[:2] == "mm" else 0
            self.values[register] = value
        view = self.view(value, part) if register[:2] == "mm" else part or ""
        self.lines.append(f"{name} {', '.join([value + view + mark, *sources])}")

    def template(self, code):
        """The one instruction, or `None`."""
        try:
            for line in code:
                if line not in ("ret", "vzeroupper"):
                    self.step(line)
        except KeyError:
            return None
        if len(self.lines) != 1:
            return None
        ((line,), ret) = self.lines, self.function.ret
        if ret == "()":
            return line
        result = self.values.get("mm0" if width(ret) else "rax")
        if result == "%1":
            is_part = width(ret) != self.widths["%1"]
            line = line.replace("%1", "$r" + (VIEWS[self.widths["%1"]] if width(ret) and is_part else ""))
        elif result is None or not re.match(r"\S+ " + re.escape(result) + r"(?!\d)", line):
            return None
        # What is in the memory of the wrapper is not in that of the function.
        return None if "%" in line or "rip" in line else line


def with_constants(function, values, line):
    """The template for all values of the constants, from that for `values`."""
    for name, (kind, _), value in zip("CDE", function.checks, values):
        if kind in ("rounding", "extended_rounding"):
            old, new = ", " + MODES.get(value, "?"), f"${name}"
        elif kind in ("sae", "mantissas_sae"):
            old, new = ", {sae}", f"${name}"
        elif kind == "imm8_scale":
            old, new = f" {value}*", f" ${name}*"
        else:
            numbers = list(re.finditer(rf"(?<![\w$.%]){value}\b", line))
            if len(numbers) != 1:
                return None
            start, end = numbers[0].span()
            line = f"{line[:start]}${name}{line[end:]}"
            continue
        if line.count(old) != 1:
            return None
        line = line.replace(old, new)
    return line


def derive(functions, toolchain, target, directory):
    """The templates of the functions that are one instruction, by their names. For a function
    with constants two values at least have to agree, as rustc makes other code for some."""
    calls = [(f, values) for f in functions for values in samples(f)]
    code = Compiler(toolchain, target, directory).all(calls)
    found = collections.defaultdict(collections.Counter)
    for (f, values), lines in zip(calls, code):
        line = Trace(f).template(lines)
        line = line and with_constants(f, values, line)
        if line:
            found[f.name][line] += 1
    templates = {}
    for f in functions:
        best = found[f.name].most_common(1)
        needed = 2 if len(samples(f)) > 2 else 1
        if best and best[0][1] >= needed:
            templates[f.name] = best[0][0]
    return templates
