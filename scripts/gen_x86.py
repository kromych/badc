#!/usr/bin/env python3
"""Makes `src/rust/sema/core_prelude/arch_x86.rs`: the functions of `core::arch::x86_64`.

    scripts/gen_x86.py generate LIBRARY [OUT]
    scripts/gen_x86.py missing LIBRARY

LIBRARY is the directory `library` of the sources of a reference rustc (the component `rust-src`
has it). The names, the signatures, the features, and the ranges of the constants come from the
documentation data of `core`. What a function does is below, in one of these ways:

- `row` names the vector instruction in `src/badc_codegen/x86_simd.rs` and its operands: the
  parameters by their numbers, and a number for the immediate if that is not a constant of the
  function.
- `code` is an instruction that has no row, in assembly: `$0` is the first parameter, `$r` the
  result, and `$C` the constant.
- `vector` lists the elements of the result: parameters by their numbers, and zeros.
- `body` has the statements of a function, which name the parameters by their numbers in braces.

`missing` lists the stable functions of the reference that have no definition.
"""

import argparse
import itertools
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile

from _x86_templates import derive

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "src/rust/sema/core_prelude/arch_x86.rs"
TABLE = ROOT / "src/badc_codegen/x86_simd.rs"
TOOLCHAIN = "+1.101.0"
TARGET = "x86_64-unknown-linux-gnu"


class Function:
    """A stable function of the reference."""

    def __init__(self, item, text):
        function = item["inner"]["function"]
        self.name = item["name"]
        self.is_unsafe = function["header"]["is_unsafe"]
        self.features = []
        for attr in item["attrs"]:
            if isinstance(attr, dict) and "target_feature" in attr:
                self.features += attr["target_feature"]["enable"]
        declared = re.search(r"fn " + re.escape(self.name) + r"\s*<([^(]*)>\s*\(", text)
        self.consts = re.findall(r"const (\w+): (\w+)", declared[1]) if declared else []
        names = {name for name, _ in self.consts}
        args = [(name, type_name(ty)) for name, ty in function["sig"]["inputs"]]
        is_const = [name in names or name.startswith("const ") for name, _ in args]
        # The constants that a call can also pass as arguments.
        self.legacy = [i for i, c in enumerate(is_const) if c]
        self.args = [a for a, c in zip(args, is_const) if not c]
        output = function["sig"]["output"]
        self.ret = type_name(output) if output else "()"
        self.checks = [self.check_of(name, text) for name, _ in self.consts]

    def check_of(self, const, text):
        """How the reference checks the constant: the kind of the check, and its number."""
        bits = re.search(r"static_assert_uimm_bits!\(\s*" + const + r",\s*(\d+)\)", text)
        if bits:
            return "bits", int(bits[1])
        kind = re.search(r"static_assert_(\w+)!\(\s*" + const + r"\s*\)", text)
        # Some leave the check to a function that they call, and some take any count.
        others = {"ROUNDING": "rounding", "SAE": "sae", "SCALE": "imm8_scale", "IMM5": "bits"}
        is_passed = re.search(r"::<[^>]*\b" + const + r"\b", text.split(") ", 1)[1])
        others = others.get(const, "bits" if is_passed else "count")
        return kind[1] if kind else others, 5 if const == "IMM5" else 8


def type_name(ty):
    ((kind, value),) = ty.items()
    if kind == "resolved_path":
        return value["path"].split("::")[-1]
    if kind == "raw_pointer":
        return ("*mut " if value["is_mutable"] else "*const ") + type_name(value["type"])
    if kind == "borrowed_ref":
        return ("&mut " if value["is_mutable"] else "&") + type_name(value["type"])
    if kind == "tuple":
        return f"({', '.join(map(type_name, value))})"
    return value


class Interface:
    """The stable functions and constants, from the documentation data of `core`."""

    def __init__(self, library):
        with tempfile.TemporaryDirectory() as directory:
            command = ["rustdoc", TOOLCHAIN, "-Zunstable-options", "--output-format", "json"]
            command += ["--edition", "2024", "--crate-type", "lib", "--crate-name", "core"]
            command += ["--target", TARGET, "-A", "warnings", "-o", directory]
            env = dict(os.environ, RUSTC_BOOTSTRAP="1")
            made = subprocess.run(
                command + [str(library / "core/src/lib.rs")], capture_output=True, text=True, env=env
            )
            if made.returncode:
                sys.exit(made.stderr[:2000])
            index = json.loads((pathlib.Path(directory) / "core.json").read_text())["index"]
        self.functions, self.constants = {}, {}
        texts = {}
        for item in index.values():
            inner, span = item["inner"], item.get("span")
            level = (item.get("stability") or {}).get("level")
            if not isinstance(inner, dict) or not span or not isinstance(level, dict):
                continue
            file = span["filename"]
            if "core_arch" not in file or not re.search(r"/x86(_64)?/", file):
                continue
            if "constant" in inner:
                value = inner["constant"]["const"]["value"].replace("_", "")
                ty = type_name(inner["constant"]["type"])
                self.constants[item["name"]] = (ty, int(re.match(r"-?\d+", value)[0]))
            if "function" not in inner or not (item["name"].startswith("_") or "cmpx" in item["name"]):
                continue
            if file not in texts:
                texts[file] = (library / "core" / file).read_text().split("\n")
            lines = texts[file]
            text = "\n".join(lines[span["begin"][0] - 1 : span["end"][0]])
            self.functions[item["name"]] = Function(item, text)


# The definitions, by the names of the functions.
ROWS = {}
CODE = {}
VECTORS = {}
BODIES = {}
# The names among them that need not exist.
FAMILIES = set()
OPTIONS = {
    "value": "pure, nomem, nostack, preserves_flags",
    "flags": "pure, nomem, nostack",
    "effect": "nomem, nostack, preserves_flags",
    "read": "pure, readonly, nostack, preserves_flags",
    "write": "nostack, preserves_flags",
    "write flags": "nostack",
}


def is_defined(name):
    return any(name in known for known in (ROWS, CODE, VECTORS, BODIES))


def row(name, instruction, *operands):
    """The function is the instruction; without operands, it has the parameters in their order."""
    assert not is_defined(name), name
    ROWS[name] = (instruction, operands)


def code(name, text):
    """The function is this assembly. The result is in `$r` or, without that, in the first operand;
    `$&r` is in no register that another operand has."""
    assert not is_defined(name), name
    CODE[name] = text


def vector(name, *elements, count=None):
    """The function makes the vector with these elements, or with `count` copies of one."""
    assert not is_defined(name), name
    VECTORS[name] = (elements, count)


def body(name, *lines):
    assert not is_defined(name), name
    BODIES[name] = list(lines)


def asm(name, lines, operands, kind, result=None, before=(), checks=()):
    """The function is these instructions with these operands, some of which are in registers that
    an instruction demands."""
    lines = [lines] if isinstance(lines, str) else lines
    text = ", ".join([*(f'"{line}"' for line in lines), *operands, f"options({OPTIONS[kind]})"])
    lines = [*checks]
    if result:
        lines += [f"let {result};", *before, f"unsafe {{{{ asm!({text}) }}}};", result.split(":")[0]]
    else:
        lines += [*before, f"unsafe {{{{ asm!({text}) }}}};"]
    body(name, *lines)


# The intrinsic that makes a value of zeros.
ZERO = "zeroed"


LANES = {8: "b", 16: "w", 32: "d", 64: "q"}
WIDTHS = {128: ("_mm_", "128", "si128"), 256: ("_mm256_", "256", "si256")}


