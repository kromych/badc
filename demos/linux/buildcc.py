#!/usr/bin/env python3
"""Kbuild CC shim: badc builds the kernel's C, gcc keeps the rest.

Named as the kernel's CC. Per invocation:

- Kernel C compile (-c, -D__KERNEL__, a .c source, not -m16/-m32): badc
  compiles it, and only badc. The rewritten flag set carries the
  dependency flags through, so badc writes the .d file kbuild's fixdep
  consumes; no other compiler runs and no other compiler's object can
  end up in the image. A badc failure is the shim's failure: its exit
  status and diagnostic go straight to make, which stops at the defect.
  Recorded in the manifest as `badc` or `fail`.
- Kernel assembly (-c, -D__KERNEL__, a .S / .s source): badc assembles
  it, and gas assembles it when badc cannot. kbuild routes .S through
  $(CC), not $(AS), so this shim is where an assembly unit is decided.
  Recorded in the manifest as `badc-asm` or `gas`, with badc's own
  diagnostic as the detail of a `gas` line. Unlike the C path a
  fallback here is expected, so it is measured rather than fatal: the
  count of each is what the manifest is for.
- A unit named in ``$BADC_FALLBACK`` is compiled by the real compiler and
  recorded as `fallback`. That list is the bisect tool for a suspected
  miscompile: naming a unit is explicit and shows up in the manifest, so
  a build that used it cannot be mistaken for a pure one.
- A kernel unit whose source is not in the tree when the shim runs: no
  compiler runs and the unit is recorded as `missing`. Nothing about badc
  is decided by a source that is not there, and the caller separates a
  tree that changed under the build from a unit badc cannot compile.
- ``--version``: answered with badc's identification when ``$BADC`` is set.
  The kernel captures ``$(CC) --version | head -n1`` as
  ``CONFIG_CC_VERSION_TEXT``, which reaches the boot banner and
  ``/proc/version``; the answer must come from this shim itself --
  Kconfig re-runs whenever the recorded text disagrees with what the
  build's ``$(CC)`` reports, so an identification the shim did not give
  cannot survive the build. Classification stays with the reference
  compiler: ``scripts/cc-version.sh`` asks via ``-E``, and badc's claimed
  ``__GNUC__`` (4.3.0) is below the kernel's gcc floor (8.1.0).
- Anything else (cc-option probes, -E, -S, links, the host tools under
  scripts/ and tools/): the real compiler, untouched. Configuration
  answers stay the reference compiler's, so the built object population
  matches the corpus the sweep measured.

There is no gcc pre-pass and no substitution. Every kernel C object in
the tree was produced by badc unless its source is on the fallback list.

Every flag on a kernel unit's command line is accounted for. It is
forwarded to badc, or listed in ``UNSUPPORTED_*`` -- badc has no
equivalent and the object differs without it, so each unit that passes
one says so down the diagnostic channel -- or listed in ``IGNORE_*``
with the measured reason badc's object is the same without it. A flag on
no list fails the unit: a shim that cannot account for a flag must not
decide that the compiler does not need it. A ``-W`` diagnostic option
badc takes is forwarded, so its warnings are the ones the kernel's own
configuration selects; one it does not take names no diagnostic badc
has and is dropped.

A warning comes with `rc == 0`, so the success path decides whether it is
observable. With ``$BADC_WARN_LOG`` set, what badc wrote on a successful
compile is appended there tagged with the unit, for the caller to
summarize; without it, it goes to stderr.

Environment: BADC (badc binary, required once a kernel unit appears),
BADC_REAL_CC (default gcc), BADC_TARGET (default linux-x64),
BADC_FALLBACK (file of kernel-relative source paths to leave to the real
compiler), BADC_MANIFEST (append `badc|fallback|fail|missing|badc-asm|gas
<TAB>source[<TAB>detail]` per kernel unit), BADC_WARN_LOG (append
`cc<TAB>source<TAB>diagnostic` per line badc wrote on a successful compile),
BADC_TIMEOUT (seconds per badc run, default 300), BADC_VERIFY_SSA (`1` to
compile every unit under `--verify-ssa`, the SSA checks after each pass).
"""

from __future__ import annotations

import io
import json
import os
import shutil
import subprocess
import sys
import tempfile
from typing import NamedTuple

# Flag policy as in sweep.py: keep the preprocessor surface and the code
# model (-mcmodel=), fold -isystem/-idirafter into -I, honor the recorded
# optimization level, drop the rest (warnings, the gcc hardening
# spellings badc has no equivalent for). It differs in the dependency
# flags below: the sweep compiles into a scratch directory and wants no
# .d files, while this shim is the kernel's CC and must produce them.
KEEP_ARG = {"-I", "-include", "-iquote", "-MF", "-MT", "-MQ"}
FOLD_TO_I = {"-isystem", "-idirafter"}
DROP_ARG = {"-o", "--param", "-Xassembler", "-Xlinker"}

# Dependency generation. kbuild names the depfile with -Wp,-MMD,<path> and
# turns it into the .cmd file with fixdep, so a unit whose compiler never
# sees these rebuilds on the wrong triggers. badc implements the gcc
# surface, so the flags forward unchanged.
DEP_FLAG = {"-M", "-MM", "-MD", "-MMD", "-MP"}
DEP_WP_PREFIX = ("-Wp,-MMD,", "-Wp,-MD,")

# Debug-info request. CONFIG_DEBUG_INFO_DWARF{4,5} spell it -gdwarf-N;
# -g/-g1/-g2/-g3 are the level spellings. badc takes all of them, and
# reports a version it does not emit; the report would land once per unit
# under CONFIG_DEBUG_INFO_DWARF5 and CONFIG_WERROR would then fail the
# build, so they map onto -g and the version is settled here instead.
DEBUG_EXACT = {"-g", "-g1", "-g2", "-g3", "-ggdb"}
DEBUG_PREFIX = ("-gdwarf", "-ggdb")

