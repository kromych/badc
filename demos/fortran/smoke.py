#!/usr/bin/env python3
"""Build, link, and verify Reference BLAS, Reference LAPACK, MINPACK, FFTPACK,
and QUADPACK using badc's Fortran 90 frontend."""

import glob
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.abspath(os.path.join(HERE, "..", ".."))
SRC_DIR = os.environ.get("FORTRAN_LIBS_DIR", os.path.join(HERE, "src"))
BUILD_DIR = os.path.join(HERE, "build")
EXE = ".exe" if sys.platform == "win32" else ""


def compile_and_archive(badc: str, files: list[str], out_dir: str, lib_name: str, extra_flags=()) -> tuple[list[str], str]:
    objs = []
    for f in files:
        stem = os.path.splitext(os.path.basename(f))[0]
        obj = os.path.join(out_dir, f"{stem}.o")
        run([badc, "-O", "--verify-ssa", *extra_flags, "-J", out_dir, "-c", f, "-o", obj], capture=True)
        objs.append(obj)
    lib = os.path.join(out_dir, lib_name)
    run([badc, "--ar", "rcs", lib, *objs], capture=True)
    return objs, lib


def find_badc() -> str:
    env = os.environ.get("BADC")
    if env:
        return env
    for rel in ("target/release/badc", "target/debug/badc"):
        p = os.path.join(ROOT, rel)
        if os.path.isfile(p):
            return p
    return shutil.which("badc") or os.path.join(ROOT, "target/release/badc")


def run(cmd, *, cwd=None, stdin_data=None, capture=False, check=True):
    res = subprocess.run(
        cmd,
        cwd=cwd,
        input=stdin_data,
        capture_output=capture,
        text=True,
    )
    if check and res.returncode != 0:
        if capture:
            sys.stderr.write(res.stdout)
            sys.stderr.write(res.stderr)
        raise RuntimeError(f"command failed (rc={res.returncode}): {' '.join(cmd)}")
    return res


def has_fortran_feature(badc: str) -> bool:
    res = subprocess.run([badc, "--help"], capture_output=True, text=True)
    return "fortran" in (res.stdout + res.stderr).lower()


def verify_blas(badc: str, lapack_root: str) -> str:
    out = os.path.join(BUILD_DIR, "blas")
    shutil.rmtree(out, ignore_errors=True)
    os.makedirs(out, exist_ok=True)
    src = os.path.join(lapack_root, "BLAS", "SRC")
    tst = os.path.join(lapack_root, "BLAS", "TESTING")

    files = sorted(glob.glob(os.path.join(src, "*.f")) + glob.glob(os.path.join(src, "*.f90")))
    assert len(files) >= 169, f"expected >=169 BLAS files, got {len(files)}"
    objs, libblas = compile_and_archive(badc, files, out, "libblas.a")

    # Level 1 tests
    total_tests = 0
    for pfx in ("s", "d", "c", "z"):
        exe = os.path.join(out, f"{pfx}blat1{EXE}")
        run([badc, "-O", "--verify-ssa", os.path.join(tst, f"{pfx}blat1.f"), libblas, "-o", exe], capture=True)
        res = run([exe], capture=True)
        matches = list(re.finditer(r"(\d+)\s+RUN,\s+(\d+)\s+FAILED", res.stdout))
        assert len(matches) >= 10, f"{pfx}blat1 produced too few results:\n{res.stdout}"
        for m in matches:
            total_tests += int(m.group(1))
            assert int(m.group(2)) == 0, f"{pfx}blat1 had failures:\n{res.stdout}"

    # Level 2 & 3 tests (data-driven)
    for pfx in ("s", "d", "c", "z"):
        for lvl in ("2", "3"):
            name = f"{pfx}blat{lvl}"
            exe = os.path.join(out, f"{name}{EXE}")
            run([badc, "-O", "--verify-ssa", os.path.join(tst, f"{name}.f"), libblas, "-o", exe], capture=True)
            inp = Path(tst, f"{name}.in").read_text(encoding="utf-8", errors="ignore")
            run([exe], cwd=out, stdin_data=inp, capture=True)
            summ = Path(out, f"{name}.out").read_text(encoding="utf-8", errors="ignore")
            assert "FATAL" not in summ and not re.search(r"[1-9]\d*\s+FAILED", summ) and "PASSED THE TESTS" in summ, (
                f"{name} failed:\n{summ[-800:]}"
            )
            for m in re.finditer(r"(\d+)\s+TESTS RUN", summ):
                total_tests += int(m.group(1))

    print(f"[PASS] Reference BLAS: {len(objs)} objects, 12/12 Netlib suites passed ({total_tests:,} tests, 0 failures)")
    return libblas