def integers():
    """The operations on integers that SSE has for 128 bits and AVX2 for 256."""
    for bits, (p, v, si) in WIDTHS.items():
        narrow = bits == 128
        for w, lane in LANES.items():
            row(f"{p}add_epi{w}", f"padd{lane}{v}")
            row(f"{p}sub_epi{w}", f"psub{lane}{v}")
            wide = narrow and w == 64
            row(f"{p}cmpeq_epi{w}", f"pcmpeq{lane}{'' if wide else v}")
            row(f"{p}cmpgt_epi{w}", f"pcmpgt{lane}{'' if wide else v}")
            if narrow and w < 64:
                row(f"{p}cmplt_epi{w}", f"pcmpgt{lane}{v}", 1, 0)
            double = {8: "bw", 16: "wd", 32: "dq", 64: "qdq"}[w]
            row(f"{p}unpacklo_epi{w}", f"punpckl{double}{v}")
            row(f"{p}unpackhi_epi{w}", f"punpckh{double}{v}")
        for w in (8, 16):
            row(f"{p}adds_epi{w}", f"padds{LANES[w]}{v}")
            row(f"{p}adds_epu{w}", f"paddus{LANES[w]}{v}")
            row(f"{p}subs_epi{w}", f"psubs{LANES[w]}{v}")
            row(f"{p}subs_epu{w}", f"psubus{LANES[w]}{v}")
            row(f"{p}avg_epu{w}", f"pavg{LANES[w]}{v}")
        for w in (8, 16, 32):
            row(f"{p}min_epi{w}", f"pmins{LANES[w]}{v}")
            row(f"{p}max_epi{w}", f"pmaxs{LANES[w]}{v}")
            row(f"{p}min_epu{w}", f"pminu{LANES[w]}{v}")
            row(f"{p}max_epu{w}", f"pmaxu{LANES[w]}{v}")
            row(f"{p}abs_epi{w}", f"pabs{LANES[w]}{v}")
            row(f"{p}sign_epi{w}", f"psign{LANES[w]}{v}")
        for name, instruction in {
            "mullo_epi16": "pmullw",
            "mullo_epi32": "pmulld",
            "mulhi_epi16": "pmulhw",
            "mulhi_epu16": "pmulhuw",
            "mulhrs_epi16": "pmulhrsw",
            "mul_epi32": "pmuldq",
            "mul_epu32": "pmuludq",
            "madd_epi16": "pmaddwd",
            "maddubs_epi16": "pmaddubsw",
            "sad_epu8": "psadbw",
            "packs_epi16": "packsswb",
            "packs_epi32": "packssdw",
            "packus_epi16": "packuswb",
            "packus_epi32": "packusdw",
            "hadd_epi16": "phaddw",
            "hadd_epi32": "phaddd",
            "hadds_epi16": "phaddsw",
            "hsub_epi16": "phsubw",
            "hsub_epi32": "phsubd",
            "hsubs_epi16": "phsubsw",
            "shuffle_epi8": "pshufb",
            "alignr_epi8": "palignr",
            "blend_epi16": "pblendw",
            "mpsadbw_epu8": "mpsadbw",
            "blendv_epi8": "pblendvb",
            "movemask_epi8": "pmovmskb",
        }.items():
            row(p + name, instruction + v)
        row(f"{p}and_{si}", f"pand{v}" if narrow else "andsi256")
        row(f"{p}andnot_{si}", f"pandn{v}" if narrow else "andnotsi256")
        row(f"{p}or_{si}", f"por{v}")
        row(f"{p}xor_{si}", f"pxor{v}")
        w = "" if narrow else "256"
        row(f"{p}shuffle_epi32", f"pshufd{w}")
        row(f"{p}shufflehi_epi16", f"pshufhw{w}")
        row(f"{p}shufflelo_epi16", f"pshuflw{w}")
        for name, instruction, widths in (
            ("sll", "psll", (16, 32, 64)),
            ("srl", "psrl", (16, 32, 64)),
            ("sra", "psra", (16, 32)),
        ):
            for w in widths:
                row(f"{p}{name}_epi{w}", f"{instruction}{LANES[w]}{v}")
                row(f"{p}{name}i_epi{w}", f"{instruction}{LANES[w]}i{v}")
        whole = "si128" if narrow else "epi128"
        for name in (f"slli_{si}", f"bslli_{whole}"):
            row(p + name, f"pslldqi{v}")
        for name in (f"srli_{si}", f"bsrli_{whole}"):
            row(p + name, f"psrldqi{v}")
        for kind, sign in (("epi", "s"), ("epu", "z")):
            for a, b in ((8, 16), (8, 32), (8, 64), (16, 32), (16, 64), (32, 64)):
                row(f"{p}cvt{kind}{a}_epi{b}", f"pmov{sign}x{LANES[a]}{LANES[b]}{v}")
        n = {(32, 128): "4si", (64, 128): "2di", (32, 256): "8si", (64, 256): "4di"}
        for w in (32, 64):
            row(f"{p}sllv_epi{w}", f"psllv{n[w, bits]}")
            row(f"{p}srlv_epi{w}", f"psrlv{n[w, bits]}")
        row(f"{p}srav_epi32", f"psrav{n[32, bits]}")
        for w, lane in LANES.items():
            row(f"{p}broadcast{lane}_epi{w}", f"pbroadcast{lane}{v}")
        row(f"{p}blend_epi32", "blendps" + ("" if narrow else "256"))
        row(f"{p}loadu_{si}", f"loaddqu{'' if narrow else 256}")
        row(f"{p}lddqu_{si}", f"loaddqu{'' if narrow else 256}")
        row(f"{p}storeu_{si}", f"storedqu{'' if narrow else 256}")
        body(f"{p}load_{si}", "unsafe {{ *{0} }}")
        body(f"{p}store_{si}", "unsafe {{ *{0} = {1} }}")
    row("_mm_minpos_epu16", "phminposuw128")
    row("_mm256_permutevar8x32_epi32", "permvarsi256")
    row("_mm256_permutevar8x32_ps", "permvarsi256")
    row("_mm256_permute4x64_epi64", "permdi256")
    row("_mm256_permute4x64_pd", "permdi256")
    for name in ("permute2x128_si256", "permute2f128_si256", "permute2f128_ps", "permute2f128_pd"):
        row(f"_mm256_{name}", "permti256")
    row("_mm256_broadcastsd_pd", "pbroadcastq256")
    row("_mm256_broadcastss_ps", "pbroadcastd256")
    row("_mm_broadcastsd_pd", "pbroadcastq128")
    row("_mm_broadcastss_ps", "pbroadcastd128")
    row("_mm256_broadcastsi128_si256", "concat128i256", 0, 0)
    row("_mm_broadcastsi128_si256", "concat128i256", 0, 0)


def floats():
    """The operations on floating-point numbers that SSE has for 128 bits and AVX for 256."""
    predicates = {"eq": 0, "lt": 1, "le": 2, "unord": 3, "neq": 4, "nlt": 5, "nle": 6, "ord": 7}
    for bits, (p, v, _) in WIDTHS.items():
        v = "" if bits == 128 else v
        for t in ("ps", "pd"):
            for name in ("add", "sub", "mul", "div", "min", "max", "sqrt", "addsub", "hadd", "hsub"):
                row(f"{p}{name}_{t}", f"{name}{t}{v}")
            for name, instruction in {
                "and": "andps",
                "andnot": "andnps",
                "or": "orps",
                "xor": "xorps",
                "movemask": f"movmsk{t}",
                "unpacklo": f"unpckl{t}",
                "unpackhi": f"unpckh{t}",
                "shuffle": f"shuf{t}",
                "blend": f"blend{t}",
                "blendv": f"blendv{t}",
                "permute": f"vpermil{t}",
                "permutevar": f"vpermilvar{t}",
                "cmp": f"cmp{t}",
                "round": f"round{t}",
                "loadu": "loaddqu",
                "storeu": "storedqu",
                "testz": f"vtestz{t}",
                "testc": f"vtestc{t}",
                "testnzc": f"vtestnzc{t}",
            }.items():
                row(f"{p}{name}_{t}", f"{instruction}{v}")
            row(f"{p}floor_{t}", f"round{t}{v}", 0, "9")
            row(f"{p}ceil_{t}", f"round{t}{v}", 0, "10")
            body(f"{p}load_{t}", "unsafe {{ *{0}.cast() }}")
            body(f"{p}store_{t}", "unsafe {{ *{0}.cast() = {1} }}")
        row(f"{p}movehdup_ps", f"movshdup{v}")
        row(f"{p}moveldup_ps", f"movsldup{v}")
        row(f"{p}movedup_pd", f"unpcklpd{v}", 0, 0)
        row(f"{p}dp_ps", f"dpps{v}")
        row(f"{p}rcp_ps", f"rcpps{v}")
        row(f"{p}rsqrt_ps", f"rsqrtps{v}")
        row(f"{p}cvtepi32_ps", f"cvtdq2ps{v}")
        row(f"{p}cvtepi32_pd", f"cvtdq2pd{v}")
        row(f"{p}cvtps_epi32", f"cvtps2dq{v}")
        row(f"{p}cvttps_epi32", f"cvttps2dq{v}")
        row(f"{p}cvtpd_epi32", f"cvtpd2dq{v}")
        row(f"{p}cvttpd_epi32", f"cvttpd2dq{v}")
        row(f"{p}cvtps_pd", f"cvtps2pd{v}")
        row(f"{p}cvtpd_ps", f"cvtpd2ps{v}")
        row(f"{p}cvtph_ps", f"vcvtph2ps{v}")
        row(f"{p}cvtps_ph", f"vcvtps2ph{v}")
        for t in ("ps", "pd"):
            for name in ("fmadd", "fmsub", "fnmadd", "fnmsub", "fmaddsub", "fmsubadd"):
                row(f"{p}{name}_{t}", f"v{name}231{t}{v}", 2, 0, 1)
    row("_mm_dp_pd", "dppd")
    for t, s in (("ps", "ss"), ("pd", "sd")):
        for name in ("add", "sub", "mul", "div", "min", "max", "round", "cmp"):
            row(f"_mm_{name}_{s}", f"{name}{s}")
        row(f"_mm_floor_{s}", f"round{s}", 0, 1, "1")
        row(f"_mm_ceil_{s}", f"round{s}", 0, 1, "2")
        for name, n in predicates.items():
            row(f"_mm_cmp{name}_{t}", f"cmp{t}", 0, 1, str(n))
            row(f"_mm_cmp{name}_{s}", f"cmp{s}", 0, 1, str(n))
        for name, opposite in {"gt": "lt", "ge": "le", "ngt": "nlt", "nge": "nle"}.items():
            row(f"_mm_cmp{name}_{t}", f"cmp{t}", 1, 0, str(predicates[opposite]))
            # The other lanes are those of the first parameter.
            made = f"_mm_cmp{opposite}_{s}({{1}}, {{0}})"
            body(f"_mm_cmp{name}_{s}", f"_mm_move_{s}({{0}}, {made})")
        for name, op in {"eq": "==", "ge": ">=", "gt": ">", "le": "<=", "lt": "<", "neq": "!="}.items():
            for kind in ("comi", "ucomi"):
                body(f"_mm_{kind}{name}_{s}", f"({{0}}.0[0] {op} {{1}}.0[0]) as i32")
        for name in ("fmadd", "fmsub", "fnmadd", "fnmsub"):
            row(f"_mm_{name}_{s}", f"v{name}{s}3")
        row(f"_mm_move_{s}", f"blend{t}", 0, 1, "1")
        n = {"ss": 32, "sd": 64}[s]
        for name in (f"cvt{s}_si32", f"cvtt{s}_si32"):
            row(f"_mm_{name}", f"{name.split('_')[0]}2si")
        for name in (f"cvt{s}_si64", f"cvtt{s}_si64", f"cvt{s}_si64x", f"cvtt{s}_si64x"):
            if s == "sd" or not name.endswith("x"):
                row(f"_mm_{name}", f"{name.split('_')[0]}2si64")
        row(f"_mm_cvtsi32_{s}", f"cvtsi2{s}")
        row(f"_mm_cvtsi64_{s}", f"cvtsi642{s}")
        body(f"_mm_cvt{s}_f{n}", "{0}.0[0]")
        body(f"_mm256_cvt{s}_f{n}", "{0}.0[0]")
    row("_mm_cvtsi64x_sd", "cvtsi642sd")
    row("_mm_cvt_si2ss", "cvtsi2ss")
    row("_mm_cvt_ss2si", "cvtss2si")
    row("_mm_cvtt_ss2si", "cvttss2si")
    row("_mm_cvtsd_ss", "cvtsd2ss")
    row("_mm_cvtss_sd", "cvtss2sd")
    row("_mm_sqrt_ss", "sqrtss")
    body("_mm_sqrt_sd", "_mm_move_sd({0}, _mm_sqrt_pd(_mm_unpacklo_pd({1}, {1})))")
    row("_mm_rcp_ss", "rcpss")
    row("_mm_rsqrt_ss", "rsqrtss")
    row("_mm_insert_ps", "insertps128")
    row("_mm_movehl_ps", "unpckhpd", 1, 0)
    row("_mm_movelh_ps", "unpcklpd")
    for bits, (p, v, si) in WIDTHS.items():
        for name in ("testz", "testc", "testnzc"):
            row(f"{p}{name}_{si}", f"p{name}{v}")
    row("_mm_test_all_zeros", "ptestz128")
    row("_mm_test_mix_ones_zeros", "ptestnzc128")
    body("_mm_test_all_ones", "_mm_testc_si128({0}, _mm_cmpeq_epi32({0}, {0}))")
    body(
        "_MM_TRANSPOSE4_PS",
        "let (a, b) = (_mm_unpacklo_ps(*{0}, *{1}), _mm_unpackhi_ps(*{0}, *{1}));",
        "let (c, d) = (_mm_unpacklo_ps(*{2}, *{3}), _mm_unpackhi_ps(*{2}, *{3}));",
        "(*{0}, *{1}) = (_mm_movelh_ps(a, c), _mm_movehl_ps(c, a));",
        "(*{2}, *{3}) = (_mm_movelh_ps(b, d), _mm_movehl_ps(d, b));",
    )


