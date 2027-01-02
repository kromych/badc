//! CLI integration tests for the Fortran 90/77 frontend: native binaries,
//! `--interp`, `--jit`, `-O --verify-ssa`, separate `-c` with `.mod` files,
//! `--ar` archives, fixed-form/free-form flags, preprocessing, file I/O, and
//! mixed C + Fortran linking.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};

mod common;
use common::TempDir;

/// badc run in `dir`, so the files it writes by default (`.mod` files
/// without `-J`, objects of `-c` without `-o`) land in the test's directory.
fn badc(dir: &Path) -> Command {
    let mut cmd = Command::new(env!("CARGO_BIN_EXE_badc"));
    cmd.current_dir(dir)
        .env_remove("BADC_MAX_GPR")
        .env_remove("BADC_MAX_FPR");
    cmd
}

fn exe_path(dir: &Path, stem: &str) -> PathBuf {
    if cfg!(windows) {
        dir.join(format!("{stem}.exe"))
    } else {
        dir.join(stem)
    }
}

#[test]
fn fortran_native_jit_interp_and_stdin() {
    let dir = TempDir::new("badc-cli-f90-basic");
    let src = dir.join("calc.f90");
    std::fs::write(
        &src,
        r#"
program calc
  implicit none
  integer :: i, s
  real(8) :: x(3), y(3)
  s = 0
  do i = 1, 6
     s = s + i
  end do
  x = (/ 1.0d0, 2.0d0, 3.0d0 /)
  y = x * 2.0d0
  print *, 'S=', s, 'DOT=', int(dot_product(x, y))
  stop s + int(dot_product(x, y))
end program calc
"#,
    )
    .unwrap();

    // s = 21, dot = 2 + 8 + 18 = 28 -> exit 49
    for (tag, extra) in [("o0", vec![]), ("opt", vec!["-O", "--verify-ssa"])] {
        let bin = exe_path(&dir, &format!("calc_{tag}"));
        let out = badc(&dir)
            .args(&extra)
            .arg(&src)
            .arg("-o")
            .arg(&bin)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "badc ({tag}) failed:\n{}",
            String::from_utf8_lossy(&out.stderr)
        );
        let run = Command::new(&bin).output().unwrap();
        assert_eq!(run.status.code(), Some(49));
        // A formatted record ends with CR LF on Windows, as gfortran's does.
        let eol = if cfg!(windows) { "\r\n" } else { "\n" };
        let stdout = String::from_utf8_lossy(&run.stdout);
        assert_eq!(
            stdout,
            format!(" S=          21 DOT=          28{eol}"),
            "stdout ({tag})"
        );
    }

    let jit = badc(&dir)
        .args(["--jit", "-O", "--verify-ssa"])
        .arg(&src)
        .output()
        .unwrap();
    assert_eq!(
        jit.status.code(),
        Some(49),
        "jit stderr: {}",
        String::from_utf8_lossy(&jit.stderr)
    );

    let interp = badc(&dir).arg("--interp").arg(&src).output().unwrap();
    assert_eq!(
        interp.status.code(),
        Some(49),
        "interp stderr: {}",
        String::from_utf8_lossy(&interp.stderr)
    );

    let mut child = badc(&dir)
        .args(["--interp", "-x", "f90", "-"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .as_mut()
        .unwrap()
        .write_all(b"program p\nstop 17\nend program p\n")
        .unwrap();
    let stdin_out = child.wait_with_output().unwrap();
    assert_eq!(stdin_out.status.code(), Some(17));
}

#[test]
fn fortran_separate_compile_modfile_and_archive() {
    let dir = TempDir::new("badc-cli-f90-mod");
    let mod_dir = dir.join("mods");
    let mod_src = dir.join("vecops.f90");
    let f77_src = dir.join("scale.f");
    let main_src = dir.join("driver.f90");

    std::fs::write(
        &mod_src,
        r#"
module vecops
  implicit none
  integer, parameter :: FACTOR = 3
contains
  function vsum(a, n) result(r)
    integer, intent(in) :: n
    integer, intent(in) :: a(n)
    integer :: r, i
    r = 0
    do i = 1, n
       r = r + a(i)
    end do
  end function vsum
end module vecops
"#,
    )
    .unwrap();

    std::fs::write(
        &f77_src,
        concat!(
            "      SUBROUTINE SCALE_ARR(N, K, A)\n",
            "      INTEGER N, K, A(N), I\n",
            "      DO 10 I = 1, N\n",
            "         A(I) = A(I) * K\n",
            "   10 CONTINUE\n",
            "      END\n"
        ),
    )
    .unwrap();

    std::fs::write(
        &main_src,
        r#"
program driver
  use vecops
  implicit none
  integer :: a(4)
  a = (/ 1, 2, 3, 4 /)
  call scale_arr(4, FACTOR, a)
  ! (1+2+3+4) * 3 = 30
  stop vsum(a, 4)
end program driver
"#,
    )
    .unwrap();

    // Build static archive with `-J mods`, producing `vecops.mod` and `libvec.a`.
    let archive = dir.join("libvec.a");
    let ar_out = badc(&dir)
        .args(["--ar", "-O", "-J"])
        .arg(&mod_dir)
        .arg(&mod_src)
        .arg(&f77_src)
        .arg("-o")
        .arg(&archive)
        .output()
        .unwrap();
    assert!(
        ar_out.status.success(),
        "ar build failed:\n{}",
        String::from_utf8_lossy(&ar_out.stderr)
    );
    assert!(
        mod_dir.join("vecops.mod").is_file(),
        "expected vecops.mod in -J directory"
    );

    // Compile driver separately with `-c -I mods` then link against `-L dir -lvec`.
    let drv_o = dir.join("driver.o");
    let cc_out = badc(&dir)
        .args(["-c", "-O", "-I"])
        .arg(&mod_dir)
        .arg(&main_src)
        .arg("-o")
        .arg(&drv_o)
        .output()
        .unwrap();
    assert!(
        cc_out.status.success(),
        "driver -c failed:\n{}",
        String::from_utf8_lossy(&cc_out.stderr)
    );

    let bin = exe_path(&dir, "driver_bin");
    let link_out = badc(&dir)
        .arg(&drv_o)
        .arg("-L")
        .arg(&dir)
        .arg("-lvec")
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        link_out.status.success(),
        "link failed:\n{}",
        String::from_utf8_lossy(&link_out.stderr)
    );

    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(30));
}