def verify_lapack(badc: str, lapack_root: str, libblas: str) -> None:
    out = os.path.join(BUILD_DIR, "lapack")
    shutil.rmtree(out, ignore_errors=True)
    os.makedirs(out, exist_ok=True)

    blas_objs = glob.glob(os.path.join(os.path.dirname(libblas), "*.o"))
    blas_names = {os.path.splitext(os.path.basename(p))[0].lower() for p in blas_objs}

    src_map = {}
    for d in (os.path.join(lapack_root, "SRC"), os.path.join(lapack_root, "INSTALL")):
        for ext in ("*.f", "*.f90", "*.F", "*.F90"):
            for p in glob.glob(os.path.join(d, ext)):
                stem = os.path.splitext(os.path.basename(p))[0].lower()
                src_map.setdefault(stem, p)
    src_map["dlamch"] = os.path.join(lapack_root, "INSTALL", "dlamch.f")
    src_map["slamch"] = os.path.join(lapack_root, "INSTALL", "slamch.f")

    roots = ["dgesv", "dpotrf", "dpotrs", "dgeqrf", "dorgqr", "dsyev", "dgesvd", "zgesv"]
    re_use = re.compile(r"^\s*USE\s+([A-Za-z0-9_]+)", re.I | re.M)
    re_word = re.compile(r"\b([A-Za-z][A-Za-z0-9_]*)\b")
    seen, queue, visited = set(), list(roots), []
    while queue:
        name = queue.pop(0)
        if name in seen or name in blas_names or name not in src_map:
            continue
        seen.add(name)
        visited.append(name)
        txt = Path(src_map[name]).read_text(encoding="utf-8", errors="ignore")
        is_f90 = src_map[name].lower().endswith(".f90")
        code = "\n".join(
            ln.split("!")[0]
            for ln in txt.splitlines()
            if is_f90 or not (ln and ln[0] in "Cc*!")
        )
        for m in re_use.finditer(code):
            w = m.group(1).lower()
            if w in src_map and w not in seen:
                queue.append(w)
        for m in re_word.finditer(code):
            w = m.group(1).lower()
            if w in src_map and w not in seen and w not in blas_names:
                queue.append(w)

    ordered = [x for x in visited if x.startswith("la_")] + sorted(x for x in visited if not x.startswith("la_"))
    objs, liblapack = compile_and_archive(badc, [src_map[n] for n in ordered], out, "liblapack.a", extra_flags=("-I", out))

    driver = os.path.join(out, "verify_lapack.f90")
    Path(driver).write_text("""program verify_lapack
  implicit none
  integer, parameter :: wp = kind(1.0d0)
  real(wp), parameter :: tol = 1.0d-12
  call test_dgesv(); call test_zgesv(); call test_dpotrf()
  call test_dgeqrf(); call test_dsyev(); call test_dgesvd()
contains
  subroutine test_dgesv()
    integer, parameter :: n = 12
    real(wp) :: a(n,n), a0(n,n), b(n), b0(n)
    integer :: ipiv(n), info, i, j
    do j = 1, n
      do i = 1, n; a(i,j) = 1.0_wp / real(i + j + 1, wp); end do
      a(j,j) = a(j,j) + 2.5_wp; b(j) = sin(real(j, wp))
    end do
    a0 = a; b0 = b
    call dgesv(n, 1, a, n, ipiv, b, n, info)
    if (info /= 0 .or. maxval(abs(matmul(a0, b) - b0)) > tol) error stop 1
  end subroutine
  subroutine test_zgesv()
    integer, parameter :: n = 8
    complex(wp) :: a(n,n), a0(n,n), b(n), b0(n)
    integer :: ipiv(n), info, i, j
    do j = 1, n
      do i = 1, n; a(i,j) = cmplx(cos(0.3_wp*(i+j)), sin(0.4_wp*(i-j)), wp); end do
      a(j,j) = a(j,j) + (4.0_wp, 1.0_wp); b(j) = cmplx(real(j, wp), -0.5_wp*real(j, wp), wp)
    end do
    a0 = a; b0 = b
    call zgesv(n, 1, a, n, ipiv, b, n, info)
    if (info /= 0 .or. maxval(abs(matmul(a0, b) - b0)) > tol) error stop 2
  end subroutine
  subroutine test_dpotrf()
    integer, parameter :: n = 10
    real(wp) :: m(n,n), a(n,n), a0(n,n), b(n), b0(n)
    integer :: info, i, j
    do j = 1, n
      do i = 1, n; m(i,j) = cos(0.2_wp*real(i*j, wp)); end do
      b(j) = real(j, wp) * 0.25_wp
    end do
    a = matmul(transpose(m), m)
    do i = 1, n; a(i,i) = a(i,i) + 3.0_wp; end do
    a0 = a; b0 = b
    call dpotrf('L', n, a, n, info)
    if (info /= 0) error stop 3
    call dpotrs('L', n, 1, a, n, b, n, info)
    if (info /= 0 .or. maxval(abs(matmul(a0, b) - b0)) > tol) error stop 4
  end subroutine
  subroutine test_dgeqrf()
    integer, parameter :: m = 10, n = 6, lwork = 256
    real(wp) :: a(m,n), a0(m,n), q(m,n), r(n,n), tau(n), work(lwork), qtq(n,n)
    integer :: info, i, j
    do j = 1, n; do i = 1, m; a(i,j) = sin(0.5_wp*real(i,wp) + 0.7_wp*real(j,wp)); end do; end do
    a0 = a
    call dgeqrf(m, n, a, m, tau, work, lwork, info)
    if (info /= 0) error stop 5
    r = 0.0_wp
    do j = 1, n; do i = 1, j; r(i,j) = a(i,j); end do; end do
    q = a
    call dorgqr(m, n, n, q, m, tau, work, lwork, info)
    qtq = matmul(transpose(q), q)
    do i = 1, n; qtq(i,i) = qtq(i,i) - 1.0_wp; end do
    if (info /= 0 .or. maxval(abs(matmul(q, r) - a0)) > tol .or. maxval(abs(qtq)) > tol) error stop 6
  end subroutine
  subroutine test_dsyev()
    integer, parameter :: n = 10, lwork = 512
    real(wp) :: a(n,n), v(n,n), w(n), work(lwork), vd(n,n), vtv(n,n)
    integer :: info, i, j
    do j = 1, n
      do i = 1, j; a(i,j) = cos(0.4_wp*real(i+j, wp)); a(j,i) = a(i,j); end do
      a(j,j) = a(j,j) + real(j, wp)
    end do
    v = a
    call dsyev('V', 'U', n, v, n, w, work, lwork, info)
    do j = 1, n; vd(:,j) = v(:,j) * w(j); end do
    vtv = matmul(transpose(v), v)
    do i = 1, n; vtv(i,i) = vtv(i,i) - 1.0_wp; end do
    if (info /= 0 .or. maxval(abs(matmul(a, v) - vd)) > tol .or. maxval(abs(vtv)) > tol) error stop 7
  end subroutine
  subroutine test_dgesvd()
    integer, parameter :: m = 8, n = 6, lwork = 1024
    real(wp) :: a(m,n), a0(m,n), u(m,m), vt(n,n), s(n), work(lwork), us(m,n)
    integer :: info, i, j
    do j = 1, n; do i = 1, m; a(i,j) = 1.0_wp / real(i + 2*j, wp) + sin(0.6_wp*real(i*j, wp)); end do; end do
    a0 = a
    call dgesvd('A', 'A', m, n, a, m, s, u, m, vt, n, work, lwork, info)
    do j = 1, n; us(:,j) = u(:,j) * s(j); end do
    if (info /= 0 .or. maxval(abs(matmul(us, vt) - a0)) > tol) error stop 8
  end subroutine
end program verify_lapack
""")
    exe = os.path.join(out, f"verify_lapack{EXE}")
    run([badc, "-O", "--verify-ssa", driver, liblapack, libblas, "-o", exe], capture=True)
    run([exe], capture=True)

    # Mixed C17 caller exercising Fortran BLAS + LAPACK
    c_drv = os.path.join(out, "mixed_c.c")
    Path(c_drv).write_text("""#include <math.h>
extern void dgemm_(const char*, const char*, const int*, const int*, const int*,
                   const double*, const double*, const int*, const double*, const int*,
                   const double*, double*, const int*, long long, long long);
extern void dgesv_(const int*, const int*, double*, const int*, int*, double*, const int*, int*);
int main(void) {
    double A[4] = {1, 3, 2, 4}, B[4] = {5, 7, 6, 8}, C[4] = {0};
    int n = 2, nrhs = 1, ipiv[2] = {0}, info = -1;
    double one = 1.0, zero = 0.0;
    dgemm_("N", "N", &n, &n, &n, &one, A, &n, B, &n, &zero, C, &n, 1, 1);
    if (fabs(C[0]-19) + fabs(C[1]-43) + fabs(C[2]-22) + fabs(C[3]-50) > 1e-12) return 1;
    double M[4] = {2, 1, 1, 3}, rhs[2] = {5, 5};
    dgesv_(&n, &nrhs, M, &n, ipiv, rhs, &n, &info);
    if (info != 0 || fabs(rhs[0]-2.0) + fabs(rhs[1]-1.0) > 1e-12) return 2;
    return 0;
}
""")
    c_exe = os.path.join(out, f"mixed_c{EXE}")
    run([badc, "-O", c_drv, liblapack, libblas, "-o", c_exe], capture=True)
    run([c_exe], capture=True)
    print(f"[PASS] Reference LAPACK: {len(objs)} objects, 6/6 drivers + mixed C17 caller passed")