def parts():
    """Constants, elements, and the halves of vectors."""
    for p, ps, pd, si in (("_mm_", 4, 2, "si128"), ("_mm256_", 8, 4, "si256")):
        for t in ("ps", "pd", si):
            code(f"{p}setzero_{t}", ZERO)
            code(f"{p}undefined_{t}", ZERO)
        counts = {"ps": ps, "pd": pd, "epi8": 8 * pd, "epi16": 4 * pd, "epi32": ps, "epi64x": pd}
        for t, n in counts.items():
            vector(f"{p}set1_{t}", 0, count=n)
            vector(f"{p}set_{t}", *reversed(range(n)))
            if (p, t) != ("_mm_", "epi64x"):
                vector(f"{p}setr_{t}", *range(n))
    vector("_mm_set_ps1", 0, count=4)
    vector("_mm_set_pd1", 0, count=2)
    vector("_mm_set_ss", 0, "0", "0", "0")
    vector("_mm_set_sd", 0, "0")
    for p, si in (("_mm_", "si128"), ("_mm256_", "si256")):
        for a, b in itertools.permutations(("ps", "pd", si), 2):
            code(f"{p}cast{a}_{b}", "$0")
    for a, b in (("ps128", "ps256"), ("pd128", "pd256"), ("si128", "si256")):
        row(f"_mm256_cast{a}_{b}", "si256_si")
        row(f"_mm256_zext{a}_{b}", "si256_si")
        row(f"_mm256_cast{b}_{a}", "extract128i256", 0, "0")
    for name in ("extracti128_si256", "extractf128_si256", "extractf128_ps", "extractf128_pd"):
        row(f"_mm256_{name}", "extract128i256")
    for name in ("inserti128_si256", "insertf128_si256", "insertf128_ps", "insertf128_pd"):
        row(f"_mm256_{name}", "insert128i256")
    for m, t in (("m128", "ps"), ("m128d", "pd"), ("m128i", "si256")):
        row(f"_mm256_set_{m}", "concat128i256", 1, 0)
        row(f"_mm256_setr_{m}", "concat128i256", 0, 1)
        u = "si128" if t == "si256" else t
        halves = f"_mm_loadu_{u}({{0}}), _mm_loadu_{u}({{1}})"
        body(f"_mm256_loadu2_{m}", f"unsafe {{{{ _mm256_set_{m}({halves}) }}}}")
        body(
            f"_mm256_storeu2_{m}",
            f"unsafe {{{{ _mm_storeu_{u}({{1}}, _mm256_extractf128_{t}::<0>({{2}})) }}}};",
            f"unsafe {{{{ _mm_storeu_{u}({{0}}, _mm256_extractf128_{t}::<1>({{2}})) }}}}",
        )
    body("_mm256_broadcast_ps", "_mm256_set_m128(*{0}, *{0})")
    body("_mm256_broadcast_pd", "_mm256_set_m128d(*{0}, *{0})")
    body("_mm256_broadcast_ss", "_mm256_set1_ps(*{0})")
    body("_mm256_broadcast_sd", "_mm256_set1_pd(*{0})")
    body("_mm_broadcast_ss", "_mm_set1_ps(*{0})")
    # Elements.
    row("_mm_extract_epi8", "vec_ext_v16qi")
    row("_mm_extract_epi16", "vec_ext_v8hi")
    row("_mm_extract_epi32", "vec_ext_v4si")
    row("_mm_extract_epi64", "vec_ext_v2di")
    row("_mm_extract_ps", "vec_ext_v4si")
    row("_mm_insert_epi8", "vec_set_v16qi")
    row("_mm_insert_epi16", "vec_set_v8hi")
    row("_mm_insert_epi32", "vec_set_v4si")
    row("_mm_insert_epi64", "vec_set_v2di")
    for w in (8, 16, 32, 64):
        elem = f"u{w}" if w < 32 else f"i{w}"
        ret = " as i32" if w < 32 else ""
        lanes = f"unsafe {{{{ transmute::<_, [{elem}; {256 // w}]>({{0}}) }}}};"
        body(f"_mm256_extract_epi{w}", "{CHECKS}", f"let lanes = {lanes}", f"lanes[{{C}} as usize]{ret}")
        body(
            f"_mm256_insert_epi{w}",
            "{CHECKS}",
            f"let mut lanes = {lanes.replace(f'[u{w}', f'[i{w}')}",
            "lanes[{C} as usize] = {1};",
            "unsafe {{ transmute(lanes) }}",
        )
    vector("_mm_cvtsi32_si128", 0, "0", "0", "0")
    body("_mm_cvtsi128_si32", "{0}.0[0] as i32")
    body("_mm256_cvtsi256_si32", "{0}.0[0] as i32")
    vector("_mm_cvtsi64_si128", 0, "0")
    vector("_mm_cvtsi64x_si128", 0, "0")
    for name in ("cvtsi128_si64", "cvtsi128_si64x"):
        body(f"_mm_{name}", "{0}.0[0]")
    row("_mm_move_epi64", "movq128")


def memory():
    for name in ("load1_ps", "load_ps1"):
        body(f"_mm_{name}", "unsafe {{ _mm_set1_ps(*{0}) }}")
    for name in ("load1_pd", "load_pd1", "loaddup_pd"):
        body(f"_mm_{name}", "unsafe {{ _mm_set1_pd(*{0}) }}")
    body("_mm_load_ss", "unsafe {{ _mm_set_ss(*{0}) }}")
    body("_mm_load_sd", "unsafe {{ _mm_set_sd(*{0}) }}")
    body("_mm_loadr_ps", "let a = unsafe {{ _mm_load_ps({0}) }};", "_mm_shuffle_ps::<27>(a, a)")
    body("_mm_loadr_pd", "let a = unsafe {{ _mm_load_pd({0}) }};", "_mm_shuffle_pd::<1>(a, a)")
    body("_mm_loadh_pd", "unsafe {{ {T}([{0}.0[0], *{1}]) }}")
    body("_mm_loadl_pd", "unsafe {{ {T}([*{1}, {0}.0[1]]) }}")
    body("_mm_loadl_epi64", "unsafe {{ {T}([{0}.cast::<i64>().read_unaligned(), 0]) }}")
    body("_mm_loadu_si64", "unsafe {{ {T}([{0}.cast::<i64>().read_unaligned(), 0]) }}")
    body("_mm_loadu_si32", "unsafe {{ _mm_cvtsi32_si128({0}.cast::<i32>().read_unaligned()) }}")
    body(
        "_mm_loadu_si16",
        "unsafe {{ _mm_cvtsi32_si128(i32::from({0}.cast::<u16>().read_unaligned())) }}",
    )
    body("_mm_store_ss", "unsafe {{ *{0} = {1}.0[0] }}")
    body("_mm_store_sd", "unsafe {{ *{0} = {1}.0[0] }}")
    body("_mm_storel_pd", "unsafe {{ *{0} = {1}.0[0] }}")
    body("_mm_storeh_pd", "unsafe {{ *{0} = {1}.0[1] }}")
    for name in ("store1_ps", "store_ps1"):
        body(f"_mm_{name}", "unsafe {{ _mm_store_ps({0}, _mm_shuffle_ps::<0>({1}, {1})) }}")
    for name in ("store1_pd", "store_pd1"):
        body(f"_mm_{name}", "unsafe {{ _mm_store_pd({0}, _mm_unpacklo_pd({1}, {1})) }}")
    body("_mm_storer_ps", "unsafe {{ _mm_store_ps({0}, _mm_shuffle_ps::<27>({1}, {1})) }}")
    body("_mm_storer_pd", "unsafe {{ _mm_store_pd({0}, _mm_shuffle_pd::<1>({1}, {1})) }}")
    body("_mm_storel_epi64", "unsafe {{ {0}.cast::<i64>().write_unaligned({1}.0[0]) }}")
    body("_mm_storeu_si64", "unsafe {{ {0}.cast::<i64>().write_unaligned({1}.0[0]) }}")
    body("_mm_storeu_si32", "unsafe {{ {0}.cast::<i32>().write_unaligned({1}.0[0] as i32) }}")
    body("_mm_storeu_si16", "unsafe {{ {0}.cast::<i16>().write_unaligned({1}.0[0] as i16) }}")
    # Transfers past the caches, which are weakly ordered.
    for name, instruction in {
        "_mm_stream_ps": "movntps",
        "_mm_stream_pd": "movntpd",
        "_mm_stream_si128": "movntdq",
        "_mm_stream_ss": "movntss",
        "_mm_stream_sd": "movntsd",
        "_mm_stream_si64": "movnti",
        "_mm256_stream_ps": "vmovntps",
        "_mm256_stream_pd": "vmovntpd",
        "_mm256_stream_si256": "vmovntdq",
    }.items():
        code(name, f"{instruction} [$0], $1")
    code("_mm_stream_si32", "movnti [$0], $1:e")
    code("_mm_stream_load_si128", "movntdqa $r, [$0]")
    code("_mm256_stream_load_si256", "vmovntdqa $r, [$0]")
    asm(
        "_mm_maskmoveu_si128",
        "maskmovdqu {{a}}, {{m}}",
        ["a = in(xmm_reg) {0}", "m = in(xmm_reg) {1}", 'in("rdi") {2}'],
        "write",
    )
    for p in ("_mm_", "_mm256_"):
        for t, instruction in {
            "ps": "vmaskmovps",
            "pd": "vmaskmovpd",
            "epi32": "vpmaskmovd",
            "epi64": "vpmaskmovq",
        }.items():
            code(f"{p}maskload_{t}", f"{instruction} $r, $1, [$0]")
            code(f"{p}maskstore_{t}", f"{instruction} [$0], $1, $2")
    gathers()


def gathers():
    """Each function has the scale of the indexes as a constant. The instruction clears the mask,
    and none of its three vector registers can be another one of them."""
    names = {"epi32": "vpgather{}d", "epi64": "vpgather{}q", "ps": "vgather{}ps", "pd": "vgather{}pd"}
    for p, bits in (("_mm_", 128), ("_mm256_", 256)):
        for i, t in ((i, t) for i in (32, 64) for t in names):
            size = 32 if t in ("epi32", "ps") else 64
            instruction = names[t].format("d" if i == 32 else "q")
            # The vector with the larger elements has the width of the function's name.
            index, value = (bits if i >= size else 128, bits if size >= i else 128)
            index, value = ({128: "xmm_reg", 256: "ymm_reg"}[w] for w in (index, value))
            asm(
                f"{p}mask_i{i}gather_{t}",
                f"{instruction} {{{{r}}}}, [{{{{p}}}} + {{{{i}}}}*{{{{s}}}}], {{{{m}}}}",
                [
                    f"r = inout({value}) {{0}} => r",
                    "p = in(reg) {1}",
                    f"i = in({index}) {{2}}",
                    f"m = inout({value}) {{3}} => _",
                    "s = const SCALE",
                ],
                "read",
                "r",
                checks=["{CHECKS}"],
            )
            q, si = ("_mm256_", "si256") if value == "ymm_reg" else ("_mm_", "si128")
            zero, ones = f"{q}setzero_{si}()", f"{q}set1_epi32(-1)"
            if not t.startswith("epi"):
                zero, ones = f"{q}setzero_{t}()", f"{q}cast{si}_{t}({ones})"
            call = f"{p}mask_i{i}gather_{t}::<SCALE>({zero}, {{0}}, {{1}}, {ones})"
            body(f"{p}i{i}gather_{t}", f"unsafe {{{{ {call} }}}}")