# Speculative-execution mitigations. These change what the built object
# guarantees, not just how it is built, so they are forwarded rather than
# dropped: a mitigation flag that the compiler never sees produces an
# unmitigated object that still links and boots, which is indistinguishable
# from a mitigated one without disassembling it.
#
# Valued forms are matched by prefix; badc accepts the argument set it
# implements and rejects the rest, so a spelling it does not cover fails the
# unit instead of building it unprotected.
#
# `-mbranch-protection=` is one of them. kbuild probes it with `cc-option`,
# which this shim delegates to the reference compiler, so the probe answers
# yes whatever badc does; withholding the flag would leave every unit
# unsigned under a configuration that says otherwise, and
# `arch/arm64/kernel/pi/map_kernel.c` drops the shadow call stack on the
# strength of that configuration.
# `-fno-stack-protector` belongs here rather than among the ignored flags:
# the kernel adds it per unit after the global `-fstack-protector-strong`,
# so dropping it would leave the unit protected against the build's wish.
HARDENING_EXACT = {"-mindirect-branch-register", "-mindirect-branch-cs-prefix",
                   "-fstack-protector", "-fstack-protector-all",
                   "-fstack-protector-strong", "-fno-stack-protector"}
HARDENING_PREFIX = ("-mindirect-branch=", "-mfunction-return=", "-mharden-sls=",
                    "-fcf-protection=", "-mbranch-protection=",
                    "-mstack-protector-guard=", "-mstack-protector-guard-reg=",
                    "-mstack-protector-guard-offset=",
                    "-mstack-protector-guard-symbol=")


FORWARD_EXACT = {
    # Code mode. Only an assembly unit reaches this with a non-64-bit
    # spelling (the C path leaves those to the real compiler); forwarding it
    # makes badc name the gap in the manifest rather than the shim guess.
    "-m16", "-m32", "-m64",
    # arch/x86/Makefile adds -fno-jump-tables under
    # CONFIG_MITIGATION_RETPOLINE and probes it with the IBT pair: a table
    # dispatch is an indirect branch, which those configurations forbid
    # unthunked and require a landing pad at.
    "-fno-jump-tables", "-fjump-tables",
    # The 64-bit vDSO units ask for unwind tables, which a userspace unwinder
    # walking into them reads; every other unit passes the negative spelling,
    # and badc, which emits `.eh_frame` by default as gcc does, then emits none.
    "-fasynchronous-unwind-tables", "-funwind-tables",
    "-fno-asynchronous-unwind-tables", "-fno-unwind-tables",
    # The top-level Makefile adds this: the inliner's stack-growth bounds
    # tighten to gcc's values under it. The sanitizer and kcov runtime units
    # take it back with the negative spelling, which badc also takes.
    "-fconserve-stack", "-fno-conserve-stack",
    # The purgatory units keep an object initialized to zero in .data.
    "-fno-zero-initialized-in-bss",
    # Early-boot units that run with the MMU off are built with this: memory
    # is Device-typed there and an unaligned access raises an alignment
    # fault. badc caps every compiler-generated access at the alignment its
    # operand types guarantee.
    "-mstrict-align",
    # Keep generated code off the floating-point / SIMD register file, which
    # a linked kernel object must do: the kernel runs with it trapped (no
    # CR4.OSFXSR on x86_64, CPACR_EL1.FPEN on aarch64) and callers do not
    # maintain the System V `al` convention.
    "-mgeneral-regs-only",
    # ftrace's x86_64 form (CONFIG_FUNCTION_TRACER with
    # CONFIG_FTRACE_MCOUNT_USE_CC): `call __fentry__` at every function
    # entry and the `__mcount_loc` table ftrace patches from. Withheld, no
    # unit built here carries a call to patch. badc rejects the set on
    # aarch64 as gcc does.
    "-pg", "-mfentry", "-mrecord-mcount", "-mnop-mcount",
    # Signed overflow. The top-level Makefile builds every unit
    # -fno-strict-overflow, which gcc >= 8 spells -fwrapv -fwrapv-pointer;
    # without it badc may assume at -O that a signed + - * does not overflow.
    "-fno-strict-overflow", "-fstrict-overflow", "-fwrapv", "-fno-wrapv",
    # wchar_t width. The kernel builds the whole tree with -fshort-wchar and
    # stages L"..." into efi_char16_t (u16) arrays, so a compiler that never
    # sees it lays out the wrong element width.
    "-fshort-wchar", "-fno-short-wchar",
    # Plain char signedness. The kernel builds every unit -funsigned-char
    # because the ABI default differs per architecture; it inverts badc's
    # linux-x64 default and matches its linux-aarch64 one.
    "-funsigned-char", "-fsigned-char", "-fno-unsigned-char", "-fno-signed-char",
    # The EFI-stub island copies its objects wholesale and rejects any
    # absolute relocation, and the boot decompressor links its objects into a
    # segment that may carry none, so units built position-independent must
    # take badc's position-independent object form (label-difference switch
    # tables). Elsewhere the default absolute form stays: its relocations
    # name the branch targets, which the ORC pass requires.
    "-fPIC", "-fpic", "-fPIE", "-fpie", "-fno-pic", "-fno-PIC",
    "-fno-pie", "-fno-PIE",
    # The kernel supplies every header it includes and states that the
    # compiler must supply none. Withheld, a `#include <...>` its own tree
    # does not carry resolves from badc's bundled libc instead of failing.
    "-nostdinc",
    # A unit that names a library function means its own definition, not a
    # value the compiler may substitute. Withheld, badc folds `strlen` of a
    # literal to its length and recovers an undeclared library call by
    # auto-including its bundled header.
    "-fno-builtin", "-ffreestanding", "-fbuiltin", "-fhosted",
    # A unit's opt-out of the frame-size bound `-Wframe-larger-than=` sets.
    "-Wno-frame-larger-than",
    # The frame pointer, and code that runs where an interrupt or exception
    # pushes onto the current stack: under -mno-red-zone badc stores nothing
    # below rsp, and a frame with no pointer keeps what its lowerings borrow
    # in slots of its own.
    "-fomit-frame-pointer", "-fno-omit-frame-pointer", "-mno-red-zone", "-mred-zone",
}