#[test]
fn fortran_mixed_c_and_bind_c_abi() {
    let dir = TempDir::new("badc-cli-f90-c-interop");
    let f_src = dir.join("fmath.f90");
    let c_src = dir.join("cmain.c");

    std::fs::write(
        &f_src,
        r#"
subroutine axpy_d(n, alpha, x, y)
  implicit none
  integer, intent(in) :: n
  real(8), intent(in) :: alpha
  real(8), intent(in) :: x(n)
  real(8), intent(inout) :: y(n)
  integer :: i
  do i = 1, n
     y(i) = y(i) + alpha * x(i)
  end do
end subroutine axpy_d

function cadd_d(a, b) result(r)
  implicit none
  complex(8), intent(in) :: a, b
  complex(8) :: r
  r = a + b
end function cadd_d

function call_c_mul(x, y) bind(C, name="f_call_c_mul") result(r)
  use iso_c_binding
  implicit none
  integer(c_int), value :: x, y
  integer(c_int) :: r
  interface
     function c_mul(a, b) bind(C, name="c_mul") result(res)
       use iso_c_binding
       integer(c_int), value :: a, b
       integer(c_int) :: res
     end function c_mul
  end interface
  r = c_mul(x, y) + 2
end function call_c_mul
"#,
    )
    .unwrap();

    std::fs::write(
        &c_src,
        r#"
#include <math.h>
typedef struct { double re; double im; } c128;
extern void axpy_d_(const int *n, const double *alpha, const double *x, double *y);
extern c128 cadd_d_(const c128 *a, const c128 *b);
extern int f_call_c_mul(int x, int y);

int c_mul(int a, int b) {
    return a * b;
}

int main(void) {
    int n = 3;
    double alpha = 2.0;
    double x[3] = {1.0, 2.0, 3.0};
    double y[3] = {10.0, 20.0, 30.0};
    axpy_d_(&n, &alpha, x, y);
    /* y = [12, 24, 36], sum = 72 */
    c128 a = {1.5, 2.5}, b = {3.5, -0.5};
    c128 c = cadd_d_(&a, &b);
    if (fabs(c.re - 5.0) > 1e-12 || fabs(c.im - 2.0) > 1e-12) return 99;
    int m = f_call_c_mul(6, 7); /* 44 */
    return (int)(y[0] + y[1] + y[2]) - m; /* 72 - 44 = 28 */
}
"#,
    )
    .unwrap();

    let bin = exe_path(&dir, "mixed_bin");
    let out = badc(&dir)
        .args(["-O", "--verify-ssa"])
        .arg(&f_src)
        .arg(&c_src)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "mixed C+Fortran link failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(28));
}

/// INTEGER(C_LONG) and INTEGER(C_INT_FAST16_T) dummies and actuals have the width of C's
/// `long` and `int_fast16_t` on the host: a store from either side keeps to its object.
#[test]
fn fortran_c_long_and_int_fast16_t_have_the_c_width() {
    let dir = TempDir::new("badc-cli-f90-c-widths");
    let f_src = dir.join("widths.f90");
    let c_src = dir.join("widths.c");
    std::fs::write(
        &f_src,
        r#"
function bump(l, f) bind(C, name="f_bump") result(st)
  use iso_c_binding
  implicit none
  integer(c_long), intent(inout) :: l
  integer(c_int_fast16_t), intent(inout) :: f
  integer(c_int) :: st
  integer(c_long) :: la(2)
  integer(c_int_fast16_t) :: fa(2)
  interface
    subroutine set(l, f) bind(C, name="c_set")
      use iso_c_binding
      integer(c_long), intent(out) :: l
      integer(c_int_fast16_t), intent(out) :: f
    end subroutine
  end interface
  l = -l - 1
  f = f + 1
  la = 7
  fa = 9
  call set(la(1), fa(1))
  st = 0
  if (la(1) /= -123456 .or. la(2) /= 7) st = 1
  if (fa(1) /= -1234 .or. fa(2) /= 9) st = st + 2
end function
"#,
    )
    .unwrap();
    std::fs::write(
        &c_src,
        r#"
#include <stdint.h>
int f_bump(long *l, int_fast16_t *f);
void c_set(long *l, int_fast16_t *f) { *l = -123456; *f = -1234; }
int main(void) {
    long l[2] = {41, 0x5a5a5a5a};
    int_fast16_t f[2] = {-1, 0x5a5a};
    int st = f_bump(&l[0], &f[0]);
    if (l[0] != -42 || l[1] != 0x5a5a5a5a) st += 4;
    if (f[0] != 0 || f[1] != 0x5a5a) st += 8;
    return st ? st : 77;
}
"#,
    )
    .unwrap();
    for opt in [None, Some("-O")] {
        let bin = exe_path(&dir, "widths");
        let out = badc(&dir)
            .args(opt)
            .arg(&f_src)
            .arg(&c_src)
            .arg("-o")
            .arg(&bin)
            .output()
            .unwrap();
        assert!(
            out.status.success(),
            "{opt:?}: {}",
            String::from_utf8_lossy(&out.stderr)
        );
        let run = Command::new(&bin).output().unwrap();
        assert_eq!(run.status.code(), Some(77), "{opt:?}");
    }
}

/// A WRITE after a READ ends the file at its record (F2018 12.3.4.3 p4), in a program the
/// preprocessor and the default-kind flags shape.
#[test]
fn fortran_file_io_cpp_and_flags() {
    let dir = TempDir::new("badc-cli-f90-io-cpp");
    let data_file = dir.join("vals.txt");
    let src = dir.join("fio.F90");

    std::fs::write(
        &src,
        format!(
            r#"
program fio
  implicit none
  real :: x
  integer :: a, b, ios
  character(3) :: c, d
#ifdef EXTRA_VAL
  integer, parameter :: E = EXTRA_VAL
#else
  integer, parameter :: E = 0
#endif
  open(unit=11, file='{}', status='replace')
  write(11, '(I4, 1X, I4)') 12, 18
  write(11, '(A)') 'aaa', 'bbb'
  rewind(11)
  read(11, *) a, b
  write(11, '(A)') 'end'
  rewind(11)
  read(11, *)
  read(11, '(A)') c
  read(11, '(A)', iostat=ios) d
  if (c /= 'end' .or. ios /= -1) stop 92
  close(11)
  x = 1.0
  if (kind(x) /= 8) stop 91
  stop a + b + E
end program fio
"#,
            data_file.to_string_lossy()
        ),
    )
    .unwrap();

    let bin = exe_path(&dir, "fio_bin");
    let out = badc(&dir)
        .args([
            "-O",
            "-fdefault-real-8",
            "-fimplicit-none",
            "-DEXTRA_VAL=12",
        ])
        .arg(&src)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "fio compile failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(42));
}

/// `-ffixed-line-length-none` reads fixed-form lines past column 72, and
/// `-fdefault-double-8` leaves default `REAL` at kind 4.
#[test]
fn fortran_fixed_line_length_none_and_default_double_8() {
    let dir = TempDir::new("badc-cli-f90-line-length");
    let long_f = dir.join("long.f");
    std::fs::write(
        &long_f,
        "      PROGRAM LONG\n\
         \x20     REAL X\n\
         \x20     INTEGER A\n\
         \x20     A = 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 10\n\
         \x20     IF (KIND(X) .NE. 4) STOP 91\n\
         \x20     STOP A\n\
         \x20     END\n",
    )
    .unwrap();
    let long_bin = exe_path(&dir, "long_bin");
    let out = badc(&dir)
        .args(["-ffixed-line-length-none", "-fdefault-double-8"])
        .arg(&long_f)
        .arg("-o")
        .arg(&long_bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "long fixed compile failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        Command::new(&long_bin).output().unwrap().status.code(),
        Some(27)
    );
}