def scalars():
    """The functions on general registers, and those that control the processor."""
    for w, x in ((32, ":e"), (64, "")):
        t = f"u{w}"
        body(f"_andn_{t}", "!{0} & {1}")
        body(f"_blsi_{t}", "{0} & {0}.wrapping_neg()")
        body(f"_blsmsk_{t}", "{0} ^ {0}.wrapping_sub(1)")
        body(f"_blsr_{t}", "{0} & {0}.wrapping_sub(1)")
        body(f"_blcfill_{t}", "{0} & {0}.wrapping_add(1)")
        body(f"_blci_{t}", "{0} | !{0}.wrapping_add(1)")
        body(f"_blcic_{t}", "!{0} & {0}.wrapping_add(1)")
        body(f"_blcmsk_{t}", "{0} ^ {0}.wrapping_add(1)")
        body(f"_blcs_{t}", "{0} | {0}.wrapping_add(1)")
        body(f"_blsfill_{t}", "{0} | {0}.wrapping_sub(1)")
        body(f"_blsic_{t}", "!{0} | {0}.wrapping_sub(1)")
        body(f"_t1mskc_{t}", "!{0} | {0}.wrapping_add(1)")
        body(f"_tzmsk_{t}", "!{0} & {0}.wrapping_sub(1)")
        body(
            f"_bextri_{t}",
            "{CHECKS}",
            "let (start, len) = ({C} as u32 & 0xff, {C} as u32 >> 8 & 0xff);",
            f"let a = if start < {w} {{{{ {{0}} >> start }}}} else {{{{ 0 }}}};",
            f"if len < {w} {{{{ a & ((1 << len) - 1) }}}} else {{{{ a }}}}",
        )
        code(f"_tzcnt_{t}", f"tzcnt $r{x}, $0{x}")
        code(f"_mm_tzcnt_{w}", f"tzcnt $r{x}, $0{x}")
        code(f"_lzcnt_{t}", f"lzcnt $r{x}, $0{x}")
        for name, instruction in {
            "_bextr2_": "bextr",
            "_bzhi_": "bzhi",
            "_pdep_": "pdep",
            "_pext_": "pext",
        }.items():
            code(f"{name}{t}", f"{instruction} $r{x}, $0{x}, $1{x}")
        cast = " as u64" if w == 64 else ""
        body(f"_bextr_{t}", f"_bextr2_{t}({{0}}, (({{1}} & 0xff) | (({{2}} & 0xff) << 8)){cast})")
        body(f"_popcnt{w}", "{0}.count_ones() as i32")
        double = f"u{2 * w}"
        body(
            f"_mulx_{t}",
            f"let product = {{0}} as {double} * {{1}} as {double};",
            f"*{{2}} = (product >> {w}) as {t};",
            f"product as {t}",
        )
        for name, operation in {
            "_addcarry_": "adc",
            "_addcarryx_": "adc",
            "_subborrow_": "sbb",
        }.items():
            body(
                name + t,
                "let (carry, sum): (u8, _);",
                f'unsafe {{{{ asm!("add {{{{c}}}}, 255", "{operation} {{{{a{x}}}}}, {{{{b{x}}}}}", "setc {{{{c}}}}", '
                f"c = inout(reg_byte) {{0}} => carry, a = inout(reg) {{1}} => sum, b = in(reg) {{2}}, "
                f"options({OPTIONS['flags']})) }}}};",
                "*{3} = sum;",
                "carry",
            )
        size, suffix = ("qword", "64") if w == 64 else ("dword", "")
        for name, instruction in {
            "": "bt",
            "andcomplement": "btc",
            "andreset": "btr",
            "andset": "bts",
        }.items():
            asm(
                f"_bittest{name}{suffix}",
                [f"{instruction} {size} ptr [{{{{p}}}}], {{{{b{x}}}}}", "setc {{r}}"],
                ["r = out(reg_byte) r", "p = in(reg) {0}", "b = in(reg) {1}"],
                "write flags",
                "r",
            )
        kind = "" if w == 32 else "64"
        for name in ("_fxsave", "_fxrstor"):
            code(f"{name}{kind}", f"{name[1:]}{kind} [$0]")
        for name in ("_xsave", "_xrstor", "_xsaveopt", "_xsavec", "_xsaves", "_xrstors"):
            asm(
                f"{name}{kind}",
                f"{name[1:]}{kind} [{{{{p}}}}]",
                ["p = in(reg) {0}", 'in("eax") {1} as u32', 'in("edx") ({1} >> 32) as u32'],
                "write",
            )
    body("_tzcnt_u16", "_tzcnt_u32(u32::from({0}) | 0x10000) as u16")
    body("_bswap", "{0}.swap_bytes()")
    body("_bswap64", "{0}.swap_bytes()")
    for w, x in ((8, ":l"), (16, ":x"), (32, ":e"), (64, "")):
        code(f"_mm_crc32_u{w}", f"crc32 $0{'' if w == 64 else ':e'}, $1{x}")
    for w in (16, 32, 64):
        row(f"_rdrand{w}_step", f"rdrand{w}_step")
        row(f"_rdseed{w}_step", f"rdseed{w}_step")
    halves = "(u64::from(high) << 32) | u64::from(low)"
    body(
        "_rdtsc",
        "let (low, high): (u32, u32);",
        'unsafe {{ asm!("rdtsc", out("eax") low, out("edx") high, options(nomem, nostack, preserves_flags)) }};',
        halves,
    )
    body(
        "__rdtscp",
        "let (low, high): (u32, u32);",
        'unsafe {{ asm!("rdtscp", "mov [{{p}}], ecx", p = in(reg) {0}, out("eax") low, out("edx") high, '
        'out("ecx") _, options(nostack, preserves_flags)) }};',
        halves,
    )
    body(
        "_xgetbv",
        "let (low, high): (u32, u32);",
        'unsafe {{ asm!("xgetbv", in("ecx") {0}, out("eax") low, out("edx") high, '
        "options(nomem, nostack, preserves_flags)) }};",
        halves,
    )
    asm(
        "_xsetbv",
        "xsetbv",
        ['in("ecx") {0}', 'in("eax") {1} as u32', 'in("edx") ({1} >> 32) as u32'],
        "write",
    )
    body(
        "__cpuid_count",
        "let (eax, ebx, ecx, edx);",
        'unsafe {{ asm!("mov {{b:r}}, rbx", "cpuid", "xchg {{b:r}}, rbx", b = out(reg) ebx, '
        'inout("eax") {0} => eax, inout("ecx") {1} => ecx, out("edx") edx, '
        "options(nostack, preserves_flags)) }};",
        "CpuidResult {{ eax, ebx, ecx, edx }}",
    )
    body("__cpuid", "__cpuid_count({0}, 0)")
    body("__get_cpuid_max", "let CpuidResult {{ eax, ebx, .. }} = __cpuid({0});", "(eax, ebx)")
    for name in ("lfence", "mfence", "sfence"):
        asm(f"_mm_{name}", name, [], "write")
    body("_mm_pause", "crate::hint::spin_loop()")
    code("_mm_clflush", "clflush [$0]")
    body(
        "_mm_prefetch",
        "{CHECKS}",
        "unsafe {{",
        "    match {C} & 3 {{",
        *(
            f'        {n} => asm!("prefetch{instruction} [{{{{p}}}}]", p = in(reg) {{0}}, '
            f'options({OPTIONS["read"].removeprefix("pure, ")})),'
            for n, instruction in (("0", "nta"), ("1", "t2"), ("2", "t1"), ("_", "t0"))
        ),
        "    }}",
        "}}",
    )
    body(
        "_mm_getcsr",
        "let mut state = 0u32;",
        'unsafe {{ asm!("stmxcsr [{{p}}]", p = in(reg) &mut state, options(nostack, preserves_flags)) }};',
        "state",
    )
    body(
        "_mm_setcsr",
        'unsafe {{ asm!("ldmxcsr [{{p}}]", p = in(reg) &{0}, options(nostack, preserves_flags)) }}',
    )
    for name, mask in (
        ("EXCEPTION_MASK", "_MM_MASK_MASK"),
        ("EXCEPTION_STATE", "_MM_EXCEPT_MASK"),
        ("FLUSH_ZERO_MODE", "_MM_FLUSH_ZERO_MASK"),
        ("ROUNDING_MODE", "_MM_ROUND_MASK"),
    ):
        body(f"_MM_GET_{name}", f"unsafe {{{{ _mm_getcsr() & {mask} }}}}")
        body(f"_MM_SET_{name}", f"unsafe {{{{ _mm_setcsr(_mm_getcsr() & !{mask} | {{0}} & {mask}) }}}}")
    everything = [f'out("xmm{i}") _' for i in range(16)]
    asm("_mm256_zeroall", "vzeroall", everything, "effect")
    # The code generator clears the upper halves where that matters.
    body("_mm256_zeroupper")
    body(
        "cmpxchg16b",
        "match {4} {{",
        '    Ordering::Release => panic!("there is no such thing as a release failure ordering"),',
        '    Ordering::AcqRel => panic!("there is no such thing as an acquire-release failure ordering"),',
        "    _ => {{}}",
        "}}",
        "let _ = {3};",
        "let (low, high): (u64, u64);",
        'unsafe {{ asm!("xchg {{b}}, rbx", "lock cmpxchg16b [{{p}}]", "mov rbx, {{b}}", p = in(reg) {0}, '
        'b = inout(reg) {2} as u64 => _, in("rcx") ({2} >> 64) as u64, '
        'inout("rax") {1} as u64 => low, inout("rdx") ({1} >> 64) as u64 => high, options(nostack)) }};',
        "u128::from(high) << 64 | u128::from(low)",
    )


