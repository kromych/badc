#!/usr/bin/env python3
"""Bootstrap the upstream Zig 0.15.2 compiler with badc for all five targets
and validate a bit-for-bit Stage 3 == Stage 4 fixed point.

Pipeline (zero external C or Zig compilers; badc compiles and links every stage):
  Stage 0: badc compiles stage1/wasm2c.c -> zig-wasm2c -> translates stage1/zig1.wasm -> zig1.c
  Stage 1: badc compiles zig1.c + stage1/wasi.c -> zig1
  Stage 2: zig1 compiles lib/compiler_rt.zig + src/main.zig (dev = .full) for all 5 targets
           badc compiles and links all 5 standalone Stage 2 executables
  Stage 3: Stage 2 host zig compiles compiler_rt.zig + src/main.zig for all 5 targets
           badc compiles and links all 5 standalone Stage 3 executables
  Stage 4: Stage 3 host zig compiles compiler_rt.zig + src/main.zig for all 5 targets
           badc compiles and links all 5 standalone Stage 4 executables
  Verify : SHA-256 bit-for-bit equality between Stage 3 and Stage 4 across all 25 artifacts
           (compiler_rt.c, zig.c, compiler_rt.o, zig.o, and executable for every target).
"""

from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor
from dataclasses import dataclass
import hashlib
import platform
import shutil
import subprocess
import sys
import time
from pathlib import Path

ZIG_VERSION = "0.15.2"
ZIG_REPO = "https://github.com/ziglang/zig.git"
ZIG_COMMIT = "e4cbd752c8c05f131051f8c873cff7823177d7d3"

ROOT = Path(__file__).resolve().parents[2]
DEMO_DIR = Path(__file__).resolve().parent
SRC_DIR = DEMO_DIR / "src" / f"zig-{ZIG_VERSION}"
BUILD_DIR = DEMO_DIR / "build_zig"


@dataclass(frozen=True)
class TargetSpec:
    badc: str
    zig: str
    c_flags: tuple[str, ...]
    ext: str


@dataclass(frozen=True)
class BuildCtx:
    badc: Path
    config_zig: Path
    sdk: str | None
    linux_stubs: dict[str, Path]
    jobs: int


ALL_TARGETS: tuple[TargetSpec, ...] = (
    TargetSpec("macos-aarch64", "aarch64-macos", (), ""),
    TargetSpec("linux-aarch64", "aarch64-linux-musl", (), ""),
    TargetSpec("linux-x64", "x86_64-linux-musl", ("-Dzig_gnuc_asm=1",), ""),
    TargetSpec("windows-x64", "x86_64-windows-msvc", ("-Dzig_gnuc_asm=1",), ".exe"),
    TargetSpec("windows-arm64", "aarch64-windows-msvc", (), ".exe"),
)

CONFIG_FULL_ZIG = f"""pub const have_llvm = false;
pub const llvm_has_m68k = false;
pub const llvm_has_csky = false;
pub const llvm_has_arc = false;
pub const llvm_has_xtensa = false;
pub const version: [:0]const u8 = "{ZIG_VERSION}";
pub const semver = @import("std").SemanticVersion.parse(version) catch unreachable;
pub const enable_debug_extensions = false;
pub const enable_logging = false;
pub const enable_link_snapshots = false;
pub const enable_tracy = false;
pub const value_tracing = false;
pub const skip_non_native = false;
pub const debug_gpa = false;
pub const dev = .full;
pub const value_interpret_mode = .direct;
"""


def host_badc_target() -> str:
    sys_name = platform.system().lower()
    mach = platform.machine().lower()
    is_arm = mach in ("arm64", "aarch64")
    if sys_name == "darwin":
        if not is_arm:
            raise RuntimeError(f"unsupported macOS architecture: {mach} (badc supports macos-aarch64)")
        return "macos-aarch64"
    if sys_name == "linux":
        return "linux-aarch64" if is_arm else "linux-x64"
    if sys_name == "windows":
        return "windows-arm64" if is_arm else "windows-x64"
    raise RuntimeError(f"unsupported host platform: {sys_name} / {mach}")