FORWARD_PREFIX = (
    "-D", "-U",
    # The vDSO units ask for `memset` expanded inline whatever its length
    # (CONFIG_CC_OPT_INLINE_MEMSET): a vDSO links no C library, so a call
    # the compiler made to it would not resolve. badc validates the list.
    "-finline-stringops", "-fno-inline-stringops",
    # The dialect selects which declarations the kernel's headers reach:
    # `<asm/xen/interface_64.h>` gates the anonymous union naming both `rip`
    # and `eip` on `__GNUC__ && !__STRICT_ANSI__`. badc keys `__STRICT_ANSI__`
    # off this flag as gcc does, so the kernel's own `-std=gnu11` reaches it.
    "-std=",
    # Code model: under `kernel` external addresses become the sign-extended
    # 32-bit absolutes the module loader applies, not GOT loads. badc
    # validates the value.
    "-mcmodel=",
    # Assembler options. badc checks each against what its own assembler
    # implements and rejects the rest, so an option it does not cover fails
    # the unit instead of assembling under different rules -- which is what
    # `-Wa,-mrelax-relocations=no` selects for the boot units that pass it.
    "-Wa,",
    # Function entry alignment, under either spelling the kernel picks.
    # Withheld, functions pack against their predecessors and
    # CONFIG_FUNCTION_ALIGNMENT does not hold: measured, a three-function
    # object placed the third at offset 0x61, and an arm64 kernel with
    # CALL_OPS panicked in ftrace_init on a misaligned patch site. badc
    # validates the operand.
    "-fmin-function-alignment=", "-falign-functions=",
    # ftrace patch sites: the NOP area at every function entry and its
    # `__patchable_function_entries` record (CONFIG_CALL_PADDING on x86_64,
    # CONFIG_DYNAMIC_FTRACE_WITH_CALL_OPS on arm64). Withheld, the image
    # has no site for ftrace to patch. badc validates the operands.
    "-fpatchable-function-entry=",
    # Which trailing arrays __builtin_object_size bounds, hence what the
    # FORTIFY_SOURCE checks are computed against. badc validates the level.
    "-fstrict-flex-arrays=",
    # `-fno-builtin`, per library function.
    "-fno-builtin-",
    # CONFIG_INIT_STACK_ALL_ZERO: every automatic object declared without
    # an initializer is zeroed where its storage is established. badc
    # validates the value and implements all three.
    "-ftrivial-auto-var-init=",
    # AArch64 CPU selection: the crypto/aes/sha2 extensions set the
    # __ARM_FEATURE_* macros the NEON units gate on; badc validates the
    # extension list and refuses one it does not implement.
    "-mcpu=",
    # A reserved register. badc keeps it out of its allocator and its own
    # scratch picks, and refuses a name it cannot honor (the stack and frame
    # pointers, its scratch registers), so the unit fails rather than
    # compiling with the register in use. x18, the shadow-call-stack
    # register, is outside badc's aarch64 pool on every target already.
    "-ffixed-",
    # CONFIG_FRAME_WARN: the bound a function's stack frame is reported
    # against. Withheld, the kernel's guard against a frame that threatens
    # its stack never fires; a frame that did reached real hardware.
    "-Wframe-larger-than=",
    # The ELF visibility of each external definition no attribute or pragma
    # states; a hidden one does not bind outside its own link. badc
    # validates the value.
    "-fvisibility=",
    *HARDENING_PREFIX,
)

# Flags badc has no equivalent for whose effect on the object is either
# measured to differ or not ruled out. They are not dropped quietly: every
# unit that passes one reports it (`report_unsupported`), so the count
# reaches the build's diagnostic summary rather than only the reader of this
# file.
UNSUPPORTED_EXACT = {
    # Calls mcount/__fentry__ on entry; see -mfentry below.
    "-pg",
    # gcov's arc counters and notes (CONFIG_GCOV_KERNEL); badc emits neither,
    # so a unit built here has no coverage. -fno-tree-loop-im rides with
    # them, keeping the counter updates in their loops.
    "-fprofile-arcs", "-ftest-coverage", "-fno-tree-loop-im",
}

UNSUPPORTED_PREFIX = (
    # A CONFIG_UBSAN check badc implements is forwarded (`sanitizer_option`,
    # answered by `badc_accepts`) and calls the handlers in lib/ubsan.c; one
    # it does not -- array bounds and `bool` among them -- is absent from a
    # unit built here and reported.
    "-fsanitize=", "-fsanitize-trap=",
    # KASAN's shadow mapping and KCOV's call per block or comparison, for
    # the instrumentation badc does not emit; gcov's counter update mode.
    "-fasan-", "-fsanitize-coverage=", "-fprofile-update=",
    # Clears the call-clobbered registers a function used before it returns
    # (CONFIG_ZERO_CALL_USED_REGS). badc emits no such epilogue.
    # TODO: implement the register-clearing epilogue and forward the flag.
    "-fzero-call-used-regs=",
    # CONFIG_READABLE_ASM keeps blocks in source order for a readable
    # listing; badc's layout pass reorders them (fallthrough chains, loop
    # rotation). The order is not a property the kernel relies on.
    "-fno-reorder-blocks",
    # Rewrites the prefix of the path `__FILE__` and `__builtin_FILE()`
    # expand to; kbuild's `./=` (6.1 through 6.12) strips a leading `./`.
    # badc expands the path it was given, so a unit's file-name strings can
    # differ by that prefix.
    "-fmacro-prefix-map=",
)