def texts():
    """The comparison of strings, by SSE4.2."""
    flags = {"a": "seta", "c": "setc", "o": "seto", "s": "sets", "z": "setz"}
    for form, inputs in (("istr", (0, 1)), ("estr", (0, 2))):
        base = [f"a = in(xmm_reg) {{{inputs[0]}}}", f"b = in(xmm_reg) {{{inputs[1]}}}", "n = const {C}"]
        if form == "estr":
            base += ['in("eax") {1}', 'in("edx") {3}']
        line = f"pcmp{form}i {{{{a}}}}, {{{{b}}}}, {{{{n}}}}"
        checks = ["{CHECKS}"]
        asm(f"_mm_cmp{form}i", line, [*base, 'out("ecx") r'], "flags", "r", checks=checks)
        line = line.replace("i ", "m ", 1)
        asm(f"_mm_cmp{form}m", line, [*base, 'out("xmm0") r'], "flags", "r", checks=checks)
        line = line.replace("m ", "i ", 1)
        for flag, instruction in flags.items():
            operands = ["r = out(reg_byte) r", *base, 'out("ecx") _']
            body(
                f"_mm_cmp{form}{flag}",
                "{CHECKS}",
                "let r: u8;",
                f'unsafe {{{{ asm!("{line}", "{instruction} {{{{r}}}}", {", ".join(operands)}, options({OPTIONS["flags"]})) }}}};',
                "i32::from(r)",
            )


def key_locker():
    """The instructions with keys in handles have their vectors in fixed registers, and tell by the
    zero flag whether the handle is valid."""
    asm(
        "_mm_loadiwkey",
        "loadiwkey {{lo}}, {{hi}}",
        ['in("eax") {0}', 'in("xmm0") {1}', "lo = in(xmm_reg) {2}", "hi = in(xmm_reg) {3}"],
        "write flags",
    )

    def moves(base, count, is_store):
        places = [(f"[{{{{{base}}}}} + {16 * i}]", f"xmm{i}") for i in range(count)]
        return [f"movups {m}, {x}" if is_store else f"movups {x}, {m}" for m, x in places]

    for bits, keys in ((128, 1), (256, 2)):
        for direction in ("enc", "dec"):
            asm(
                f"_mm_aes{direction}{bits}kl_u8",
                [f"aes{direction}{bits}kl {{{{x}}}}, [{{{{h}}}}]", "sete {{r}}", "movups [{{o}}], {{x}}"],
                ["o = in(reg) {0}", "x = inout(xmm_reg) {1} => _", "h = in(reg) {2}", "r = out(reg_byte) r"],
                "write flags",
                "r: u8",
            )
            line = f"aes{direction}wide{bits}kl [{{{{h}}}}]"
            asm(
                f"_mm_aes{direction}wide{bits}kl_u8",
                [*moves("i", 8, False), line, "sete {{r}}", *moves("o", 8, True)],
                ["o = in(reg) {0}", "i = in(reg) {1}", "h = in(reg) {2}", "r = out(reg_byte) r"]
                + [f'out("xmm{i}") _' for i in range(8)],
                "write flags",
                "r: u8",
            )
        given = [f'inout("xmm{i}") {{{i + 1}}} => _' for i in range(keys)]
        asm(
            f"_mm_encodekey{bits}_u32",
            [f"encodekey{bits} {{{{r:e}}}}, {{{{p:e}}}}", *moves("h", keys + 2, True)],
            ["p = in(reg) {0}", *given, f"h = in(reg) {{{keys + 1}}}", "r = out(reg) r"]
            + [f'out("xmm{i}") _' for i in range(keys, 7)],
            "write flags",
            "r: u32",
        )


def ciphers():
    for name in ("aesenc", "aesenclast", "aesdec", "aesdeclast", "aesimc"):
        row(f"_mm_{name}_si128", f"{name}128")
        if name != "aesimc":
            row(f"_mm256_{name}_epi128", f"v{name}_v32qi")
    row("_mm_aeskeygenassist_si128", "aeskeygenassist128")
    row("_mm_clmulepi64_si128", "pclmulqdq128")
    row("_mm256_clmulepi64_epi128", "vpclmulqdq_v4di")
    for name in ("sha1msg1", "sha1msg2", "sha1nexte", "sha1rnds4", "sha256msg1", "sha256msg2"):
        row(f"_mm_{name}_epu32", name)
    asm(
        "_mm_sha256rnds2_epu32",
        "sha256rnds2 {{a}}, {{b}}, xmm0",
        ["a = inlateout(xmm_reg) {0} => r", "b = in(xmm_reg) {1}", 'in("xmm0") {2}'],
        "value",
        "r",
    )
    key_locker()
    for p, n in (("_mm_", "16qi"), ("_mm256_", "32qi")):
        row(f"{p}gf2p8mul_epi8", f"vgf2p8mulb_v{n}")
        row(f"{p}gf2p8affine_epi64_epi8", f"vgf2p8affineqb_v{n}")
        row(f"{p}gf2p8affineinv_epi64_epi8", f"vgf2p8affineinvqb_v{n}")
    code("_mm256_sha512msg1_epi64", "vsha512msg1 $0, $1")
    code("_mm256_sha512msg2_epi64", "vsha512msg2 $0, $1")
    code("_mm256_sha512rnds2_epi64", "vsha512rnds2 $0, $1, $2")
    code("_mm_sm3msg1_epi32", "vsm3msg1 $0, $1, $2")
    code("_mm_sm3msg2_epi32", "vsm3msg2 $0, $1, $2")
    asm(
        "_mm_sm3rnds2_epi32",
        "vsm3rnds2 {{a}}, {{b}}, {{c}}, {{n}}",
        ["a = inlateout(xmm_reg) {0} => r", "b = in(xmm_reg) {1}", "c = in(xmm_reg) {2}", "n = const {C}"],
        "value",
        "r",
        checks=['const {{ assert!({C} == {C} & 0x3e, "IMM8 must be an even number in the range `0..=62`") }};'],
    )
    for name in ("sm4key4", "sm4rnds4"):
        code(f"_mm_{name}_epi32", f"v{name} $r, $0, $1")
        code(f"_mm256_{name}_epi32", f"v{name} $r, $0, $1")
    sse4a()


def sse4a():
    code("_mm_extract_si64", "extrq $0, $1")
    code("_mm_insert_si64", "insertq $0, $1")
    fits = "const {{ assert!((LEN == 0 && IDX == 0) || (LEN != 0 && LEN + IDX <= 64)) }};"
    field = "i64::from(LEN | IDX << 8)"
    body("_mm_extracti_si64", "{CHECKS}", fits, f"_mm_extract_si64({{0}}, {{T}}([{field}, 0]))")
    line = f"_mm_insert_si64({{0}}, {{T}}([{{1}}.0[0], {field}]))"
    body("_mm_inserti_si64", "{CHECKS}", fits, line)


def products():
    """The extensions of AVX that AVX-512 had first. The assembler takes the names that both have
    for AVX-512, without `{vex}`."""
    for p in ("_mm_", "_mm256_"):
        for kind in ("dpbusd", "dpbusds", "dpwssd", "dpwssds"):
            code(f"{p}{kind}_avx_epi32", f"{{vex}} vp{kind} $0, $1, $2")
        for signs in ("bss", "bsu", "buu", "wsu", "wus", "wuu"):
            for end in ("d", "ds"):
                code(f"{p}dp{signs}{end}_epi32", f"vpdp{signs}{end} $0, $1, $2")
        for part, name in (("lo", "l"), ("hi", "h")):
            code(f"{p}madd52{part}_avx_epu64", f"{{vex}} vpmadd52{name}uq $0, $1, $2")
        for half in ("e", "o"):
            code(f"{p}cvtne{half}bf16_ps", f"vcvtne{half}bf162ps $r, [$0]")
            code(f"{p}cvtne{half}ph_ps", f"vcvtne{half}ph2ps $r, [$0]")
        code(f"{p}cvtneps_avx_pbh", "{vex} vcvtneps2bf16 $r, $0")


def maybe(name, define, *what, **how):
    """A definition for a family of names, some of which the reference does not have."""
    if not is_defined(name):
        define(name, *what, **how)
        FAMILIES.add(name)


def masked(p, name, instruction, count, end="", own=""):
    """The function `name` of `count` operands, and its forms with a mask: where that has a zero,
    `mask_` keeps the lane of the first parameter, and `maskz_` clears it. `own` is `&` if the
    result is in no register of an operand."""

    def text(result, first):
        operands = "".join(f", ${n}" for n in range(first, first + count))
        return f"{instruction} {result}{operands}{end}"

    maybe(f"{p}{name}", code, text(f"${own}r", 0))
    maybe(f"{p}mask_{name}", code, text(f"${own}0{{$1}}", 2))
    maybe(f"{p}maskz_{name}", code, text(f"${own}r{{$0}}{{z}}", 1))


def compared(p, name, instruction, end, before_end=""):
    """A comparison to a mask, and its form with a mask for the lanes that count."""
    maybe(f"{p}{name}", code, f"{instruction} $r, $0, $1{before_end}{end}")
    maybe(f"{p}mask_{name}", code, f"{instruction} $r{{$0}}, $1, $2{before_end}{end}")


WIDE = ("_mm_", "_mm256_", "_mm512_")
RELATIONS = {"eq": 0, "lt": 1, "le": 2, "neq": 4, "ge": 5, "gt": 6}