def run(cmd: list[str], *, timeout: int, cwd: Path | None = None, label: str = ""):
    t0 = time.monotonic()
    try:
        r = subprocess.run(cmd, cwd=cwd, capture_output=True, text=True, timeout=timeout)
    except subprocess.TimeoutExpired as exc:
        raise RuntimeError(f"TIMEOUT after {timeout}s ({label or cmd[0]})") from exc
    dt = time.monotonic() - t0
    if r.returncode != 0:
        parts = [p.strip() for p in (r.stdout, r.stderr) if p and p.strip()]
        msg = "\n".join(parts)
        if len(msg) > 1200:
            msg = "...\n" + msg[-1200:]
        raise RuntimeError(f"FAILED rc={r.returncode} after {dt:.1f}s ({label or cmd[0]}):\n{msg}")
    return r, dt


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        for chunk in iter(lambda: f.read(1 << 20), b""):
            h.update(chunk)
    return h.hexdigest()


def ensure_zig_source() -> None:
    if not (SRC_DIR / ".git").exists():
        if SRC_DIR.exists():
            shutil.rmtree(SRC_DIR)
        SRC_DIR.parent.mkdir(parents=True, exist_ok=True)
        tmp_dir = SRC_DIR.parent / f".tmp-zig-{ZIG_VERSION}"
        shutil.rmtree(tmp_dir, ignore_errors=True)
        try:
            run(
                ["git", "clone", "--depth", "1", "--branch", ZIG_VERSION, ZIG_REPO, str(tmp_dir)],
                timeout=300,
                label="git clone zig",
            )
            tmp_dir.rename(SRC_DIR)
        except Exception:
            shutil.rmtree(tmp_dir, ignore_errors=True)
            raise
    rev, _ = run(["git", "-C", str(SRC_DIR), "rev-parse", "HEAD"], timeout=30, label="git rev-parse")
    if rev.stdout.strip() != ZIG_COMMIT:
        raise RuntimeError(f"expected zig {ZIG_VERSION} ({ZIG_COMMIT}), got {rev.stdout.strip()}")


def patch_file(path: Path, edits: list[tuple[str, str, int]]) -> None:
    text = path.read_text(encoding="utf-8")
    updated = text
    for old, new, expected in edits:
        if old in updated:
            count = updated.count(old)
            if count != expected:
                raise RuntimeError(f"{path}: expected {expected} match(es), found {count}")
            updated = updated.replace(old, new)
        elif new not in updated:
            raise RuntimeError(f"{path}: neither original nor patched snippet found")
    if updated != text:
        with path.open("w", encoding="utf-8", newline="\n") as f:
            f.write(updated)


def apply_upstream_ub_fixes() -> None:
    """Apply two minimal UB fixes to upstream Zig 0.15.2's C backend:
    1. src/codegen/c/Type.zig:2322,2371: call !compareAllWithZero(.eq, zcu) instead of
       orderAgainstZero(zcu).compare(.neq) so aggregate sentinels on char-sized packed
       structs do not hit Value.orderAgainstZeroInner's unreachable (also triggers
       Clang -fsanitize=unreachable).
    2. src/codegen/c/Type.zig:3364 & src/codegen/c.zig:181: widen AlignAs from packed u12
       to packed u16 with `_pad: u4 = 0` so C uint16_t storage has no uninitialized top
       4 bits when hashed/compared in free_locals_map.
    """
    patch_file(
        SRC_DIR / "src/codegen/c/Type.zig",
        [
            (
                "else => |sentinel| Value.fromInterned(sentinel).orderAgainstZero(zcu).compare(.neq),",
                "else => |sentinel| !Value.fromInterned(sentinel).compareAllWithZero(.eq, zcu),",
                2,
            ),
            (
                "        const Flags = packed struct(u32) {\n"
                "            alignas: AlignAs,\n"
                "            _: u20 = 0,\n"
                "        };",
                "        const Flags = packed struct(u32) {\n"
                "            alignas: AlignAs,\n"
                "            _: u16 = 0,\n"
                "        };",
                1,
            ),
            (
                "pub const AlignAs = packed struct {\n"
                "    @\"align\": InternPool.Alignment,\n"
                "    abi: InternPool.Alignment,",
                "pub const AlignAs = packed struct(u16) {\n"
                "    @\"align\": InternPool.Alignment,\n"
                "    abi: InternPool.Alignment,\n"
                "    _pad: u4 = 0,",
                1,
            ),
        ],
    )
    patch_file(
        SRC_DIR / "src/codegen/c.zig",
        [
            (
                "    flags: packed struct(u32) {\n"
                "        alignas: CType.AlignAs,\n"
                "        _: u20 = undefined,\n"
                "    },",
                "    flags: packed struct(u32) {\n"
                "        alignas: CType.AlignAs,\n"
                "        _: u16 = undefined,\n"
                "    },",
                1,
            ),
        ],
    )