# Flags measured to leave badc's object unchanged, with the measurement.
# Nothing outside these lists may be dropped: `rewrite` reports an unlisted
# flag and the caller fails the unit, so a new kernel flag cannot change what
# is compiled without saying so.
IGNORE_EXACT = {
    # Driver bookkeeping. The shim passes its own -c.
    "-c",
    # badc performs no type-based alias analysis and deletes no null check
    # on the strength of a preceding dereference, so the kernel's two
    # relaxations are already what it does.
    "-fno-strict-aliasing", "-fno-delete-null-pointer-checks",
    # What badc already emits: a tentative definition placed in .data rather
    # than left common, no stack probe, and one .text and one .data per
    # object.
    "-fno-common", "-fno-stack-check", "-fno-stack-clash-protection",
    "-fno-function-sections", "-fno-data-sections",
    # Anonymous members of a named struct type are accepted unconditionally,
    # which is what the kernel asks -fms-extensions for.
    "-fms-extensions",
    # Passes badc does not have: it runs no global common subexpression
    # elimination, invents no store, and turns no return-of-call into a
    # branch -- an aarch64 `return g(x)` emits BL, not B.
    "-fno-gcse", "-fno-allow-store-data-races",
    "-foptimize-sibling-calls", "-fno-optimize-sibling-calls",
    # Debug-info detail. badc emits one DWARF form per construct, so these
    # change nothing outside the .debug_* sections.
    "-fno-var-tracking", "-femit-struct-debug-baseonly",
    # badc's aarch64 targets are little-endian LP64 only; -mbig-endian and
    # -mabi=ilp32 are unlisted and fail the unit rather than being assumed.
    "-mlittle-endian", "-mabi=lp64",
    # The x87 / MMX / SSE-extension subsets of what the forwarded -mno-sse
    # already selects: under it badc emits nothing from those register files.
    "-mno-80387", "-mno-fp-ret-in-387", "-mno-mmx", "-mno-3dnow",
    "-mno-sse2", "-mno-sse4a", "-mno-avx",
    # badc's System V variadic prologue is what the kernel skips setting `al`
    # for.
    "-mskip-rax-setup",
    # An inliner tuning hint. badc's inliner does not distinguish a callee
    # by its call count, so declining that heuristic asks for what it
    # already does; measured to leave the object unchanged.
    "-fno-inline-functions-called-once",
    # Turns off gcc's hoisting of expressions computed on every path out of
    # branches (6.18's crypto/aes_generic.c asks for it). badc's passes
    # perform no such hoisting, so the unit gets what the flag asks for.
    "-fno-code-hoisting",
    # Instruction-scheduling hints. badc schedules to its own model and
    # exposes no knob either names, so both ask for what a unit gets.
    "-fsched-pressure", "-fno-schedule-insns", "-fno-schedule-insns2",
    # x87 for floating point, which badc's x86-64 backend never uses; the
    # kernel's FPU units pass it beside -msse.
    "-mhard-float",
    # CONFIG_READABLE_ASM's other two: badc clones no function for a
    # constant argument (`ipa_const_param` substitutes the constant every
    # call site agrees on) and inlines only whole functions.
    "-fno-ipa-cp-clone", "-fno-partial-inlining",
}

IGNORE_PREFIX = (
    "-fdiagnostics-", "-femit-struct-debug-detailed=",
    # Loop / jump / label alignment padding the kernel asks to be dropped,
    # which badc emits none of. Function alignment is forwarded: a reference
    # gcc without `-fmin-function-alignment=` (before GCC 14) leaves the
    # configuration on `-falign-functions=`, which ftrace's patch sites need.
    "-falign-jumps", "-falign-loops", "-falign-labels",
    # Instruction selection. badc emits its own baseline
    # (doc/native-compilation.md); off the FP/SIMD registers, as a kernel
    # object is, its integer lowering stays in the base architecture these
    # name.
    "-march=", "-mtune=",
    # 32-bit calling convention and stack alignment. Only the -m16 / -m32
    # units carry them, and of those only the hand-written assembly reaches
    # badc -- the C ones go to the real compiler -- where neither applies.
    "-mregparm=", "-mpreferred-stack-boundary=",
    # Padding of a partially initialized automatic aggregate. Measured on
    # x86_64, aarch64 and the macOS host at -O0 and -O: a struct or union
    # initializer zero-fills the whole object before storing the members,
    # so every value of the flag names what the object already gets. badc
    # validates the value.
    "-fzero-init-padding-bits=",
)


def forwarded(a: str) -> bool:
    """True when the flag reaches badc as written."""
    return (a in FORWARD_EXACT or a in DEP_FLAG or a in HARDENING_EXACT
            or a.startswith(FORWARD_PREFIX) or a.startswith(DEP_WP_PREFIX))


def unsupported(a: str) -> bool:
    """True when badc has no equivalent and the object differs without it."""
    return a in UNSUPPORTED_EXACT or a.startswith(UNSUPPORTED_PREFIX)


def warning_option(a: str) -> bool:
    """True for a `-W` diagnostic option: not `-Wa,`, `-Wl,` or `-Wp,`,
    which hand an option to another tool."""
    return a.startswith("-W") and not a.startswith(("-Wa,", "-Wl,", "-Wp,"))


def sanitizer_option(a: str) -> bool:
    """An option naming UndefinedBehaviorSanitizer checks, which badc takes
    for the checks it implements and refuses for the others."""
    return a == "-fsanitize-undefined-trap-on-error" or a.startswith((
        "-fsanitize=", "-fsanitize-trap=", "-fno-sanitize=", "-fsanitize-recover=",
        "-fno-sanitize-recover="))