def avx512():
    """AVX-512: the functions that are more than one instruction in the code of rustc, or another
    one for some constants. `derive` finds the rest."""
    for p in WIDE:
        for w, lane in LANES.items():
            for kind, sign in (("epi", ""), ("epu", "u")):
                instruction = f"vpcmp{sign}{lane}"
                compared(p, f"cmp_{kind}{w}_mask", instruction, ", $C")
                for relation, n in RELATIONS.items():
                    compared(p, f"cmp{relation}_{kind}{w}_mask", instruction, f", {n}")
            compared(p, f"test_epi{w}_mask", f"vptestm{lane}", "")
            compared(p, f"testn_epi{w}_mask", f"vptestnm{lane}", "")
        for t in ("ps", "pd", "ph"):
            compared(p, f"cmp_{t}_mask", f"vcmp{t}", ", $C")
            compared(p, f"cmp_round_{t}_mask", f"vcmp{t}", ", $C", "$D")
            maybe(f"{p}fpclass_{t}_mask", code, f"vfpclass{t} $r, $0, $C")
            maybe(f"{p}mask_fpclass_{t}_mask", code, f"vfpclass{t} $r{{$0}}, $1, $C")
            masked(p, f"getmant_{t}", f"vgetmant{t}", 1, ", $D*4|$C")
            masked(p, f"getmant_round_{t}", f"vgetmant{t}", 1, "$E, $D*4|$C")
            # Up to 15 the constant is one of `vround*` as well, and rustc writes that.
            masked(p, f"roundscale_{t}", f"vrndscale{t}", 1, ", $C")
        compared(p, "bitshuffle_epi64_mask", "vpshufbitqmb", "")
        for w, lane in ((32, "d"), (64, "q")):
            masked(p, f"ror_epi{w}", f"vpror{lane}", 1, ", $C")
            masked(p, f"rol_epi{w}", f"vprol{lane}", 1, ", $C")
            masked(p, f"alignr_epi{w}", f"valign{lane}", 2, ", $C")
        masked(p, "alignr_epi8", "vpalignr", 2, ", $C")
        for w, lane in ((16, "w"), (32, "d"), (64, "q")):
            for side in ("shl", "shr"):
                masked(p, f"{side}di_epi{w}", f"vp{side}d{lane}", 2, ", $C")
            for name, instruction in (("slli", "sll"), ("srli", "srl"), ("srai", "sra")):
                masked(p, f"{name}_epi{w}", f"vp{instruction}{lane}", 1, ", $C")
        for w, lane in LANES.items():
            code_of = f"vpexpand{lane}"
            maybe(f"{p}mask_expandloadu_epi{w}", code, f"{code_of} $0{{$1}}, [$2]")
            maybe(f"{p}maskz_expandloadu_epi{w}", code, f"{code_of} $r{{$0}}{{z}}, [$1]")
        for t in ("f32x4", "f64x2", "i32x4", "i64x2"):
            masked(p, f"shuffle_{t}", f"vshuf{t}", 2, ", $C")
        for w, lane in ((32, "d"), (64, "q")):
            maybe(f"{p}ternarylogic_epi{w}", code, f"vpternlog{lane} $0, $1, $2, $C")
            maybe(f"{p}mask_ternarylogic_epi{w}", code, f"vpternlog{lane} $0{{$1}}, $2, $3, $C")
            maybe(f"{p}maskz_ternarylogic_epi{w}", code, f"vpternlog{lane} $1{{$0}}{{z}}, $2, $3, $C")
        for name, instruction in (("cvtepi16_epi8", "vpmovwb"), ("cvtepi32_epi16", "vpmovdw")):
            masked(p, name, instruction, 1)
        masked(p, "cvtpd_epi32", "vcvtpd2dq", 1)
        masked(p, "cvtpd_ps", "vcvtpd2ps", 1)
        masked(p, "cvtneps_pbh", "vcvtneps2bf16", 1)
        masked(p, "cvtne2ps_pbh", "vcvtne2ps2bf16", 2)
        masked(p, "shuffle_pd", "vshufpd", 2, ", $C")
        complex_products(p)
        gathered(p)
    scalar_avx512()
    masks()
    whole_avx512()
    conversions()
    reductions()


def complex_products(p):
    """The products of FP16 on pairs of numbers. The register of the result is no other one."""
    for name, instruction in {"mul": "vfmul", "fmul": "vfmul", "cmul": "vfcmul", "fcmul": "vfcmul"}.items():
        masked(p, f"{name}_pch", f"{instruction}cph", 2, own="&")
        masked(p, f"{name}_round_pch", f"{instruction}cph", 2, "$C", own="&")
    for name in ("fmadd", "fcmadd"):
        for extra, given in (("", ""), ("_round", "::<ROUNDING>")):
            made = f"{p}{name}{extra}_pch{given}({{0}}, {{2}}, {{3}})"
            blend = f"{p}mask_blend_ps({{1}}, {p}castph_ps({{0}}), {p}castph_ps({made}))"
            maybe(f"{p}mask_{name}{extra}_pch", body, f"{p}castps_ph({blend})")
    signs = f"{p}set1_epi32(i32::MIN)"
    whole = {"_mm_": "si128", "_mm256_": "si256", "_mm512_": "si512"}[p]
    flipped = f"{p}xor_{whole}({p}castph_{whole}({{0}}), {signs})"
    maybe(f"{p}conj_pch", body, f"{p}cast{whole}_ph({flipped})")
    for form in ("mask_", "maskz_"):
        a = "{2}" if form == "mask_" else "{1}"
        given = "{0}, {1}" if form == "mask_" else "{0}"
        given = given.replace("{0}", f"{p}castph_{whole}({{0}})") if form == "mask_" else given
        flipped = f"{p}{form}xor_epi32({given}, {p}castph_{whole}({a}), {signs})"
        maybe(f"{p}{form}conj_pch", body, f"{p}cast{whole}_ph({flipped})")


def gathered(p):
    """The forms without a mask take all lanes."""
    zeros = {"_mm_": "si128", "_mm256_": "si256", "_mm512_": "si512"}[p]
    for i in (32, 64):
        for t in ("epi32", "epi64", "ps", "pd"):
            name = f"i{i}scatter_{t}"
            maybe(f"{p}{name}", body, f"unsafe {{{{ {p}mask_{name}::<SCALE>({{0}}, !0, {{1}}, {{2}}) }}}}")
            if p == "_mm512_":
                q = "_mm256_" if i == 64 and t in ("epi32", "ps") else p
                zero = zeros if q == p else "si256"
                zero = f"{q}setzero_{t if t[0] == 'p' else zero}()"
                call = f"{p}mask_i{i}gather_{t}::<SCALE>({zero}, !0, {{0}}, {{1}})"
                maybe(f"{p}i{i}gather_{t}", body, f"unsafe {{{{ {call} }}}}")
    for t in ("epi64", "pd") if p == "_mm512_" else ():
        low = "_mm512_castsi512_si256"
        call = f"_mm512_i32gather_{t}::<SCALE>({low}({{0}}), {{1}})"
        maybe(f"_mm512_i32logather_{t}", body, f"unsafe {{{{ {call} }}}}")
        call = f"_mm512_mask_i32gather_{t}::<SCALE>({{0}}, {{1}}, {low}({{2}}), {{3}})"
        maybe(f"_mm512_mask_i32logather_{t}", body, f"unsafe {{{{ {call} }}}}")
        call = f"_mm512_i32scatter_{t}::<SCALE>({{0}}, {low}({{1}}), {{2}})"
        maybe(f"_mm512_i32loscatter_{t}", body, f"unsafe {{{{ {call} }}}}")
        call = f"_mm512_mask_i32scatter_{t}::<SCALE>({{0}}, {{1}}, {low}({{2}}), {{3}})"
        maybe(f"_mm512_mask_i32loscatter_{t}", body, f"unsafe {{{{ {call} }}}}")


def scalar_avx512():
    """The operations on the lowest lane."""
    for s in ("ss", "sd", "sh"):
        compared("_mm_", f"cmp_{s}_mask", f"vcmp{s}", ", $C")
        compared("_mm_", f"cmp_round_{s}_mask", f"vcmp{s}", ", $C", "$D")
        maybe(f"_mm_comi_round_{s}", body, f"_mm_cmp_round_{s}_mask::<IMM5, SAE>({{0}}, {{1}}) as i32")
        masked("_mm_", f"getmant_{s}", f"vgetmant{s}", 2, ", $D*4|$C")
        masked("_mm_", f"getmant_round_{s}", f"vgetmant{s}", 2, "$E, $D*4|$C")
        masked("_mm_", f"roundscale_{s}", f"vrndscale{s}", 2, ", $C")
        for name in ("add", "sub", "mul", "div"):
            masked("_mm_", f"{name}_{s}", f"v{name}{s}", 2)
        for name in ("fmadd", "fmsub", "fnmadd", "fnmsub"):
            for extra, end in (("", ""), ("_round", "$C")):
                known = f"{name}{extra}_{s}"
                maybe(f"_mm_mask_{known}", code, f"v{name}213{s} $0{{$1}}, $2, $3{end}")
                maybe(f"_mm_maskz_{known}", code, f"v{name}213{s} $1{{$0}}{{z}}, $2, $3{end}")
                maybe(f"_mm_mask3_{known}", code, f"v{name}231{s} $2{{$3}}, $0, $1{end}")
        for extra, end in (("", ""), ("_round", "$D")):
            known, instruction = f"fixupimm{extra}_{s}", f"vfixupimm{s}"
            maybe(f"_mm_{known}", code, f"{instruction} $0, $1, $2{end}, $C")
            maybe(f"_mm_mask_{known}", code, f"{instruction} $0{{$1}}, $2, $3{end}, $C")
            maybe(f"_mm_maskz_{known}", code, f"{instruction} $1{{$0}}{{z}}, $2, $3{end}, $C")
    maybe("_mm_comi_sh", body, "_mm_cmp_sh_mask::<IMM5>({0}, {1}) as i32")
    for name in ("eq", "neq", "ge", "gt", "le", "lt"):
        kinds = ("US", "UQ") if name == "neq" else ("OS", "OQ")
        for form, kind in zip(("comi", "ucomi"), kinds):
            maybe(f"_mm_{form}{name}_sh", body, f"_mm_comi_sh::<_CMP_{name.upper()}_{kind}>({{0}}, {{1}})")
    masked("_mm_", "move_sh", "vmovsh", 2)
    for name, instruction in {"mul": "vfmul", "fmul": "vfmul", "cmul": "vfcmul", "fcmul": "vfcmul"}.items():
        masked("_mm_", f"{name}_sch", f"{instruction}csh", 2, own="&")
        masked("_mm_", f"{name}_round_sch", f"{instruction}csh", 2, "$C", own="&")
    for name in ("fmadd", "fcmadd"):
        for extra, given in (("", ""), ("_round", "::<ROUNDING>")):
            blend = "_mm_mask_blend_ps({k} & 1, _mm_castph_ps({a}), _mm_castph_ps({made}))"
            blend = f"_mm_castps_ph(unsafe {{{{ {blend} }}}})"
            call = f"_mm_{name}{extra}_sch{given}"
            made = blend.replace("{k}", "{1}").replace("{a}", "{0}").replace("{made}", f"{call}({{0}}, {{2}}, {{3}})")
            maybe(f"_mm_mask_{name}{extra}_sch", body, made)
            made = blend.replace("{k}", "{3}").replace("{a}", "{2}").replace("{made}", f"{call}({{0}}, {{1}}, {{2}})")
            maybe(f"_mm_mask3_{name}{extra}_sch", body, made)