/// `USE` passes over a `.mod` that is not a badc Fortran module file (a
/// Modula-2 source of the same name) to the next search directory, and an
/// `INCLUDE` inside an included file resolves against that file's directory.
#[test]
fn fortran_use_skips_foreign_mod_files_and_include_nests_by_directory() {
    let dir = TempDir::new("badc-cli-f90-mod-search");
    let bogus_dir = dir.join("m2_mods");
    let real_mod_dir = dir.join("f_mods");
    std::fs::create_dir_all(&bogus_dir).unwrap();
    std::fs::create_dir_all(&real_mod_dir).unwrap();
    std::fs::write(
        bogus_dir.join("probe_m.mod"),
        "MODULE probe_m;\nBEGIN\nEND probe_m.\n",
    )
    .unwrap();

    let mod_src = dir.join("probe_m.f90");
    std::fs::write(
        &mod_src,
        "module probe_m\n  implicit none\n  integer, parameter :: val = 19\nend module probe_m\n",
    )
    .unwrap();
    let mod_o = dir.join("probe_m.o");
    let out = badc(&dir)
        .arg("-J")
        .arg(&real_mod_dir)
        .arg("-c")
        .arg(&mod_src)
        .arg("-o")
        .arg(&mod_o)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "probe_m -c failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let sub_inc = dir.join("sub_inc");
    std::fs::create_dir_all(&sub_inc).unwrap();
    std::fs::write(sub_inc.join("outer.inc"), "include 'inner.inc'\n").unwrap();
    std::fs::write(
        sub_inc.join("inner.inc"),
        "integer, parameter :: inc_val = 23\n",
    )
    .unwrap();

    let use_src = dir.join("use_probe.f90");
    std::fs::write(
        &use_src,
        "program use_probe\n  use probe_m\n  implicit none\n  include 'sub_inc/outer.inc'\n  stop val + inc_val\nend program use_probe\n",
    )
    .unwrap();
    let use_bin = exe_path(&dir, "use_probe");
    let out = badc(&dir)
        .arg("-I")
        .arg(&bogus_dir)
        .arg("-I")
        .arg(&real_mod_dir)
        .arg(&use_src)
        .arg(&mod_o)
        .arg("-o")
        .arg(&use_bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "use_probe link failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        Command::new(&use_bin).output().unwrap().status.code(),
        Some(42)
    );
}

/// Modes and flags the Fortran driver does not support fail.
#[test]
fn fortran_unsupported_modes_and_flags_fail() {
    let dir = TempDir::new("badc-cli-f90-unsupported");
    let long_f = dir.join("long.f");
    std::fs::write(
        &long_f,
        "      PROGRAM LONG\n\
         \x20     REAL X\n\
         \x20     INTEGER A\n\
         \x20     A = 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 1 + 10\n\
         \x20     IF (KIND(X) .NE. 4) STOP 91\n\
         \x20     STOP A\n\
         \x20     END\n",
    )
    .unwrap();
    let mod_src = dir.join("probe_m.f90");
    std::fs::write(
        &mod_src,
        "module probe_m\n  implicit none\n  integer, parameter :: val = 19\nend module probe_m\n",
    )
    .unwrap();
    for bad_args in [
        vec!["-M"],
        vec!["--dump-records"],
        vec!["-m32"],
        vec!["-E", "-fsyntax-only"],
        vec!["-E", "-c"],
        vec!["-E", "-S"],
        vec!["--jit", "-c"],
        vec!["--interp", "-S"],
    ] {
        let out = badc(&dir).args(&bad_args).arg(&long_f).output().unwrap();
        assert!(
            !out.status.success(),
            "expected failure for flags {bad_args:?}, got success"
        );
    }

    // A failed `--ar` writes no `.mod` file.
    let ar_bad_mod_dir = dir.join("ar_bad_mods");
    for extra in [["-S"].as_slice(), &["-lfoo"]] {
        let out = badc(&dir)
            .arg("--ar")
            .args(extra)
            .args(["-J"])
            .arg(&ar_bad_mod_dir)
            .arg(&mod_src)
            .arg("-o")
            .arg(dir.join("bad.a"))
            .output()
            .unwrap();
        assert!(!out.status.success(), "--ar {extra:?} must fail");
        assert!(
            !ar_bad_mod_dir.join("probe_m.mod").exists(),
            "--ar {extra:?} failure must not emit probe_m.mod"
        );
    }

    // -c -o with multiple Fortran files must fail.
    let out = badc(&dir)
        .args(["-c", "-o"])
        .arg(dir.join("dup.o"))
        .arg(&long_f)
        .arg(&mod_src)
        .output()
        .unwrap();
    assert!(
        !out.status.success(),
        "-c -o with two Fortran files must fail"
    );

    // Empty -J "" must fail.
    let out = badc(&dir)
        .args(["-J", "", "-fsyntax-only"])
        .arg(&long_f)
        .output()
        .unwrap();
    assert!(!out.status.success(), "empty -J must fail");
}

/// `-fsyntax-only` checks the C inputs beside the Fortran ones, and a
/// semantic error names the file it is in.
#[test]
fn fortran_syntax_only_checks_c_inputs_and_names_the_failing_file() {
    let dir = TempDir::new("badc-cli-f90-syntax-only");
    let mod_src = dir.join("probe_m.f90");
    std::fs::write(
        &mod_src,
        "module probe_m\n  implicit none\n  integer, parameter :: val = 19\nend module probe_m\n",
    )
    .unwrap();
    // Mixed -fsyntax-only must also syntax-check C inputs.
    let bad_c = dir.join("broken.c");
    std::fs::write(&bad_c, "int main(void) { return ; }\n").unwrap();
    let out = badc(&dir)
        .arg("-fsyntax-only")
        .arg(&mod_src)
        .arg(&bad_c)
        .output()
        .unwrap();
    assert!(
        !out.status.success(),
        "mixed -fsyntax-only must catch broken C file"
    );

    // Multi-file semantic error must cite the offending second file's name.
    let bad_f = dir.join("second_bad.f90");
    std::fs::write(
        &bad_f,
        "program b\n  implicit none\n  undecl_v = 1\nend program b\n",
    )
    .unwrap();
    let out = badc(&dir)
        .arg("-fsyntax-only")
        .arg(&mod_src)
        .arg(&bad_f)
        .output()
        .unwrap();
    assert!(!out.status.success());
    let stderr = String::from_utf8_lossy(&out.stderr);
    assert!(
        stderr.contains("second_bad.f90"),
        "expected diagnostic to cite second_bad.f90, got:\n{stderr}"
    );
}

/// A module function returning an array `POINTER` and one returning a
/// `CHARACTER` whose length its argument sets, compiled with `-c` and called
/// through the `.mod` file.
#[test]
fn fortran_separate_compile_of_pointer_and_dummy_length_results() {
    let dir = TempDir::new("badc-cli-f90-results");
    let ptr_mod = dir.join("ptr_mod.f90");
    let ptr_main = dir.join("ptr_main.f90");
    let ptr_mod_dir = dir.join("ptr_mods");
    let ptr_o = dir.join("ptr_mod.o");
    let ptr_bin = exe_path(&dir, "ptr_bin");
    std::fs::write(
        &ptr_mod,
        r#"
module ptr_mod
  implicit none
  integer, target :: store(3) = [10, 20, 30]
contains
  function view_store() result(p)
    integer, pointer :: p(:)
    p => store
  end function view_store
  function repeat_a(n) result(s)
    integer, intent(in) :: n
    character(len=n) :: s
    s = repeat('A', n)
  end function repeat_a
end module ptr_mod
"#,
    )
    .unwrap();
    std::fs::write(
        &ptr_main,
        r#"
program ptr_main
  use ptr_mod
  implicit none
  integer, pointer :: q(:)
  q => view_store()
  if (sum(q) /= 60) stop 1
  if (sum(view_store()) /= 60) stop 2
  if (len(repeat_a(5)) /= 5 .or. repeat_a(5) /= 'AAAAA') stop 3
  stop 57
end program ptr_main
"#,
    )
    .unwrap();
    let out = badc(&dir)
        .args(["-O", "-c", "-J"])
        .arg(&ptr_mod_dir)
        .arg(&ptr_mod)
        .arg("-o")
        .arg(&ptr_o)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "ptr_mod -c failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let out = badc(&dir)
        .args(["-O", "--verify-ssa", "-I"])
        .arg(&ptr_mod_dir)
        .arg(&ptr_main)
        .arg(&ptr_o)
        .arg("-o")
        .arg(&ptr_bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "ptr_main link failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        Command::new(&ptr_bin).output().unwrap().status.code(),
        Some(57)
    );
}