def verify_minpack(badc: str, minpack_root: str) -> None:
    out = os.path.join(BUILD_DIR, "minpack")
    shutil.rmtree(out, ignore_errors=True)
    os.makedirs(out, exist_ok=True)
    _, lib = compile_and_archive(badc, [os.path.join(minpack_root, "src", "minpack.f90")], out, "libminpack.a")

    examples = sorted(glob.glob(os.path.join(minpack_root, "examples", "example_*.f90")))
    tests = sorted(glob.glob(os.path.join(minpack_root, "test", "test_*.f90")))
    for src in examples + tests:
        stem = os.path.splitext(os.path.basename(src))[0]
        exe = os.path.join(out, f"{stem}{EXE}")
        run([badc, "-O", "--verify-ssa", "-I", out, "-J", out, src, lib, "-o", exe], capture=True)
        run([exe], capture=True)
    print(f"[PASS] MINPACK: libminpack.a, {len(examples)}/{len(examples)} examples, {len(tests)}/{len(tests)} official tests passed")


def verify_fftpack(badc: str, fftpack_root: str) -> None:
    out = os.path.join(BUILD_DIR, "fftpack")
    shutil.rmtree(out, ignore_errors=True)
    os.makedirs(out, exist_ok=True)
    src = os.path.join(fftpack_root, "src")

    ordered = [os.path.join(src, "rk.f90"), os.path.join(src, "fftpack.f90")]
    ordered += sorted(
        f for f in glob.glob(os.path.join(src, "*.f90"))
        if os.path.basename(f) not in ("rk.f90", "fftpack.f90")
    )
    objs, lib = compile_and_archive(badc, ordered, out, "libfftpack.a", extra_flags=("-I", out))

    driver = os.path.join(out, "verify_fftpack.f90")
    Path(driver).write_text("""program verify_fftpack
  use fftpack
  implicit none
  real(rk), parameter :: tol = 1.0e-12_rk
  complex(rk) :: x4(4), y4(4), orig(127), wc(127)
  real(rk) :: wsave(4*127 + 15), r8(8), r8_out(8), d8_rt(8), v4(4)
  integer :: i
  x4 = [(1.0_rk, 0.0_rk), (2.0_rk, 0.0_rk), (3.0_rk, 0.0_rk), (4.0_rk, 0.0_rk)]
  y4 = fft(x4)
  if (sum(abs(y4 - [(10.0_rk, 0.0_rk), (-2.0_rk, 2.0_rk), (-2.0_rk, 0.0_rk), (-2.0_rk, -2.0_rk)])) > tol) error stop 1
  if (sum(abs(ifft(y4)/4.0_rk - x4)) > tol) error stop 2
  do i = 1, 127; orig(i) = cmplx(cos(0.3_rk*i), sin(0.5_rk*i), rk); end do
  wc = orig
  call zffti(127, wsave); call zfftf(127, wc, wsave)
  if (abs(sum(abs(orig)**2) - sum(abs(wc)**2)/127.0_rk) > 1.0e-11_rk) error stop 3
  call zfftb(127, wc, wsave)
  if (maxval(abs(wc/127.0_rk - orig)) > tol) error stop 4
  do i = 1, 8; r8(i) = sin(0.7_rk*real(i, rk)) + 0.3_rk*cos(1.9_rk*real(i, rk)); end do
  r8_out = irfft(rfft(r8)) / 8.0_rk
  d8_rt = idct(dct(r8)) / 32.0_rk
  if (maxval(abs(r8_out - r8)) > tol .or. maxval(abs(d8_rt - r8)) > tol) error stop 5
  if (any(fftfreq(4) /= [0, 1, -2, -1]) .or. any(rfftfreq(4) /= [0, 1, 1, -2])) error stop 6
  v4 = [0.0_rk, 0.25_rk, -0.5_rk, -0.25_rk]
  if (maxval(abs(ifftshift(fftshift(v4)) - v4)) > tol) error stop 7
end program verify_fftpack
""")
    exe = os.path.join(out, f"verify_fftpack{EXE}")
    run([badc, "-O", "--verify-ssa", "-I", out, "-J", out, driver, lib, "-o", exe], capture=True)
    run([exe], capture=True)
    print(f"[PASS] FFTPACK: {len(objs)} objects (incl. F2008 submodules), F77 + F90/F2008 FFT/RFFT/DCT/shift checks passed")