def masks():
    """The operations on masks, which are numbers here."""
    for w in (8, 16, 32, 64):
        m, name = f"mask{w}", f"__mmask{w}"
        for operation, text in {
            "kadd": "{0}.wrapping_add({1})",
            "kand": "{0} & {1}",
            "kandn": "!{0} & {1}",
            "kor": "{0} | {1}",
            "kxnor": "!({0} ^ {1})",
            "kxor": "{0} ^ {1}",
            "knot": "!{0}",
        }.items():
            maybe(f"_{operation}_{m}", body, text)
        maybe(f"_kshiftli_{m}", body, "{0}.unbounded_shl({C})")
        maybe(f"_kshiftri_{m}", body, "{0}.unbounded_shr({C})")
        ones, zeros = "u8::from({0} | {1} == !0)", "u8::from({0} | {1} == 0)"
        maybe(f"_kortest_{m}_u8", body, f"unsafe {{{{ *{{2}} = {ones} }}}};", zeros)
        maybe(f"_kortestc_{m}_u8", body, ones)
        maybe(f"_kortestz_{m}_u8", body, zeros)
        rest, common = "u8::from(!{0} & {1} == 0)", "u8::from({0} & {1} == 0)"
        maybe(f"_ktest_{m}_u8", body, f"unsafe {{{{ *{{2}} = {rest} }}}};", common)
        maybe(f"_ktestc_{m}_u8", body, rest)
        maybe(f"_ktestz_{m}_u8", body, common)
        maybe(f"_load_{m}", body, "unsafe {{ *{0} }}")
        maybe(f"_store_{m}", body, "unsafe {{ *{0} = {1} }}")
        for p in WIDE:
            t = "bwdq"[(8, 16, 32, 64).index(w)]
            maybe(f"{p}movepi{w}_mask", code, f"vpmov{t}2m $r, $0")
        wide = "u64" if w == 64 else "u32"
        maybe(f"_cvt{m}_{wide}", body, f"{{0}} as {wide}")
        maybe(f"_cvt{wide}_{m}", body, f"{{0}} as {name}")
    for operation, text in {
        "kand": "{0} & {1}",
        "kandn": "!{0} & {1}",
        "kor": "{0} | {1}",
        "kxnor": "!({0} ^ {1})",
        "kxor": "{0} ^ {1}",
        "knot": "!{0}",
        "kmov": "{0}",
        "int2mask": "{0} as u16",
        "mask2int": "{0} as i32",
        "kunpackb": "{0} << 8 | {1} & 0xff",
        "kunpackw": "{0} << 16 | {1} & 0xffff",
        "kunpackd": "{0} << 32 | {1} & 0xffff_ffff",
        "kortestc": "i32::from({0} | {1} == !0)",
        "kortestz": "i32::from({0} | {1} == 0)",
    }.items():
        maybe(f"_mm512_{operation}", body, text)