def resolve_macos_sdk(override: str | None) -> str:
    if override:
        return override
    if platform.system().lower() != "darwin":
        raise RuntimeError(
            "macos-aarch64 requested on a non-macOS host; pass --macos-sdk=<path> "
            "or omit macos-aarch64 from --targets"
        )
    r, _ = run(["xcrun", "--show-sdk-path"], timeout=15, label="xcrun sdk")
    return r.stdout.strip()


def prepare_linux_errno_stubs(badc: Path, stub_root: Path, wanted: list[str]) -> dict[str, Path]:
    linux_targets = [t for t in ("linux-aarch64", "linux-x64") if t in wanted]
    if not linux_targets:
        return {}
    stub_root.mkdir(parents=True, exist_ok=True)
    stub_src = stub_root / "errno_stub.c"
    stub_src.write_text("int *__errno_location(void) { return 0; }\n", encoding="utf-8")
    out: dict[str, Path] = {}
    for tgt in linux_targets:
        d = stub_root / tgt
        d.mkdir(parents=True, exist_ok=True)
        so = d / "libc.so.6"
        run([str(badc), f"--target={tgt}", "-shared", str(stub_src), "-o", str(so)], timeout=60, label=f"stub {tgt}")
        out[tgt] = so
    return out


def link_flags_for(tgt: str, ctx: BuildCtx) -> list[str]:
    if tgt == "macos-aarch64":
        if ctx.sdk is None:
            raise RuntimeError("macOS SDK required to link macos-aarch64")
        return [f"--sysroot={ctx.sdk}", "-lSystem"]
    if tgt in ctx.linux_stubs:
        return [str(ctx.linux_stubs[tgt])]
    if tgt.startswith("windows-"):
        return ["-lntdll", "-lws2_32", "-lkernel32", "-ladvapi32", "-lversion", "-lcrypt32"]
    return []


def build_stage1(ctx: BuildCtx, host_tgt: str) -> Path:
    s1 = BUILD_DIR / "stage1"
    s1.mkdir(parents=True, exist_ok=True)
    ext = ".exe" if host_tgt.startswith("windows-") else ""
    wasm2c = s1 / f"zig-wasm2c_{host_tgt}{ext}"
    zig1_c = s1 / "zig1.c"
    wasi_o = s1 / f"wasi_{host_tgt}.o"
    zig1_o = s1 / f"zig1_{host_tgt}.o"
    zig1 = s1 / f"zig1_{host_tgt}{ext}"
    stamp = s1 / f"zig1_{host_tgt}.sha256"
    badc_hash = sha256_file(ctx.badc)
    if zig1.exists() and stamp.exists() and stamp.read_text(encoding="utf-8").strip() == badc_hash:
        print(f"[stage1] reusing {zig1}", flush=True)
        return zig1

    lflags = link_flags_for(host_tgt, ctx)
    _, dt = run(
        [str(ctx.badc), f"--target={host_tgt}", "-O", str(SRC_DIR / "stage1/wasm2c.c"), "-o", str(wasm2c), *lflags],
        timeout=120,
        label="badc wasm2c",
    )
    print(f"[stage0] zig-wasm2c: {dt:.2f}s", flush=True)

    _, dt = run([str(wasm2c), str(SRC_DIR / "stage1/zig1.wasm"), str(zig1_c)], timeout=120, label="wasm2c zig1.wasm")
    print(f"[stage0] zig1.c: {dt:.2f}s ({zig1_c.stat().st_size:,} B)", flush=True)

    _, dt = run(
        [str(ctx.badc), f"--target={host_tgt}", "-O", "-c", str(SRC_DIR / "stage1/wasi.c"), "-o", str(wasi_o)],
        timeout=120,
        label="badc wasi.c",
    )
    _, dt2 = run(
        [str(ctx.badc), f"--target={host_tgt}", "-O", "-c", str(zig1_c), "-o", str(zig1_o)],
        timeout=600,
        label="badc zig1.c",
    )
    _, dt3 = run(
        [str(ctx.badc), f"--target={host_tgt}", str(zig1_o), str(wasi_o), "-o", str(zig1), *lflags],
        timeout=120,
        label="link zig1",
    )
    stamp.write_text(badc_hash + "\n", encoding="utf-8")
    print(f"[stage1] zig1: wasi={dt:.2f}s zig1.o={dt2:.1f}s link={dt3:.2f}s", flush=True)
    return zig1