def verify_quadpack(badc: str, quadpack_root: str) -> None:
    out = os.path.join(BUILD_DIR, "quadpack")
    shutil.rmtree(out, ignore_errors=True)
    os.makedirs(out, exist_ok=True)
    src = os.path.join(quadpack_root, "src")
    tst = os.path.join(quadpack_root, "test")

    _, lib = compile_and_archive(
        badc,
        [os.path.join(src, "quadpack_double.F90"), os.path.join(src, "quadpack_single.F90")],
        out,
        "libquadpack.a",
        extra_flags=("-I", src),
    )

    counts = {}
    for prec in ("double", "single"):
        tm_obj = os.path.join(out, f"qtm_{prec}.o")
        exe = os.path.join(out, f"quadpack_tests_{prec}{EXE}")
        run([badc, "-O", "--verify-ssa", "-I", tst, "-I", out, "-J", out, "-c", os.path.join(tst, f"quadpack_test_module_{prec}.F90"), "-o", tm_obj], capture=True)
        run([badc, "-O", "--verify-ssa", "-I", tst, "-I", out, "-J", out, os.path.join(tst, f"quadpack_tests_{prec}.F90"), tm_obj, lib, "-o", exe], capture=True)
        res = run([exe], capture=True)
        assert "FAILED" not in res.stdout, f"quadpack_{prec} failed:\n{res.stdout}"
        lines = [ln for ln in res.stdout.splitlines() if re.search(r"E[+-]\d{2}", ln)]
        counts[prec] = len(lines)
    print(f"[PASS] QUADPACK: libquadpack.a, double ({counts['double']} cases) + single ({counts['single']} cases), 0 failures")


def main() -> int:
    badc = find_badc()
    if not os.path.isfile(badc):
        print(f"[skip] badc binary not found at {badc}")
        return 0
    if not has_fortran_feature(badc):
        print(f"[skip] {badc} built without --features fortran")
        return 0
    required = ("lapack", "minpack", "fftpack", "quadpack")
    missing = [r for r in required if not os.path.isdir(os.path.join(SRC_DIR, r))]
    if missing:
        print(f"[skip] missing upstream sources in {SRC_DIR}: {', '.join(missing)} (run demos/fortran/setup.py)")
        return 0

    os.makedirs(BUILD_DIR, exist_ok=True)
    libblas = verify_blas(badc, os.path.join(SRC_DIR, "lapack"))
    verify_lapack(badc, os.path.join(SRC_DIR, "lapack"), libblas)
    verify_minpack(badc, os.path.join(SRC_DIR, "minpack"))
    verify_fftpack(badc, os.path.join(SRC_DIR, "fftpack"))
    verify_quadpack(badc, os.path.join(SRC_DIR, "quadpack"))
    print("ALL 5 FORTRAN LIBRARIES VERIFIED SUCCESSFULLY.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