#[test]
fn fortran_mod_diamond_derived_common_and_scalar_ptr() {
    let dir = TempDir::new("badc-cli-f90-mod-diamond");
    let mod_dir = dir.join("mods");
    let mod_a = dir.join("mod_a.f90");
    let mod_b = dir.join("mod_b.f90");
    let main_f = dir.join("main.f90");
    let obj_a = dir.join("mod_a.o");
    let obj_b = dir.join("mod_b.o");
    let bin = exe_path(&dir, "diamond_bin");

    std::fs::write(
        &mod_a,
        r#"
module mod_a
  implicit none
  type :: vec2
    integer :: x, y
  end type vec2
  integer :: shared_cnt
  common /diamond_blk/ shared_cnt
  integer, target :: slot_val = 40
contains
  function get_slot() result(p)
    integer, pointer :: p
    p => slot_val
  end function get_slot
end module mod_a
"#,
    )
    .unwrap();

    std::fs::write(
        &mod_b,
        r#"
module mod_b
  use mod_a
  implicit none
  interface operator(+)
    module procedure add_vec
  end interface
contains
  function add_vec(u, v) result(r)
    type(vec2), intent(in) :: u, v
    type(vec2) :: r
    r = vec2(u%x + v%x, u%y + v%y)
  end function add_vec

  subroutine bump_shared(d)
    integer, intent(in) :: d
    shared_cnt = shared_cnt + d
  end subroutine bump_shared
end module mod_b
"#,
    )
    .unwrap();

    std::fs::write(
        &main_f,
        r#"
program main
  use mod_a
  use mod_b
  implicit none
  type(vec2) :: u, v, w
  integer, pointer :: q
  u = vec2(3, 4)
  v = vec2(5, 6)
  w = u + v
  if (w%x /= 8 .or. w%y /= 10) stop 1
  shared_cnt = 10
  call bump_shared(7)
  if (shared_cnt /= 17) stop 2
  q => get_slot()
  if (.not. associated(q) .or. q /= 40) stop 3
  get_slot() = 45
  if (q /= 45) stop 4
  ! 18 + 17 + 45 = 80
  stop w%x + w%y + shared_cnt + q
end program main
"#,
    )
    .unwrap();

    let out = badc(&dir)
        .args(["-O", "--verify-ssa", "-c", "-J"])
        .arg(&mod_dir)
        .arg(&mod_a)
        .arg("-o")
        .arg(&obj_a)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "mod_a -c failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let out = badc(&dir)
        .args(["-O", "--verify-ssa", "-c", "-I"])
        .arg(&mod_dir)
        .arg("-J")
        .arg(&mod_dir)
        .arg(&mod_b)
        .arg("-o")
        .arg(&obj_b)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "mod_b -c failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );

    let out = badc(&dir)
        .args(["-O", "--verify-ssa", "-I"])
        .arg(&mod_dir)
        .arg(&main_f)
        .arg(&obj_a)
        .arg(&obj_b)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "main link failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(Command::new(&bin).output().unwrap().status.code(), Some(80));
}