def badc_accepts(badc: str, flag: str, cache: str | None = None) -> bool:
    """Whether badc takes the diagnostic or sanitizer option `flag`:
    kbuild's `cc-option` question, an empty unit compiled under `-Werror`.
    badc refuses a selector no diagnostic, alias or group answers, and
    reports one naming a gcc or clang warning it does not implement
    (B7012), which `-Werror` makes an error, so neither is forwarded; it
    refuses a sanitizer check it does not implement. The answers
    are kept in one file, `cache` or $BADC_WFLAGS_CACHE (which verify.py
    places in the build's work directory), so a build asks once per
    spelling; a file written for another badc binary is replaced."""
    path = shutil.which(badc) or badc
    st = os.stat(path)
    key = f"{os.path.realpath(path)}:{st.st_mtime_ns}:{st.st_size}:werror"
    cache = (cache or os.environ.get("BADC_WFLAGS_CACHE")
             or os.path.join(tempfile.gettempdir(), f"badc-wflags-{os.getuid()}.json"))
    try:
        with open(cache) as f:
            stored = json.load(f)
        known = stored["answers"] if stored.get("badc") == key else {}
    except (OSError, ValueError, KeyError, TypeError, AttributeError):
        known = {}
    if flag not in known:
        r = subprocess.run([path, "-Werror", flag, "-c", "-x", "c", os.devnull,
                            "-o", os.devnull], capture_output=True)
        known[flag] = r.returncode == 0
        # Another unit may write the file meanwhile; each answer is
        # recomputed at worst, and a reader never sees a partial file.
        fd, tmp = tempfile.mkstemp(dir=os.path.dirname(cache) or ".")
        with os.fdopen(fd, "w") as f:
            json.dump({"badc": key, "answers": known}, f)
        os.replace(tmp, cache)
    return bool(known[flag])


def ignorable(a: str) -> bool:
    """True when the flag is deliberately not forwarded.

    A `-W` diagnostic option badc does not take is dropped: badc has no
    such diagnostic, so the object is the same without it. `-Wl,` cannot
    reach a `-c` compile; `-Wp,` hands its option to the preprocessor, so
    an unlisted one is answered rather than assumed inert."""
    if a.startswith("-Wp,"):
        return False
    if a.startswith("-W") and not a.startswith("-Wa,"):
        return True
    return a in IGNORE_EXACT or a.startswith(IGNORE_PREFIX)


class Rewritten(NamedTuple):
    """The badc flag set, plus what the shim did not forward: `dropped`
    listed in UNSUPPORTED_*, `unknown` matching no list at all."""
    argv: list[str]
    dropped: list[str]
    unknown: list[str]


def rewrite(argv: list[str], accepts=lambda _flag: False) -> Rewritten:
    """`accepts` answers whether badc takes a `-W` diagnostic option
    ([`badc_accepts`]); one it takes is forwarded in the kernel's order."""
    out: list[str] = []
    dropped: list[str] = []
    unknown: list[str] = []
    opt: str | None = None
    debug = False
    i = 0
    while i < len(argv):
        a = argv[i]
        if a in KEEP_ARG:
            out += [a, argv[i + 1]]
            i += 2
        elif a in FOLD_TO_I:
            out += ["-I", argv[i + 1]]
            i += 2
        elif a.startswith("-I") and len(a) > 2:
            out += ["-I", a[2:]]
            i += 1
        elif a in DROP_ARG:
            i += 2
        elif a.startswith("-O"):
            opt = a  # last one wins, as with gcc
            i += 1
        elif a in ("-mno-sse", "-msse", "-msse2"):
            # badc reads them in order, as gcc does: an FPU unit's
            # CC_FLAGS_FPU after the global -mno-sse gives it the SSE
            # registers.
            out.append(a)
            i += 1
        elif a == "-g0":
            debug = False
            i += 1
        elif a in DEBUG_EXACT or a.startswith(DEBUG_PREFIX):
            # Debug info. A configuration that asks for it and gets a kernel
            # without it is a silent divergence: layout.py and any debugger
            # have nothing to read. badc spells every level and version `-g`,
            # so the request is honored at what badc emits (DWARF 4) rather
            # than dropped. CONFIG_DEBUG_INFO_NONE passes no such flag, so
            # configurations that ask for none are unaffected.
            debug = True
            i += 1
        elif forwarded(a) or ((warning_option(a) or sanitizer_option(a)) and accepts(a)):
            out.append(a)
            i += 1
        elif not a.startswith("-"):
            i += 1  # positional: the source (re-added by the caller)
        elif unsupported(a):
            dropped.append(a)
            i += 1
        elif ignorable(a):
            i += 1
        else:
            unknown.append(a)
            i += 1
    if opt is not None and opt != "-O0":
        out.append("-O")
    if debug:
        out.append("-g")
    return Rewritten(out, dropped, unknown)


def manifest(status: str, src: str, detail: str = "") -> None:
    path = os.environ.get("BADC_MANIFEST")
    if not path:
        return
    line = f"{status}\t{src}"
    if detail:
        line += "\t" + " ".join(detail.split())[:300]
    # One O_APPEND write per line keeps parallel jobs from interleaving.
    fd = os.open(path, os.O_APPEND | os.O_CREAT | os.O_WRONLY, 0o644)
    try:
        os.write(fd, (line + "\n").encode())
    finally:
        os.close(fd)


def warn_log(kind: str, path: str, err: str) -> bool:
    """Append badc's diagnostics for one successful invocation, one line
    per diagnostic tagged with the unit it came from. Returns False when
    no log is configured, leaving the caller to forward them itself."""
    log = os.environ.get("BADC_WARN_LOG")
    if not log:
        return False
    lines = [f"{kind}\t{path}\t{ln.strip()}\n"
             for ln in err.splitlines() if ln.strip()]
    if lines:
        # One O_APPEND write per invocation keeps parallel jobs from
        # interleaving a unit's diagnostics with another's.
        fd = os.open(log, os.O_APPEND | os.O_CREAT | os.O_WRONLY, 0o644)
        try:
            os.write(fd, "".join(lines).encode())
        finally:
            os.close(fd)
    return True


