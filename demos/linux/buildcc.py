#!/usr/bin/env python3
"""Kbuild CC shim: badc builds the kernel's C, gcc keeps the rest.

Named as the kernel's CC. It routes each invocation and records the
outcome; badc's command line accounts for every flag of a unit itself.
Per invocation:

- Kernel C compile (-c, -D__KERNEL__, a .c source, not -m16/-m32): badc
  compiles it with the unit's own command line, and only badc. The
  dependency flags reach it too, so badc writes the .d file kbuild's
  fixdep consumes; no other compiler runs and no other compiler's object
  can end up in the image. A badc failure is the shim's failure: its exit
  status and diagnostic go straight to make, which stops at the defect.
  Recorded in the manifest as `badc` or `fail`.
- Kernel assembly (-c, -D__KERNEL__, a .S / .s source): badc assembles
  it, and gas assembles it when badc cannot. kbuild routes .S through
  $(CC), not $(AS), so this shim is where an assembly unit is decided.
  Recorded as `badc-asm` or `gas`, with badc's own diagnostic as the
  detail of a `gas` line. Unlike the C path a fallback here is expected,
  so it is measured rather than fatal.
- A unit named in ``$BADC_FALLBACK`` is compiled by the real compiler and
  recorded as `fallback`: the bisect tool for a suspected miscompile,
  explicit and visible in the manifest.
- A kernel unit whose source is not in the tree: no compiler runs and the
  unit is recorded as `missing`, apart from a unit badc cannot compile.
- ``--version``: answered with badc's identification when ``$BADC`` is
  set. kbuild records ``$(CC) --version | head -n1`` as
  ``CONFIG_CC_VERSION_TEXT`` and re-runs Kconfig when the build's CC
  answers otherwise, so the answer comes from this shim itself.
- Anything else (cc-option probes, -E, -S, links, the host tools, the
  16- and 32-bit C units badc does not compile): the real compiler,
  untouched. The configuration is the reference compiler's.

What the shim adds to a unit's line is the build's policy towards the
diagnostics badc's options report (``POLICY``): the probes that chose the
unit's flags asked gcc, so a `-W` option naming a warning badc does not
implement selects nothing, and an option badc takes without applying it
is reported and built without rather than failing the unit. Those reports
reach the warning log, which the build summarizes.

A warning comes with `rc == 0`. With ``$BADC_WARN_LOG`` set, what badc
wrote on a successful compile is appended there tagged with the unit;
without it, it goes to stderr.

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
import os
import subprocess
import sys
import tempfile

# The build's policy towards what badc reports about a unit's options.
# DWARF: badc writes version 4 whatever `-gdwarf-<n>` asks, one fact for
# the whole build. A warning badc does not implement selects nothing. An
# option taken without being applied builds the unit and is reported.
POLICY = [
    "-Wno-dwarf-output",
    "-Wno-unimplemented-warning-option",
    "-Wno-error=unsupported-option",
    "-Wno-error=ignored-optimization-argument",
]

# Options whose operand is the next argument, so it is not the source.
TAKES_ARG = {"-I", "-include", "-imacros", "-iquote", "-isystem", "-idirafter",
             "-MF", "-MT", "-MQ", "-o", "-x", "--param", "-Xassembler",
             "-Xlinker"}

SOURCE_SUFFIXES = (".c", ".S", ".s")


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


def source_of(argv: list[str]) -> str | None:
    """The compiled source: a positional `.c` / `.S` / `.s` argument.

    An option's separate operand is not positional: the kernel's vDSO units
    are built with `-include lib/vdso/gettimeofday.c` ahead of the source,
    and taking the first `.c` token anywhere picks that up instead."""
    i = 0
    while i < len(argv):
        a = argv[i]
        if a in TAKES_ARG:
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


def badc_command(badc: str, target: str, argv: list[str], env) -> list[str]:
    """badc's command for a kernel unit: the unit's line, then the policy."""
    return [badc, "--gnu", "-q", f"--target={target}", *checks(env), *argv,
            *POLICY]


def checks(env) -> list[str]:
    """The options $BADC_VERIFY_SSA adds to every badc compile."""
    return ["--verify-ssa"] if env.get("BADC_VERIFY_SSA") == "1" else []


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
        # and there is no verdict on badc.
        manifest("missing", src)
        sys.stderr.write(f"buildcc: error: {src}: source does not exist; "
                         f"nothing was compiled\n")
        return 1

    if not badc:
        sys.exit("buildcc: $BADC is not set")
    target = os.environ.get("BADC_TARGET", "linux-x64")
    timeout = float(os.environ.get("BADC_TIMEOUT", "300"))
    cmd = badc_command(badc, target, argv, os.environ)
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


def _self_test() -> int:
    assert checks({}) == [] and checks({"BADC_VERIFY_SSA": "0"}) == []
    assert checks({"BADC_VERIFY_SSA": "1"}) == ["--verify-ssa"]
    # The unit's line reaches badc whole and in order, the policy after it
    # so a `-Werror` on the line does not undo it.
    line = ["-c", "-D__KERNEL__", "-Werror", "-include", "lib/vdso/a.c",
            "-o", "a.o", "kernel/a.c"]
    assert badc_command("badc", "linux-x64", line, {}) == [
        "badc", "--gnu", "-q", "--target=linux-x64", *line, *POLICY]
    # The kernel provides x18. Preserve both per-unit hardening and
    # the later opt-out on files that set up the shadow stack.
    hardening = ["-fzero-call-used-regs=used-gpr", "-ffixed-x18",
                 "-fsanitize=shadow-call-stack", "-fno-sanitize=shadow-call-stack"]
    assert badc_command("badc", "linux-aarch64", [*line, *hardening], {}) == [
        "badc", "--gnu", "-q", "--target=linux-aarch64", *line, *hardening, *POLICY]
    assert source_of(line) == "kernel/a.c"
    assert source_of(["-x", "c.c", "-c", "b.S"]) == "b.S"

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