#[test]
fn fortran_module_reexport_with_only_and_separate_submodule() {
    let dir = TempDir::new("badc-cli-f90-reexport");
    let mod_dir = dir.join("mods");
    let mod_base = dir.join("mod_base.f90");
    let mod_reexport = dir.join("mod_reexport.f90");
    let submod_impl = dir.join("submod_impl.f90");
    let main_f = dir.join("main.f90");
    let obj_base = dir.join("mod_base.o");
    let obj_reexport = dir.join("mod_reexport.o");
    let obj_submod = dir.join("submod_impl.o");
    let bin = exe_path(&dir, "reexport_bin");

    std::fs::write(
        &mod_base,
        r#"
module mod_base
  implicit double precision (a-h, o-z)
  type :: hidden_pt
    integer :: x, y
  end type hidden_pt
  type :: seq_box
    sequence
    integer :: v
  end type seq_box
  interface
    module subroutine scale_arr(n, a, tag, out_sum)
      integer, intent(in) :: n
      double precision, intent(inout) :: a(n)
      character(len=n), intent(inout) :: tag
      double precision, intent(out) :: out_sum
    end subroutine scale_arr
  end interface
contains
  function make_pt(a, b) result(p)
    integer, intent(in) :: a, b
    type(hidden_pt) :: p
    p = hidden_pt(a, b)
  end function make_pt
  function pt_sum(p) result(s)
    type(hidden_pt), intent(in) :: p
    integer :: s
    s = p%x + p%y
  end function pt_sum
  function box_val(b) result(v)
    type(seq_box), intent(in) :: b
    integer :: v
    v = b%v
  end function box_val
end module mod_base
"#,
    )
    .unwrap();

    // Re-exports make_pt and pt_sum via ONLY without listing hidden_pt, plus seq_box.
    std::fs::write(
        &mod_reexport,
        r#"
module mod_reexport
  use mod_base, only: make_pt, pt_sum, seq_box
  implicit none
contains
  function bump_box(b) result(r)
    type(seq_box), intent(in) :: b
    type(seq_box) :: r
    r%v = b%v + 5
  end function bump_box
end module mod_reexport
"#,
    )
    .unwrap();

    // A separately compiled SUBMODULE takes its parent's IMPLICIT rules and the
    // dummy arguments' dimensions and character lengths from the `.mod` file.
    std::fs::write(
        &submod_impl,
        r#"
submodule (mod_base) sub_impl
contains
  module procedure scale_arr
    ! `acc` is implicitly DOUBLE PRECISION by the parent's IMPLICIT statement.
    acc = 0.0d0
    do i = 1, n
      a(i) = a(i) * 2.0d0
      acc = acc + a(i)
    end do
    if (len(tag) == n) tag = repeat('Z', n)
    out_sum = acc
  end procedure scale_arr
end submodule sub_impl
"#,
    )
    .unwrap();

    std::fs::write(
        &main_f,
        r#"
program main
  use mod_reexport
  use mod_base, only: scale_arr, box_val
  implicit none
  type(seq_box) :: sb
  double precision :: arr(3), s, neg0
  character(len=3) :: tag
  integer :: ps

  ! A derived type ONLY leaves out is still the result and argument type.
  ps = pt_sum(make_pt(11, 19))
  if (ps /= 30) stop 1

  ! A SEQUENCE type reached through two `.mod` files is one type.
  sb%v = 10
  if (box_val(bump_box(sb)) /= 15) stop 2

  ! The separately compiled SUBMODULE procedure.
  arr = [1.5d0, 2.5d0, 3.0d0]
  tag = 'abc'
  call scale_arr(3, arr, tag, s)
  if (abs(s - 14.0d0) > 1.0d-12 .or. tag /= 'ZZZ') stop 3

  ! SIGN of reals is computed inline: the link needs no libm `copysign`.
  neg0 = -0.0d0
  if (sign(4.0d0, neg0) /= -4.0d0) stop 4
  if (abs(sign(-2.5, 1.0) - 2.5) > 1.0e-5) stop 5

  stop 85
end program main
"#,
    )
    .unwrap();

    for (src, obj, use_inc) in [
        (&mod_base, &obj_base, false),
        (&mod_reexport, &obj_reexport, true),
        (&submod_impl, &obj_submod, true),
    ] {
        let mut cmd = badc(&dir);
        cmd.args(["-O", "--verify-ssa", "-c", "-J"]).arg(&mod_dir);
        if use_inc {
            cmd.arg("-I").arg(&mod_dir);
        }
        let out = cmd.arg(src).arg("-o").arg(obj).output().unwrap();
        assert!(
            out.status.success(),
            "{} -c failed:\n{}",
            src.display(),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    let out = badc(&dir)
        .args(["-O", "--verify-ssa", "-I"])
        .arg(&mod_dir)
        .arg(&main_f)
        .arg(&obj_base)
        .arg(&obj_reexport)
        .arg(&obj_submod)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "main link failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(Command::new(&bin).output().unwrap().status.code(), Some(85));
}

#[test]
fn fortran_derived_type_from_source_and_from_mod_is_one_type() {
    let dir = TempDir::new("badc-cli-f90-dedup");
    let mod_dir = dir.join("mods");
    std::fs::create_dir_all(&mod_dir).unwrap();

    let mod_a = dir.join("mod_a.f90");
    let mod_b = dir.join("mod_b.f90");
    let main_f = dir.join("main.f90");
    let obj_a = dir.join("mod_a.o");
    let obj_b = dir.join("mod_b.o");
    let bin = exe_path(&dir, "dedup_bin");

    std::fs::write(
        &mod_a,
        r#"
module mod_a
  implicit none
  type :: pair_t
    integer :: x
    integer :: y
  end type pair_t
contains
  type(pair_t) function make_pair(a, b)
    integer, intent(in) :: a, b
    make_pair%x = a
    make_pair%y = b
  end function make_pair
end module mod_a
"#,
    )
    .unwrap();

    std::fs::write(
        &mod_b,
        r#"
module mod_b
  use mod_a
  implicit none
contains
  integer function sum_pair(p)
    type(pair_t), intent(in) :: p
    sum_pair = p%x + p%y
  end function sum_pair
end module mod_b
"#,
    )
    .unwrap();

    std::fs::write(
        &main_f,
        r#"
program main_dedup
  use mod_a
  use mod_b
  implicit none
  type(pair_t) :: p
  p = make_pair(17, 25)
  stop sum_pair(p)
end program main_dedup
"#,
    )
    .unwrap();

    // Precompile mod_a and mod_b so mod_b.mod carries imported pair_t from mod_a.
    for (src, obj, use_inc) in [(&mod_a, &obj_a, false), (&mod_b, &obj_b, true)] {
        let mut cmd = badc(&dir);
        cmd.args(["-O", "--verify-ssa", "-c", "-J"]).arg(&mod_dir);
        if use_inc {
            cmd.arg("-I").arg(&mod_dir);
        }
        let out = cmd.arg(src).arg("-o").arg(obj).output().unwrap();
        assert!(
            out.status.success(),
            "{} -c failed:\n{}",
            src.display(),
            String::from_utf8_lossy(&out.stderr)
        );
    }

    // Recompile mod_a from source together with main.f90 while mod_b comes from mod_b.mod + mod_b.o.
    let out = badc(&dir)
        .args(["-O", "--verify-ssa", "-I"])
        .arg(&mod_dir)
        .arg(&mod_a)
        .arg(&main_f)
        .arg(&obj_b)
        .arg("-o")
        .arg(&bin)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "dedup link failed:\n{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(Command::new(&bin).output().unwrap().status.code(), Some(42));
}

/// Units the program holds open while EXECUTE_COMMAND_LINE runs a command.
const UNITS_OPEN_ACROSS_A_COMMAND: &str = r#"
program inherit
  implicit none
  character(len=*), parameter :: command = &
      '@command@'
  character(len=*), parameter :: baseline = &
      '@baseline@'
  character(len=20) :: line
  integer :: base, st
  logical :: ex
  base = 0
  call execute_command_line(baseline, exitstat=base)
  open(unit=10, file='@held@', status='replace')
  open(unit=11, status='scratch')
  write(10, '(A)') 'named'
  write(11, '(A)') 'scratch'
  st = 0
  call execute_command_line(command, exitstat=st)
  rewind(11)
  read(11, '(A)') line
  close(10, status='delete')
  close(11)
  inquire(file='@held@', exist=ex)
  if (line /= 'scratch') stop 2
  if (st /= base) then
    print '(I0,A)', st - base, ' unit files reached the child'
    stop 3
  end if
  if (ex) then
    print '(A)', 'CLOSE(STATUS=''DELETE'') left the file a child holds'
    stop 4
  end if
end program
"#;

// A unit's file is closed on exec, as gfortran opens one, so a child process
// holds neither a named nor a SCRATCH unit. On POSIX the command counts the
// regular files among its descriptors past 2, against the count before the
// units open, which the files the program inherited make. On Windows the
// command leaves a process running for a second, whose inherited handle
// would keep CLOSE(STATUS='DELETE') from removing the file.
#[test]
fn fortran_units_are_not_inherited_by_child_processes() {
    let dir = TempDir::new("badc-cli-f90-inherit");
    let (command, baseline) = if cfg!(windows) {
        ("start /b ping -n 2 127.0.0.1 >nul", "exit 0")
    } else {
        let count = "n=0; for f in /dev/fd/*; do case ${f##*/} in 0|1|2) ;; ' // &\n      \
                     '*) [ -f \"$f\" ] && n=$((n+1));; esac; done; exit $n";
        (count, count)
    };
    let held = dir.join("held.txt");
    let src = dir.join("inherit.f90");
    let text = UNITS_OPEN_ACROSS_A_COMMAND
        .replace("@command@", command)
        .replace("@baseline@", baseline)
        .replace("@held@", &held.to_string_lossy());
    std::fs::write(&src, text).unwrap();
    for mode in ["-O0", "-O", "--jit"] {
        let bin = exe_path(&dir, &format!("inherit{mode}"));
        let mut build = badc(&dir);
        build.args(["-q", mode]).arg(&src);
        let out = if mode == "--jit" {
            build.output().unwrap()
        } else {
            let out = build.arg("-o").arg(&bin).output().unwrap();
            assert!(out.status.success(), "{mode}: {out:?}");
            Command::new(&bin).output().unwrap()
        };
        assert_eq!(out.status.code(), Some(0), "{mode}: {out:?}");
        assert!(!held.exists(), "{mode}");
    }
}

/// Unit 0, ISO_FORTRAN_ENV's ERROR_UNIT, writes to standard error and unit 6 to standard
/// output, as in gfortran (F2018 12.5.4 p5 leaves the correspondence to the processor).
#[test]
fn fortran_error_unit_writes_to_standard_error() {
    let dir = TempDir::new("badc-cli-f90-error-unit");
    let src = dir.join("errunit.f90");
    std::fs::write(
        &src,
        r#"
program errunit
  use iso_fortran_env, only: error_unit
  implicit none
  write(error_unit, '(A)') 'err-one'
  print '(A)', 'out-one'
  write(0, *) 'err-two'
  write(6, '(A)') 'out-two'
end program errunit
"#,
    )
    .unwrap();
    let bin = exe_path(&dir, "errunit");
    let out = badc(&dir).arg(&src).arg("-o").arg(&bin).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let interp = badc(&dir).arg("--interp").arg(&src).output().unwrap();
    for run in [Command::new(&bin).output().unwrap(), interp] {
        assert_eq!(run.status.code(), Some(0), "{run:?}");
        let (out, err) = (
            String::from_utf8_lossy(&run.stdout),
            String::from_utf8_lossy(&run.stderr),
        );
        assert_eq!(out.replace('\r', ""), "out-one\nout-two\n");
        assert_eq!(err.replace('\r', ""), "err-one\n err-two\n");
    }
}

/// STOP and ERROR STOP write the stop code unless QUIET= is true, a value known at run time
/// (F2018 11.4 p2); the exit status does not change.
#[test]
fn fortran_quiet_stop_writes_no_stop_code() {
    let dir = TempDir::new("badc-cli-f90-quiet-stop");
    let src = dir.join("quiet.f90");
    std::fs::write(
        &src,
        r#"
program quiet
  implicit none
  character(8) :: a
  call get_command_argument(1, a)
  if (a == 'error') error stop 'loud', quiet=.true.
  if (a == 'code') stop 7, quiet=.true.
  stop 'said', quiet=a == 'quiet'
end program quiet
"#,
    )
    .unwrap();
    let bin = exe_path(&dir, "quiet");
    let out = badc(&dir).arg(&src).arg("-o").arg(&bin).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    for (arg, code, said) in [
        ("", 0, "said\n"),
        ("quiet", 0, ""),
        ("error", 1, ""),
        ("code", 7, ""),
    ] {
        let run = Command::new(&bin).arg(arg).output().unwrap();
        assert_eq!(run.status.code(), Some(code), "{arg}: {run:?}");
        assert_eq!(
            String::from_utf8_lossy(&run.stdout).replace('\r', ""),
            said,
            "{arg}"
        );
        assert!(run.stderr.is_empty(), "{arg}: {run:?}");
    }
    let interp = badc(&dir).arg("--interp").arg(&src).output().unwrap();
    assert_eq!(interp.status.code(), Some(0), "{interp:?}");
    assert_eq!(
        String::from_utf8_lossy(&interp.stdout).replace('\r', ""),
        "said\n"
    );
}

/// The interpreter runs a program's units for every target from any host: the Windows
/// runtime asks GetFileType whether a sequential WRITE or ENDFILE may cut the file.
#[test]
fn fortran_units_run_under_the_interpreter_for_each_target() {
    let dir = TempDir::new("badc-cli-f90-interp-targets");
    let src = dir.join("units.f90");
    std::fs::write(
        &src,
        r#"
program units
  implicit none
  integer :: ios, k
  open(10, file='u.txt', status='replace')
  write(10, *) 1
  write(10, *) 2
  rewind(10)
  write(10, *) 3
  rewind(10)
  read(10, *) k
  read(10, *, iostat=ios) k
  if (ios /= -1) stop 1
  backspace(10)
  endfile(10, iostat=ios)
  if (ios /= 0) stop 2
  close(10, status='delete')
  stop 23
end program units
"#,
    )
    .unwrap();
    for target in [
        "linux-x64",
        "linux-aarch64",
        "macos-aarch64",
        "windows-x64",
        "windows-arm64",
    ] {
        let run = badc(&dir)
            .arg(format!("--target={target}"))
            .arg("--interp")
            .arg(&src)
            .output()
            .unwrap();
        assert_eq!(run.status.code(), Some(23), "{target}: {run:?}");
        assert!(!dir.join("u.txt").exists(), "{target}");
    }
}

/// An error of the stream of a unit is an error condition of the statement that meets it
/// (F2018 12.11.2): a WRITE whose output the file takes no more, a FLUSH or a CLOSE that
/// delivers buffered output, and the termination that closes the units (12.5.7.1 p6) and
/// delivers standard output, which ends the program with status 2; an ERROR STOP keeps its
/// own status and reports the error. The files lie past RLIMIT_FSIZE, which makes each
/// write fail with EFBIG, natively and under --interp. A WRITE of a short record takes
/// IOSTAT=: a buffered stream meets the error later, the interpreter's at once. ENDFILE
/// leaves a file other than a regular one as it is.
#[test]
#[cfg(unix)]
fn fortran_stream_errors_are_error_conditions() {
    let dir = TempDir::new("badc-cli-f90-stream-errors");
    let src = dir.join("fsz.f90");
    std::fs::write(
        &src,
        r#"
program fsz
  implicit none
  integer :: k, ios
  character(80) :: m
  character(8) :: a
  call get_command_argument(1, a)
  if (a == 'print') call quit()
  open(9, file='/dev/null')
  write(9, '(A)') 'x'
  endfile(9, iostat=ios)
  if (ios /= 0) error stop 1
  close(9)
  open(10, file='a.txt', position='append')
  write(10, '(A)', iostat=ios) 'x'
  flush(10, iostat=ios, iomsg=m)
  if (ios == 0 .or. m /= 'File too large') error stop 2
  open(11, file='b.txt', position='append')
  write(11, '(A)', iostat=ios) 'x'
  close(11, iostat=ios)
  if (ios == 0) error stop 3
  open(12, file='c.txt', position='append')
  do k = 1, 1000
    write(12, '(A)', iostat=ios) repeat('y', 100)
    if (ios /= 0) exit
  end do
  if (ios == 0) error stop 4
  open(13, file='d.txt', position='append')
  write(13, '(A)', iostat=ios) 'z'
  if (a == 'error') error stop 5
  stop 28
contains
  subroutine quit()
    print '(A)', 'out'
    stop
  end subroutine quit
end program fsz
"#,
    )
    .unwrap();
    let bin = exe_path(&dir, "fsz");
    let out = badc(&dir).arg(&src).arg("-o").arg(&bin).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    // Each file is past the limit of one block; SIGXFSZ would end the program instead.
    // The argument "print" sends standard output to one such file. macOS checks the limit at
    // an append descriptor's offset before a write moves it to the end: the shell writes first.
    let script = "ulimit -f 1; trap '' XFSZ; \
                  if [ \"$0\" = print ]; then exec >> e.txt; printf . 2> /dev/null; fi; \
                  exec \"$@\" \"$0\"";
    let interp = [
        env!("CARGO_BIN_EXE_badc").as_ref(),
        "--interp".as_ref(),
        src.as_os_str(),
    ];
    let cases = [("", 2), ("error", 5), ("print", 2)];
    for (run, (arg, code)) in [&[bin.as_os_str()][..], &interp]
        .map(|r| cases.map(|c| (r, c)))
        .concat()
    {
        for f in ["a.txt", "b.txt", "c.txt", "d.txt", "e.txt"] {
            std::fs::write(dir.join(f), [b'.'; 4096]).unwrap();
        }
        let run = Command::new("sh")
            .arg("-c")
            .arg(script)
            .arg(arg)
            .args(run)
            .current_dir(&dir)
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&run.stderr);
        assert_eq!(run.status.code(), Some(code), "{arg}: {run:?}");
        assert_eq!(
            err.trim_end(),
            "Fortran runtime error: File too large",
            "{arg}: {run:?}"
        );
    }
}

/// An OPEN without FILE= of a unit that is not connected, and STATUS= other than SCRATCH,
/// connects the unit to fort.N in the current directory, as gfortran and ifort do: an
/// extension, as F2018 12.5.6.10 p2 takes STATUS='SCRATCH' there. The file outlives CLOSE.
#[test]
fn fortran_open_without_file_connects_fort_n() {
    let dir = TempDir::new("badc-cli-f90-fort-n");
    let src = dir.join("fortn.f90");
    std::fs::write(
        &src,
        r#"
program fortn
  implicit none
  integer :: k, ios
  logical :: ex
  open(10)
  write(10, *) 42
  close(10)
  inquire(file='fort.10', exist=ex)
  if (.not. ex) stop 1
  open(10)
  read(10, *) k
  if (k /= 42) stop 5
  close(10, status='delete')
  inquire(file='fort.10', exist=ex)
  if (ex) stop 2
  open(11, status='old', iostat=ios)
  if (ios == 0) stop 3
  open(12, status='scratch')
  inquire(file='fort.12', exist=ex)
  if (ex) stop 4
  close(12)
  open(11)
  write(11, '(I0)') 43
  stop 25
end program fortn
"#,
    )
    .unwrap();
    let bin = exe_path(&dir, "fortn");
    let out = badc(&dir).arg(&src).arg("-o").arg(&bin).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let runs: [&dyn Fn() -> std::process::Output; 2] = [
        &|| Command::new(&bin).current_dir(&dir).output().unwrap(),
        &|| badc(&dir).arg("--interp").arg(&src).output().unwrap(),
    ];
    for run in runs {
        let run = run();
        assert_eq!(run.status.code(), Some(25), "{run:?}");
        let kept = std::fs::read_to_string(dir.join("fort.11")).unwrap();
        assert_eq!(kept.trim_end(), "43");
        std::fs::remove_file(dir.join("fort.11")).unwrap();
    }
}

/// An array expression has the old values of the assigned variable if another name of it comes
/// from a module file: a pointer to a TARGET, or the same variable renamed by another module.
#[test]
fn array_assignments_through_names_from_module_files() {
    let dir = TempDir::new("badc-cli-f90-overlap");
    let sources = [
        (
            "arrays.f90",
            "module arrays
  implicit none
  integer, target :: t(4) = [1, 2, 3, 4]
  integer :: v(4) = [1, 2, 3, 4], w(4) = [5, 6, 7, 8]
end module
",
        ),
        (
            "renamed.f90",
            "module renamed
  use arrays, only: u => v
end module
",
        ),
        (
            "main.f90",
            "program main
  use arrays
  use renamed
  implicit none
  integer, pointer :: p(:)
  p => t(2:4)
  p = t(1:3) * 2
  u(2:4) = v(1:3) + u(2:4)
  w = w + v
  print '(12i3)', t, v, w
end program
",
        ),
    ];
    for (name, text) in sources {
        std::fs::write(dir.join(name), text).unwrap();
    }
    for name in ["arrays", "renamed"] {
        let status = badc(&dir)
            .arg("-c")
            .arg(dir.join(format!("{name}.f90")))
            .status()
            .unwrap();
        assert!(status.success(), "{name}");
    }
    let interface = std::fs::read_to_string(dir.join("arrays.mod")).unwrap();
    let is_own = |name: &str| {
        let line = interface.lines().find(|l| l.starts_with(name)).unwrap();
        line.ends_with(" OWN")
    };
    assert!(is_own("VAR v ") && is_own("VAR w ") && !is_own("VAR t "));
    for level in ["-O0", "-O"] {
        let exe = exe_path(&dir, "main");
        let out = (badc(&dir).arg(level).arg(dir.join("main.f90")))
            .args([dir.join("arrays.o"), dir.join("renamed.o")])
            .arg("-o")
            .arg(&exe)
            .output()
            .unwrap();
        assert!(out.status.success(), "{out:?}");
        let out = Command::new(&exe).output().unwrap();
        let text = String::from_utf8_lossy(&out.stdout);
        assert_eq!(
            text.trim_end(),
            "  1  2  4  6  1  3  5  7  6  9 12 15",
            "{level}"
        );
    }
}

/// A constant format is checked at compile time (F2018 13.3), so a program links the run-time
/// check of a format only with a format given at run time, for output or for input.
#[test]
fn only_a_format_given_at_run_time_links_its_check() {
    let dir = TempDir::new("badc-cli-f90-fmtcheck");
    for (stem, body, checked) in [
        ("list", "  print *, 1\n", false),
        (
            "label",
            "  write(*, '(I3)') 1\n  write(*, 10) 2.0\n10 format(1PE9.2)\n",
            false,
        ),
        (
            "output",
            "  character(4) :: f = '(I3)'\n  write(*, f) 1\n",
            true,
        ),
        (
            "input",
            "  character(4) :: f = '(I3)'\n  read(*, f) k\n",
            true,
        ),
    ] {
        let src = dir.join(format!("{stem}.f90"));
        std::fs::write(&src, format!("program {stem}\n{body}end program\n")).unwrap();
        let map = dir.join(format!("{stem}.map"));
        let out = badc(&dir)
            .arg(&src)
            .arg("-o")
            .arg(exe_path(&dir, stem))
            .arg(format!("-Wl,-Map={}", map.display()))
            .output()
            .unwrap();
        assert!(out.status.success(), "{stem}: {out:?}");
        let map = std::fs::read_to_string(&map).unwrap();
        assert_eq!(map.contains("fortran_fmtcheck.c"), checked, "{stem}");
    }
}

/// Entries of a subprogram compiled apart are called by name from Fortran through a
/// module file and an implicit interface, and from C through their binding labels.
#[test]
fn fortran_entries_compiled_apart_and_called_from_c() {
    let dir = TempDir::new("badc-cli-f90-entry");
    let ent = r#"
module ment
  implicit none
contains
  integer function inc(i)
    integer, intent(in) :: i
    integer :: dec
    inc = i + 1
    return
  entry dec(i)
    dec = i - 1
  end function inc
end module ment
subroutine setv(x)
  integer :: x
  x = 1
  return
entry setv2(x)
  x = 2
end subroutine setv
function plus(x) bind(c, name='c_plus')
  use iso_c_binding
  integer(c_int), value :: x
  integer(c_int) :: plus, minus
  plus = x + 1
  return
entry minus(x) bind(c, name='c_minus')
  minus = x - 1
end function plus
"#;
    let main = r#"
program p
  use ment
  implicit none
  integer :: y
  integer, external :: from_c
  call setv2(y)
  if (y /= 2) stop 1
  if (inc(5) /= 6 .or. dec(5) /= 4) stop 2
  if (from_c() /= 43) stop 3
  stop 7
end program p
"#;
    let c = "extern int c_plus(int);\nextern int c_minus(int);\nextern void setv_(int *);\n\
             extern void setv2_(int *);\n\
             int from_c_(void) { int a = 0, b = 0; setv_(&a); setv2_(&b);\n\
             return c_plus(30) + c_minus(10) + a + b; }\n";
    std::fs::write(dir.join("ent.f90"), ent).unwrap();
    std::fs::write(dir.join("main.f90"), main).unwrap();
    std::fs::write(dir.join("cside.c"), c).unwrap();
    for opt in ["-O0", "-O", "-g"] {
        for (src, obj) in [
            ("ent.f90", "ent.o"),
            ("main.f90", "main.o"),
            ("cside.c", "cside.o"),
        ] {
            let out = badc(&dir)
                .args([opt, "-c", src, "-o", obj])
                .output()
                .unwrap();
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(out.status.success(), "{opt} {src}: {err}");
        }
        let bin = exe_path(&dir, "entries");
        let out = badc(&dir)
            .args(["main.o", "ent.o", "cside.o", "-o"])
            .arg(&bin)
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{opt} link: {err}");
        let run = Command::new(&bin).output().unwrap();
        assert_eq!(run.status.code(), Some(7), "{opt}");
    }
}

/// A C caller passes a structure by value to BIND(C) entries whose VALUE dummy is of
/// an interoperable derived type, at another position in each entry.
#[test]
fn fortran_bind_c_entries_take_a_structure_by_value_from_c() {
    let dir = TempDir::new("badc-cli-f90-entry-value");
    let f = r#"
module mvc
  use iso_c_binding
  implicit none
  type, bind(c) :: pt
    integer(c_int) :: x, y
    real(c_double) :: w
  end type pt
contains
  function area(p, flag) bind(c, name='c_area')
    type(pt), value :: p
    logical(c_bool), value :: flag
    real(c_double) :: area, scale
    type(pt), value :: q
    real(c_double), value :: f
    area = p%x * p%y * p%w
    if (flag) area = -area
    return
  entry scale(f, q) bind(c, name='c_scale')
    q%x = q%x * 2
    scale = (q%x + q%y) * f * q%w
  end function area
end module mvc
"#;
    let c = "#include <stdbool.h>\nstruct pt { int x, y; double w; };\n\
             double c_area(struct pt p, bool flag);\ndouble c_scale(double f, struct pt q);\n\
             int main(void) {\n  struct pt a = {3, 4, 0.5};\n\
             double r = c_area(a, false) - c_area(a, true) + c_scale(2.0, a);\n\
             return a.x == 3 && r == 22.0 ? 7 : 1;\n}\n";
    std::fs::write(dir.join("ve.f90"), f).unwrap();
    std::fs::write(dir.join("vc.c"), c).unwrap();
    let bin = exe_path(&dir, "ve");
    let out = badc(&dir)
        .args(["vc.c", "ve.f90", "-o"])
        .arg(&bin)
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{err}");
    let run = Command::new(&bin).output().unwrap();
    assert_eq!(run.status.code(), Some(7));
}

/// A C caller receives the structure BIND(C) entries return, through their shared result.
#[test]
fn fortran_bind_c_entries_return_a_structure_to_c() {
    let dir = TempDir::new("badc-cli-f90-entry-result");
    let f = r#"
module mvr
  use iso_c_binding
  implicit none
  type, bind(c) :: pt
    integer(c_int) :: x, y
    real(c_double) :: w
  end type pt
  type, bind(c) :: big
    real(c_double) :: v(5)
  end type big
contains
  function mk(a) bind(c, name='c_mk') result(p)
    integer(c_int), value :: a
    type(pt) :: p, q
    p = pt(a, a + 1, a * 0.5d0)
    return
  entry flip(a) bind(c, name='c_flip') result(q)
    q = pt(-a, a, 1.5d0)
  end function mk
  function fill(a) bind(c, name='c_fill') result(r)
    real(c_double), value :: a
    type(big) :: r, s
    r = big([a, a, a, a, a])
    return
  entry ramp(a) bind(c, name='c_ramp') result(s)
    s = big([a, 2 * a, 3 * a, 4 * a, 5 * a])
  end function fill
end module mvr
"#;
    let c = "struct pt { int x, y; double w; };\nstruct big { double v[5]; };\n\
             struct pt c_mk(int);\nstruct pt c_flip(int);\n\
             struct big c_fill(double);\nstruct big c_ramp(double);\n\
             int main(void) {\n  struct pt a = c_mk(4), b = c_flip(3);\n\
             struct big f = c_fill(2.0), r = c_ramp(1.5);\n\
             return a.x == 4 && a.y == 5 && a.w == 2.0 && b.x == -3 && b.y == 3\n\
             && b.w == 1.5 && f.v[4] == 2.0 && r.v[0] == 1.5 && r.v[4] == 7.5 ? 7 : 1;\n}\n";
    std::fs::write(dir.join("re.f90"), f).unwrap();
    std::fs::write(dir.join("rc.c"), c).unwrap();
    for opt in ["-O0", "-O"] {
        let bin = exe_path(&dir, &format!("re{opt}"));
        let out = badc(&dir)
            .args([opt, "rc.c", "re.f90", "-o"])
            .arg(&bin)
            .output()
            .unwrap();
        let err = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{opt}: {err}");
        let run = Command::new(&bin).output().unwrap();
        assert_eq!(run.status.code(), Some(7), "{opt}");
    }
}

/// A VALUE dummy of an interoperable derived type of a BIND(C) procedure crosses the
/// call as C passes the structure, both ways (F2018 18.3.6): in general-purpose or
/// floating-point registers, in memory, or by reference to a copy, past exhausted
/// argument registers and from actuals that are not variables, the callee's changes to
/// its dummy staying its own. On Linux the C side is also built by the system compilers.
#[test]
fn fortran_bind_c_structures_cross_by_value_both_ways() {
    let dir = TempDir::new("badc-cli-f90-c-struct");
    std::fs::write(
        dir.join("cs.f90"),
        include_str!("cli_fortran/c_struct/cs.f90"),
    )
    .unwrap();
    std::fs::write(
        dir.join("cside.c"),
        include_str!("cli_fortran/c_struct/cside.c"),
    )
    .unwrap();
    let mut c_sides = vec![("badc", String::from("cside.c"))];
    if cfg!(target_os = "linux") {
        for cc in ["cc", "clang"] {
            let obj = format!("cside_{cc}.o");
            // The hosted Linux link produces a PIE even where cc defaults to fixed addresses.
            let built = Command::new(cc)
                .args(["-O1", "-fPIE", "-c", "cside.c", "-o", &obj])
                .current_dir(&dir)
                .output();
            if let Err(e) = &built
                && e.kind() == std::io::ErrorKind::NotFound
            {
                common::skip(&format!("no {cc}"));
                continue;
            }
            let built = built.unwrap();
            let err = String::from_utf8_lossy(&built.stderr);
            assert!(built.status.success(), "C by {cc}: {err}");
            c_sides.push((cc, obj));
        }
    }
    for (cc, c_side) in &c_sides {
        for opt in ["-O0", "-O", "-g"] {
            let bin = exe_path(&dir, &format!("cs_{cc}{opt}"));
            let out = badc(&dir)
                .args([opt, "cs.f90", c_side, "-o"])
                .arg(&bin)
                .output()
                .unwrap();
            let err = String::from_utf8_lossy(&out.stderr);
            assert!(out.status.success(), "C by {cc}, {opt}: {err}");
            let run = Command::new(&bin).output().unwrap();
            assert!(run.status.success(), "C by {cc}, {opt}: {}", run.status);
            assert_eq!(
                String::from_utf8_lossy(&run.stdout).trim(),
                "c=0 f=0",
                "C by {cc}, {opt}"
            );
        }
    }
}