def report_unsupported(src: str, flags: list[str]) -> None:
    """State, once per unit and per flag, that a flag the build asked for was
    not applied. It goes down the diagnostic channel so the count reaches the
    build's summary; a shim-side note only its own reader sees is what let a
    dropped mitigation stand."""
    text = "".join(f"buildcc: warning: {f} not applied: badc has no "
                   f"equivalent\n" for f in dict.fromkeys(flags))
    if not warn_log("flag", src, text):
        sys.stderr.write(text)


def fallback_listed(src: str, obj: str) -> bool:
    """True when the source path or the object path is listed. Object
    entries discriminate a compile context: a source shared with an
    isolated-link environment (EFI stub's lib-%.o) is listed by the object
    it becomes there, leaving its other compiles to badc."""
    path = os.environ.get("BADC_FALLBACK")
    if not path:
        return False
    try:
        with open(path) as f:
            entries = [ln.strip() for ln in f
                       if ln.strip() and not ln.startswith("#")]
    except OSError:
        return False
    return any(p == e or p.endswith("/" + e)
               for e in entries for p in (src, obj))


SOURCE_SUFFIXES = (".c", ".S", ".s")


def source_of(argv: list[str]) -> str | None:
    """The compiled source: a positional `.c` / `.S` / `.s` argument.

    An option's separate argument is not positional, so the value of
    `-include`, `-I` and the rest is skipped. The kernel's vDSO units are
    built with `-include lib/vdso/gettimeofday.c` ahead of the source, and
    taking the first `.c` token anywhere on the line picks that up instead
    and compiles a translation unit the build never asked for.
    """
    takes_arg = KEEP_ARG | FOLD_TO_I | DROP_ARG
    i = 0
    while i < len(argv):
        a = argv[i]
        if a in takes_arg:
            i += 2
            continue
        if not a.startswith("-") and a.endswith(SOURCE_SUFFIXES):
            return a
        i += 1
    return None


def first_diagnostic(err: str, rc: int) -> str:
    lines = [ln for ln in err.splitlines() if ln.strip()]
    return next((ln for ln in lines if "error" in ln or "panicked" in ln),
                lines[-1] if lines else f"exit {rc}")


def main(argv: list[str]) -> int:
    real = os.environ.get("BADC_REAL_CC", "gcc")
    badc = os.environ.get("BADC")
    if argv == ["--version"] and badc:
        os.execvp(badc, [badc, "--version"])
    src = source_of(argv)
    kernel_unit = src is not None and "-c" in argv and "-D__KERNEL__" in argv
    is_asm = kernel_unit and src.endswith((".S", ".s"))
    # A 16- / 32-bit C unit stays with the real compiler; the assembly
    # equivalent is attempted so badc's own refusal reaches the manifest.
    if kernel_unit and not is_asm and ("-m16" in argv or "-m32" in argv):
        kernel_unit = False
    if not kernel_unit:
        os.execvp(real, [real, *argv])
    try:
        obj = argv[argv.index("-o") + 1]
    except (ValueError, IndexError):
        # kbuild always names the object; a kernel compile without -o is
        # some other caller's shape, so leave it to the real compiler
        # rather than guessing an output path.
        os.execvp(real, [real, *argv])
    if fallback_listed(src, obj):
        # Opt-in only, and recorded before the exec: a build that used the
        # list says so in the manifest.
        manifest("gas" if is_asm else "fallback", src, "listed")
        os.execvp(real, [real, *argv])
    if not os.path.exists(src):
        # The build named a source the tree does not have, so no compiler ran
        # and there is no verdict on badc. Kept apart from `fail`: what a
        # compiler cannot read is not what it cannot compile.
        manifest("missing", src)
        sys.stderr.write(f"buildcc: error: {src}: source does not exist; "
                         f"nothing was compiled\n")
        return 1

    if not badc:
        sys.exit("buildcc: $BADC is not set")
    target = os.environ.get("BADC_TARGET", "linux-x64")
    timeout = float(os.environ.get("BADC_TIMEOUT", "300"))

    flags = rewrite(argv, lambda flag: badc_accepts(badc, flag))
    if flags.unknown:
        # An unclassified flag is a shim gap, not a compiler one, so no
        # fallback runs: falling back would build the unit under the flag's
        # effect and hide that this shim cannot account for it.
        detail = ("unclassified flag(s) "
                  + " ".join(dict.fromkeys(flags.unknown))
                  + "; forward them, or list them in buildcc.py's "
                    "UNSUPPORTED_* / IGNORE_* with the reason")
        manifest("fail", src, detail)
        sys.stderr.write(f"buildcc: error: {detail}\n")
        return 1
    if flags.dropped:
        report_unsupported(src, flags.dropped)

    cmd = [badc, "--gnu", "-q", "-c", f"--target={target}",
           *checks(os.environ), "-o", obj, *flags.argv, src]
    try:
        r = subprocess.run(cmd, capture_output=True, text=True,
                           timeout=timeout)
        rc, err = r.returncode, r.stderr
    except subprocess.TimeoutExpired:
        rc, err = 900, f"timeout after {timeout:.0f}s"
    if rc == 0:
        manifest("badc-asm" if is_asm else "badc", src)
        if err.strip() and not warn_log("cc", src, err):
            sys.stderr.write(err if err.endswith("\n") else err + "\n")
        return 0

    # Drop any partial object so neither make nor the fallback mistakes it
    # for a built one.
    try:
        os.unlink(obj)
    except OSError:
        pass
    first = first_diagnostic(err, rc)
    if is_asm:
        # gas assembles what badc's assembler does not yet take. The
        # manifest records which unit and why; the build carries on.
        manifest("gas", src, first)
        os.execvp(real, [real, *argv])
    # No second compiler runs for C. Put badc's diagnostic on stderr and
    # fail so the build stops at the defect.
    manifest("fail", src, first)
    sys.stderr.write(err if err.endswith("\n") else err + "\n")
    return rc or 1