def whole_avx512():
    """Constants, casts, and halves of vectors of 64 bytes, and what else has no mask."""
    lanes = {"ps": 16, "pd": 8, "epi32": 16, "epi64": 8, "epi16": 32, "epi8": 64, "ph": 32}
    for t, n in lanes.items():
        maybe(f"_mm512_set_{t}", vector, *reversed(range(n)))
        maybe(f"_mm512_setr_{t}", vector, *range(n))
        parts = range(n // 4) if n < 32 else ()
        maybe(f"_mm512_set4_{t}", vector, *(3 - i for _ in parts for i in range(4)))
        maybe(f"_mm512_setr4_{t}", vector, *(i for _ in parts for i in range(4)))
    for p, n in (("_mm_", 8), ("_mm256_", 16)):
        maybe(f"{p}set1_ph", vector, 0, count=n)
        maybe(f"{p}set_ph", vector, *reversed(range(n)))
        maybe(f"{p}setr_ph", vector, *range(n))
    maybe("_mm_set_sh", vector, 0, *"0000000")
    for t, instruction in {"epi32": "vpbroadcastd $r, $0:e", "epi64": "vpbroadcastq $r, $0"}.items():
        maybe(f"_mm512_set1_{t}", code, instruction)
    maybe("_mm512_set1_ps", code, "vbroadcastss $r, $0")
    maybe("_mm512_set1_pd", code, "vbroadcastsd $r, $0")
    # Without AVX-512BW there is no broadcast of these.
    for t in ("epi8", "epi16"):
        half = f"_mm256_set1_{t}({{0}})"
        wide = f"_mm512_castsi256_si512({half})"
        maybe(f"_mm512_set1_{t}", body, f"_mm512_inserti64x4::<1>({wide}, {half})")
    maybe("_mm512_set1_ph", body, "_mm512_castsi512_ph(_mm512_set1_epi16({0}.to_bits() as i16))")
    for p in WIDE:
        for name in ("setzero_ph", "undefined_ph"):
            maybe(f"{p}{name}", code, ZERO)
        maybe(f"{p}broadcastmb_epi64", code, "vpbroadcastmb2q $r, $0")
        maybe(f"{p}broadcastmw_epi32", code, "vpbroadcastmw2d $r, $0")
        si = {"_mm_": "si128", "_mm256_": "si256", "_mm512_": "si512"}[p]
        for a, b in itertools.permutations(("ps", "pd", "ph", si), 2):
            maybe(f"{p}cast{a}_{b}", code, "$0")
        for t, w in (("ps", 32), ("pd", 64)):
            sign = f"{p}set1_epi{w}{'x' if p != '_mm512_' and w == 64 else ''}(i{w}::MAX)"
            for form, given in (("", ""), ("mask_", f"{p}cast{t}_{si}({{0}}), {{1}}, ")):
                a = "{2}" if form else "{0}"
                bits = f"{p}{form}and_epi{w}({given}{p}cast{t}_{si}({a}), {sign})"
                maybe(f"{p}{form}abs_{t}", body, f"{p}cast{si}_{t}({bits})")
        bits = f"{p}and_{si}({p}castph_{si}({{0}}), {p}set1_epi16(i16::MAX))"
        maybe(f"{p}abs_ph", body, f"{p}cast{si}_ph({bits})")
    for name in ("setzero", "undefined"):
        for t in ("ps", "pd", "si512", "epi32", "ph"):
            maybe(f"_mm512_{name}_{t}", code, ZERO)
        maybe(f"_mm512_{name}", code, ZERO)
    # A move of a part clears the rest of the register.
    for t in ("ps", "pd", "ph", "si"):
        for small, large, view in ((128, 512, "x"), (256, 512, "y"), (128, 256, "x")):
            for kind in ("cast", "zext"):
                maybe(f"_mm{large}_{kind}{t}{small}_{t}{large}", code, f"vmovdqa $r:{view}, $0")
            maybe(f"_mm{large}_cast{t}{large}_{t}{small}", code, f"vmovdqa $r, $0:{view}")
    for t in ("f32x4_ps", "f64x2_pd", "i32x4_epi32", "i64x2_epi64"):
        maybe(f"_mm512_extract{t}", code, f"vextract{t.split('_')[0]} $r, $0, $C")
    maybe("_mm512_cvtss_f32", body, "{0}.0[0]")
    maybe("_mm512_cvtsd_f64", body, "{0}.0[0]")
    for p in WIDE:
        maybe(f"{p}cvtsh_h", body, "{0}.0[0]")
    product = "_mm512_mul_epu32"
    high = "_mm512_srli_epi64::<32>"
    maybe(
        "_mm512_mullox_epi64",
        body,
        f"let cross = _mm512_add_epi64({product}({high}({{0}}), {{1}}), {product}({{0}}, {high}({{1}})));",
        f"_mm512_add_epi64({product}({{0}}, {{1}}), _mm512_slli_epi64::<32>(cross))",
    )
    maybe("_mm512_mask_mullox_epi64", body, "_mm512_mask_mov_epi64({0}, {1}, _mm512_mullox_epi64({2}, {3}))")
    for p in WIDE:
        si = {"_mm_": "si128", "_mm256_": "si256", "_mm512_": "si512"}[p]
        wide = lambda a: f"{p}cvtepi16_epi32(unsafe {{{{ transmute({a}) }}}})"
        cast = f"{p}cast{si}_ps"
        maybe(f"{p}cvtpbh_ps", body, f"{cast}({p}slli_epi32::<16>({wide('{0}')}))")
        kept = f"{p}castps_{si}({{0}})"
        maybe(f"{p}mask_cvtpbh_ps", body, f"{cast}({p}mask_slli_epi32::<16>({kept}, {{1}}, {wide('{2}')}))")
        maybe(f"{p}maskz_cvtpbh_ps", body, f"{cast}({p}maskz_slli_epi32::<16>({{0}}, {wide('{1}')}))")


def conversions():
    """The conversions whose constant is more than one part of the instruction."""
    for name in ("cvtps_ph", "cvt_roundps_ph"):
        masked("_mm512_", name, "vcvtps2ph", 1, "$C")
    name, options = "_mm512_cvt_roundph_epu16", OPTIONS["value"]
    line = "vcvtph2uw {{r}}, {{a}}, {{{{rn-sae}}}}"
    maybe(
        name,
        body,
        "{CHECKS}",
        "if SAE == 4 {{",
        "    return _mm512_cvtph_epu16({0});",
        "}}",
        "let r;",
        f'unsafe {{{{ asm!("{line}", r = lateout(zmm_reg) r, a = in(zmm_reg) {{0}}, options({options})) }}}};',
        "r",
    )
    made = f"{name}::<SAE>"
    maybe("_mm512_mask_cvt_roundph_epu16", body, f"_mm512_mask_mov_epi16({{0}}, {{1}}, {made}({{2}}))")
    maybe("_mm512_maskz_cvt_roundph_epu16", body, f"_mm512_maskz_mov_epi16({{0}}, {made}({{1}}))")


def reductions():
    """All lanes combined into one. Halves of the vector come together, as in the reference, for
    which the order matters where numbers round."""
    first = {"add": 0, "or": 0, "and": -1, "mul": 1}

    def reduce(p, name, t, start, *lines):
        maybe(f"{p}reduce_{name}_{t}", body, *lines)
        moved = f"{p}maskz_mov_{t}({{0}}, {{1}})"
        if start != "0":
            of = f"{p}set1_{t}{'x' if t == 'epi64' and p != '_mm512_' else ''}({start})"
            moved = f"{p}mask_mov_{t}({of}, {{0}}, {{1}})"
        moved = moved.replace("epu", "epi")
        maybe(f"{p}mask_reduce_{name}_{t}", body, f"{p}reduce_{name}_{t}({moved})")

    kinds = [(op, "epi", str(n)) for op, n in first.items()]
    kinds += [("max", "epi", "i{w}::MIN"), ("min", "epi", "i{w}::MAX"), ("max", "epu", "0"), ("min", "epu", "-1")]
    for (op, kind, start), w in itertools.product(kinds, (8, 16, 32, 64)):
        t, start = f"{kind}{w}", start.replace("{w}", str(w))
        name = {"mul": "mullox" if w == 64 else "mullo"}.get(op, op)
        ty = f" as u{w}" if kind == "epu" else ""
        if w >= 32:
            step = f"let a = _mm512_{name}_{t}(a, {{}}(a{{}}));"
            lines = [step.format(f"_mm512_shuffle_i64x2::<{n}>", ", a") for n in ("0x4e", "0xb1")]
            lines += [step.format(f"_mm512_shuffle_epi32::<{n}>", "") for n in ("0x4e", "0xb1")[: 96 // w]]
            reduce("_mm512_", op, t, start, "let a = {0};", *lines, f"a.0[0] as i{w}{ty}")
            continue
        swaps = ["_mm_shuffle_epi32::<0x4e>(a)", "_mm_shuffle_epi32::<0xb1>(a)", "_mm_srli_epi32::<16>(a)"]
        swaps += ["_mm_srli_epi16::<8>(a)"] if w == 8 and op != "mul" else []
        whole = f"{name}_si128" if op in ("and", "or") else f"{name}_{t}"
        last = f"_mm_cvtsi128_si32(a) as i{w}{ty}"
        if w == 8 and op == "mul":
            # The low bytes of products of pairs of bytes.
            whole = "mullo_epi16"
            pairs = "let a = {p}mullo_epi16({0}, {p}srli_epi16::<8>({0}));"
        else:
            pairs = "let a = {0};"
        steps = [f"let a = _mm_{whole}(a, {swap});" for swap in swaps]
        halves = f"let a = _mm_{whole}(_mm256_castsi256_si128(a), _mm256_extracti128_si256::<1>(a));"
        reduce("_mm_", op, t, start, pairs.replace("{p}", "_mm_"), *steps, last)
        reduce("_mm256_", op, t, start, pairs.replace("{p}", "_mm256_"), halves, *steps, last)
    for op, start in {"add": "0", "mul": "1.0", "max": "{t}::MIN", "min": "{t}::MAX"}.items():
        for t, w, s in (("ps", 32, "ss"), ("pd", 64, "sd")):
            half, scalar = "_mm512_extractf64x4_pd", f"_mm_{op}_{s}(a, {{}})"
            low, high = f"{half}::<0>({{0}})", f"{half}::<1>({{0}})"
            if t == "ps":
                parts = (f"_mm256_castpd_ps({half}::<{i}>(_mm512_castps_pd({{0}})))" for i in (0, 1))
                low, high = parts
            lines = [f"let a = _mm256_{op}_{t}({low}, {high});"]
            quarter = f"_mm256_extractf128_{t}"
            lines += [f"let a = _mm_{op}_{t}({quarter}::<0>(a), {quarter}::<1>(a));"]
            if t == "ps":
                lines += ["let a = _mm_{0}_ps(a, _mm_movehl_ps(a, a));".replace("{0}", op)]
            other = "_mm_movehdup_ps(a)" if t == "ps" else "_mm_unpackhi_pd(a, a)"
            lines += [f"{scalar.format(other)}.0[0]"]
            reduce("_mm512_", op, t, start.replace("{t}", f"f{w}"), *lines)
        swap = "_mm_castsi128_ph(_mm_shuffle_epi32::<{}>(_mm_castph_si128(a)))"
        lines = [f"let a = _mm_{op}_ph(a, {swap.format(n)});" for n in ("0x4e", "0xe1")]
        other = "_mm_castsi128_ph(_mm_srli_epi32::<16>(_mm_castph_si128(a)))"
        maybe(f"_mm_reduce_{op}_ph", body, "let a = {0};", *lines, f"_mm_{op}_sh(a, {other}).0[0]")
        parts = "_mm256_castph256_ph128({0}), _mm_castsi128_ph(_mm256_extracti128_si256::<1>(_mm256_castph_si256({0})))"
        maybe(f"_mm256_reduce_{op}_ph", body, f"_mm_reduce_{op}_ph(_mm_{op}_ph({parts}))")
        parts = "_mm512_castph512_ph256({0}), _mm256_castsi256_ph(_mm512_extracti64x4_epi64::<1>(_mm512_castph_si512({0})))"
        maybe(f"_mm512_reduce_{op}_ph", body, f"_mm256_reduce_{op}_ph(_mm256_{op}_ph({parts}))")


HEAD = """\
// Made by `scripts/gen_x86.py`, which has the definitions. A blank line ends an item: the compiler
// leaves out the functions and constants that a program does not name.

use crate::arch::asm;
use crate::fmt;
use crate::mem::transmute;
use crate::sync::atomic::Ordering;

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

#[derive(Copy, Clone, Debug, Eq, Ord, PartialEq, PartialOrd)]
pub struct CpuidResult {
    pub eax: u32,
    pub ebx: u32,
    pub ecx: u32,
    pub edx: u32,
}

@ALIASES@

"""
ALIASES = {
    "__mmask8": "u8",
    "__mmask16": "u16",
    "__mmask32": "u32",
    "__mmask64": "u64",
    "_MM_CMPINT_ENUM": "i32",
    "_MM_MANTISSA_NORM_ENUM": "i32",
    "_MM_MANTISSA_SIGN_ENUM": "i32",
    "_MM_PERM_ENUM": "i32",
}


def head():
    vectors = []
    for width in (128, 256, 512):
        for suffix, ty in (("i", "i64"), ("", "f32"), ("d", "f64"), ("bh", "u16"), ("h", "f16")):
            vectors.append(f"    __m{width}{suffix} {width // int(ty[1:])} {ty};")
    text = HEAD.replace("@VECTORS@", "\n".join(vectors))
    aliases = [f"pub type {name} = {ty};" for name, ty in ALIASES.items()]
    return text.replace("@ALIASES@", "\n".join(aliases))


def rows():
    """The names of the rows of the table."""
    return set(re.findall(r'"__builtin_ia32_(\w+)"', TABLE.read_text()))


def check_line(f, i):
    """The statement that checks the constant with the number `i`."""
    (name, _), (kind, bits) = f.consts[i], f.checks[i]
    tests = {
        "bits": (f"{name} >> {bits} == 0", f"{name} doesn't fit in {bits} bits (unsigned)"),
        "sae": (f"matches!({name}, 4 | 8)", "Invalid IMM value"),
        "imm8_scale": (f"matches!({name}, 1 | 2 | 4 | 8)", "Invalid SCALE value"),
    }
    test, message = tests[kind]
    return f'const {{ assert!({test}, "{message}") }};'


def constant(f, i):
    """The constant with the number `i` in the attribute of the function: its name, and the number
    of its bits or the name of what it can be."""
    (name, _), (kind, bits) = f.consts[i], f.checks[i]
    kinds = {"round_mode": "mode", "mantissas_sae": "wide_sae", "imm8_scale": "scale"}
    kinds["extended_rounding"] = "half"
    return f"{name}:{bits if kind == 'bits' else kinds.get(kind, kind)}"


def of_row(f, known):
    """The attribute that names the row of the function."""
    instruction, operands = ROWS[f.name]
    if instruction not in known:
        sys.exit(f"{f.name}: there is no row `{instruction}`")
    names = [name for name, _ in f.args]
    if not operands:
        operands = [*range(len(names)), *("" for _ in f.consts)]
    parts = [names[o] if isinstance(o, int) else o or constant(f, 0) for o in operands]
    return f'#[rustc_intrinsic = "{instruction}({", ".join(parts)})"]'


def of_code(f):
    """The attribute that has the assembly of the function."""

    def operand(found):
        own, what, modifier = found.groups(default="")
        if what in "CDE":
            return f"{{{constant(f, 'CDE'.index(what))}}}"
        name = "r" if what == "r" else f.args[int(what)][0]
        return f"{{{own}{name}{modifier}}}"

    assert all(name != "r" for name, _ in f.args), f.name
    text = CODE[f.name].replace("{", "{{").replace("}", "}}")
    text = re.sub(r"\$(&?)(r|[CDE]|\d)(:\w)?", operand, text)
    return f'#[rustc_intrinsic = "{text}"]'


def of_vector(f):
    """The attribute that lists the elements."""
    elements, count = VECTORS[f.name]
    text = ", ".join(e if isinstance(e, str) else f.args[e][0] for e in elements)
    return f'#[rustc_intrinsic = "[{text}{f"; {count}" if count else ""}]"]'


def declaration(f, known):
    """The item of the function, or `None` if it has no definition."""
    generics = f"<{', '.join(f'const {c}: {ty}' for c, ty in f.consts)}>" if f.consts else ""
    args = ", ".join(f"{name}: {ty}" for name, ty in f.args)
    ret = "" if f.ret == "()" else f" -> {f.ret}"
    head = f"pub {'unsafe ' * f.is_unsafe}fn {f.name}{generics}({args}){ret}"
    attrs = []
    if f.legacy:
        attrs.append(f"#[rustc_legacy_const_generics({', '.join(map(str, f.legacy))})]")
    if f.features:
        attrs.append(f'#[target_feature(enable = "{",".join(f.features)}")]')
    if f.name in ROWS:
        return "\n".join([*attrs, of_row(f, known), head + ";"])
    if f.name in CODE:
        return "\n".join([*attrs, of_code(f), head + ";"])
    if f.name in VECTORS:
        return "\n".join([*attrs, of_vector(f), head + ";"])
    if f.name not in BODIES:
        return None
    lines = []
    names = {str(i): name for i, (name, _) in enumerate(f.args)}
    for line in BODIES[f.name]:
        if line == "{CHECKS}":
            lines += [check_line(f, i) for i in range(len(f.consts))]
            continue
        const = f.consts[0][0] if f.consts else ""
        lines.append(line.format(*names.values(), T=f.ret, C=const))
    if not lines:
        return "\n".join([*attrs, head + " {}"])
    return "\n".join([*attrs, head + " {", *(f"    {line}" for line in lines), "}"])


def define():
    for part in (integers, floats, parts, memory, scalars, texts, ciphers, products, avx512):
        part()


def find_others(functions):
    """Defines the functions that are one instruction in the code of rustc."""
    others = [f for name, f in sorted(functions.items()) if not is_defined(name)]
    with tempfile.TemporaryDirectory() as directory:
        found = derive(others, TOOLCHAIN, TARGET, pathlib.Path(directory))
    for name, text in found.items():
        # The registers of a gather all differ.
        code(name, re.sub(r"^(vp?gather\S+) \$", r"\1 $&", text))


def generate(library, out):
    interface, known = Interface(library), rows()
    define()
    find_others(interface.functions)
    unknown = {*ROWS, *CODE, *VECTORS, *BODIES} - set(interface.functions) - FAMILIES
    if unknown:
        sys.exit(f"not in the interface: {sorted(unknown)}")
    items = [f"pub const {n}: {ty} = {v};" for n, (ty, v) in sorted(interface.constants.items())]
    made = {name: declaration(f, known) for name, f in sorted(interface.functions.items())}
    items += [item for item in made.values() if item]
    out.write_text(head() + "\n\n".join(items) + "\n")
    left = sum(item is None for item in made.values())
    print(f"wrote {out}: {len(made) - left} functions, {left} without a definition")


def missing(library):
    functions = Interface(library).functions
    define()
    find_others(functions)
    for name, f in sorted(functions.items()):
        if not is_defined(name):
            print(name, ",".join(f.features))


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    for name in ("generate", "missing"):
        command = commands.add_parser(name)
        command.add_argument("library", type=pathlib.Path)
        if name == "generate":
            command.add_argument("out", type=pathlib.Path, nargs="?", default=OUT)
    options = parser.parse_args()
    library = options.library.resolve()
    if options.command == "generate":
        generate(library, options.out)
    else:
        missing(library)


if __name__ == "__main__":
    main()