def emit_and_build_stage(
    stage_name: str,
    compiler_bin: Path,
    is_zig1: bool,
    header_dir: Path,
    out_dir: Path,
    targets: list[TargetSpec],
    ctx: BuildCtx,
) -> dict[str, dict[str, Path]]:
    out_dir.mkdir(parents=True, exist_ok=True)
    cache_root = out_dir / "_cache"

    def emit_one(spec: TargetSpec) -> None:
        crt_c = out_dir / f"compiler_rt_{spec.badc}.c"
        zig_c = out_dir / f"zig_{spec.badc}.c"
        prefix = [str(compiler_bin), str(SRC_DIR / "lib")] if is_zig1 else [str(compiler_bin)]
        if is_zig1:
            cache_args: list[str] = []
        else:
            cdir = cache_root / f"c_{spec.badc}"
            gdir = cache_root / f"g_{spec.badc}"
            shutil.rmtree(cdir, ignore_errors=True)
            shutil.rmtree(gdir, ignore_errors=True)
            cache_args = [
                "--zig-lib-dir", str(SRC_DIR / "lib"),
                "--cache-dir", str(cdir),
                "--global-cache-dir", str(gdir),
            ]
        common = [
            *cache_args,
            "-ofmt=c", "-OReleaseSmall", "-fsingle-threaded",
            "-target", spec.zig, "-mcpu", "baseline",
        ]
        crt_cmd = [
            *prefix, "build-obj", *common,
            "--name", "compiler_rt",
            f"-femit-bin={crt_c}",
            f"-Mroot={SRC_DIR / 'lib/compiler_rt.zig'}",
        ]
        zig_cmd = [
            *prefix, "build-exe", *common, "-lc",
            "--name", "zig",
            f"-femit-bin={zig_c}",
            "--dep", "build_options", "--dep", "aro",
            f"-Mroot={SRC_DIR / 'src/main.zig'}",
            f"-Mbuild_options={ctx.config_zig}",
            f"-Maro={SRC_DIR / 'lib/compiler/aro/aro.zig'}",
        ]
        _, dt1 = run(crt_cmd, timeout=240, label=f"{stage_name} emit crt {spec.badc}")
        _, dt2 = run(zig_cmd, timeout=480, label=f"{stage_name} emit zig {spec.badc}")
        print(
            f"[{stage_name} emit] {spec.badc:14s}: crt={dt1:.1f}s ({crt_c.stat().st_size:,} B) "
            f"zig={dt2:.1f}s ({zig_c.stat().st_size:,} B)",
            flush=True,
        )

    workers = min(ctx.jobs, len(targets))
    with ThreadPoolExecutor(max_workers=workers) as ex:
        list(ex.map(emit_one, targets))

    def compile_one(spec: TargetSpec) -> tuple[str, dict[str, Path]]:
        crt_c = out_dir / f"compiler_rt_{spec.badc}.c"
        zig_c = out_dir / f"zig_{spec.badc}.c"
        crt_o = out_dir / f"compiler_rt_{spec.badc}.o"
        zig_o = out_dir / f"zig_{spec.badc}.o"
        exe = out_dir / f"zig_{spec.badc}{spec.ext}"

        base = [
            str(ctx.badc), f"--target={spec.badc}", "-O", "-Wno-incompatible-pointer-types",
            f"-I{header_dir}", *spec.c_flags,
        ]
        _, dt1 = run([*base, "-c", str(crt_c), "-o", str(crt_o)], timeout=240, label=f"{stage_name} crt.o {spec.badc}")
        _, dt2 = run([*base, "-c", str(zig_c), "-o", str(zig_o)], timeout=900, label=f"{stage_name} zig.o {spec.badc}")
        lflags = link_flags_for(spec.badc, ctx)
        _, dt3 = run(
            [str(ctx.badc), f"--target={spec.badc}", str(zig_o), str(crt_o), "-o", str(exe), *lflags],
            timeout=180,
            label=f"{stage_name} link {spec.badc}",
        )
        print(
            f"[{stage_name} badc] {spec.badc:14s}: crt.o={dt1:.1f}s zig.o={dt2:.1f}s "
            f"link={dt3:.2f}s exe={exe.stat().st_size:,} B",
            flush=True,
        )
        return spec.badc, {"crt.c": crt_c, "zig.c": zig_c, "crt.o": crt_o, "zig.o": zig_o, "exe": exe}

    with ThreadPoolExecutor(max_workers=workers) as ex:
        return dict(ex.map(compile_one, targets))