def checks(env) -> list[str]:
    """The options $BADC_VERIFY_SSA adds to every badc compile."""
    return ["--verify-ssa"] if env.get("BADC_VERIFY_SSA") == "1" else []


def _self_test() -> int:
    assert checks({}) == [] and checks({"BADC_VERIFY_SSA": "0"}) == []
    assert checks({"BADC_VERIFY_SSA": "1"}) == ["--verify-ssa"]
    """Check the flag rewrite. Pure, and the gate reaches a kernel unit
    only after a tree is configured, so it is checked where a push can
    afford to say so."""
    kept = rewrite(["-c", "-O2", "-Wall", "-D__KERNEL__", "-mcmodel=kernel",
                    "-mbranch-protection=pac-ret", "-mharden-sls=all",
                    "-fcf-protection=branch", "-mindirect-branch=thunk-extern"])
    # A mitigation reaches badc verbatim: kbuild probed it against the
    # reference compiler, so withholding it would leave the unit
    # unprotected under a configuration that says otherwise.
    for flag in ("-mbranch-protection=pac-ret", "-mharden-sls=all",
                 "-fcf-protection=branch", "-mindirect-branch=thunk-extern"):
        assert flag in kept.argv, flag
    assert "-Wall" not in kept.argv
    assert kept.unknown == [] and kept.dropped == [], kept
    for spec in ("none", "bti", "standard", "pac-ret+bti"):
        assert f"-mbranch-protection={spec}" in \
            rewrite([f"-mbranch-protection={spec}"]).argv

    # No flag leaves the shim unaccounted for. A spelling on no list is
    # `unknown`, which fails the unit rather than compiling under a
    # configuration the build did not ask for; one badc has no equivalent
    # for is `dropped`, which is reported per unit.
    # -mno-sse / -msse / -msse2 reach badc in order, which it reads as gcc does.
    assert rewrite(["-mno-sse", "-mno-sse2"]).argv == ["-mno-sse"]
    assert rewrite(["-mno-sse", "-mno-sse2", "-msse", "-msse2", "-mhard-float"]).argv == [
        "-mno-sse",
        "-msse",
        "-msse2",
    ]
    assert rewrite(["-msse", "-mno-sse"]).argv == ["-msse", "-mno-sse"]
    for flag in ("-fconserve-stack", "-fno-zero-initialized-in-bss"):
        assert rewrite([flag]).argv == [flag], flag
    assert rewrite(["-fno-such-flag"]).unknown == ["-fno-such-flag"]
    assert rewrite(["-Wp,-fno-such-flag"]).unknown == ["-Wp,-fno-such-flag"]
    assert rewrite(["-nostdinc"]).argv == ["-nostdinc"]
    assert rewrite(["-fmin-function-alignment=16"]).argv == \
        ["-fmin-function-alignment=16"]
    # So does the spelling a reference gcc before 14 leaves the kernel on;
    # the loop, jump and label padding badc emits none of is dropped.
    assert rewrite(["-falign-functions=8"]).argv == ["-falign-functions=8"]
    for flag in ("-falign-jumps=1", "-falign-loops=1", "-falign-labels=1"):
        assert rewrite([flag]).argv == [] and not rewrite([flag]).unknown, flag
    # The ftrace patch sites reach badc verbatim on both architectures.
    for flag in ("-fpatchable-function-entry=16,16",
                 "-fpatchable-function-entry=4,2", "-pg", "-mfentry",
                 "-mrecord-mcount"):
        assert rewrite([flag]) == Rewritten([flag], [], []), flag
    for flag in ("-fno-builtin", "-ffreestanding", "-fno-builtin-wcslen",
                 "-fno-strict-overflow", "-fstrict-overflow", "-fwrapv",
                 "-fno-wrapv", "-finline-stringops=memset", "-finline-stringops"):
        assert rewrite([flag]).argv == [flag], flag
    # The stack protector and its guard placement reach badc verbatim; the
    # canary the configuration states is the one the object carries.
    for flag in ("-fstack-protector", "-fstack-protector-strong",
                 "-fstack-protector-all", "-fno-stack-protector",
                 "-mstack-protector-guard=tls",
                 "-mstack-protector-guard-reg=gs",
                 "-mstack-protector-guard-symbol=__ref_stack_chk_guard",
                 "-mstack-protector-guard=sysreg",
                 "-mstack-protector-guard-offset=1360"):
        assert rewrite([flag]).argv == [flag], flag
    # CONFIG_INIT_STACK_ALL_ZERO's flag reaches badc; the padding flag
    # names what the object already gets and is dropped with that
    # measurement.
    for flag in ("-mcpu=generic+crypto",):
        assert rewrite([flag]).argv == [flag], flag
    for flag in ("-ftrivial-auto-var-init=zero",
                 "-ftrivial-auto-var-init=pattern"):
        assert rewrite([flag]).argv == [flag], flag
    for flag in ("-fasynchronous-unwind-tables", "-fno-asynchronous-unwind-tables",
                 "-funwind-tables", "-fno-unwind-tables"):
        assert rewrite([flag]).argv == [flag], flag
    # The flexible-array level reaches badc, which implements it.
    assert rewrite(["-fstrict-flex-arrays=3"]).argv == ["-fstrict-flex-arrays=3"]
    for flag in ("-fomit-frame-pointer", "-fno-omit-frame-pointer", "-mno-red-zone"):
        assert rewrite([flag]) == Rewritten([flag], [], []), flag
    for flag in ("-Wall", "-Werror=return-type", "-Wno-sign-compare",
                 "-fno-strict-aliasing", "-falign-loops=1",
                 "-march=x86-64", "-mregparm=3", "-Wl,-r", "-mlittle-endian",
                 "-mabi=lp64", "-fno-optimize-sibling-calls",
                 "-fzero-init-padding-bits=all"):
        r = rewrite([flag])
        assert r == Rewritten([], [], []), (flag, r)
    # A target property badc does not implement is not assumed satisfied
    # because its opposite is: only the spelling that holds is listed.
    for flag in ("-mbig-endian", "-mabi=ilp32"):
        assert rewrite([flag]).unknown == [flag], flag
    # Every reserved register reaches badc, which honors it or fails the
    # unit; the shim no longer decides which spellings it can drop.
    for flag in ("-ffixed-x18", "-ffixed-x9", "-ffixed-q16", "-ffixed-r12"):
        assert rewrite([flag]) == Rewritten([flag], [], []), flag
    assert rewrite(["-fno-PIE", "-Wa,-mrelax-relocations=no"]).argv == \
        ["-fno-PIE", "-Wa,-mrelax-relocations=no"]
    # The plain-char selection reaches badc: the kernel passes it on every
    # unit and it inverts the linux-x64 default.
    assert rewrite(["-funsigned-char"]) == Rewritten(["-funsigned-char"], [], [])
    assert rewrite(["-fsigned-char"]) == Rewritten(["-fsigned-char"], [], [])
    # CONFIG_FRAME_WARN's bound and a unit's opt-out reach badc, which
    # implements both; the rest of `-W` stays dropped.
    for flag in ("-Wframe-larger-than=2048", "-Wno-frame-larger-than"):
        assert rewrite([flag]) == Rewritten([flag], [], []), flag
    assert rewrite(["-Wframe-larger-than"]) == Rewritten([], [], [])
    # A diagnostic option badc takes reaches it in the kernel's order; one it
    # does not take is dropped, and none is taken unasked.
    # A sanitizer check badc implements is forwarded; one it refuses is
    # dropped and reported.
    takes = {"-fsanitize=shift", "-fsanitize-trap=undefined"}.__contains__
    r = rewrite(["-fsanitize=shift", "-fsanitize=bounds-strict",
                 "-fsanitize-trap=undefined"], takes)
    assert r == Rewritten(["-fsanitize=shift", "-fsanitize-trap=undefined"],
                          ["-fsanitize=bounds-strict"], []), r
    takes = {"-Wall", "-Wno-pointer-sign", "-Werror=return-type"}.__contains__
    r = rewrite(["-Wall", "-Wundef", "-Wno-pointer-sign", "-Wa,-x",
                 "-Werror=return-type", "-Wl,-r"], takes)
    assert r == Rewritten(["-Wall", "-Wno-pointer-sign", "-Wa,-x",
                           "-Werror=return-type"], [], []), r
    # badc answers once per spelling, through one file a build's units
    # share, which another badc binary's answers replace.
    if os.name == "posix":
        with tempfile.TemporaryDirectory() as d:
            fake, calls = os.path.join(d, "badc"), os.path.join(d, "calls")
            cache = os.path.join(d, "wflags.json")
            with open(fake, "w") as f:
                f.write(f"#!/bin/sh\necho \"$2\" >> '{calls}'\n[ \"$2\" = -Wall ]\n")
            os.chmod(fake, 0o755)
            for _ in range(2):
                assert badc_accepts(fake, "-Wall", cache) is True
                assert badc_accepts(fake, "-Wbogus", cache) is False
            with open(calls) as f:
                assert f.read() == "-Wall\n-Wbogus\n"
            os.utime(fake, ns=(1, 1))
            assert badc_accepts(fake, "-Wall", cache) is True
            with open(calls) as f:
                assert f.read() == "-Wall\n-Wbogus\n-Wall\n"
            with open(cache) as f:
                assert set(json.load(f)["answers"]) == {"-Wall"}
            assert sorted(os.listdir(d)) == ["badc", "calls", "wflags.json"]

    # Success-path diagnostics: tagged with the unit when a log is
    # configured, left to the caller to forward when none is.
    saved = os.environ.pop("BADC_WARN_LOG", None)
    try:
        assert warn_log("cc", "kernel/fork.c", "badc: warning: w\n") is False
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "warnings.txt")
            os.environ["BADC_WARN_LOG"] = path
            assert warn_log("cc", "kernel/fork.c", "a\n\nb\n") is True
            with open(path) as f:
                assert f.read() == ("cc\tkernel/fork.c\ta\n"
                                    "cc\tkernel/fork.c\tb\n")
            # An unapplied flag goes down the same channel, once per
            # spelling, so the build's diagnostic summary counts it.
            os.truncate(path, 0)
            report_unsupported("mm/slub.c", ["-funsigned-char",
                                            "-funsigned-char"])
            with open(path) as f:
                assert f.read() == ("flag\tmm/slub.c\tbuildcc: warning: "
                                    "-funsigned-char not applied: badc has "
                                    "no equivalent\n")
    finally:
        os.environ.pop("BADC_WARN_LOG", None)
        if saved is not None:
            os.environ["BADC_WARN_LOG"] = saved

    # A kernel unit whose source the tree does not have: no compiler runs and
    # the unit is recorded apart from a compile failure.
    saved = os.environ.pop("BADC_MANIFEST", None)
    err, sys.stderr = sys.stderr, io.StringIO()
    try:
        with tempfile.TemporaryDirectory() as d:
            path = os.path.join(d, "manifest.txt")
            os.environ["BADC_MANIFEST"] = path
            gone = os.path.join(d, "generated.c")
            rc = main(["-c", "-D__KERNEL__", "-o",
                       os.path.join(d, "generated.o"), gone])
            assert rc == 1, rc
            assert "source does not exist" in sys.stderr.getvalue()
            with open(path) as f:
                assert f.read() == f"missing\t{gone}\n"
    finally:
        sys.stderr = err
        os.environ.pop("BADC_MANIFEST", None)
        if saved is not None:
            os.environ["BADC_MANIFEST"] = saved
    print("linux buildcc: self-test ok", flush=True)
    return 0


if __name__ == "__main__":
    if sys.argv[1:] == ["--self-test"]:
        raise SystemExit(_self_test())
    raise SystemExit(main(sys.argv[1:]))