def default_badc_path() -> Path:
    ext = ".exe" if platform.system().lower() == "windows" else ""
    return ROOT / "target/release" / f"badc{ext}"


def main() -> int:
    ap = argparse.ArgumentParser(
        description="Bootstrap Zig 0.15.2 with badc across all 5 platforms and verify Stage 3 == Stage 4 fixed point."
    )
    ap.add_argument("--badc", type=Path, default=default_badc_path(), help="Path to badc binary")
    ap.add_argument("--targets", default=",".join(s.badc for s in ALL_TARGETS), help="Comma-separated badc targets")
    ap.add_argument("--macos-sdk", default=None, help="Path to macOS SDK sysroot (default: xcrun --show-sdk-path on macOS)")
    ap.add_argument("--jobs", type=int, default=5, help="Max parallel target workers")
    ap.add_argument("--skip-clone", action="store_true", help="Assume demos/zig/src/zig-0.15.2 already exists")
    args = ap.parse_args()

    if args.jobs < 1:
        print("error: --jobs must be >= 1", file=sys.stderr)
        return 1
    if not args.badc.exists():
        print(
            f"error: badc binary not found at {args.badc}; build with `cargo build --release --features \"full zig\"`",
            file=sys.stderr,
        )
        return 1

    spec_map = {s.badc: s for s in ALL_TARGETS}
    wanted: list[str] = []
    for raw in args.targets.split(","):
        t = raw.strip()
        if not t:
            continue
        if t not in spec_map:
            print(f"error: unknown target `{t}` (valid: {', '.join(spec_map)})", file=sys.stderr)
            return 1
        if t not in wanted:
            wanted.append(t)
    host_tgt = host_badc_target()
    if host_tgt not in wanted:
        print(f"error: host target `{host_tgt}` must be included in --targets for self-hosting stages", file=sys.stderr)
        return 1
    targets = [spec_map[t] for t in wanted]

    if not args.skip_clone:
        ensure_zig_source()
    apply_upstream_ub_fixes()

    BUILD_DIR.mkdir(parents=True, exist_ok=True)
    config_zig = BUILD_DIR / "config_full.zig"
    config_zig.write_text(CONFIG_FULL_ZIG, encoding="utf-8")

    sdk = resolve_macos_sdk(args.macos_sdk) if "macos-aarch64" in wanted else None
    linux_stubs = prepare_linux_errno_stubs(args.badc, BUILD_DIR / "stubs", wanted)
    ctx = BuildCtx(args.badc, config_zig, sdk, linux_stubs, args.jobs)

    t_total = time.monotonic()
    compiler = build_stage1(ctx, host_tgt)
    stages: dict[str, dict[str, dict[str, Path]]] = {}
    for stage_name, is_zig1, header_dir in (
        ("stage2", True, SRC_DIR / "stage1"),
        ("stage3", False, SRC_DIR / "lib"),
        ("stage4", False, SRC_DIR / "lib"),
    ):
        built = emit_and_build_stage(stage_name, compiler, is_zig1, header_dir, BUILD_DIR / stage_name, targets, ctx)
        stages[stage_name] = built
        compiler = built[host_tgt]["exe"]
        r, _ = run([str(compiler), "version"], timeout=30, label=f"{stage_name} version")
        got = r.stdout.strip()
        print(f"[{stage_name} check] {compiler.name} version => {got}", flush=True)
        if got != ZIG_VERSION:
            raise RuntimeError(f"{stage_name} version mismatch: expected {ZIG_VERSION}, got {got!r}")

    print("\n=== FIXED-POINT VALIDATION (STAGE 3 == STAGE 4) ===", flush=True)
    mismatches = 0
    for spec in targets:
        for kind in ("crt.c", "zig.c", "crt.o", "zig.o", "exe"):
            p3 = stages["stage3"][spec.badc][kind]
            p4 = stages["stage4"][spec.badc][kind]
            h3 = sha256_file(p3)
            h4 = sha256_file(p4)
            ok = h3 == h4
            if not ok:
                mismatches += 1
            status = "MATCH" if ok else "MISMATCH"
            print(f"  {spec.badc:14s} {kind:5s} ({p4.stat().st_size:11,d} B)  {h4[:16]}  {status}", flush=True)

    print(f"\nTotal wall time: {time.monotonic() - t_total:.1f}s, mismatches={mismatches}", flush=True)
    return 0 if mismatches == 0 else 1


if __name__ == "__main__":
    raise SystemExit(main())
