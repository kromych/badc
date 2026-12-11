//! Adversarial regression tests (Rounds 33-40) for the Fortran 90/77 frontend.

use super::*;
use alloc::string::String;
use alloc::vec::Vec;

#[test]
fn adversarial_round33_sema_modfile_and_irgen() {
    let invalid_cases: &[(&str, &str)] = &[
        // P2-1: Non-procedure entities named after intrinsic subroutines + main program name.
        (
            "p2_1_call_var_named_cpu_time",
            r#"
program p
  implicit none
  integer :: cpu_time
  real :: t
  cpu_time = 1
  call cpu_time(t)
end program
"#,
        ),
        (
            "p2_1_call_param_named_cpu_time",
            r#"
program p
  implicit none
  integer, parameter :: cpu_time = 1
  real :: t
  call cpu_time(t)
end program
"#,
        ),
        (
            "p2_1_call_type_named_cpu_time",
            r#"
program p
  implicit none
  type :: cpu_time
    integer :: a
  end type
  real :: t
  call cpu_time(t)
end program
"#,
        ),
        (
            "p2_1_call_stmt_func_named_cpu_time",
            r#"
program p
  real :: cpu_time, x, t
  cpu_time(x) = x + 1.0
  call cpu_time(t)
end program
"#,
        ),
        (
            "p2_1_call_main_prog_name",
            r#"
program my_main
  call my_main()
end program
"#,
        ),
        (
            "p2_1_fn_call_main_prog_name",
            r#"
program my_main
  print *, my_main(1)
end program
"#,
        ),
        // P2-2: BLOCK executable-body DATA on derived type & DATA on BLOCK generic.
        (
            "p2_2_block_body_data_type",
            r#"
program p
  block
    type :: t
      integer :: x
    end type
    integer :: a
    a = 1
    data t /1/
  end block
end program
"#,
        ),
        (
            "p2_2_block_data_on_generic",
            r#"
program p
  block
    interface g
      subroutine s(x)
        integer :: x
      end subroutine
    end interface
    data g /1/
  end block
end program
"#,
        ),
        // P2-3: Statement function checks.
        (
            "p2_3_typed_sf_assign",
            r#"
program p
  implicit none
  integer :: sf, x
  sf(x) = x + 1
  sf = 5
end program
"#,
        ),
        (
            "p2_3_typed_sf_read_var",
            r#"
program p
  implicit none
  integer :: sf, x, y
  sf(x) = x + 1
  y = sf + 1
end program
"#,
        ),
        (
            "p2_3_sf_collides_sub_name",
            r#"
subroutine s(x)
  integer :: x
  s(x) = x + 1
end subroutine
"#,
        ),
        (
            "p2_3_sf_on_saved_var",
            r#"
program p
  integer, save :: sf
  integer :: x
  sf(x) = x + 1
end program
"#,
        ),
        (
            "p2_3_sf_duplicate_def",
            r#"
program p
  integer :: sf, x, y
  sf(x) = x + 1
  sf(y) = y + 2
end program
"#,
        ),
        (
            "p2_3_sf_duplicate_dummy",
            r#"
program p
  integer :: sf, x
  sf(x, x) = x + 1
end program
"#,
        ),
        (
            "p2_3_sf_implicit_none_undeclared_name",
            r#"
program p
  implicit none
  integer :: x
  sf(x) = x + 1
  print *, sf(2)
end program
"#,
        ),
        (
            "p2_3_sf_implicit_none_undeclared_dummy",
            r#"
program p
  implicit none
  integer :: sf
  sf(x) = x + 1
  print *, sf(2)
end program
"#,
        ),
        // P2-5: Generic INTERFACE name conflicts across MODULE, process_unit, BLOCK.
        (
            "p2_5_mod_generic_vs_var",
            r#"
module m
  integer :: g = 1
  interface g
    module procedure s
  end interface
contains
  subroutine s()
  end subroutine
end module
"#,
        ),
        (
            "p2_5_mod_generic_vs_param",
            r#"
module m
  integer, parameter :: g = 1
  interface g
    module procedure s
  end interface
contains
  subroutine s()
  end subroutine
end module
"#,
        ),
        (
            "p2_5_proc_generic_vs_var",
            r#"
program p
  integer :: g = 1
  interface g
    module procedure s
  end interface
contains
  subroutine s()
  end subroutine
end program
"#,
        ),
        (
            "p2_5_proc_generic_vs_proc_ptr",
            r#"
program p
  abstract interface
    subroutine s()
    end subroutine
  end interface
  procedure(s), pointer :: g
  interface g
    subroutine s2()
    end subroutine
  end interface
end program
"#,
        ),
        (
            "p2_5_proc_generic_vs_dummy",
            r#"
subroutine sub(g)
  integer :: g
  interface g
    subroutine s()
    end subroutine
  end interface
end subroutine
"#,
        ),
        (
            "p2_5_block_generic_vs_var",
            r#"
program p
  block
    integer :: g
    interface g
      subroutine s()
      end subroutine
    end interface
  end block
end program
"#,
        ),
        // P2-6: Invalid OPERATOR / ASSIGNMENT inside BLOCK.
        (
            "p2_6_block_bad_assignment_fn",
            r#"
program p
  block
    interface assignment(=)
      integer function bad(a, b)
        integer :: a, b
      end function
    end interface
  end block
end program
"#,
        ),
        (
            "p2_6_block_bad_operator_sub",
            r#"
program p
  block
    interface operator(.myop.)
      subroutine bad(a, b)
        integer, intent(in) :: a, b
      end subroutine
    end interface
  end block
end program
"#,
        ),
        // P2-7: Keyword arguments in implicit-interface calls.
        (
            "p2_7_implicit_sub_kw_arg",
            r#"
program p
  call ext_sub(b=2, a=1)
end program
"#,
        ),
        (
            "p2_7_implicit_fn_kw_arg",
            r#"
program p
  real, external :: f
  print *, f(x=1)
end program
"#,
        ),
        // P2-8: PROCEDURE(unknown_iface) and PROCEDURE(implicit_ext).
        (
            "p2_8_mod_unknown_proc_iface",
            r#"
module m
  procedure(no_such_iface), pointer :: fp
end module
"#,
        ),
        (
            "p2_8_proc_unknown_proc_iface",
            r#"
program p
  procedure(no_such_iface), pointer :: fp
end program
"#,
        ),
        (
            "p2_8_block_unknown_proc_iface",
            r#"
program p
  block
    procedure(no_such_iface) :: g
  end block
end program
"#,
        ),
        (
            "p2_8_implicit_ext_proc_iface",
            r#"
program p
  real, external :: f
  procedure(f), pointer :: fp
end program
"#,
        ),
        // P2-9: INTERFACE body attribute conflicts & process_unit non-result proc_name collisions.
        (
            "p2_9_iface_ext_target",
            r#"
module m
  interface
    subroutine s()
      real, external, target :: f
    end subroutine
  end interface
end module
"#,
        ),
        (
            "p2_9_iface_intr_save",
            r#"
module m
  interface
    subroutine s()
      intrinsic :: sin
      save :: sin
    end subroutine
  end interface
end module
"#,
        ),
        (
            "p2_9_iface_non_ptr_proc_target",
            r#"
module m
  interface
    subroutine s()
      procedure(real), target :: f
    end subroutine
  end interface
end module
"#,
        ),
        (
            "p2_9_iface_dummy_collides_sub",
            r#"
module m
  interface
    subroutine s(s)
      integer :: s
    end subroutine
  end interface
end module
"#,
        ),
        (
            "p2_9_sub_dummy_collides_name",
            r#"
subroutine s(s)
  integer :: s
end subroutine
"#,
        ),
        (
            "p2_9_sub_var_collides_name",
            r#"
subroutine s()
  integer :: s
  s = 1
end subroutine
"#,
        ),
        (
            "p2_9_func_result_var_collides_func_name",
            r#"
function f() result(r)
  integer :: f, r
  r = 1
end function
"#,
        ),
        (
            "p2_9_prog_var_collides_name",
            r#"
program p
  integer :: p
  p = 1
end program
"#,
        ),
        (
            "p2_9_prog_type_collides_name",
            r#"
program p
  type :: p
    integer :: a
  end type
end program
"#,
        ),
        (
            "p2_9_prog_ext_collides_name",
            r#"
program p
  external :: p
end program
"#,
        ),
        (
            "p2_9_prog_save_collides_name",
            r#"
program p
  save :: p
end program
"#,
        ),
        (
            "p2_9_sub_equiv_collides_name",
            r#"
subroutine s()
  integer :: a
  equivalence (s, a)
end subroutine
"#,
        ),
    ];

    for (name, src) in invalid_cases {
        assert!(
            compile_source(src).is_err(),
            "Round 33 invalid case `{name}` should have failed semantic analysis"
        );
    }

    let exec_src = r#"
subroutine r33_g(x, out)
  implicit none
  integer, intent(in) :: x
  integer, intent(out) :: out
  out = x + 100
end subroutine r33_g

integer function r33_blk_op(a, b)
  implicit none
  integer, intent(in) :: a, b
  r33_blk_op = a * 10 + b
end function r33_blk_op

module r33_m1
  implicit none
  interface r33_g
    module procedure g_real
  end interface
contains
  subroutine g_real(x, out)
    real, intent(in) :: x
    integer, intent(out) :: out
    out = int(x) + 200
  end subroutine
end module r33_m1

module r33_m2
  use r33_m1
  implicit none
  interface r33_g
    subroutine r33_g(x, out)
      integer, intent(in) :: x
      integer, intent(out) :: out
    end subroutine
  end interface
end module r33_m2

module r33_box_mod
  implicit none
  type :: r33_box
    integer :: v = 0
  end type
contains
  subroutine set_box_blk(lhs, rhs)
    type(r33_box), intent(out) :: lhs
    integer, intent(in) :: rhs
    lhs%v = rhs * 7
  end subroutine
end module r33_box_mod

program r33_all
  use r33_m2
  use r33_box_mod
  use iso_fortran_env, only: int8, int16, int32, int64
  use ieee_arithmetic
  implicit none
  integer :: sf, x, out1, out2, out3, opv
  type(r33_box) :: bx
  integer(int8) :: c1, r1, m1
  integer(int16) :: c2, r2, m2
  integer(int32) :: c4, r4, m4
  integer(int64) :: c8, r8, m8
  real(4) :: z4, nan4, pinf4, ninf4, a4(2), a4_2d(2, 2), d4(2)
  real(8) :: z8, nan8, pinf8, ninf8, a8(2), a8_2d(2, 2), d8(2)
  integer :: loc1(1), loc2(2), e_inf
  logical :: mf(2)

  sf(x) = x * 2 + 3

  ! 1. P2-3: Explicitly-typed statement function under IMPLICIT NONE.
  if (sf(10) /= 23) stop 1

  ! 2. P2-4: Extending imported generic `r33_g` with specific `r33_g` preserves both overloads.
  call r33_g(5, out1)
  call r33_g(5.0, out2)
  if (out1 /= 105 .or. out2 /= 205) stop 2
  block
    interface r33_g
      subroutine r33_g(x, out)
        integer, intent(in) :: x
        integer, intent(out) :: out
      end subroutine
    end interface
    call r33_g(7, out1)
    call r33_g(7.0, out2)
    if (out1 /= 107 .or. out2 /= 207) stop 3
  end block
  call r33_g(9.0, out3)
  if (out3 /= 209) stop 4

  ! 3. P2-6: BLOCK-scoped INTERFACE OPERATOR(.myop.) and INTERFACE ASSIGNMENT(=).
  block
    interface operator(.myop.)
      integer function r33_blk_op(a, b)
        integer, intent(in) :: a, b
      end function
    end interface
    interface assignment(=)
      procedure :: set_box_blk
    end interface
    opv = 4 .myop. 6
    if (opv /= 46) stop 5
    bx = 5
    if (bx%v /= 35) stop 6
  end block

  ! 4. P3-1: MAX/MIN/MAXVAL/MINVAL/MAXLOC/MINLOC with leading NaN (REAL(4) and REAL(8)).
  z4 = 0.0
  nan4 = z4 / z4
  pinf4 = 1.0 / z4
  ninf4 = -1.0 / z4
  z8 = 0.0d0
  nan8 = z8 / z8
  pinf8 = 1.0d0 / z8
  ninf8 = -1.0d0 / z8

  if (abs(max(nan4, 5.0) - 5.0) > 1.0e-6 .or. abs(max(5.0, nan4) - 5.0) > 1.0e-6) stop 10
  if (abs(min(nan4, 5.0) - 5.0) > 1.0e-6 .or. abs(min(5.0, nan4) - 5.0) > 1.0e-6) stop 11
  if (abs(max(nan8, 5.0d0) - 5.0d0) > 1.0d-12 .or. abs(min(nan8, 5.0d0) - 5.0d0) > 1.0d-12) stop 12

  a4 = [nan4, 5.0]
  if (abs(maxval(a4) - 5.0) > 1.0e-6 .or. abs(minval(a4) - 5.0) > 1.0e-6) stop 13
  loc1 = maxloc(a4)
  if (loc1(1) /= 2) stop 14
  loc1 = minloc(a4)
  if (loc1(1) /= 2) stop 15
  a4 = [5.0, nan4]
  if (abs(maxval(a4) - 5.0) > 1.0e-6 .or. abs(minval(a4) - 5.0) > 1.0e-6) stop 16
  loc1 = maxloc(a4)
  if (loc1(1) /= 1) stop 17
  loc1 = maxloc([nan4, 5.0, 5.0], back=.true.)
  if (loc1(1) /= 3) stop 18

  a8 = [nan8, ninf8]
  if (ieee_is_finite(maxval(a8)) .or. ieee_is_nan(maxval(a8)) .or. maxval(a8) > 0.0d0) stop 19
  a8 = [nan8, nan8]
  if (.not. ieee_is_nan(maxval(a8)) .or. .not. ieee_is_nan(minval(a8))) stop 20
  mf = [.false., .false.]
  if (maxval(a8, mask=mf) /= -huge(0.0d0) .or. minval(a8, mask=mf) /= huge(0.0d0)) stop 21

  a4_2d(:, 1) = [nan4, -3.5]
  a4_2d(:, 2) = [nan4, ninf4]
  d4 = maxval(a4_2d, dim=1)
  if (abs(d4(1) + 3.5) > 1.0e-6 .or. ieee_is_finite(d4(2)) .or. ieee_is_nan(d4(2))) stop 22
  a8_2d(:, 1) = [nan8, 4.25d0]
  a8_2d(:, 2) = [4.25d0, nan8]
  d8 = minval(a8_2d, dim=1)
  if (abs(d8(1) - 4.25d0) > 1.0d-12 .or. abs(d8(2) - 4.25d0) > 1.0d-12) stop 23
  loc2 = maxloc(a8_2d, dim=1)
  if (loc2(1) /= 2 .or. loc2(2) /= 1) stop 24

  ! 5. P3-2: SYSTEM_CLOCK kind-safe values for int8/int16/int32/int64.
  call system_clock(c1, r1, m1)
  if (c1 /= -127_int8 .or. r1 /= 0_int8 .or. m1 /= 0_int8) stop 30
  call system_clock(c2, r2, m2)
  if (c2 /= -32767_int16 .or. r2 /= 0_int16 .or. m2 /= 0_int16) stop 31
  call system_clock(c4, r4, m4)
  if (c4 < 0 .or. c4 > m4 .or. r4 <= 0 .or. m4 <= 0) stop 32
  call system_clock(c8, r8, m8)
  if (c8 < 0 .or. c8 > m8 .or. r8 <= 0 .or. m8 < int(m4, int64)) stop 33

  ! 6. P3-3: SPACING / RRSPACING / EXPONENT on NaN, Inf, and 0.
  if (.not. ieee_is_nan(spacing(nan4)) .or. .not. ieee_is_nan(spacing(pinf4))) stop 40
  if (.not. ieee_is_nan(spacing(ninf8)) .or. .not. ieee_is_nan(rrspacing(pinf4))) stop 41
  if (.not. ieee_is_nan(rrspacing(ninf8)) .or. .not. ieee_is_nan(rrspacing(nan8))) stop 42
  if (spacing(0.0) /= tiny(0.0) .or. spacing(0.0d0) /= tiny(0.0d0)) stop 43
  if (rrspacing(0.0) /= 0.0 .or. rrspacing(0.0d0) /= 0.0d0) stop 44
  e_inf = exponent(pinf8)
  if (e_inf /= e_inf) stop 45

  ! 7. P3-4: SCALE / SET_EXPONENT with huge INTEGER(8) exponents (> i32::MAX).
  if (ieee_is_finite(scale(1.0d0, 2_int64**32)) .or. scale(1.0d0, 2_int64**32) <= 0.0d0) stop 50
  if (ieee_is_finite(scale(1.0d0, 2_int64**31)) .or. scale(1.0d0, 2_int64**31) <= 0.0d0) stop 51
  if (scale(1.0d0, -(2_int64**32)) /= 0.0d0) stop 52
  if (ieee_is_finite(scale(1.0, 2_int64**32)) .or. scale(1.0, 2_int64**32) <= 0.0) stop 53
  if (ieee_is_finite(set_exponent(1.5d0, 2_int64**32)) .or. set_exponent(1.5d0, 2_int64**32) <= 0.0d0) stop 54
  if (set_exponent(1.5d0, -(2_int64**32)) /= 0.0d0) stop 55

  stop 330
end program r33_all
"#;
    assert_eq!(run_all(exec_src), 330);
}

#[test]
fn adversarial_round34_sema_modfile_and_irgen() {
    let invalid_cases: &[(&str, &str)] = &[
        // P2-1: erroneous unit-level decl matching main program name does not shadow it.
        (
            "p2_1_unit_iface_main_name",
            r#"
program p
  interface
    subroutine p()
    end subroutine
  end interface
  call p()
end program p
"#,
        ),
        (
            "p2_1_unit_typedef_main_name",
            r#"
program p
  type :: p
    integer :: x
  end type
  call p()
end program p
"#,
        ),
        (
            "p2_1_unit_proc_main_name",
            r#"
program p
  procedure() :: p
  call p()
end program p
"#,
        ),
        // P2-2: statement function shadows host variable and rejects duplicate with host array.
        (
            "p2_2_stmt_func_shadows_host_var",
            r#"
program p
  implicit none
  integer :: f
  f = 10
  call sub()
contains
  subroutine sub()
    integer :: f, x
    f(x) = x + 1
    f = 99
  end subroutine
end program
"#,
        ),
        (
            "p2_2_dup_stmt_func_host_array",
            r#"
program p
  implicit none
  integer :: f(10)
  f = 0
  call sub()
contains
  subroutine sub()
    integer :: f, x
    f(x) = x + 1
    f(x) = x + 2
    print *, f(1)
  end subroutine
end program
"#,
        ),
        // P2-3: resolve_proc_ref rejects non-proc entities even when top-level external exists.
        (
            "p2_3_proc_ref_parameter",
            r#"
subroutine foo()
end subroutine
program p
  implicit none
  abstract interface
    subroutine s()
    end subroutine
  end interface
  integer, parameter :: foo = 42
  procedure(s), pointer :: fp
  fp => foo
end program
"#,
        ),
        (
            "p2_3_proc_ref_mod_var",
            r#"
subroutine foo()
end subroutine
module m_r34_v
  integer :: foo = 1
end module
program p
  use m_r34_v
  implicit none
  abstract interface
    subroutine s()
    end subroutine
  end interface
  procedure(s), pointer :: fp
  fp => foo
end program
"#,
        ),
        (
            "p2_3_proc_ref_host_var",
            r#"
subroutine foo()
end subroutine
program p
  implicit none
  integer :: foo
  foo = 1
  call inner()
contains
  subroutine inner()
    abstract interface
      subroutine s()
      end subroutine
    end interface
    procedure(s), pointer :: fp
    fp => foo
  end subroutine
end program
"#,
        ),
        (
            "p2_3_proc_ref_typedef",
            r#"
subroutine foo()
end subroutine
program p
  implicit none
  abstract interface
    subroutine s()
    end subroutine
  end interface
  type :: foo
    integer :: a
  end type
  procedure(s), pointer :: fp
  fp => foo
end program
"#,
        ),
        (
            "p2_3_proc_ref_stmt_func",
            r#"
subroutine foo()
end subroutine
program p
  implicit none
  abstract interface
    subroutine s()
    end subroutine
  end interface
  integer :: foo, x
  procedure(s), pointer :: fp
  foo(x) = x + 1
  fp => foo
end program
"#,
        ),
        (
            "p2_3_proc_ref_pure_generic",
            r#"
subroutine foo()
end subroutine
module m_r34_g
  interface foo
    module procedure s1
  end interface
contains
  subroutine s1()
  end subroutine
end module
program p
  use m_r34_g
  implicit none
  abstract interface
    subroutine s()
    end subroutine
  end interface
  procedure(s), pointer :: fp
  fp => foo
end program
"#,
        ),
        (
            "p2_3_proc_ref_main_program",
            r#"
subroutine foo()
end subroutine
program foo
  implicit none
  abstract interface
    subroutine s()
    end subroutine
  end interface
  procedure(s), pointer :: fp
  fp => foo
end program foo
"#,
        ),
        // P2-4: Class-1 collisions for TypeDef vs dummy/result and INTERFACE body decls vs sub.name.
        (
            "p2_4_typedef_dummy",
            r#"
subroutine s(x)
  type :: x
    integer :: a
  end type
end subroutine
"#,
        ),
        (
            "p2_4_typedef_result",
            r#"
function f(x) result(r)
  integer, intent(in) :: x
  type :: r
    integer :: a
  end type
end function
"#,
        ),
        (
            "p2_4_typedef_func_result_name",
            r#"
function f(x)
  integer, intent(in) :: x
  type :: f
    integer :: a
  end type
end function
"#,
        ),
        (
            "p2_4_iface_body_typedecl_sub_name",
            r#"
program p
  interface
    subroutine s(x)
      integer :: x
      integer :: s
    end subroutine
  end interface
end program
"#,
        ),
        (
            "p2_4_iface_body_typedef_dummy",
            r#"
program p
  interface
    subroutine s(x)
      type :: x
        integer :: a
      end type
    end subroutine
  end interface
end program
"#,
        ),
        (
            "p2_4_iface_body_typedef_sub_name",
            r#"
program p
  interface
    subroutine s(x)
      integer :: x
      type :: s
        integer :: a
      end type
    end subroutine
  end interface
end program
"#,
        ),
        (
            "p2_4_iface_body_param_sub_name",
            r#"
program p
  interface
    subroutine s(x)
      integer :: x
      parameter (s = 1)
    end subroutine
  end interface
end program
"#,
        ),
        (
            "p2_4_iface_body_ext_sub_name",
            r#"
program p
  interface
    subroutine s(x)
      integer :: x
      external :: s
    end subroutine
  end interface
end program
"#,
        ),
        (
            "p2_4_iface_body_intr_sub_name",
            r#"
program p
  interface
    subroutine s(x)
      integer :: x
      intrinsic :: s
    end subroutine
  end interface
end program
"#,
        ),
        (
            "p2_4_iface_body_proc_sub_name",
            r#"
program p
  interface
    subroutine s(x)
      integer :: x
      procedure() :: s
    end subroutine
  end interface
end program
"#,
        ),
        (
            "p2_4_iface_body_fn_result_typedecl_fn_name",
            r#"
program p
  interface
    function f(x) result(r)
      integer, intent(in) :: x
      integer :: r
      integer :: f
    end function
  end interface
end program
"#,
        ),
        (
            "p2_4_iface_body_fn_result_nonptr_proc",
            r#"
program p
  interface
    function f(x) result(r)
      integer, intent(in) :: x
      procedure() :: r
    end function
  end interface
end program
"#,
        ),
        // P2-5: ABSTRACT INTERFACE with generic spec and invalid MODULE PROCEDURE / PROCEDURE lists.
        (
            "p2_5_mod_abstract_generic",
            r#"
module m
  abstract interface bad_gen
    subroutine s()
    end subroutine
  end interface
end module
"#,
        ),
        (
            "p2_5_mod_abstract_operator",
            r#"
module m
  abstract interface operator(.bad.)
    integer function f(a, b)
      integer, intent(in) :: a, b
    end function
  end interface
end module
"#,
        ),
        (
            "p2_5_mod_unnamed_modproc",
            r#"
module m
  interface
    module procedure s
  end interface
contains
  subroutine s()
  end subroutine
end module
"#,
        ),
        (
            "p2_5_mod_abstract_modproc",
            r#"
module m
  abstract interface
    module procedure s
  end interface
contains
  subroutine s()
  end subroutine
end module
"#,
        ),
        (
            "p2_5_mod_generic_nonproc_var",
            r#"
module m
  integer :: x
  interface g
    module procedure x
  end interface
end module
"#,
        ),
        (
            "p2_5_mod_generic_nonexistent",
            r#"
module m
  interface g
    module procedure does_not_exist
  end interface
end module
"#,
        ),
        (
            "p2_5_mod_generic_implicit_ext",
            r#"
module m
  real, external :: extf
  interface g
    procedure :: extf
  end interface
end module
"#,
        ),
        (
            "p2_5_mod_generic_implicit_proc_decl",
            r#"
module m
  procedure(real) :: p_imp
  interface g
    procedure :: p_imp
  end interface
end module
"#,
        ),
        (
            "p2_5_prog_abstract_generic",
            r#"
program p
  abstract interface bad_gen
    subroutine s()
    end subroutine
  end interface
end program
"#,
        ),
        (
            "p2_5_block_abstract_generic",
            r#"
program p
  block
    abstract interface bad_gen
      subroutine s()
      end subroutine
    end interface
  end block
end program
"#,
        ),
        (
            "p2_5_block_generic_nonexistent",
            r#"
program p
  block
    interface g
      procedure :: missing_proc
    end interface
  end block
end program
"#,
        ),
        // P2-7: Untyped F77 PARAMETER under IMPLICIT NONE, incompatible implicit type, or rank mismatch.
        (
            "p2_7_f77_param_implicit_none_prog",
            r#"
program p
  implicit none
  parameter (n = 42)
  print *, n
end program
"#,
        ),
        (
            "p2_7_f77_param_implicit_none_mod",
            r#"
module m
  implicit none
  parameter (n = 42)
end module
"#,
        ),
        (
            "p2_7_f77_param_implicit_none_block",
            r#"
program p
  implicit none
  block
    parameter (n = 42)
    print *, n
  end block
end program
"#,
        ),
        (
            "p2_7_f77_param_implicit_none_iface",
            r#"
program p
  interface
    subroutine s(x)
      implicit none
      parameter (n = 42)
      integer :: x(n)
    end subroutine
  end interface
end program
"#,
        ),
        (
            "p2_7_f77_param_incompat_char",
            r#"
program p
  parameter (n = 'abc')
  print *, n
end program
"#,
        ),
        (
            "p2_7_f77_param_incompat_logical",
            r#"
program p
  parameter (x = .true.)
  print *, x
end program
"#,
        ),
        (
            "p2_7_f77_param_rank_mismatch",
            r#"
program p
  parameter (a = [1, 2, 3])
  print *, a
end program
"#,
        ),
    ];

    for (tag, src) in invalid_cases {
        let file = parse(src, SourceForm::Free).unwrap_or_else(|e| panic!("parse {tag}: {e:?}"));
        let errs = analyze_units(
            &[SourceUnit {
                file_name: format!("{tag}.f90"),
                external_only: false,
                file,
            }],
            SemaOptions::default(),
        )
        .expect_err(&format!("expected Sema error for {tag}"));
        assert!(
            errs.iter().any(|d| d.phase == Phase::Sema),
            "expected Phase::Sema for {tag}, got: {errs:?}"
        );
    }

    // P2-8: collect_unit_uses discovers USE statements inside BLOCK-scoped INTERFACE bodies.
    let uses_src = r#"
program p
  if (.true.) then
    block
      interface
        subroutine ext1(x)
          use m_blk_if
          real(k) :: x
        end subroutine
      end interface
    end block
  end if
  do i = 1, 1
    block
      block
        interface
          subroutine ext2(y)
            use m_blk_do
            integer(k) :: y
          end subroutine
        end interface
      end block
    end block
  end do
end program
subroutine s()
  select case (1)
  case (1)
    block
      interface
        subroutine ext3(z)
          use m_blk_sub
          real(k) :: z
        end subroutine
      end interface
    end block
  end select
end subroutine
"#;
    let uses_sf = parse(uses_src, SourceForm::Free).expect("parse uses_src");
    let found_uses = crate::fortran::sema::collect_unit_uses(&uses_sf);
    assert_eq!(
        found_uses,
        vec![
            String::from("m_blk_if"),
            String::from("m_blk_do"),
            String::from("m_blk_sub"),
        ]
    );

    // P2-1 valid: BLOCK shadows enclosing main program name for INTRINSIC fn, INTRINSIC sub, EXTERNAL.
    assert_eq!(
        run_all(
            r#"
program sin
  implicit none
  real :: y
  block
    intrinsic :: sin
    y = sin(0.0)
  end block
  if (abs(y) > 1.0e-6) stop 1
  stop 11
end program sin
"#
        ),
        11
    );
    assert_eq!(
        run_all(
            r#"
program cpu_time
  implicit none
  real :: t
  t = -1.0
  block
    intrinsic :: cpu_time
    call cpu_time(t)
  end block
  if (t < 0.0) stop 1
  stop 12
end program cpu_time
"#
        ),
        12
    );
    assert_eq!(
        run_all(
            r#"
subroutine r34_p(v)
  integer, intent(out) :: v
  v = 77
end subroutine
program r34_p
  implicit none
  integer :: v
  v = 0
  block
    external :: r34_p
    call r34_p(v)
  end block
  if (v /= 77) stop 1
  stop 13
end program r34_p
"#
        ),
        13
    );

    // Combined execution test for P2-2, P2-6, P2-7 valid cases + all 6 Partition 3 runtime fixes.
    let exec_src = r#"
module m_r34_stmt_dep
  implicit none
  integer :: uvar = 100
  integer, parameter :: upar = 200
end module

module m_r34_g1
  implicit none
  type :: box
    integer :: v
  end type
  interface g
    module procedure g_int
  end interface
  interface box
    module procedure make_box_int
  end interface
contains
  subroutine g_int(x, out)
    integer, intent(in) :: x
    integer, intent(out) :: out
    out = x + 10
  end subroutine
  type(box) function make_box_int(x)
    integer, intent(in) :: x
    make_box_int%v = x * 2
  end function
end module

subroutine g_real_ext(x, out)
  real, intent(in) :: x
  integer, intent(out) :: out
  out = nint(x) + 100
end subroutine

module m_r34_g2
  use m_r34_g1
  implicit none
  abstract interface
    subroutine proto_r(x, out)
      real, intent(in) :: x
      integer, intent(out) :: out
    end subroutine
  end interface
  procedure(proto_r) :: g
  interface g
    procedure :: g
  end interface
  type :: box
    integer :: a, b
  end type
  interface box
    module procedure make_box_pair
  end interface
contains
  type(box) function make_box_pair(a, b)
    integer, intent(in) :: a, b
    make_box_pair%a = a
    make_box_pair%b = b
  end function
end module

subroutine g(x, out)
  real, intent(in) :: x
  integer, intent(out) :: out
  out = nint(x) + 200
end subroutine

module m_r34_f77p
  implicit character(len=4) (c)
  dimension ia(3)
  parameter (c = 'hi')
  parameter (ia = [3, 4, 5])
end module

program r34_all
  use iso_fortran_env, only: int8, int16, int32, int64
  use ieee_arithmetic, only: ieee_is_nan, ieee_is_finite
  use m_r34_stmt_dep
  use m_r34_g2
  use m_r34_f77p
  implicit none
  parameter (def_p = 42)
  integer :: def_p
  integer :: sf1, sf2, out_g, hvar, n_env, st_env, trim_calls
  type(box) :: b2
  real(4) :: z4, nan4, pinf4, ninf4, r_sp
  real(8) :: z8, nan8, pinf8, ninf8
  complex(8) :: cz, rz
  integer(int8) :: c1, r1, m1
  integer(int16) :: c2, r2, m2
  integer(int32) :: c4, r4, m4
  integer(int64) :: c8, r8, m8, re_bits, im_bits
  character(len=64) :: val_env
  character(len=600) :: long_env

  ! P2-2 valid: statement function under IMPLICIT NONE with USE-associated dummy names.
  sf1(uvar) = uvar + 7
  sf2(upar) = upar * 3
  if (sf1(5) /= 12 .or. sf2(4) /= 12) stop 1
  hvar = 10
  call check_host_stmt_fn(hvar)
  if (hvar /= 25) stop 2

  ! P2-6 valid: inherited generic preserved alongside local PROCEDURE :: g and TYPE :: box.
  call g(5, out_g)
  if (out_g /= 15) stop 3
  call g(3.0, out_g)
  if (out_g /= 203) stop 4
  b2 = box(7, 8)
  if (b2%a /= 7 .or. b2%b /= 8) stop 5
  block
    procedure(proto_r) :: g
    interface g
      procedure :: g
    end interface
    call g(6, out_g)
    if (out_g /= 16) stop 6
    call g(4.0, out_g)
    if (out_g /= 204) stop 7
  end block

  ! P2-7 valid: deferred typed PARAMETER under IMPLICIT NONE, IMPLICIT CHAR padding, DIMENSION F77 param.
  if (def_p /= 42) stop 8
  if (len(c) /= 4 .or. c /= 'hi  ') stop 9
  if (sum(ia) /= 12) stop 10

  ! P3-1: MAX1 / MIN1 compare in REAL before converting to INTEGER.
  z4 = 0.0
  nan4 = z4 / z4
  pinf4 = 1.0 / z4
  ninf4 = -1.0 / z4
  z8 = 0.0d0
  nan8 = z8 / z8
  pinf8 = 1.0d0 / z8
  ninf8 = -1.0d0 / z8

  if (min1(1.0e20, 5.0) /= 5) stop 20
  if (min1(pinf4, 5.0) /= 5) stop 21
  if (min1(nan4, 5.0) /= 5 .or. min1(5.0, nan4) /= 5) stop 22
  if (max1(nan4, -5.0) /= -5 .or. max1(-5.0, nan4) /= -5) stop 23
  if (max1(-1.0e20, -5.0) /= -5) stop 24

  ! P3-2: SYSTEM_CLOCK mixed-kind consistency.
  call system_clock(c4, r2, m4)
  if (c4 /= -huge(c4) .or. r2 /= 0_int16 .or. m4 /= 0) stop 30
  call system_clock(c8, r4, m1)
  if (c8 /= -huge(c8) .or. r4 /= 0 .or. m1 /= 0_int8) stop 31
  call system_clock(c4, r_sp, m2)
  if (c4 /= -huge(c4) .or. r_sp /= 0.0 .or. m2 /= 0_int16) stop 32
  call system_clock(c4, r4, m8)
  if (c4 < 0 .or. int(c4, int64) > m8 .or. m8 /= int(huge(c4), int64) .or. r4 <= 0) stop 33
  call system_clock(c8, r4, m4)
  if (c8 < 0 .or. c8 > int(m4, int64) .or. m4 /= huge(m4) .or. r4 <= 0) stop 34
  call system_clock(c8, r8, m8)
  if (c8 < 0 .or. c8 > m8 .or. r8 <= 0 .or. m8 < int(huge(c4), int64)) stop 35

  ! P3-3: EXPONENT, FRACTION, SET_EXPONENT on Inf, NaN, and 0.
  if (exponent(pinf4) /= huge(0) .or. exponent(ninf8) /= huge(0)) stop 40
  if (exponent(nan4) /= huge(0) .or. exponent(nan8) /= huge(0)) stop 41
  if (exponent(0.0) /= 0 .or. exponent(0.0d0) /= 0) stop 42
  if (.not. ieee_is_nan(fraction(pinf4)) .or. .not. ieee_is_nan(fraction(ninf8))) stop 43
  if (.not. ieee_is_nan(fraction(nan4)) .or. .not. ieee_is_nan(fraction(nan8))) stop 44
  if (.not. ieee_is_nan(set_exponent(pinf4, 1)) .or. .not. ieee_is_nan(set_exponent(ninf8, 2))) stop 45
  if (.not. ieee_is_nan(set_exponent(nan4, 0)) .or. .not. ieee_is_nan(set_exponent(nan8, -3))) stop 46
  if (set_exponent(0.0d0, 5) /= 0.0d0 .or. abs(set_exponent(1.5d0, 3) - 6.0d0) > 1.0d-12) stop 47

  ! P3-4: DIM signed wrap avoidance on INTEGER(8) and REAL overflow avoidance.
  if (dim(-5_int64, huge(0_int64)) /= 0_int64) stop 50
  if (dim(-huge(0_int64), huge(0_int64)) /= 0_int64) stop 51
  if (dim(10_int64, 3_int64) /= 7_int64 .or. dim(3_int64, 10_int64) /= 0_int64) stop 52
  if (dim(-1.0d308, 1.0d308) /= 0.0d0) stop 53
  if (abs(dim(5.5d0, 2.0d0) - 3.5d0) > 1.0d-12) stop 54

  ! P3-5: GET_ENVIRONMENT_VARIABLE honors TRIM_NAME and handles >511 byte names.
  trim_calls = 0
  call get_environment_variable('PATH   ', val_env, length=n_env, status=st_env, trim_name=get_trim(.false.))
  if (trim_calls /= 1 .or. st_env /= 1 .or. n_env /= 0 .or. val_env /= '') stop 60
  call get_environment_variable('PATH   ', val_env, length=n_env, status=st_env, trim_name=get_trim(.true.))
  if (trim_calls /= 2 .or. st_env > 0 .or. n_env <= 0) stop 61
  long_env = repeat('Z', 600)
  call get_environment_variable(long_env, val_env, length=n_env, status=st_env, trim_name=.false.)
  if (st_env /= 1 .or. n_env /= 0) stop 62

  ! P3-6: COMPLEX(8) SQRT scaling for large finite inputs and (-x, -0.0) branch cut.
  rz = sqrt(cmplx(1.0d308, 0.0d0, kind=8))
  if (.not. ieee_is_finite(real(rz)) .or. abs(real(rz) - 1.0d154) / 1.0d154 > 1.0d-12) stop 70
  if (abs(aimag(rz)) > 1.0d-12) stop 71
  rz = sqrt(cmplx(-1.0d308, 0.0d0, kind=8))
  if (abs(real(rz)) > 1.0d-12 .or. abs(aimag(rz) - 1.0d154) / 1.0d154 > 1.0d-12) stop 72
  rz = sqrt(cmplx(1.0d308, 1.0d308, kind=8))
  if (.not. ieee_is_finite(real(rz)) .or. .not. ieee_is_finite(aimag(rz))) stop 73
  if (abs(real(rz) - 1.09868411346781d154) / 1.09868411346781d154 > 1.0d-12) stop 74
  if (abs(aimag(rz) - 4.55089860562227d153) / 4.55089860562227d153 > 1.0d-12) stop 75
  rz = sqrt(cmplx(huge(0.0d0), huge(0.0d0), kind=8))
  if (.not. ieee_is_finite(real(rz)) .or. .not. ieee_is_finite(aimag(rz))) stop 76
  cz = cmplx(-1.0d0, -z8, kind=8)
  rz = sqrt(cz)
  re_bits = transfer(real(rz), 0_int64)
  if (re_bits /= 0_int64 .or. abs(aimag(rz) + 1.0d0) > 1.0d-12) stop 77
  cz = cmplx(-z8, -z8, kind=8)
  rz = sqrt(cz)
  re_bits = transfer(real(rz), 0_int64)
  im_bits = transfer(aimag(rz), 0_int64)
  if (re_bits /= 0_int64 .or. im_bits >= 0_int64) stop 78

  stop 340
contains
  subroutine check_host_stmt_fn(res)
    integer, intent(inout) :: res
    integer :: sf_h
    sf_h(hvar) = hvar + 15
    res = sf_h(res)
  end subroutine
  logical function get_trim(v)
    logical, intent(in) :: v
    trim_calls = trim_calls + 1
    get_trim = v
  end function
end program r34_all
"#;
    assert_eq!(run_all(exec_src), 340);
}

#[test]
fn adversarial_round35_sema_modfile_and_irgen() {
    let invalid_cases: &[(&str, &str)] = &[
        // P2-1: ABSTRACT INTERFACE bodies cannot be called, targeted, passed, or put in generic INTERFACE.
        (
            "p2_1_call_abstract_sub",
            r#"
program p
  implicit none
  abstract interface
    subroutine proto(x)
      integer, intent(in) :: x
    end subroutine
  end interface
  call proto(1)
end program
"#,
        ),
        (
            "p2_1_call_abstract_fn",
            r#"
program p
  implicit none
  abstract interface
    integer function fproto(x)
      integer, intent(in) :: x
    end function
  end interface
  print *, fproto(1)
end program
"#,
        ),
        (
            "p2_1_ptr_assign_abstract",
            r#"
program p
  implicit none
  abstract interface
    subroutine proto(x)
      integer, intent(in) :: x
    end subroutine
  end interface
  procedure(proto), pointer :: fp
  fp => proto
end program
"#,
        ),
        (
            "p2_1_ptr_init_abstract",
            r#"
program p
  implicit none
  abstract interface
    subroutine proto(x)
      integer, intent(in) :: x
    end subroutine
  end interface
  procedure(proto), pointer :: fp => proto
end program
"#,
        ),
        (
            "p2_1_associated_abstract",
            r#"
program p
  implicit none
  abstract interface
    subroutine proto(x)
      integer, intent(in) :: x
    end subroutine
  end interface
  procedure(proto), pointer :: fp => null()
  print *, associated(fp, proto)
end program
"#,
        ),
        (
            "p2_1_actual_arg_abstract",
            r#"
program p
  implicit none
  abstract interface
    subroutine proto(x)
      integer, intent(in) :: x
    end subroutine
  end interface
  call take(proto)
contains
  subroutine take(cb)
    procedure(proto) :: cb
    call cb(1)
  end subroutine
end program
"#,
        ),
        (
            "p2_1_generic_member_abstract_prog",
            r#"
program p
  implicit none
  abstract interface
    subroutine proto(x)
      integer, intent(in) :: x
    end subroutine
  end interface
  interface gen
    procedure :: proto
  end interface
end program
"#,
        ),
        (
            "p2_1_generic_member_abstract_mod",
            r#"
module m
  implicit none
  abstract interface
    subroutine proto(x)
      integer, intent(in) :: x
    end subroutine
  end interface
  interface gen
    procedure :: proto
  end interface
end module
"#,
        ),
        (
            "p2_1_generic_member_abstract_block",
            r#"
program p
  implicit none
  block
    abstract interface
      subroutine proto(x)
        integer, intent(in) :: x
      end subroutine
    end interface
    interface gen
      procedure :: proto
    end interface
  end block
end program
"#,
        ),
        (
            "p2_1_abstract_collides_dummy",
            r#"
subroutine s(f)
  abstract interface
    subroutine f()
    end subroutine
  end interface
end subroutine
"#,
        ),
        (
            "p2_1_use_module_abstract_call",
            r#"
module m_abs
  implicit none
  abstract interface
    subroutine proto(x)
      integer, intent(in) :: x
    end subroutine
  end interface
end module
program p
  use m_abs
  implicit none
  call proto(1)
end program
"#,
        ),
        (
            "p2_1_use_module_abstract_ptr",
            r#"
module m_abs2
  implicit none
  abstract interface
    subroutine proto(x)
      integer, intent(in) :: x
    end subroutine
  end interface
end module
program p
  use m_abs2
  implicit none
  procedure(proto), pointer :: fp
  fp => proto
end program
"#,
        ),
        // P2-2: resolve_proc_ref rejects undeclared top-level external under IMPLICIT NONE.
        (
            "p2_2_undeclared_ext_ptr",
            r#"
subroutine secret()
end subroutine
program p
  implicit none
  abstract interface
    subroutine s()
    end subroutine
  end interface
  procedure(s), pointer :: fp
  fp => secret
end program
"#,
        ),
        (
            "p2_2_undeclared_ext_assoc",
            r#"
subroutine secret()
end subroutine
program p
  implicit none
  abstract interface
    subroutine s()
    end subroutine
  end interface
  procedure(s), pointer :: fp => null()
  print *, associated(fp, secret)
end program
"#,
        ),
        (
            "p2_2_undeclared_ext_actual",
            r#"
subroutine secret()
end subroutine
program p
  implicit none
  abstract interface
    subroutine s()
    end subroutine
  end interface
  call take(secret)
contains
  subroutine take(cb)
    procedure(s) :: cb
    call cb()
  end subroutine
end program
"#,
        ),
        // P2-4: BLOCK Pass B PROCEDURE, POINTER conflicts with EXTERNAL/INTRINSIC/PARAMETER.
        (
            "p2_4_block_ext_proc_ptr",
            r#"
program p
  implicit none
  block
    external :: f
    procedure(), pointer :: f
  end block
end program
"#,
        ),
        (
            "p2_4_block_intr_proc_ptr",
            r#"
program p
  implicit none
  block
    intrinsic :: sin
    procedure(), pointer :: sin
  end block
end program
"#,
        ),
        (
            "p2_4_block_f77_param_proc_ptr",
            r#"
program p
  block
    parameter (f = 1)
    procedure(), pointer :: f
  end block
end program
"#,
        ),
        // P2-5: inner INTERFACE body colliding with POINTER function result in INTERFACE body.
        (
            "p2_5_iface_inner_body_ptr_result",
            r#"
program p
  implicit none
  interface
    function f(x) result(r)
      integer, intent(in) :: x
      integer, pointer :: r
      interface
        subroutine r()
        end subroutine
      end interface
    end function
  end interface
end program
"#,
        ),
        (
            "p2_5_iface_inner_body_ptr_fn_name",
            r#"
program p
  implicit none
  interface
    function f(x)
      integer, intent(in) :: x
      integer, pointer :: f
      interface
        subroutine f()
        end subroutine
      end interface
    end function
  end interface
end program
"#,
        ),
        // P2-6: SUBMODULE missing parent module and unmatched separate MODULE PROCEDURE.
        (
            "p2_6_submodule_missing_parent",
            r#"
submodule (no_such_parent) child
end submodule
"#,
        ),
        (
            "p2_6_submodule_unmatched_modproc",
            r#"
module parent_r35
end module
submodule (parent_r35) child_r35
contains
  module procedure ghost
  end procedure
end submodule
"#,
        ),
        (
            "p2_6_module_unmatched_modproc",
            r#"
module m_not_submod
contains
  module procedure ghost
  end procedure
end module
"#,
        ),
    ];

    for (tag, src) in invalid_cases {
        let file = parse(src, SourceForm::Free).unwrap_or_else(|e| panic!("parse {tag}: {e:?}"));
        let errs = analyze_units(
            &[SourceUnit {
                file_name: format!("{tag}.f90"),
                external_only: false,
                file,
            }],
            SemaOptions::default(),
        )
        .expect_err(&format!("expected Sema error for {tag}"));
        assert!(
            errs.iter().any(|d| d.phase == Phase::Sema),
            "expected Phase::Sema for {tag}, got: {errs:?}"
        );
    }

    // P2-1 modfile roundtrip for ABSTRACT INTERFACE + validation rejecting abstract generic members.
    let abs_mod_src = r#"
module m_r35_abs_mod
  implicit none
  abstract interface
    subroutine proto(x)
      integer, intent(in) :: x
    end subroutine
  end interface
  procedure(proto) :: concrete_p
end module m_r35_abs_mod
"#;
    let abs_sf = parse(abs_mod_src, SourceForm::Free).expect("parse abs_mod_src");
    let (_, mods) = analyze_units(
        &[SourceUnit {
            file_name: String::from("m_r35_abs_mod.f90"),
            external_only: false,
            file: abs_sf,
        }],
        SemaOptions::default(),
    )
    .expect("sema abs_mod_src");
    let iface = mods
        .iter()
        .find(|m| m.name == "m_r35_abs_mod")
        .expect("m_r35_abs_mod");
    assert!(iface.procs["proto"].is_abstract);
    assert!(!iface.procs["concrete_p"].is_abstract);
    let mod_txt = crate::fortran::modfile::serialize_mod(iface);
    assert!(
        mod_txt.contains("ABSTRACT\n"),
        "missing ABSTRACT:\n{mod_txt}"
    );
    let decoded =
        crate::fortran::modfile::deserialize_mod(&mod_txt).expect("deserialize m_r35_abs_mod");
    assert!(decoded.procs["proto"].is_abstract);
    assert!(!decoded.procs["concrete_p"].is_abstract);
    let bad_gen_mod = "!BADC_F90_MOD v1\nMODULE m_bad_abs\nGENERIC g proto proto_ S 0 0 1 0 0 - V\nABSTRACT\nENDPROC\n";
    assert!(crate::fortran::modfile::deserialize_mod(bad_gen_mod).is_none());

    // Combined execution test for valid P2-2/P2-3 + all 6 Partition 3 runtime fixes.
    let exec_src = r#"
module m_r35_p1
  implicit none
  integer, parameter :: ext_s = 99
  interface f
    module procedure f_i
  end interface
contains
  subroutine f_i(x, out)
    integer, intent(in) :: x
    integer, intent(out) :: out
    out = x + 50
  end subroutine
end module

subroutine ext_s(out)
  integer, intent(out) :: out
  out = 321
end subroutine

module m_r35_p2
  use m_r35_p1
  implicit none
  external :: ext_s
contains
  subroutine call_ext_s(out)
    integer, intent(out) :: out
    call ext_s(out)
  end subroutine
end module

subroutine foo_r35(x, out)
  integer, intent(in) :: x
  integer, intent(out) :: out
  out = x * 3
end subroutine

real function f_r(x)
  real, intent(in) :: x
  f_r = x + 1.5
end function

subroutine rec_ext_r35(n, out)
  implicit none
  integer, intent(in) :: n
  integer, intent(out) :: out
  abstract interface
    subroutine rsig(k, res)
      integer, intent(in) :: k
      integer, intent(out) :: res
    end subroutine
  end interface
  procedure(rsig), pointer :: self_fp
  if (n <= 0) then
    out = 0
  else
    self_fp => rec_ext_r35
    call self_fp(n - 1, out)
    out = out + n
  end if
end subroutine

program r35_all
  use iso_c_binding, only: c_ptr, c_loc, c_associated
  use iso_fortran_env, only: int16, int32, int64
  use ieee_arithmetic, only: ieee_is_nan, ieee_is_finite
  use m_r35_p1, only: f
  use m_r35_p2, only: call_ext_s
  implicit none
  external :: foo_r35, rec_ext_r35
  real, external :: f
  interface foo_r35
    subroutine foo_r35_real(x, out)
      real, intent(in) :: x
      integer, intent(out) :: out
    end subroutine
  end interface
  interface f
    real function f_r(x)
      real, intent(in) :: x
    end function
  end interface
  abstract interface
    subroutine isub_r35(x, out)
      integer, intent(in) :: x
      integer, intent(out) :: out
    end subroutine
  end interface
  procedure(isub_r35), pointer :: fp
  integer :: outv, rec_out, len_v, st_v, rsz, dtv(8)
  integer(int16) :: r2
  integer(int32) :: c4, m4
  integer(int64) :: c8, mn, m1, re_bits
  real(8) :: z8, pinf, nan8, sub, rv8, e_res
  complex(8) :: cz, qz, pz
  character(len=32) :: env_v
  integer, target :: c_t1, c_t2
  type(c_ptr) :: cp1, cp2
  integer :: seed_a(2), seed_b(2)

  ! P2-2 valid: EXTERNAL :: foo_r35 + generic INTERFACE foo_r35 -> fp => foo_r35, plus recursive self-ref.
  fp => foo_r35
  call fp(7, outv)
  if (outv /= 21) stop 1
  call rec_ext_r35(4, rec_out)
  if (rec_out /= 10) stop 2

  ! P2-3 valid: EXTERNAL + local generic preserves imported generic; MODULE standalone EXTERNAL shadows USE const.
  call f(5, outv)
  if (outv /= 55) stop 3
  if (abs(f(2.0) - 3.5) > 1.0e-5) stop 4
  block
    real, external :: f
    interface f
      real function f_r(x)
        real, intent(in) :: x
      end function
    end interface
    call f(6, outv)
    if (outv /= 56) stop 5
  end block
  call call_ext_s(outv)
  if (outv /= 321) stop 6

  ! P3-1 & P3-2: ensure_csqrt8 on (x, +-Inf) and subnormal finite inputs.
  z8 = 0.0d0
  pinf = 1.0d0 / z8
  nan8 = z8 / z8
  cz = sqrt(cmplx(1.0d0, pinf, kind=8))
  if (ieee_is_nan(real(cz)) .or. ieee_is_nan(aimag(cz)) .or. real(cz) <= 0.0d0 .or. aimag(cz) <= 0.0d0) stop 10
  if (ieee_is_finite(real(cz)) .or. ieee_is_finite(aimag(cz))) stop 11
  cz = sqrt(cmplx(-1.0d0, -pinf, kind=8))
  if (ieee_is_nan(real(cz)) .or. ieee_is_nan(aimag(cz)) .or. real(cz) <= 0.0d0 .or. aimag(cz) >= 0.0d0) stop 12
  cz = sqrt(cmplx(nan8, pinf, kind=8))
  if (ieee_is_nan(real(cz)) .or. ieee_is_nan(aimag(cz)) .or. real(cz) <= 0.0d0 .or. aimag(cz) <= 0.0d0) stop 13

  sub = transfer(1_int64, 0.0d0)
  cz = sqrt(cmplx(0.0d0, sub, kind=8))
  if (abs(real(cz) - 1.5717277847026288d-162) / 1.5717277847026288d-162 > 1.0d-12) stop 14
  if (abs(aimag(cz) - 1.5717277847026288d-162) / 1.5717277847026288d-162 > 1.0d-12) stop 15
  cz = sqrt(cmplx(-sub, -z8, kind=8))
  re_bits = transfer(real(cz), 0_int64)
  if (re_bits /= 0_int64 .or. aimag(cz) > -1.0d-170) stop 16

  ! P3-3: Absent OPTIONAL dummy forwarding to intrinsic subroutines and functions.
  c8 = -1_int64
  call wrap_clock_mix(c8)
  if (c8 < 0_int64) stop 20
  call wrap_clock_mix(c8, r2)
  if (c8 /= -huge(c8) .or. r2 /= 0_int16) stop 21
  call wrap_clock_m4(c8, m4)
  if (c8 < 0_int64 .or. c8 > int(m4, int64) .or. m4 /= huge(m4)) stop 22

  env_v = 'unset'
  len_v = -1
  st_v = -99
  call wrap_env('PATH   ', env_v, len_v, st_v)
  if (st_v > 0 .or. len_v <= 0) stop 23
  call wrap_env('PATH   ', status=st_v)
  if (st_v /= 0) stop 24
  call wrap_env('PATH   ', status=st_v, trim_name=.false.)
  if (st_v /= 1) stop 25

  st_v = -99
  call wrap_cmd(0, length=len_v, status=st_v)
  if (st_v /= 0 .and. st_v /= 1) stop 26
  dtv = 0
  call wrap_dt(vals=dtv)
  if (dtv(1) < 2000) stop 27
  rsz = 0
  call wrap_rng(sz=rsz)
  if (rsz /= 2) stop 28
  seed_a = [12345, 67890]
  call wrap_rng(put=seed_a)
  seed_b = 0
  call wrap_rng(get=seed_b)
  if (seed_b(1) /= 12345 .or. seed_b(2) /= 67890) stop 29

  c_t1 = 1; c_t2 = 2
  cp1 = c_loc(c_t1); cp2 = c_loc(c_t2)
  if (.not. wrap_cassoc(cp1)) stop 30
  if (wrap_cassoc(cp1, cp2)) stop 31
  if (.not. wrap_cassoc(cp1, cp1)) stop 32

  call check_scalar_and_elem_opts()
  call check_red_and_xform_opts([1, 2, 3, 4], reshape([1, 2, 3, 4], [2, 2]))

  ! P3-4: ensure_cdiv8 scaling and finite / (Inf, Inf).
  qz = cmplx(1.0d308, 0.0d0, kind=8) / cmplx(1.0d308, 1.0d308, kind=8)
  if (abs(real(qz) - 0.5d0) > 1.0d-12 .or. abs(aimag(qz) + 0.5d0) > 1.0d-12) stop 40
  qz = cmplx(1.0d308, 1.0d308, kind=8) / cmplx(2.0d0, 2.0d0, kind=8)
  if (abs(real(qz) - 5.0d307) / 5.0d307 > 1.0d-12 .or. abs(aimag(qz)) > 1.0d295) stop 41
  qz = cmplx(huge(0.0d0), huge(0.0d0), kind=8) / cmplx(huge(0.0d0), huge(0.0d0), kind=8)
  if (abs(real(qz) - 1.0d0) > 1.0d-12 .or. abs(aimag(qz)) > 1.0d-12) stop 42
  qz = cmplx(1.0d0, 2.0d0, kind=8) / cmplx(pinf, pinf, kind=8)
  if (real(qz) /= 0.0d0 .or. aimag(qz) /= 0.0d0) stop 43
  qz = cmplx(1.0d-310, 1.0d-310, kind=8) / cmplx(1.0d-310, 1.0d-310, kind=8)
  if (abs(real(qz) - 1.0d0) > 1.0d-12 .or. abs(aimag(qz)) > 1.0d-12) stop 44

  ! P3-5: Real MODULO precision/overflow & integer MOD/MODULO(i64::MIN, -1).
  if (modulo(1.0d308, 0.5d0) /= 0.0d0) stop 50
  if (modulo(1.0d20, 3.0d0) /= 1.0d0) stop 51
  if (modulo(1.0d0, pinf) /= 1.0d0) stop 52
  if (modulo(-1.0d0, 3.0d0) /= 2.0d0 .or. modulo(1.0d0, -3.0d0) /= -2.0d0) stop 53
  mn = -huge(0_int64) - 1_int64
  m1 = -1_int64
  if (mod(mn, m1) /= 0_int64 .or. modulo(mn, m1) /= 0_int64) stop 54

  ! P3-6: ensure_rpowi8 and ensure_cpowi8 subnormal negative integer powers.
  c4 = -1024
  rv8 = 2.0d0 ** c4
  e_res = rv8 * (2.0d0 ** 1000)
  if (rv8 <= 0.0d0 .or. abs(e_res - 2.0d0 ** (-24)) > 1.0d-15) stop 60
  c4 = -2
  rv8 = (1.0d160) ** c4
  if (rv8 <= 0.0d0 .or. abs(rv8 * 1.0d300 - 1.0d-20) / 1.0d-20 > 1.0d-3) stop 61
  c4 = -1024
  pz = cmplx(2.0d0, 0.0d0, kind=8) ** c4
  if (ieee_is_nan(real(pz)) .or. ieee_is_nan(aimag(pz)) .or. real(pz) <= 0.0d0 .or. aimag(pz) /= 0.0d0) stop 62
  if (abs(real(pz) * (2.0d0 ** 1000) - 2.0d0 ** (-24)) > 1.0d-15) stop 63
  c4 = -2
  pz = cmplx(1.0d160, 0.0d0, kind=8) ** c4
  if (ieee_is_nan(real(pz)) .or. real(pz) <= 0.0d0 .or. abs(real(pz) * 1.0d300 - 1.0d-20) / 1.0d-20 > 1.0d-3) stop 64

  stop 350
contains
  subroutine wrap_clock_mix(c, r)
    integer(int64), intent(out), optional :: c
    integer(int16), intent(out), optional :: r
    call system_clock(c, r)
  end subroutine
  subroutine wrap_clock_m4(c, m)
    integer(int64), intent(out), optional :: c
    integer(int32), intent(out), optional :: m
    call system_clock(count=c, count_max=m)
  end subroutine
  subroutine wrap_env(name, val, length, status, trim_name)
    character(*), intent(in) :: name
    character(*), intent(out), optional :: val
    integer, intent(out), optional :: length, status
    logical, intent(in), optional, value :: trim_name
    call get_environment_variable(name, val, length, status, trim_name)
  end subroutine
  subroutine wrap_cmd(n, val, length, status)
    integer, intent(in) :: n
    character(*), intent(out), optional :: val
    integer, intent(out), optional :: length, status
    call get_command_argument(n, val, length, status)
  end subroutine
  subroutine wrap_dt(d, t, z, vals)
    character(*), intent(out), optional :: d, t, z
    integer, intent(out), optional :: vals(:)
    call date_and_time(d, t, z, vals)
  end subroutine
  subroutine wrap_rng(sz, put, get)
    integer, intent(out), optional :: sz
    integer, intent(in), optional :: put(:)
    integer, intent(out), optional :: get(:)
    call random_seed(size=sz, put=put, get=get)
  end subroutine
  logical function wrap_cassoc(p1, p2)
    type(c_ptr), intent(in) :: p1
    type(c_ptr), intent(in), optional :: p2
    wrap_cassoc = c_associated(p1, p2)
  end function
  subroutine check_scalar_and_elem_opts(back_o, sz_o, y_o, a3_o, c3_o, y_arr_o)
    logical, intent(in), optional :: back_o
    integer, intent(in), optional :: sz_o, a3_o
    real(8), intent(in), optional :: y_o, y_arr_o(2)
    character(*), intent(in), optional :: c3_o
    complex(8) :: zc, za(2)
    integer :: ia(2)
    logical :: wm(2)
    if (index('ababa', 'a', back=back_o) /= 1) stop 70
    if (scan('ababa', 'b', back=back_o) /= 2) stop 71
    if (verify('aabaa', 'a', back=back_o) /= 3) stop 72
    if (ishftc(1, 1, sz_o) /= 2) stop 73
    zc = cmplx(3.0d0, y_o, kind=8)
    if (real(zc) /= 3.0d0 .or. aimag(zc) /= 0.0d0) stop 74
    if (max(4, 9, a3_o) /= 9 .or. min(4, 9, a3_o) /= 4) stop 75
    if (max('aa', 'zz', c3_o) /= 'zz') stop 76
    za = cmplx([1.0d0, 2.0d0], y_arr_o, kind=8)
    if (real(za(1)) /= 1.0d0 .or. aimag(za(2)) /= 0.0d0) stop 77
    ia = 0
    wm = [.true., .false.]
    where (wm) ia = max([1, 2], [5, 6], a3_o)
    if (ia(1) /= 5 .or. ia(2) /= 0) stop 78
  end subroutine
  subroutine check_red_and_xform_opts(a1, a2, m1, m2, back_o, vec_o, pad_o, ord_o, bnd_o, bnda_o, dim_o, sz_o)
    integer, intent(in) :: a1(:), a2(:, :)
    logical, intent(in), optional :: m1(:), m2(:, :), back_o
    integer, intent(in), optional :: vec_o(:), pad_o(:), ord_o(:), bnd_o, bnda_o(:), dim_o, sz_o
    integer :: pk(4), rs(2, 2), eo(4), eo2(2, 2), cs(4), tr(4), loc(1), s2(2)
    if (sum(a1, mask=m1) /= 10) stop 80
    if (product(a1, mask=m1) /= 24) stop 81
    if (maxval(a1, mask=m1) /= 4 .or. minval(a1, mask=m1) /= 1) stop 82
    loc = maxloc(a1, mask=m1, back=back_o)
    if (loc(1) /= 4) stop 83
    s2 = sum(a2, dim=1, mask=m2)
    if (s2(1) /= 3 .or. s2(2) /= 7) stop 84
    s2 = maxloc(a2, dim=1, mask=m2, back=back_o)
    if (s2(1) /= 2 .or. s2(2) /= 2) stop 85
    pk = pack(a1, .true., vector=vec_o)
    if (sum(pk) /= 10) stop 86
    rs = reshape(a1, [2, 2], pad=pad_o, order=ord_o)
    if (rs(2, 1) /= 2 .or. rs(1, 2) /= 3) stop 87
    eo = eoshift(a1, 1, boundary=bnd_o, dim=dim_o)
    if (eo(1) /= 2 .or. eo(4) /= 0) stop 88
    eo2 = eoshift(a2, 1, boundary=bnda_o, dim=dim_o)
    if (eo2(1, 1) /= 2 .or. eo2(2, 1) /= 0) stop 89
    cs = cshift(a1, 1, dim=dim_o)
    if (cs(1) /= 2 .or. cs(4) /= 1) stop 90
    tr = transfer(a1, [0], size=sz_o)
    if (sum(tr) /= 10) stop 91
  end subroutine
end program r35_all
"#;
    assert_eq!(run_all(exec_src), 350);
}

#[test]
fn adversarial_round36_sema_modfile_and_irgen() {
    let invalid_cases: Vec<(&str, &str)> = vec![
        // P2-2: SUBMODULE separate module procedure validation gaps.
        (
            "SUBMODULE MODULE PROCEDURE redefines parent CONTAINS proc",
            "module m\n  implicit none\ncontains\n  subroutine already_here()\n  end subroutine\nend module\nsubmodule (m) s\ncontains\n  module procedure already_here\n  end procedure\nend submodule\n",
        ),
        (
            "duplicate separate MODULE PROCEDURE across two submodules",
            "module m\n  implicit none\n  interface\n    module subroutine foo(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\nend module\nsubmodule (m) s1\ncontains\n  module procedure foo\n  end procedure\nend submodule\nsubmodule (m) s2\ncontains\n  module procedure foo\n  end procedure\nend submodule\n",
        ),
        (
            "SUBMODULE MODULE PROCEDURE matches USE-associated proc",
            "module other\n  implicit none\ncontains\n  subroutine bar()\n  end subroutine\nend module\nmodule m\n  use other\n  implicit none\nend module\nsubmodule (m) s\ncontains\n  module procedure bar\n  end procedure\nend submodule\n",
        ),
        (
            "SUBMODULE MODULE PROCEDURE matches external INTERFACE body",
            "module m\n  implicit none\n  interface\n    subroutine ext()\n    end subroutine\n  end interface\nend module\nsubmodule (m) s\ncontains\n  module procedure ext\n  end procedure\nend submodule\n",
        ),
        (
            "SUBMODULE explicit MODULE SUBROUTINE signature mismatch",
            "module m\n  implicit none\n  interface\n    module subroutine foo(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\nend module\nsubmodule (m) s\ncontains\n  module subroutine foo(a, b)\n    real, intent(in) :: a, b\n  end subroutine\nend submodule\n",
        ),
        (
            "SUBMODULE explicit MODULE SUBROUTINE dummy name mismatch",
            "module m\n  implicit none\n  interface\n    module subroutine foo(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\nend module\nsubmodule (m) s\ncontains\n  module subroutine foo(y)\n    integer, intent(in) :: y\n  end subroutine\nend submodule\n",
        ),
        (
            "SUBMODULE explicit MODULE SUBROUTINE with no parent interface",
            "module m\n  implicit none\nend module\nsubmodule (m) s\ncontains\n  module subroutine ghost()\n  end subroutine\nend submodule\n",
        ),
        (
            "SUBMODULE explicit MODULE SUBROUTINE matches ABSTRACT INTERFACE",
            "module m\n  implicit none\n  abstract interface\n    subroutine proto()\n    end subroutine\n  end interface\nend module\nsubmodule (m) s\ncontains\n  module subroutine proto()\n  end subroutine\nend submodule\n",
        ),
        (
            "MODULE SUBROUTINE inside ABSTRACT INTERFACE",
            "module m\n  implicit none\n  abstract interface\n    module subroutine bad_abs()\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "MODULE SUBROUTINE inside PROGRAM INTERFACE",
            "program p\n  implicit none\n  interface\n    module subroutine bad_prog()\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "MODULE SUBROUTINE inside BLOCK INTERFACE",
            "program p\n  implicit none\n  block\n    interface\n      module subroutine bad_blk()\n      end subroutine\n    end interface\n  end block\nend program\n",
        ),
        // P2-3: untyped EXTERNAL :: sin under IMPLICIT NONE must not silently call intrinsic sin.
        (
            "MODULE IMPLICIT NONE untyped EXTERNAL :: sin called as function",
            "module m\n  implicit none\n  external :: sin\ncontains\n  real function f(x)\n    real, intent(in) :: x\n    f = sin(x)\n  end function\nend module\n",
        ),
        // P2-5: dummy and RESULT shadow outer derived type, generic, and abstract interface.
        (
            "RESULT variable shadows outer derived TYPE",
            "module m\n  implicit none\n  type :: r\n    integer :: a\n  end type\ncontains\n  integer function foo() result(r)\n    type(r) :: bad_t\n    r = bad_t%a\n  end function\nend module\n",
        ),
        (
            "RESULT variable shadows outer generic INTERFACE",
            "module m\n  implicit none\n  interface r\n    module procedure sub_r\n  end interface\ncontains\n  subroutine sub_r(x)\n    integer, intent(in) :: x\n  end subroutine\n  integer function foo() result(r)\n    call r(1)\n    r = 0\n  end function\nend module\n",
        ),
        (
            "implicitly typed dummy shadows outer ABSTRACT INTERFACE",
            "module m\n  abstract interface\n    subroutine f()\n    end subroutine\n  end interface\ncontains\n  subroutine bar(f)\n    procedure(f), pointer :: p\n    p => null()\n  end subroutine\nend module\n",
        ),
        (
            "INTERFACE body RESULT shadows outer derived TYPE",
            "module m\n  implicit none\n  type :: r\n    integer :: a\n  end type\n  interface\n    integer function ext_f(x) result(r)\n      import :: r\n      type(r), intent(in) :: x\n    end function\n  end interface\nend module\n",
        ),
        // P2-6: ABSTRACT INTERFACE and generic INTERFACE share the same name.
        (
            "MODULE ABSTRACT INTERFACE and generic INTERFACE share name",
            "module m\n  implicit none\n  abstract interface\n    subroutine f(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\n  interface f\n    module procedure impl\n  end interface\ncontains\n  subroutine impl(x)\n    integer, intent(in) :: x\n  end subroutine\nend module\n",
        ),
        (
            "PROGRAM ABSTRACT INTERFACE and generic INTERFACE share name",
            "program p\n  implicit none\n  abstract interface\n    subroutine f(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\n  interface f\n    procedure impl\n  end interface\ncontains\n  subroutine impl(x)\n    integer, intent(in) :: x\n  end subroutine\nend program\n",
        ),
        (
            "BLOCK ABSTRACT INTERFACE and generic INTERFACE share name",
            "program p\n  implicit none\n  block\n    abstract interface\n      subroutine f(x)\n        integer, intent(in) :: x\n      end subroutine\n    end interface\n    interface f\n      procedure impl\n    end interface\n  end block\ncontains\n  subroutine impl(x)\n    integer, intent(in) :: x\n  end subroutine\nend program\n",
        ),
        // P2-7: INTERFACE body TypeDecl vs Interface/Procedure & duplicate/invalid nested INTERFACE.
        (
            "INTERFACE body dummy has both TypeDecl and nested INTERFACE",
            "program p\n  implicit none\n  interface\n    subroutine s(f)\n      integer :: f\n      interface\n        subroutine f()\n        end subroutine\n      end interface\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "INTERFACE body dummy has duplicate nested INTERFACE bodies",
            "program p\n  implicit none\n  interface\n    subroutine s(f)\n      interface\n        subroutine f()\n        end subroutine\n        subroutine f()\n        end subroutine\n      end interface\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "INTERFACE body has nested MODULE SUBROUTINE",
            "program p\n  implicit none\n  interface\n    subroutine s(f)\n      interface\n        module subroutine f()\n        end subroutine\n      end interface\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "INTERFACE body dummy has both TypeDecl and PROCEDURE",
            "program p\n  implicit none\n  interface\n    subroutine s(f)\n      integer :: f\n      procedure() :: f\n    end subroutine\n  end interface\nend program\n",
        ),
    ];
    for (desc, src) in &invalid_cases {
        let parsed = parse(src, SourceForm::Free).expect(desc);
        let res = analyze_units(
            &[SourceUnit {
                file_name: String::from("r36_neg.f90"),
                external_only: false,
                file: parsed,
            }],
            SemaOptions::default(),
        );
        assert!(
            res.is_err(),
            "expected Sema error for Round 36 case `{desc}`, but it compiled"
        );
    }

    // Modfile roundtrip for SEPARATE, EXT, INTR, plus rejection of invalid `.mod` combos.
    let mod_src = r#"
module r36_mod_rt
  implicit none
  private
  public :: ext_s, ext_s2, dsin, sep_s, plain_s, pub_g
  external :: ext_s
  procedure() :: ext_s2
  intrinsic :: dsin
  interface
    module subroutine sep_s(x)
      integer, intent(inout) :: x
    end subroutine
  end interface
  interface pub_g
    module subroutine priv_sep(x)
      integer, intent(inout) :: x
    end subroutine
  end interface
contains
  subroutine plain_s()
  end subroutine
end module
"#;
    let parsed_m = parse(mod_src, SourceForm::Free).expect("parse r36_mod_rt");
    let (_, mods_m) = analyze_units(
        &[SourceUnit {
            file_name: String::from("r36_mod_rt.f90"),
            external_only: false,
            file: parsed_m,
        }],
        SemaOptions::default(),
    )
    .expect("sema r36_mod_rt");
    let iface = mods_m
        .iter()
        .find(|m| m.name == "r36_mod_rt")
        .expect("r36_mod_rt iface");
    let txt = crate::fortran::modfile::serialize_mod(iface);
    assert!(
        txt.contains("SEPARATE\n"),
        "expected SEPARATE in .mod:\n{txt}"
    );
    assert!(
        txt.contains("PRIV priv_sep\n"),
        "expected PRIV priv_sep in .mod:\n{txt}"
    );
    assert!(
        txt.contains("EXT ext_s\n"),
        "expected EXT ext_s in .mod:\n{txt}"
    );
    assert!(
        txt.contains("EXT ext_s2\n"),
        "expected EXT ext_s2 in .mod:\n{txt}"
    );
    assert!(
        txt.contains("INTR dsin\n"),
        "expected INTR dsin in .mod:\n{txt}"
    );
    let rt = crate::fortran::modfile::deserialize_mod(&txt).expect("deserialize r36_mod_rt");
    assert!(rt.procs["sep_s"].is_separate_iface);
    assert!(rt.procs["priv_sep"].is_separate_iface);
    assert!(rt.private_names.contains("priv_sep"));
    assert!(!rt.procs["plain_s"].is_separate_iface);
    assert!(rt.external_names.contains_key("ext_s"));
    assert!(rt.external_names.contains_key("ext_s2"));
    assert!(rt.intrinsic_names.contains_key("dsin"));

    // Separate-compilation submodule against deserialized `.mod`: accepts public & private SEPARATE procs, rejects plain_s.
    let sub_ok = parse(
        "submodule (r36_mod_rt) sm_ok\ncontains\n  module subroutine sep_s(x)\n    integer, intent(inout) :: x\n    x = x + 1\n  end subroutine\n  module procedure priv_sep\n    x = x + 2\n  end procedure\nend submodule\n",
        SourceForm::Free,
    )
    .unwrap();
    assert!(
        analyze_units(
            &[SourceUnit {
                file_name: String::from("sm_ok.f90"),
                external_only: false,
                file: sub_ok,
            }],
            SemaOptions {
                external_modules: vec![rt.clone()],
                ..Default::default()
            },
        )
        .is_ok(),
        "separate submodule implementing SEPARATE proc via .mod should succeed"
    );
    let sub_bad = parse(
        "submodule (r36_mod_rt) sm_bad\ncontains\n  module procedure plain_s\n  end procedure\nend submodule\n",
        SourceForm::Free,
    )
    .unwrap();
    assert!(
        analyze_units(
            &[SourceUnit {
                file_name: String::from("sm_bad.f90"),
                external_only: false,
                file: sub_bad,
            }],
            SemaOptions {
                external_modules: vec![rt.clone()],
                ..Default::default()
            },
        )
        .is_err(),
        "separate submodule redefining CONTAINS proc via .mod must fail"
    );
    // Reject `.mod` with EXT + INTR conflict and ABSTRACT + GENERIC same-name collision.
    let bad_ext_intr = format!("{txt}INTR ext_s\n");
    assert!(crate::fortran::modfile::deserialize_mod(&bad_ext_intr).is_none());
    let bad_abs_gen = format!(
        "{}\nMODULE m_bad_ag\nIMPLICIT NONE\nPROC f f f_ S 0 0 1 0 0 - V\nABSTRACT\nENDPROC\nGENERIC f impl __m_bad_ag_MOD_impl S 0 0 1 0 0 - V\nENDPROC\n",
        crate::fortran::modfile::MOD_MAGIC
    );
    assert!(crate::fortran::modfile::deserialize_mod(&bad_abs_gen).is_none());

    // End-to-end runtime verification across VM and JIT for all Round 36 P2 & P3 fixes.
    let exec_src = r#"
real function sin(x)
  real, intent(in) :: x
  sin = x + 42.0
end function

subroutine r36_ext_inc(n)
  integer, intent(inout) :: n
  n = n + 7
end subroutine

subroutine r36_ext_inc2(n)
  integer, intent(inout) :: n
  n = n + 13
end subroutine

module r36_other_m
  implicit none
contains
  subroutine foo(x)
    real, intent(inout) :: x
    x = x + 1.5
  end subroutine
end module

module r36_parent_m
  use r36_other_m, only: other_foo => foo
  implicit none
  interface g
    module procedure other_foo
    module procedure foo
  end interface
  interface
    module subroutine foo(i)
      integer, intent(inout) :: i
    end subroutine
    module subroutine foo_hdr(a, b)
      integer, intent(in) :: a
      integer, intent(out) :: b
    end subroutine
  end interface
end module

submodule (r36_parent_m) r36_sub_m
contains
  module procedure foo
    i = i + 100
  end procedure
  module subroutine foo_hdr(a, b)
    integer, intent(in) :: a
    integer, intent(out) :: b
    b = a * 4
  end subroutine
end submodule

module r36_ext_mod
  external :: sin
  external :: r36_ext_inc
  procedure() :: r36_ext_inc2
  intrinsic :: dsin
contains
  real function call_ext_sin(x)
    real, intent(in) :: x
    call_ext_sin = sin(x)
  end function
  subroutine test_ptrs(out_n, out_d)
    integer, intent(out) :: out_n
    real(8), intent(out) :: out_d
    procedure(), pointer :: p
    procedure(real(8)), pointer :: pf
    out_n = 0
    p => r36_ext_inc
    call p(out_n)
    p => r36_ext_inc2
    call p(out_n)
    pf => dsin
    out_d = pf(0.0d0)
  end subroutine
end module

module r36_gen_self_m
  implicit none
  interface gen_f
    module procedure gen_f, gen_f_real
  end interface
contains
  integer function gen_f(x) result(res)
    integer, intent(in) :: x
    res = int(gen_f(real(x)))
  end function
  real function gen_f_real(x)
    real, intent(in) :: x
    gen_f_real = x * 2.0 + 1.0
  end function
end module

subroutine r36_apply_cb(cb, n, acc)
  implicit none
  interface
    subroutine cb(k, a)
      integer, intent(in) :: k
      integer, intent(inout) :: a
    end subroutine
  end interface
  integer, intent(in) :: n
  integer, intent(inout) :: acc
  call cb(n, acc)
end subroutine

recursive subroutine r36_outer(n, acc)
  implicit none
  integer, intent(in) :: n
  integer, intent(inout) :: acc
  procedure(r36_outer), pointer :: self_p
  interface apply
    subroutine r36_apply_cb(cb, n, acc)
      interface
        subroutine cb(k, a)
          integer, intent(in) :: k
          integer, intent(inout) :: a
        end subroutine
      end interface
      integer, intent(in) :: n
      integer, intent(inout) :: acc
    end subroutine
  end interface
  acc = acc + n
  if (n > 1) then
    self_p => r36_outer
    call apply(r36_outer, n - 1, acc)
    call inner()
  end if
contains
  subroutine inner()
    procedure(r36_outer), pointer :: hp
    hp => r36_outer
    call hp(0, acc)
  end subroutine
end subroutine

program r36_all
  use ieee_arithmetic, only: ieee_is_nan, ieee_is_finite
  use r36_parent_m
  use r36_ext_mod
  use r36_gen_self_m
  implicit none
  type :: inner_box
    integer, allocatable :: v
  end type
  type :: outer_box
    integer, allocatable :: val
    logical, allocatable :: mask(:)
    character(len=:), allocatable :: str
    type(inner_box), allocatable :: sub
  end type
  abstract interface
    integer function unary_i(x)
      integer, intent(in) :: x
    end function
  end interface

  real :: rv
  integer :: iv, out_n, acc
  real(8) :: out_d, zero, nzero, tv
  complex(8) :: z1, z2, z3, z4, z5, z6
  integer :: mat(2, 3), wa(3), wb(3), wout(3)
  integer, target :: t_arr(3), t_arr2(3), t_sca, t_sca2
  integer, pointer :: p_arr(:), p_sca, p_null_arr(:), p_null_sca
  character(len=4), target :: t_ch, t_ch2
  character(len=4), pointer :: p_ch, p_null_ch
  procedure(unary_i), pointer :: p_fn, p_null_fn
  integer, allocatable :: u_dim
  integer, pointer :: p_dim
  type(outer_box) :: bx

  ! P2-1 & P2-2: SUBMODULE generic proc_id patching does not clobber renamed USE proc.
  rv = 2.5
  iv = 5
  call g(rv)
  call g(iv)
  if (abs(rv - 4.0) > 1.0e-5 .or. iv /= 105) stop 1
  call foo_hdr(7, iv)
  if (iv /= 28) stop 2

  ! P2-3: MODULE EXTERNAL / bare PROCEDURE() / INTRINSIC.
  if (abs(call_ext_sin(1.0) - 43.0) > 1.0e-5) stop 3
  call test_ptrs(out_n, out_d)
  if (out_n /= 20 .or. out_d /= 0.0d0) stop 4

  ! P2-4: external subprogram in own visible_procs (generic self-pass, PROCEDURE(self), CONTAINS).
  acc = 0
  call r36_outer(4, acc)
  if (acc /= 10) stop 5

  ! P2-5: module generic self-overload still works when function result shares proc name.
  if (gen_f(5) /= 11) stop 6

  ! P2-6: BLOCK generic INTERFACE cleanly shadows outer ABSTRACT INTERFACE.
  block
    interface unary_i
      procedure blk_add10
    end interface
    if (unary_i(5) /= 15) stop 7
  end block

  ! P3-1: SIZE(ARRAY, DIM) with absent OPTIONAL (by-ref & VALUE), unallocated, null pointer, NULL().
  mat = 0
  if (get_sz_ref(mat) /= 6 .or. get_sz_ref(mat, 1) /= 2 .or. get_sz_ref(mat, 2) /= 3) stop 10
  if (get_sz_val(mat) /= 6 .or. get_sz_val(mat, 1) /= 2 .or. get_sz_val(mat, 2) /= 3) stop 11
  p_dim => null()
  if (size(mat, u_dim) /= 6 .or. size(mat, p_dim) /= 6) stop 12
  allocate(u_dim, source=2)
  if (size(mat, u_dim) /= 3) stop 13
  deallocate(u_dim)

  ! P3-2: ASSOCIATED(POINTER, TARGET) with absent OPTIONAL TARGET vs present disassociated POINTER TARGET.
  t_arr = [1, 2, 3]
  t_arr2 = [4, 5, 6]
  t_sca = 7
  t_sca2 = 8
  t_ch = 'abcd'
  t_ch2 = 'wxyz'
  p_arr => t_arr
  p_sca => t_sca
  p_ch => t_ch
  p_fn => blk_add10
  p_null_arr => null()
  p_null_sca => null()
  p_null_ch => null()
  p_null_fn => null()
  if (.not. chk_assoc_arr(p_arr) .or. chk_assoc_arr(p_null_arr)) stop 20
  if (.not. chk_assoc_arr(p_arr, t_arr) .or. chk_assoc_arr(p_arr, t_arr2)) stop 21
  if (.not. chk_assoc_arr(p_arr, p_null_arr)) stop 210
  if (.not. chk_assoc_arr_ptr(p_arr) .or. chk_assoc_arr_ptr(p_arr, p_null_arr) .or. associated(p_arr, p_null_arr)) stop 211
  if (.not. chk_assoc_sca(p_sca) .or. chk_assoc_sca(p_null_sca)) stop 22
  if (.not. chk_assoc_sca(p_sca, t_sca) .or. chk_assoc_sca(p_sca, t_sca2)) stop 23
  if (.not. chk_assoc_sca(p_sca, p_null_sca)) stop 230
  if (.not. chk_assoc_sca_ptr(p_sca) .or. chk_assoc_sca_ptr(p_sca, p_null_sca) .or. associated(p_sca, p_null_sca)) stop 231
  if (.not. chk_assoc_ch(p_ch) .or. chk_assoc_ch(p_null_ch)) stop 24
  if (.not. chk_assoc_ch(p_ch, t_ch) .or. chk_assoc_ch(p_ch, t_ch2)) stop 25
  if (.not. chk_assoc_ch(p_ch, p_null_ch)) stop 250
  if (.not. chk_assoc_ch_ptr(p_ch) .or. chk_assoc_ch_ptr(p_ch, p_null_ch) .or. associated(p_ch, p_null_ch)) stop 251
  if (.not. chk_assoc_fn(p_fn) .or. chk_assoc_fn(p_null_fn)) stop 26
  if (.not. chk_assoc_fn(p_fn, blk_add10) .or. chk_assoc_fn(p_fn, blk_add20)) stop 27
  if (.not. chk_assoc_fn(p_fn, p_null_fn)) stop 270
  if (.not. chk_assoc_fn_ptr(p_fn) .or. chk_assoc_fn_ptr(p_fn, p_null_fn) .or. associated(p_fn, p_null_fn)) stop 271

  ! P3-3: ALLOCATABLE/POINTER derived-type component (including nested chains) in optional intrinsic args.
  if (max(10, 20, bx%val) /= 20) stop 30
  if (sum([1, 2, 3], mask=bx%mask) /= 6) stop 31
  if (size(mat, bx%val) /= 6) stop 32
  if (max(10, 20, bx%sub%v) /= 20) stop 33
  allocate(bx%sub)
  if (max(10, 20, bx%sub%v) /= 20) stop 34
  allocate(bx%sub%v, source=99)
  if (max(10, 20, bx%sub%v) /= 99) stop 35
  allocate(bx%val, source=2)
  if (size(mat, bx%val) /= 3) stop 36
  allocate(bx%mask(3), source=[.true., .false., .true.])
  if (sum([1, 2, 3], mask=bx%mask) /= 4) stop 37
  if (max('aa', 'mm', bx%str) /= 'mm') stop 38
  bx%str = 'zz'
  if (max('aa', 'mm', bx%str) /= 'zz') stop 39

  ! P3-4: ensure_cdiv8 division by (0, 0) and ensure_cpowi8 underflow retry.
  zero = 0.0d0
  nzero = -0.0d0
  z1 = cmplx(1.0d0, 2.0d0, kind=8) / cmplx(zero, zero, kind=8)
  if (ieee_is_finite(real(z1)) .or. ieee_is_nan(real(z1)) .or. real(z1) <= 0.0d0) stop 40
  if (ieee_is_finite(aimag(z1)) .or. ieee_is_nan(aimag(z1)) .or. aimag(z1) <= 0.0d0) stop 41
  z2 = cmplx(1.0d0, 2.0d0, kind=8) / cmplx(nzero, zero, kind=8)
  if (ieee_is_finite(real(z2)) .or. ieee_is_nan(real(z2)) .or. real(z2) >= 0.0d0) stop 42
  z3 = cmplx(zero, zero, kind=8) / cmplx(zero, zero, kind=8)
  if (.not. ieee_is_nan(real(z3)) .or. .not. ieee_is_nan(aimag(z3))) stop 43
  iv = -1075
  z4 = cmplx(0.5d0, 0.0d0, kind=8) ** iv
  if (ieee_is_finite(real(z4)) .or. ieee_is_nan(real(z4)) .or. real(z4) <= 0.0d0) stop 44
  tv = 1.0d-200
  iv = -2
  z5 = cmplx(tv, tv, kind=8) ** iv
  if (ieee_is_finite(aimag(z5)) .or. ieee_is_nan(aimag(z5)) .or. aimag(z5) >= 0.0d0) stop 45
  iv = -1
  z6 = cmplx(zero, zero, kind=8) ** iv
  if (ieee_is_finite(real(z6)) .or. ieee_is_nan(real(z6)) .or. real(z6) <= 0.0d0) stop 46

  ! P3-5: masked WHERE with elemental intrinsic taking absent/present optional arg (no SIGFPE on 10/0).
  wa = [2, 0, 5]
  wb = -1
  call run_where_opt(wa, wb, wout)
  if (wb(1) /= 5 .or. wb(2) /= -1 .or. wb(3) /= 2) stop 50
  if (wout(1) /= 6 .or. wout(2) /= -1 .or. wout(3) /= 3) stop 51
  wb = -1
  call run_where_opt(wa, wb, wout, 3)
  if (wb(1) /= 5 .or. wb(2) /= -1 .or. wb(3) /= 3) stop 52
  if (wout(1) /= 6 .or. wout(2) /= -1 .or. wout(3) /= 4) stop 53

  stop 360
contains
  integer function blk_add10(x)
    integer, intent(in) :: x
    blk_add10 = x + 10
  end function
  integer function blk_add20(x)
    integer, intent(in) :: x
    blk_add20 = x + 20
  end function
  integer function get_sz_ref(x, d)
    integer, intent(in) :: x(:, :)
    integer, intent(in), optional :: d
    get_sz_ref = size(x, d)
  end function
  integer function get_sz_val(x, d)
    integer, intent(in) :: x(:, :)
    integer, intent(in), optional, value :: d
    get_sz_val = size(x, d)
  end function
  logical function chk_assoc_arr(p, t)
    integer, pointer, intent(in) :: p(:)
    integer, target, intent(in), optional :: t(:)
    chk_assoc_arr = associated(p, t)
  end function
  logical function chk_assoc_arr_ptr(p, t)
    integer, pointer, intent(in) :: p(:)
    integer, pointer, intent(in), optional :: t(:)
    chk_assoc_arr_ptr = associated(p, t)
  end function
  logical function chk_assoc_sca(p, t)
    integer, pointer, intent(in) :: p
    integer, target, intent(in), optional :: t
    chk_assoc_sca = associated(p, t)
  end function
  logical function chk_assoc_sca_ptr(p, t)
    integer, pointer, intent(in) :: p
    integer, pointer, intent(in), optional :: t
    chk_assoc_sca_ptr = associated(p, t)
  end function
  logical function chk_assoc_ch(p, t)
    character(len=4), pointer, intent(in) :: p
    character(len=4), target, intent(in), optional :: t
    chk_assoc_ch = associated(p, t)
  end function
  logical function chk_assoc_ch_ptr(p, t)
    character(len=4), pointer, intent(in) :: p
    character(len=4), pointer, intent(in), optional :: t
    chk_assoc_ch_ptr = associated(p, t)
  end function
  logical function chk_assoc_fn(p, t)
    procedure(unary_i), pointer, intent(in) :: p
    procedure(unary_i), optional :: t
    chk_assoc_fn = associated(p, t)
  end function
  logical function chk_assoc_fn_ptr(p, t)
    procedure(unary_i), pointer, intent(in) :: p
    procedure(unary_i), pointer, intent(in), optional :: t
    chk_assoc_fn_ptr = associated(p, t)
  end function
  subroutine run_where_opt(a, b, c_out, opt_c)
    integer, intent(in) :: a(:)
    integer, intent(inout) :: b(:)
    integer, intent(out) :: c_out(:)
    integer, intent(in), optional :: opt_c
    c_out = -1
    where (a /= 0)
      b = max(10 / a, 0, opt_c)
      c_out = max(10 / a, 0, opt_c) + 1
    end where
  end subroutine
end program r36_all
"#;
    assert_eq!(run_all(exec_src), 360);
}

#[test]
fn adversarial_round37_sema_modfile_and_irgen() {
    let bad_cases: &[(&str, &str)] = &[
        (
            "use_renamed_intr_fn_as_sub",
            "module m\n  intrinsic :: dsin\nend module\nprogram p\n  use m, only: my_sin => dsin\n  call my_sin(0.0d0)\nend program\n",
        ),
        (
            "use_renamed_intr_sub_as_fn",
            "module m\n  intrinsic :: cpu_time\nend module\nprogram p\n  use m, only: my_cpu => cpu_time\n  real :: x\n  x = my_cpu()\nend program\n",
        ),
        (
            "use_abs_then_gen_prog",
            "module m1\n  abstract interface\n    subroutine f(x)\n      integer :: x\n    end subroutine\n  end interface\nend module\nmodule m2\n  interface f\n    module procedure g\n  end interface\ncontains\n  subroutine g(x)\n    integer :: x\n  end subroutine\nend module\nprogram p\n  use m1\n  use m2\nend program\n",
        ),
        (
            "use_gen_then_abs_prog",
            "module m1\n  interface f\n    module procedure g\n  end interface\ncontains\n  subroutine g(x)\n    integer :: x\n  end subroutine\nend module\nmodule m2\n  abstract interface\n    subroutine f(x)\n      integer :: x\n    end subroutine\n  end interface\nend module\nprogram p\n  use m1\n  use m2\nend program\n",
        ),
        (
            "use_abs_then_gen_mod",
            "module m1\n  abstract interface\n    subroutine f(x)\n      integer :: x\n    end subroutine\n  end interface\nend module\nmodule m2\n  interface f\n    module procedure g\n  end interface\ncontains\n  subroutine g(x)\n    integer :: x\n  end subroutine\nend module\nmodule m3\n  use m1\n  use m2\nend module\n",
        ),
        (
            "use_gen_then_abs_mod",
            "module m1\n  interface f\n    module procedure g\n  end interface\ncontains\n  subroutine g(x)\n    integer :: x\n  end subroutine\nend module\nmodule m2\n  abstract interface\n    subroutine f(x)\n      integer :: x\n    end subroutine\n  end interface\nend module\nmodule m3\n  use m1\n  use m2\nend module\n",
        ),
        (
            "sep_char_dyn_vs_deferred",
            "module m\n  interface\n    module subroutine s(n, c)\n      integer, intent(in) :: n\n      character(len=n), intent(inout) :: c\n    end subroutine\n  end interface\nend module\nsubmodule (m) sm\ncontains\n  module subroutine s(n, c)\n    integer, intent(in) :: n\n    character(len=:), allocatable, intent(inout) :: c\n  end subroutine\nend submodule\n",
        ),
        (
            "sep_char_dyn_vs_assumed",
            "module m\n  interface\n    module subroutine s(n, c)\n      integer, intent(in) :: n\n      character(len=n), intent(inout) :: c\n    end subroutine\n  end interface\nend module\nsubmodule (m) sm\ncontains\n  module subroutine s(n, c)\n    integer, intent(in) :: n\n    character(len=*), intent(inout) :: c\n  end subroutine\nend submodule\n",
        ),
        (
            "mod_typedef_clears_use_intrinsic",
            "module base\n  intrinsic :: sin\nend module\nmodule m\n  use base\n  type :: sin\n    integer :: x\n  end type\nend module\nsubroutine take_proc(f)\n  external :: f\nend subroutine\nprogram p\n  use m\n  call take_proc(sin)\nend program\n",
        ),
        (
            "iface_body_abs_then_proc_same_name",
            "module m\n  interface\n    subroutine foo(x)\n      abstract interface\n        subroutine bar(a)\n          integer :: a\n        end subroutine\n      end interface\n      procedure(bar) :: bar\n      integer :: x\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_proc_standalone_alloc",
            "module m\n  interface\n    subroutine foo(x)\n      procedure() :: p\n      allocatable :: p\n      integer :: x\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_proc_standalone_dim",
            "module m\n  interface\n    subroutine foo(x)\n      procedure() :: p\n      dimension :: p(3)\n      integer :: x\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_proc_vs_typedef",
            "module m\n  interface\n    subroutine foo(x)\n      type :: bar\n        integer :: v\n      end type\n      procedure() :: bar\n      integer :: x\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_abs_vs_f77_param",
            "module m\n  interface\n    subroutine foo(x)\n      parameter(bar=1)\n      abstract interface\n        subroutine bar(a)\n          integer :: a\n        end subroutine\n      end interface\n      integer :: x\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_mod_proc_in_unnamed_iface",
            "module m\n  interface\n    subroutine foo(x)\n      interface\n        module procedure g\n      end interface\n      integer :: x\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "top_level_module_sub",
            "module subroutine foo(x)\n  integer :: x\nend subroutine\n",
        ),
        (
            "contains_module_sub",
            "program p\ncontains\n  module subroutine foo(x)\n    integer :: x\n  end subroutine\nend program\n",
        ),
        (
            "contains_module_proc",
            "program p\ncontains\n  module procedure foo\n  end procedure\nend program\n",
        ),
        (
            "block_gen_shadows_host_abs_for_proc_decl",
            "program p\n  abstract interface\n    subroutine f(x)\n      integer :: x\n    end subroutine\n  end interface\n  block\n    interface f\n      procedure :: g\n    end interface\n    procedure(f), pointer :: fp\n  end block\ncontains\n  subroutine g(x)\n    integer :: x\n  end subroutine\nend program\n",
        ),
        (
            "contains_gen_shadows_host_abs_for_proc_decl",
            "program p\n  abstract interface\n    subroutine f(x)\n      integer :: x\n    end subroutine\n  end interface\n  call h()\ncontains\n  subroutine g(x)\n    integer :: x\n  end subroutine\n  subroutine h()\n    interface f\n      procedure :: g\n    end interface\n    procedure(f), pointer :: fp\n  end subroutine\nend program\n",
        ),
        (
            "submodule_gen_shadows_parent_abs_for_proc_decl",
            "module m\n  abstract interface\n    subroutine f(x)\n      integer :: x\n    end subroutine\n  end interface\n  interface\n    module subroutine run()\n    end subroutine\n  end interface\nend module\nsubmodule (m) sm\n  interface f\n    module procedure g\n  end interface\n  procedure(f), pointer :: fp\ncontains\n  subroutine g(x)\n    integer :: x\n  end subroutine\n  module subroutine run()\n  end subroutine\nend submodule\n",
        ),
    ];
    for &(label, src) in bad_cases {
        let parsed =
            parse(src, SourceForm::Free).unwrap_or_else(|e| panic!("{label}: parse: {e:?}"));
        let res = analyze_units(
            &[SourceUnit {
                file_name: format!("{label}.f90"),
                external_only: false,
                file: parsed,
            }],
            SemaOptions::default(),
        );
        assert!(res.is_err(), "{label}: expected sema error, but succeeded");
    }

    // `.mod` roundtrip for renamed EXT and INTR entries (re-exported via USE rename).
    let mod_rt_src = r#"
module r37_base_rt
  external :: real_sub
  procedure() :: real_sub2
  intrinsic :: dsin
end module
module r37_reexp_rt
  use r37_base_rt, only: aliased_sub => real_sub, aliased_sub2 => real_sub2, aliased_sin => dsin
end module
"#;
    let parsed_rt = parse(mod_rt_src, SourceForm::Free).expect("parse r37_reexp_rt");
    let (_, mods_rt) = analyze_units(
        &[SourceUnit {
            file_name: String::from("r37_reexp_rt.f90"),
            external_only: false,
            file: parsed_rt,
        }],
        SemaOptions::default(),
    )
    .expect("sema r37_reexp_rt");
    let iface_re = mods_rt
        .iter()
        .find(|m| m.name == "r37_reexp_rt")
        .expect("r37_reexp_rt iface");
    let txt_re = crate::fortran::modfile::serialize_mod(iface_re);
    assert!(
        txt_re.contains("EXT aliased_sub real_sub R4\n"),
        "expected renamed EXT in .mod:\n{txt_re}"
    );
    assert!(
        txt_re.contains("EXT aliased_sub2 real_sub2 R4\n"),
        "expected renamed bare PROCEDURE EXT in .mod:\n{txt_re}"
    );
    assert!(
        txt_re.contains("INTR aliased_sin dsin\n"),
        "expected renamed INTR in .mod:\n{txt_re}"
    );
    let rt_re =
        crate::fortran::modfile::deserialize_mod(&txt_re).expect("deserialize r37_reexp_rt");
    assert_eq!(
        rt_re
            .external_names
            .get("aliased_sub")
            .map(|i| i.target.as_str()),
        Some("real_sub")
    );
    assert_eq!(
        rt_re
            .external_names
            .get("aliased_sub")
            .and_then(|i| i.implicit_ret),
        Some(crate::fortran::types::BaseType::Real(4))
    );
    assert_eq!(
        rt_re
            .external_names
            .get("aliased_sub2")
            .map(|i| i.target.as_str()),
        Some("real_sub2")
    );
    assert_eq!(
        rt_re.intrinsic_names.get("aliased_sin").map(String::as_str),
        Some("dsin")
    );

    // End-to-end runtime verification across VM and JIT for Round 37 P2 & P3 fixes.
    let exec_src = r#"
subroutine r37_real_sub(x)
  integer, intent(inout) :: x
  x = x + 42
end subroutine

subroutine r37_real_sub2(x)
  integer, intent(inout) :: x
  x = x + 10
end subroutine

subroutine r37_coex()
  ! Specific external procedure sharing name with generic interface from another module.
end subroutine

subroutine r37_call_cb(cb, v)
  external :: cb
  integer, intent(inout) :: v
  call cb(v)
end subroutine

subroutine r37_call_cb0(cb, ok)
  external :: cb
  logical, intent(out) :: ok
  call cb()
  ok = .true.
end subroutine

real(8) function r37_call_fn(f, x)
  real(8), external :: f
  real(8), intent(in) :: x
  r37_call_fn = f(x)
end function

module r37_m_ext
  external :: r37_real_sub
  procedure() :: r37_real_sub2
  external :: r37_coex
  intrinsic :: dsin
  intrinsic :: sin
  intrinsic :: cpu_time
  intrinsic :: kind
end module

module r37_m_reexp
  use r37_m_ext, only: re_sub => r37_real_sub, re_sin => dsin
end module

module r37_m_gen_coex
  implicit none
  interface r37_coex
    module procedure r37_coex_int
  end interface
contains
  subroutine r37_coex_int(x)
    integer, intent(inout) :: x
    x = x + 77
  end subroutine
end module

module r37_m_const_shadow
  integer, parameter :: mfun = 999
  integer, parameter :: mfun2 = 888
  integer, parameter :: r37_fact = 777
  integer, parameter :: r37_rec_s = 666
  integer, parameter :: r37_int_fact = 555
end module

module r37_m_sep_shadow
  use r37_m_const_shadow
  implicit none
  interface
    module function mfun(x)
      integer, intent(in) :: x
      integer :: mfun
    end function
  end interface
contains
  module function mfun2(x)
    integer, intent(in) :: x
    integer :: mfun2
    mfun2 = x * 3
  end function
end module

submodule (r37_m_sep_shadow) r37_sm_sep_shadow
contains
  module function mfun(x)
    integer, intent(in) :: x
    integer :: mfun
    mfun = x + 15
  end function
end submodule

module r37_m_gen_self
  implicit none
  interface gself
    module procedure gself, gself_r
  end interface
contains
  function gself(x)
    integer :: gself
    integer, intent(in) :: x
    gself = int(gself(1.5)) + x
  end function
  real function gself_r(x)
    real, intent(in) :: x
    gself_r = x * 4.0
  end function
end module

module r37_m_sub_gen_self
  implicit none
  interface sgself
    module function sgself(x)
      integer :: sgself
      integer, intent(in) :: x
    end function
    module function sgself_r(x)
      real :: sgself_r
      real, intent(in) :: x
    end function
  end interface
end module

submodule (r37_m_sub_gen_self) r37_sm_gen_self
contains
  module function sgself(x)
    integer :: sgself
    integer, intent(in) :: x
    sgself = int(sgself(2.5)) + x
  end function
  module function sgself_r(x)
    real :: sgself_r
    real, intent(in) :: x
    sgself_r = x * 4.0
  end function
end submodule

recursive function r37_fact(n) result(r)
  use r37_m_const_shadow
  implicit none
  integer, intent(in) :: n
  integer :: r
  if (n <= 1) then
    r = 1
  else
    r = n * r37_fact(n - 1)
  end if
end function

recursive subroutine r37_rec_s(n, acc)
  use r37_m_const_shadow
  implicit none
  integer, intent(in) :: n
  integer, intent(inout) :: acc
  if (n > 0) then
    acc = acc + n
    call r37_rec_s(n - 1, acc)
  end if
end subroutine

program r37_all
  use r37_m_ext, only: my_sub => r37_real_sub, my_sub2 => r37_real_sub2, &
      my_sin => dsin, my_cpu => cpu_time, my_kind => kind, r37_coex
  use r37_m_reexp
  use r37_m_gen_coex
  use r37_m_sep_shadow, only: mfun, mfun2
  use r37_m_gen_self
  use r37_m_sub_gen_self
  implicit none
  integer, external :: r37_fact
  real(8), external :: r37_call_fn
  integer :: iv, acc, a(3), b(3), res_arr(3)
  integer, allocatable :: u_arr(:), p_arr(:)
  real :: ct, sv
  real(8) :: dv
  logical :: ok
  character(len=0), target :: zch(3)
  character(len=0), pointer :: pzch(:)
  character(len=8) :: ch_out(3)

  ! P2-1: USE rename of EXTERNAL, bare PROCEDURE(), INTRINSIC, and re-export chain.
  iv = 0
  call my_sub(iv)
  call my_sub2(iv)
  call re_sub(iv)
  if (iv /= 94) stop 1
  call r37_call_cb(my_sub, iv)
  if (iv /= 136) stop 2
  dv = my_sin(0.0d0) + re_sin(0.0d0) + r37_call_fn(my_sin, 0.0d0)
  if (abs(dv) > 1.0d-12) stop 3
  if (my_kind(1.0d0) /= 8) stop 4
  ct = -1.0
  call my_cpu(ct)
  if (ct < 0.0) stop 5

  ! P2-2: USE of INTRINSIC shadows host proc; USE generic preserves earlier USE external.
  sv = test_use_intr_shadow()
  if (abs(sv) > 1.0e-5) stop 6
  iv = 3
  call r37_coex(iv)
  if (iv /= 80) stop 7
  ok = .false.
  call r37_call_cb0(r37_coex, ok)
  if (.not. ok) stop 8

  ! P2-4 & P2-10: MODULE/SUBMODULE function shadows USE constant; F2008 module-prefixed CONTAINS.
  if (mfun(5) /= 20 .or. mfun2(6) /= 18) stop 9

  ! P2-6: MODULE & SUBMODULE generic self-overload without RESULT clause.
  if (gself(5) /= 11 .or. sgself(7) /= 17) stop 10

  ! P2-7: USE m does not clobber own subprogram name (external fn, external sub, internal fn).
  if (r37_fact(5) /= 120) stop 11
  acc = 0
  call r37_rec_s(4, acc)
  if (acc /= 10) stop 12
  if (r37_int_fact(4) /= 24) stop 13

  ! P3-1: ASSOCIATED(p, a) is .FALSE. for CHARACTER(LEN=0) array (ISO 13.7.16 Case vii/viii).
  pzch => zch
  if (.not. associated(pzch)) stop 20
  if (associated(pzch, zch)) stop 21

  ! P3-2: eval_elemental_intrinsic with absent optional array arg under WHERE & mixed unalloc/alloc.
  a = [2, 0, 5]
  b = -1
  call where_opt_arr(a, b)
  if (b(1) /= 5 .or. b(2) /= -1 .or. b(3) /= 2) stop 22
  b = -1
  call where_opt_arr(a, b, [1, 99, 4])
  if (b(1) /= 5 .or. b(2) /= -1 .or. b(3) /= 4) stop 23
  allocate(p_arr(3), source=[10, 0, 20])
  res_arr = max(1, 2, u_arr, p_arr)
  if (res_arr(1) /= 10 .or. res_arr(2) /= 2 .or. res_arr(3) /= 20) stop 24

  ! P3-3: dynamic-length BinaryOp::Concat under WHERE without SIGFPE on masked-out elements.
  ch_out = 'keep'
  call where_dyn_concat(a, 'ab', ch_out)
  if (ch_out(1) /= 'abE' .or. ch_out(2) /= 'keep' .or. ch_out(3) /= 'abB') stop 25

  stop 370
contains
  real function sin(x)
    real, intent(in) :: x
    sin = 999.0 + x
  end function
  real function test_use_intr_shadow()
    use r37_m_ext, only: sin
    test_use_intr_shadow = sin(0.0)
  end function
  recursive function r37_int_fact(n) result(r)
    use r37_m_const_shadow
    integer, intent(in) :: n
    integer :: r
    if (n <= 1) then
      r = 1
    else
      r = n * r37_int_fact(n - 1)
    end if
  end function
  subroutine where_opt_arr(x, y, opt_z)
    integer, intent(in) :: x(:)
    integer, intent(inout) :: y(:)
    integer, intent(in), optional :: opt_z(:)
    where (x /= 0) y = max(10 / x, 0, opt_z)
  end subroutine
  subroutine where_dyn_concat(x, pfx, res)
    integer, intent(in) :: x(:)
    character(len=*), intent(in) :: pfx
    character(len=8), intent(inout) :: res(:)
    where (x /= 0) res = pfx // char(64 + 10 / x)
  end subroutine
end program r37_all
"#;
    assert_eq!(run_all(exec_src), 370);
}

#[test]
fn adversarial_round38_sema_and_modfile() {
    let bad_cases: &[(&str, &str)] = &[
        // Bug 1A: EXTERNAL or non-intrinsic proc must not constant-fold as intrinsic.
        (
            "ext_abs_folded_in_prog",
            "program p\n  integer, external :: abs\n  integer, parameter :: n = abs(-5)\nend program\n",
        ),
        (
            "ext_abs_after_param_in_prog",
            "program p\n  integer, parameter :: n = abs(-5)\n  integer, external :: abs\nend program\n",
        ),
        (
            "ext_abs_folded_in_mod",
            "module m\n  external :: abs\n  integer, parameter :: n = abs(-5)\nend module\n",
        ),
        (
            "contains_abs_folded_in_mod",
            "module m\n  integer, parameter :: n = abs(-5)\ncontains\n  integer function abs(x)\n    integer, intent(in) :: x\n    abs = x\n  end function\nend module\n",
        ),
        (
            "ext_abs_folded_in_block",
            "program p\n  block\n    integer, parameter :: n = abs(-5)\n    integer, external :: abs\n  end block\nend program\n",
        ),
        (
            "ext_abs_folded_in_iface_body",
            "module m\n  interface\n    subroutine s(a)\n      integer, external :: abs\n      integer, parameter :: n = abs(-5)\n      integer :: a(n)\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "ext_overrides_use_renamed_intr_const",
            "module m1\n  intrinsic :: abs\nend module\nprogram p\n  use m1, only: my_abs => abs\n  external :: my_abs\n  integer, parameter :: n = my_abs(-5)\nend program\n",
        ),
        // Bug 2: untyped EXTERNAL from IMPLICIT NONE module cannot be called as a function.
        (
            "use_impnone_ext_as_fn",
            "module m\n  implicit none\n  external :: foo\nend module\nprogram p\n  use m\n  print *, foo(1.0)\nend program\n",
        ),
        // Bug 3: USE ABSTRACT INTERFACE vs USE generic + same-named specific proc (both orders, prog & mod).
        (
            "use_abs_then_gen_with_specific_prog",
            "module m_abs\n  abstract interface\n    subroutine f(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\nend module\nmodule m_gen\n  interface f\n    module procedure f, f_real\n  end interface\ncontains\n  subroutine f(x)\n    integer, intent(in) :: x\n  end subroutine\n  subroutine f_real(x)\n    real, intent(in) :: x\n  end subroutine\nend module\nprogram p\n  use m_abs\n  use m_gen\n  call f(1)\nend program\n",
        ),
        (
            "use_gen_with_specific_then_abs_prog",
            "module m_abs\n  abstract interface\n    subroutine f(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\nend module\nmodule m_gen\n  interface f\n    module procedure f, f_real\n  end interface\ncontains\n  subroutine f(x)\n    integer, intent(in) :: x\n  end subroutine\n  subroutine f_real(x)\n    real, intent(in) :: x\n  end subroutine\nend module\nprogram p\n  use m_gen\n  use m_abs\n  call f(1)\nend program\n",
        ),
        (
            "use_abs_then_gen_with_specific_mod",
            "module m_abs\n  abstract interface\n    subroutine f(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\nend module\nmodule m_gen\n  interface f\n    module procedure f, f_real\n  end interface\ncontains\n  subroutine f(x)\n    integer, intent(in) :: x\n  end subroutine\n  subroutine f_real(x)\n    real, intent(in) :: x\n  end subroutine\nend module\nmodule m_bad\n  use m_abs\n  use m_gen\nend module\n",
        ),
        // Bug 4: INTERFACE body conflicts between EXTERNAL/INTRINSIC/TypeDecl/PARAMETER and TYPE/PARAMETER.
        (
            "iface_body_ext_vs_f90_param",
            "module m\n  interface\n    subroutine bad(x)\n      integer :: x\n      external :: k1\n      integer, parameter :: k1 = 1\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_intr_vs_f77_param",
            "module m\n  interface\n    subroutine bad(x)\n      integer :: x\n      intrinsic :: k2\n      parameter (k2 = 2)\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_ext_vs_typedef",
            "module m\n  interface\n    subroutine bad(x)\n      integer :: x\n      type :: t1\n        integer :: v\n      end type\n      external :: t1\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_typedecl_vs_typedef",
            "module m\n  interface\n    subroutine bad(x)\n      integer :: x\n      type :: t2\n        integer :: v\n      end type\n      integer :: t2\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_param_vs_typedef",
            "module m\n  interface\n    subroutine bad(x)\n      integer :: x\n      type :: t3\n        integer :: v\n      end type\n      parameter (t3 = 3)\n    end subroutine\n  end interface\nend module\n",
        ),
        // Bug 6: ALLOCATABLE and non-INTENT(IN) POINTER deferred vs non-deferred CHARACTER mismatch.
        (
            "alloc_char_fix_to_def_out",
            "module m\ncontains\n  subroutine s(c)\n    character(len=:), allocatable, intent(out) :: c\n    c = 'hello'\n  end subroutine\nend module\nprogram p\n  use m\n  character(len=5), allocatable :: a\n  call s(a)\nend program\n",
        ),
        (
            "alloc_char_def_to_fix_out",
            "module m\ncontains\n  subroutine s(c)\n    character(len=5), allocatable, intent(out) :: c\n    allocate(c)\n    c = 'hello'\n  end subroutine\nend module\nprogram p\n  use m\n  character(len=:), allocatable :: a\n  call s(a)\nend program\n",
        ),
        (
            "alloc_char_fix_to_def_in",
            "module m\ncontains\n  subroutine s(c)\n    character(len=:), allocatable, intent(in) :: c\n  end subroutine\nend module\nprogram p\n  use m\n  character(len=5), allocatable :: a\n  call s(a)\nend program\n",
        ),
        (
            "ptr_char_fix_to_def_no_intent",
            "module m\ncontains\n  subroutine s(c)\n    character(len=:), pointer :: c\n  end subroutine\nend module\nprogram p\n  use m\n  character(len=5), pointer :: a\n  call s(a)\nend program\n",
        ),
        (
            "ptr_char_def_to_fix_inout",
            "module m\ncontains\n  subroutine s(c)\n    character(len=5), pointer, intent(inout) :: c\n  end subroutine\nend module\nprogram p\n  use m\n  character(len=:), pointer :: a\n  call s(a)\nend program\n",
        ),
        (
            "alloc_char_arr_fix_to_def",
            "module m\ncontains\n  subroutine s(c)\n    character(len=:), allocatable, intent(inout) :: c(:)\n  end subroutine\nend module\nprogram p\n  use m\n  character(len=5), allocatable :: a(:)\n  call s(a)\nend program\n",
        ),
    ];
    for &(label, src) in bad_cases {
        let parsed =
            parse(src, SourceForm::Free).unwrap_or_else(|e| panic!("{label}: parse: {e:?}"));
        let res = analyze_units(
            &[SourceUnit {
                file_name: format!("{label}.f90"),
                external_only: false,
                file: parsed,
            }],
            SemaOptions::default(),
        );
        assert!(res.is_err(), "{label}: expected sema error, but succeeded");
    }

    // Bug 2 `.mod` roundtrip: IMPLICIT DOUBLE PRECISION & IMPLICIT TYPE(box) on untyped EXTERNAL.
    let mod_rt_src = r#"
module r38_ext_dble_rt
  type :: box_t
    integer :: v
  end type
  implicit double precision (a-h, o-z)
  implicit type(box_t) (b)
  external :: dfun, bfun
end module
module r38_ext_re_rt
  use r38_ext_dble_rt, only: idfun => dfun, ibfun => bfun
  implicit none
end module
"#;
    let parsed_rt = parse(mod_rt_src, SourceForm::Free).expect("parse r38_ext_re_rt");
    let (_, mods_rt) = analyze_units(
        &[SourceUnit {
            file_name: String::from("r38_ext_re_rt.f90"),
            external_only: false,
            file: parsed_rt,
        }],
        SemaOptions::default(),
    )
    .expect("sema r38_ext_re_rt");
    let iface_re = mods_rt
        .iter()
        .find(|m| m.name == "r38_ext_re_rt")
        .expect("r38_ext_re_rt iface");
    let txt_re = crate::fortran::modfile::serialize_mod(iface_re);
    assert!(
        txt_re.contains("EXT idfun dfun R8\n"),
        "expected EXT idfun dfun R8 in .mod:\n{txt_re}"
    );
    assert!(
        txt_re.contains("EXT ibfun bfun T"),
        "expected derived implicit EXT ibfun bfun T... in .mod:\n{txt_re}"
    );
    let rt_re =
        crate::fortran::modfile::deserialize_mod(&txt_re).expect("deserialize r38_ext_re_rt");
    assert_eq!(
        rt_re
            .external_names
            .get("idfun")
            .map(|i| (i.target.as_str(), i.implicit_ret)),
        Some(("dfun", Some(crate::fortran::types::BaseType::Real(8))))
    );
    assert!(matches!(
        rt_re
            .external_names
            .get("ibfun")
            .and_then(|i| i.implicit_ret),
        Some(crate::fortran::types::BaseType::Derived(_))
    ));
    // Reject malformed EXT / INTR lines in `.mod`.
    let bad_ext_void = format!("{txt_re}EXT bad_e bad_e V\n");
    assert!(crate::fortran::modfile::deserialize_mod(&bad_ext_void).is_none());
    let bad_ext_def = format!("{txt_re}EXT bad_e bad_e S:\n");
    assert!(crate::fortran::modfile::deserialize_mod(&bad_ext_def).is_none());
    let bad_ext_oob = format!("{txt_re}EXT bad_e bad_e T999\n");
    assert!(crate::fortran::modfile::deserialize_mod(&bad_ext_oob).is_none());
    let bad_intr_3tok = format!("{txt_re}INTR a b c\n");
    assert!(crate::fortran::modfile::deserialize_mod(&bad_intr_3tok).is_none());

    // End-to-end runtime verification across VM and JIT for all Round 38 fixes.
    let exec_src = r#"
real(8) function r38_dfun(x)
  real(8), intent(in) :: x
  r38_dfun = x * 3.0d0
end function

real function r38_rfun(x)
  real, intent(in) :: x
  r38_rfun = x + 2.5
end function

module r38_m_intr
  intrinsic :: selected_int_kind, selected_real_kind, abs
end module

module r38_m_const_use
  use r38_m_intr, only: sik => selected_int_kind, my_abs => abs
  implicit none
  integer, parameter :: k4 = sik(9)
  integer, parameter :: n4 = my_abs(-4)
  integer(k4) :: mod_arr(my_abs(-3)) = [11, 22, 33]
  type :: box_k
    integer(sik(9)) :: v
  end type
end module

module r38_m_ext_dble
  implicit double precision (a-h, o-z)
  external :: r38_dfun
end module

module r38_m_ext_re
  use r38_m_ext_dble, only: ifun => r38_dfun
  implicit none
end module

module r38_m_ext_def
  external :: r38_rfun
end module

module r38_m_gext_extra
  implicit none
  interface gext
    module procedure gext_real
  end interface
contains
  subroutine gext_real(x, out_i)
    real, intent(in) :: x
    integer, intent(out) :: out_i
    out_i = int(x * 10.0)
  end subroutine
end module

module r38_m_gext_main
  implicit none
  interface gext
    module procedure gext
  end interface
contains
  subroutine gext(n, out_i)
    use r38_m_gext_extra
    integer, intent(in) :: n
    integer, intent(out) :: out_i
    integer :: tmp
    call gext(1.5, tmp)
    out_i = tmp + n
  end subroutine
end module

module r38_m_char_gen
  implicit none
  interface set_str
    module procedure set_str_def, set_str_fix
  end interface
contains
  subroutine set_str_def(s, tag)
    character(len=:), allocatable, intent(out) :: s
    integer, intent(out) :: tag
    s = 'deferred'
    tag = 1
  end subroutine
  subroutine set_str_fix(s, tag)
    character(len=5), allocatable, intent(out) :: s
    integer, intent(out) :: tag
    allocate(s)
    s = 'fixed'
    tag = 2
  end subroutine
  integer function read_ptr_in(p)
    character(len=:), pointer, intent(in) :: p
    read_ptr_in = len(p)
  end function
end module

module r38_m_cpu_ext
  implicit none
  interface cpu_time
    module procedure my_cpu_int
  end interface
contains
  subroutine my_cpu_int(t)
    integer, intent(out) :: t
    t = 42
  end subroutine
end module

module r38_m_ovl_edge
  implicit none
  interface g_vr
    module procedure g_val, g_ref
  end interface
  interface g_ap
    module procedure g_alloc, g_plain
  end interface
  interface g_pp
    module procedure g_ptr, g_plain_p
  end interface
contains
  subroutine g_val(a, tag)
    integer, value :: a(4)
    integer, intent(out) :: tag
    tag = 100 + a(1)
  end subroutine
  subroutine g_ref(a, tag)
    integer, intent(in) :: a(4)
    integer, intent(out) :: tag
    tag = 200 + sum(a)
  end subroutine
  subroutine g_alloc(x, tag)
    integer, allocatable, intent(in) :: x
    integer, intent(out) :: tag
    tag = 10 + x
  end subroutine
  subroutine g_plain(x, tag)
    integer, intent(in) :: x
    integer, intent(out) :: tag
    tag = 20 + x
  end subroutine
  subroutine g_ptr(x, tag)
    integer, pointer, intent(in) :: x
    integer, intent(out) :: tag
    tag = 30 + x
  end subroutine
  subroutine g_plain_p(x, tag)
    integer, intent(in) :: x
    integer, intent(out) :: tag
    tag = 40 + x
  end subroutine
end module

program r38_all
  use r38_m_intr, only: sik => selected_int_kind, my_abs => abs
  use r38_m_const_use
  use r38_m_ext_re, only: jfun => ifun
  use r38_m_ext_def, only: irfun => r38_rfun
  use r38_m_gext_main
  use r38_m_char_gen
  use r38_m_cpu_ext
  use r38_m_ovl_edge
  use iso_c_binding, only: c_ptr, my_loc => c_loc, my_assoc => c_associated, my_cfp => c_f_pointer
  use ieee_arithmetic, only: my_isnan => ieee_is_nan, my_isfin => ieee_is_finite, &
      my_csign => ieee_copy_sign, my_sup => ieee_support_nan
  implicit none

  type :: selected_int_kind
    integer :: x
  end type
  logical, parameter :: has_nan = my_sup(1.0)
  integer :: d_arr(3), i, tag, out_i, mat(2, 2)
  data (d_arr(i), i = 1, my_abs(-3)) / 10, 20, 30 /
  integer, target :: c_tgt
  integer, pointer :: c_fp
  type(c_ptr) :: cp
  real :: ct_r
  character(len=:), allocatable :: s_def
  character(len=5), allocatable :: s_fix
  character(len=5), target :: ch_tgt
  integer, allocatable :: a_val
  integer, pointer :: p_val
  type(box_k) :: bk

  ! Bug 1A & 1B: renamed intrinsics in PARAMETER, module arrays, DATA implied-DO,
  ! BLOCK intrinsic override, and selected_int_kind not hijacked by local derived type.
  if (k4 /= 4 .or. n4 /= 4 .or. sum(mod_arr) /= 66 .or. sum(d_arr) /= 60) stop 1
  if (sik(9) /= 4 .or. sik(18) /= 8) stop 2
  bk = box_k(7)
  if (kind(bk%v) /= 4 .or. bk%v /= 7) stop 3
  block
    integer, external :: abs
    block
      intrinsic :: abs
      integer, parameter :: blk_k = abs(-9)
      if (blk_k /= 9) stop 4
    end block
  end block

  ! Bug 2: USE-renamed untyped EXTERNAL preserves defining module implicit type.
  if (kind(jfun(2.5d0)) /= 8 .or. abs(jfun(2.5d0) - 7.5d0) > 1.0d-12) stop 5
  if (kind(irfun(1.5)) /= 4 .or. abs(irfun(1.5) - 4.0) > 1.0e-5) stop 6

  ! Bug 5: USE-extended generic overload preserved inside member subprogram.
  call gext(4, out_i)
  if (out_i /= 19) stop 7

  ! Bug 6: deferred vs fixed ALLOCATABLE generic dispatch, and POINTER INTENT(IN) still works.
  call set_str(s_def, tag)
  if (tag /= 1 .or. s_def /= 'deferred') stop 8
  call set_str(s_fix, tag)
  if (tag /= 2 .or. s_fix /= 'fixed') stop 9
  ch_tgt = 'abcde'
  if (read_ptr_in(ch_tgt) /= 5) stop 10

  ! Bug 7: ISO_C_BINDING and IEEE_ARITHMETIC renamed procedures & constant inquiry.
  if (.not. has_nan .or. .not. my_sup(1.0d0)) stop 11
  c_tgt = 77
  cp = my_loc(c_tgt)
  if (.not. my_assoc(cp)) stop 12
  call my_cfp(cp, c_fp)
  if (c_fp /= 77) stop 13
  if (my_isnan(1.0) .or. .not. my_isfin(1.0)) stop 14
  if (abs(my_csign(3.0, -1.0) + 3.0) > 1.0e-5) stop 15

  ! Bug 8: generic INTERFACE extending intrinsic subroutine cpu_time.
  out_i = 0
  call cpu_time(out_i)
  ct_r = -1.0
  call cpu_time(ct_r)
  if (out_i /= 42 .or. ct_r < 0.0) stop 16

  ! Bug 9: matches_overload skips VALUE array on rank mismatch and rejects parenthesized args.
  mat = reshape([1, 2, 3, 4], [2, 2])
  call g_vr(mat, tag)
  if (tag /= 210) stop 17
  allocate(a_val, source=5)
  call g_ap(a_val, tag)
  if (tag /= 15) stop 18
  call g_ap((a_val), tag)
  if (tag /= 25) stop 19
  p_val => c_tgt
  call g_pp(p_val, tag)
  if (tag /= 107) stop 20
  call g_pp((p_val), tag)
  if (tag /= 117) stop 21

  stop 380
end program r38_all
"#;
    assert_eq!(run_all(exec_src), 380);
}

#[test]
fn adversarial_round39_sema_and_modfile() {
    let bad_cases: &[(&str, &str)] = &[
        // Bug 1: IMPLICIT NONE untyped EXTERNAL must remain untyped in CONTAINS and re-exports.
        (
            "use_impnone_ext_in_contains",
            "module m\n  implicit none\n  external :: f\nend module\nprogram p\n  use m\ncontains\n  subroutine s()\n    print *, f(1.0)\n  end subroutine\nend program\n",
        ),
        (
            "host_impnone_ext_in_contains",
            "program p\n  implicit none\n  external :: f\ncontains\n  subroutine s()\n    implicit real (a-z)\n    print *, f(1.0)\n  end subroutine\nend program\n",
        ),
        (
            "mod_reexport_impnone_ext_in_contains",
            "module m1\n  implicit none\n  external :: f\nend module\nmodule m2\n  use m1\ncontains\n  subroutine s()\n    print *, f(1.0)\n  end subroutine\nend module\n",
        ),
        (
            "mod_impnone_ext_in_contains",
            "module m\n  implicit none\n  external :: f\ncontains\n  subroutine s()\n    implicit real (a-z)\n    print *, f(1.0)\n  end subroutine\nend module\n",
        ),
        // Bug 2: module implicit DIMENSION and DATA subscript must respect module CONTAINS shadowing.
        (
            "mod_implicit_dim_contains_abs",
            "module m\n  dimension a(abs(-3))\ncontains\n  integer function abs(x)\n    integer, intent(in) :: x\n    abs = x\n  end function\nend module\n",
        ),
        (
            "mod_data_sub_contains_abs",
            "module m\n  integer :: a(5)\n  data a(abs(-2)) / 99 /\ncontains\n  integer function abs(x)\n    integer, intent(in) :: x\n    abs = x\n  end function\nend module\n",
        ),
        // Bug 3: PROCEDURE(...) declaration blocks intrinsic constant folding (before, after, and in BLOCK).
        (
            "proc_ptr_abs_after_param",
            "program p\n  integer, parameter :: k = abs(-3)\n  abstract interface\n    integer function fi(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  procedure(fi), pointer :: abs\nend program\n",
        ),
        (
            "proc_ptr_abs_before_param",
            "program p\n  abstract interface\n    integer function fi(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  procedure(fi), pointer :: abs\n  integer, parameter :: k = abs(-3)\nend program\n",
        ),
        (
            "proc_ptr_abs_in_block",
            "program p\n  abstract interface\n    integer function fi(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  block\n    integer, parameter :: k = abs(-3)\n    procedure(fi), pointer :: abs\n  end block\nend program\n",
        ),
        // Bug 4: dummy scalar, module var, statement function, and function self-name block intrinsic folding.
        (
            "dummy_scalar_blocks_intr",
            "subroutine f(abs)\n  integer, intent(in) :: abs\n  integer, parameter :: k = abs(-3)\nend subroutine\n",
        ),
        (
            "mod_scalar_var_blocks_intr",
            "module m\n  integer :: abs = 5\nend module\nprogram p\n  use m\n  integer, parameter :: k = abs(-3)\nend program\n",
        ),
        (
            "stmt_func_blocks_intr_in_block",
            "program p\n  integer :: abs, x\n  abs(x) = x + 10\n  block\n    integer, parameter :: k = abs(-3)\n  end block\nend program\n",
        ),
        (
            "self_fn_name_blocks_intr_in_param",
            "module m\ncontains\n  integer function abs(x)\n    integer, intent(in) :: x\n    integer, parameter :: k = abs(-3)\n    abs = x + k\n  end function\nend module\n",
        ),
        (
            "iface_proc_decl_blocks_intr",
            "module m\n  abstract interface\n    integer function fi(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  interface\n    subroutine s(a)\n      import fi\n      procedure(fi), pointer :: abs\n      integer, parameter :: n = abs(-3)\n      integer :: a(n)\n    end subroutine\n  end interface\nend module\n",
        ),
        // Bug 6: derived type + generic shadowing intrinsic subroutine must not fall back to intrinsic sub.
        (
            "type_shadows_intr_sub",
            "module m\n  type :: cpu_time\n    integer :: x\n  end type\n  interface cpu_time\n    module procedure make_ct\n  end interface\ncontains\n  type(cpu_time) function make_ct(a, b)\n    integer, intent(in) :: a, b\n    make_ct = cpu_time(a + b)\n  end function\nend module\nprogram p\n  use m\n  real :: t\n  call cpu_time(t)\nend program\n",
        ),
        // Bug 7.2: INTERFACE body attribute collisions & duplicate TypeDecl / PARAMETER declarations.
        (
            "iface_dim_vs_type",
            "module m\n  interface\n    subroutine s(a)\n      type :: t\n        integer :: v\n      end type\n      dimension :: t(5)\n      integer :: a\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_dim_vs_sub_name",
            "module m\n  interface\n    subroutine s(a)\n      dimension :: s(5)\n      integer :: a\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_dup_typedecl",
            "module m\n  interface\n    subroutine s(x)\n      integer :: x\n      real :: x\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_dup_f77_param",
            "module m\n  interface\n    subroutine s(x)\n      integer :: x\n      parameter (k = 1)\n      parameter (k = 2)\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_dup_f90_param",
            "module m\n  interface\n    subroutine s(x)\n      integer :: x\n      integer, parameter :: k = 1\n      real, parameter :: k = 2.0\n    end subroutine\n  end interface\nend module\n",
        ),
        // Bug 7.3: unextended mismatched-rank binary op must still be rejected.
        (
            "mismatched_rank_add_unextended",
            "program p\n  integer :: v(2), m(2, 2)\n  print *, v + m\nend program\n",
        ),
    ];
    for &(label, src) in bad_cases {
        let parsed =
            parse(src, SourceForm::Free).unwrap_or_else(|e| panic!("{label}: parse: {e:?}"));
        let res = analyze_units(
            &[SourceUnit {
                file_name: format!("{label}.f90"),
                external_only: false,
                file: parsed,
            }],
            SemaOptions::default(),
        );
        assert!(res.is_err(), "{label}: expected sema error, but succeeded");
    }

    // Bug 1 `.mod` roundtrip: EXTERNAL before IMPLICIT INTEGER(a-z) captures post-IMPLICIT return type.
    let mod_ord_src = r#"
module r39_ext_order_rt
  external :: r39_ifun
  implicit integer (a-z)
end module
"#;
    let parsed_ord = parse(mod_ord_src, SourceForm::Free).expect("parse r39_ext_order_rt");
    let (_, mods_ord) = analyze_units(
        &[SourceUnit {
            file_name: String::from("r39_ext_order_rt.f90"),
            external_only: false,
            file: parsed_ord,
        }],
        SemaOptions::default(),
    )
    .expect("sema r39_ext_order_rt");
    let iface_ord = mods_ord
        .iter()
        .find(|m| m.name == "r39_ext_order_rt")
        .expect("r39_ext_order_rt iface");
    let txt_ord = crate::fortran::modfile::serialize_mod(iface_ord);
    assert!(
        txt_ord.contains("EXT r39_ifun r39_ifun I4\n"),
        "expected EXT r39_ifun r39_ifun I4 in .mod:\n{txt_ord}"
    );
    let rt_ord =
        crate::fortran::modfile::deserialize_mod(&txt_ord).expect("deserialize r39_ext_order_rt");
    assert_eq!(
        rt_ord.external_names.get("r39_ifun").map(|i| (
            i.target.as_str(),
            i.implicit_ret,
            i.fixed_implicit
        )),
        Some((
            "r39_ifun",
            Some(crate::fortran::types::BaseType::Integer(4)),
            true
        ))
    );

    // End-to-end runtime verification across VM and JIT for all Round 39 fixes.
    let exec_src = r#"
integer function r39_ifun(x)
  integer, intent(in) :: x
  r39_ifun = x * 3
end function

real function r39_rfun(x)
  real, intent(in) :: x
  r39_rfun = x + 4.5
end function

real(8) function r39_dfun(x)
  real(8), intent(in) :: x
  r39_dfun = x * 2.5d0
end function

module r39_m_ext_order
  external :: r39_ifun
  implicit integer (a-z)
end module

module r39_m_param_shadow
  implicit none
  integer, parameter :: r39_rfun = 1
end module

module r39_m_intr_mod
  intrinsic :: abs, null
end module

module r39_m_imp_dim_intr
  use r39_m_intr_mod, only: my_abs => abs
  dimension a(my_abs(-3))
  data a(my_abs(-2)) / 99.0 /
end module

module r39_m_abi
  implicit none
contains
  function make_mod_str()
    character(len=abs(-3)) :: make_mod_str
    make_mod_str = 'abcdefg'
  end function
  integer function abs(y)
    integer, intent(in) :: y
    abs = 7
  end function
end module

module r39_m_var_abs
  implicit none
  integer :: abs = 5
end module

module r39_m_rank_op
  implicit none
  interface operator(+)
    module procedure add_vec_mat
  end interface
contains
  function add_vec_mat(v, m) result(r)
    integer, intent(in) :: v(:), m(:, :)
    integer :: r(size(m, 1), size(m, 2))
    integer :: i, j
    do j = 1, size(m, 2)
      do i = 1, size(m, 1)
        r(i, j) = v(i) + m(i, j)
      end do
    end do
  end function
end module

subroutine r39_block_ext_shadow(res)
  use r39_m_param_shadow
  real, intent(out) :: res
  block
    external :: r39_rfun
    res = r39_rfun(2.0)
  end block
end subroutine

subroutine r39_host_ext_check(res)
  implicit double precision (a-h, o-z)
  external :: r39_dfun
  real(8), intent(out) :: res
  call inner_call(res)
contains
  subroutine inner_call(out_d)
    implicit none
    real(8), intent(out) :: out_d
    out_d = r39_dfun(4.0d0)
  end subroutine
end subroutine

subroutine r39_internal_abi_check(out_len, out_ok)
  implicit none
  integer, intent(out) :: out_len, out_ok
  character(len=9) :: s
  s = make_int_str()
  out_len = len(make_int_str())
  if (s == '123456789') then
    out_ok = 1
  else
    out_ok = 0
  end if
contains
  function make_int_str()
    character(len=abs(-3)) :: make_int_str
    make_int_str = '123456789'
  end function
  integer function abs(y)
    integer, intent(in) :: y
    abs = 9
  end function
end subroutine

subroutine r39_block_intr_restore(abs, out_k)
  implicit none
  integer, intent(in) :: abs
  integer, intent(out) :: out_k
  block
    intrinsic :: abs
    integer, parameter :: k = abs(-11)
    out_k = k
  end block
  out_k = out_k + abs
end subroutine

subroutine r39_f77_dsqrt_check(x, y)
  double precision dsqrt, x, y
  y = dsqrt(x)
end subroutine

subroutine r39_user_cptr_check(out_sum)
  implicit none
  type :: c_ptr
    integer :: x
    integer :: y
  end type
  type :: c_funptr
    integer :: tag
  end type
  type(c_ptr) :: cp
  type(c_funptr) :: fp
  integer, intent(out) :: out_sum
  cp = c_ptr(40, 2)
  fp = c_funptr(7)
  out_sum = cp%x + cp%y + fp%tag
end subroutine

subroutine r39_mod_var_block_restore(out_k)
  use r39_m_var_abs
  implicit none
  integer, intent(out) :: out_k
  block
    intrinsic :: abs
    integer, parameter :: km = abs(-6)
    out_k = km
  end block
  out_k = out_k + abs
end subroutine

program r39_all
  use r39_m_ext_order, only: my_ifun => r39_ifun
  use r39_m_imp_dim_intr, only: imp_a => a
  use r39_m_abi, only: make_mod_str
  use r39_m_intr_mod, only: my_null => null
  use r39_m_rank_op
  use iso_c_binding, only: c_ptr, c_loc, c_associated
  implicit none

  real(8) :: null(5)
  real(8), pointer :: rp
  integer, parameter :: k_n1 = kind(null(1))
  integer, parameter :: k_n3 = kind(my_null(rp))
  integer :: out_len, out_ok, out_k, out_m, out_sum
  real :: r_res
  real(8) :: d_res, sq_res
  integer :: v(2), mat(2, 2), mres(2, 2)
  integer, target :: ct
  type(c_ptr) :: real_cp

  ! Bug 1: EXTERNAL before IMPLICIT INTEGER(a-z), BLOCK local EXTERNAL shadowing USE, and HostView freeze.
  if (kind(my_ifun(5)) /= 4 .or. my_ifun(5) /= 15) stop 1
  call r39_block_ext_shadow(r_res)
  if (abs(r_res - 6.5) > 1.0e-5) stop 2
  call r39_host_ext_check(d_res)
  if (abs(d_res - 10.0d0) > 1.0d-12) stop 3

  ! Bug 2: renamed intrinsic in module implicit DIMENSION & DATA subscript.
  if (size(imp_a) /= 3 .or. abs(imp_a(2) - 99.0) > 1.0e-5) stop 4

  ! Bug 4: caller/callee ABI consistency when CONTAINS shadows intrinsic in result length,
  ! BLOCK INTRINSIC restoration over dummy & module var, and F77 DOUBLE PRECISION DSQRT preserved.
  if (len(make_mod_str()) /= 7 .or. make_mod_str() /= 'abcdefg') stop 5
  call r39_internal_abi_check(out_len, out_ok)
  if (out_len /= 9 .or. out_ok /= 1) stop 6
  call r39_block_intr_restore(4, out_k)
  if (out_k /= 15) stop 7
  call r39_mod_var_block_restore(out_m)
  if (out_m /= 11) stop 8
  call r39_f77_dsqrt_check(16.0d0, sq_res)
  if (abs(sq_res - 4.0d0) > 1.0d-12) stop 9

  ! Bug 5: local array / PARAMETER / substring named null precedes intrinsic null(mold);
  ! USE-renamed my_null(rp) still resolves intrinsic null(mold).
  if (k_n1 /= 8 .or. k_n3 /= 8) stop 10
  block
    real(8), parameter :: null(2) = [1.0d0, 2.0d0]
    integer, parameter :: k_n2 = kind(null(1))
    if (k_n2 /= 8) stop 11
  end block
  block
    character(len=6) :: null
    null = 'abcdef'
    if (len(null(2:4)) /= 3 .or. null(2:4) /= 'bcd') stop 12
  end block

  ! Bug 7.1: user-defined TYPE :: c_ptr / c_funptr works alongside ISO_C_BINDING c_ptr.
  call r39_user_cptr_check(out_sum)
  if (out_sum /= 49) stop 13
  ct = 123
  real_cp = c_loc(ct)
  if (.not. c_associated(real_cp)) stop 14

  ! Bug 7.3: defined operator(+) extending + to mismatched ranks (1D + 2D) while keeping conforming +.
  v = [10, 20]
  mat = reshape([1, 2, 3, 4], [2, 2])
  mres = v + mat
  if (any(mres /= reshape([11, 22, 13, 24], [2, 2]))) stop 15
  if (any(v + v /= [20, 40])) stop 16

  stop 390
end program r39_all
"#;
    assert_eq!(run_all(exec_src), 390);
}

#[test]
fn adversarial_round40_sema_and_modfile() {
    let bad_cases: &[(&str, &str)] = &[
        // Bug 1b & 1c: compute_subprogram_sig_with_host shadowing of sig_intr_names and derived_map.
        (
            "sig_local_var_shadows_use_renamed_intr",
            "module m1\n  intrinsic :: kind\nend module\nmodule m2\ncontains\n  subroutine s(a)\n    use m1, only: k => kind\n    integer :: k\n    integer(kind=k(1_8)) :: a\n    a = 1\n  end subroutine\nend module\n",
        ),
        (
            "iface_body_var_shadows_imported_type",
            "program p\n  type :: t\n    integer :: x\n  end type\n  interface\n    subroutine ext(a)\n      import :: t\n      integer :: t\n      type(t) :: a\n    end subroutine\n  end interface\nend program\n",
        ),
        // Bug 2: RESULT name and named main PROGRAM name block intrinsic folding.
        (
            "result_name_blocks_kind_in_own_decl",
            "module m\ncontains\n  function f(x) result(kind)\n    integer, intent(in) :: x\n    integer(kind=kind(1_8)) :: kind\n    kind = x\n  end function\nend module\n",
        ),
        (
            "result_name_blocks_abs_in_param",
            "function f(x) result(abs)\n  integer, intent(in) :: x\n  integer, parameter :: k = abs(-3)\n  integer :: abs\n  abs = x + k\nend function\n",
        ),
        (
            "program_name_blocks_abs_in_param",
            "program abs\n  integer, parameter :: k = abs(-3)\n  print *, k\nend program\n",
        ),
        // Bug 5: non-constant KIND= expressions must be rejected on all intrinsic types.
        (
            "nonconst_kind_var",
            "program p\n  implicit none\n  integer :: n = 8\n  integer(kind=n) :: x\nend program\n",
        ),
        (
            "nonconst_kind_undeclared",
            "program p\n  implicit none\n  real(kind=undeclared_param) :: y\nend program\n",
        ),
        (
            "nonconst_kind_real_lit",
            "program p\n  implicit none\n  integer(kind=3.5) :: z\nend program\n",
        ),
        (
            "nonconst_kind_char",
            "program p\n  implicit none\n  integer :: n = 1\n  character(len=4, kind=n) :: c\nend program\n",
        ),
        // Bug 7a: bare PROCEDURE(), POINTER blocks intrinsic folding in BLOCK and DATA.
        (
            "proc_ptr_abs_in_block",
            "program p\n  procedure(), pointer :: abs\n  block\n    integer, parameter :: k = abs(-3)\n    print *, k\n  end block\nend program\n",
        ),
        (
            "proc_ptr_abs_in_data",
            "program p\n  integer :: a(5)\n  procedure(), pointer :: abs\n  data a(abs(-2)) / 99 /\nend program\n",
        ),
        // Bug 7b: BLOCK-local and initialized/saved scalar locals block intrinsic folding / call fallthrough.
        (
            "block_init_var_abs_const",
            "program p\n  implicit none\n  block\n    integer :: abs = 5\n    integer, parameter :: k = abs(-3)\n    print *, abs, k\n  end block\nend program\n",
        ),
        (
            "block_save_var_under_outer_save",
            "program p\n  implicit none\n  save\n  block\n    integer, save :: abs\n    print *, abs(-3)\n  end block\nend program\n",
        ),
        (
            "proc_init_var_abs_const",
            "program p\n  implicit none\n  integer :: abs = 5\n  integer, parameter :: k = abs(-3)\n  print *, abs, k\nend program\n",
        ),
        // Bug 7c: construct-local loop indices (DO CONCURRENT, FORALL, implied-DO) cannot fall through to intrinsics.
        (
            "do_concurrent_idx_abs",
            "program p\n  implicit none\n  integer :: a(3)\n  do concurrent (integer :: abs = 1:3)\n    a(abs) = abs(-5)\n  end do\nend program\n",
        ),
        (
            "forall_idx_abs",
            "program p\n  implicit none\n  integer :: a(3), abs\n  forall (abs = 1:3) a(abs) = abs(-5)\nend program\n",
        ),
        (
            "implied_do_idx_abs",
            "program p\n  implicit none\n  integer :: a(3), abs\n  a = [(abs(-5), abs = 1, 3)]\nend program\n",
        ),
        // Bug 8b: shadowed EXTERNAL :: null cannot be used as NULL() pointer initializer.
        (
            "ext_null_ptr_init_mod",
            "module m\n  external :: null\n  integer, pointer :: p => null()\nend module\n",
        ),
        (
            "ext_null_ptr_init_comp",
            "module m\n  external :: null\n  type :: t\n    integer, pointer :: p => null()\n  end type\nend module\n",
        ),
        (
            "ext_null_ptr_init_block",
            "program p\n  external :: null\n  block\n    integer, pointer :: q => null()\n  end block\nend program\n",
        ),
        // Bug 9a & 9b: shadow_mod_attr! and module COMMON split-borrow shadowing.
        (
            "mod_save_shadows_use_intr",
            "module m1\n  intrinsic :: kind\nend module\nmodule m2\n  use m1, only: k => kind\n  save :: k\n  integer, parameter :: n = k(1_8)\nend module\n",
        ),
        (
            "mod_save_shadows_use_type",
            "module m1\n  type :: t\n    integer :: x\n  end type\nend module\nmodule m2\n  use m1\n  save :: t\n  type(t) :: y\nend module\n",
        ),
        (
            "mod_save_blocks_intr",
            "module m\n  save :: abs\n  integer, parameter :: k = abs(-3)\nend module\n",
        ),
        (
            "mod_common_uses_mod_var_abs",
            "module m1\n  integer :: abs = 5\nend module\nmodule m2\n  use m1\n  integer :: a\n  common /c/ a(abs(-3))\nend module\n",
        ),
        // S1: kind(my_null()) rejected identically to kind(null()).
        (
            "kind_of_renamed_null",
            "module m\n  intrinsic :: null\nend module\nprogram p\n  use m, only: my_null => null\n  integer, parameter :: k = kind(my_null())\nend program\n",
        ),
    ];
    for &(label, src) in bad_cases {
        let parsed =
            parse(src, SourceForm::Free).unwrap_or_else(|e| panic!("{label}: parse: {e:?}"));
        let res = analyze_units(
            &[SourceUnit {
                file_name: format!("{label}.f90"),
                external_only: false,
                file: parsed,
            }],
            SemaOptions::default(),
        );
        assert!(res.is_err(), "{label}: expected sema error, but succeeded");
    }

    let exec_src = r#"
module r40_m_kind_type
  implicit none
  type :: kind
    integer :: x
  end type
contains
  subroutine set_i8(a)
    intrinsic :: kind
    integer(kind=kind(1_8)), intent(out) :: a
    a = 123456789012_8
  end subroutine
end module

module r40_m_spec
  implicit none
contains
  integer function foo(x)
    integer, intent(in) :: x
    foo = x * 2
  end function
end module

module r40_m_gen
  implicit none
  interface foo
    module procedure foo_real
  end interface
contains
  real function foo_real(x)
    real, intent(in) :: x
    foo_real = x * 3.0
  end function
end module

module r40_m_rec_gen
  implicit none
  interface rec_f
    module procedure rec_f_real
  end interface
contains
  recursive integer function rec_f(n)
    integer, intent(in) :: n
    if (n <= 1) then
      rec_f = 1
    else
      rec_f = n * rec_f(n - 1)
    end if
  end function
  real function rec_f_real(x)
    real, intent(in) :: x
    rec_f_real = x * 2.0
  end function
end module

module r40_m_null_src
  intrinsic :: null
end module

module r40_m_null_init
  use r40_m_null_src, only: my_null => null
  implicit none
  integer, pointer :: mod_p => my_null()
  type :: pbox_t
    integer, pointer :: q => my_null()
  end type
end module

subroutine r40_sf_host_check(res)
  implicit none
  integer, intent(out) :: res
  integer :: hx, hy
  hx = 100
  hy = 7
  call inner()
  if (hx /= 100) stop 91
contains
  subroutine inner()
    integer :: sf, hx
    sf(hx) = hx + hy
    res = sf(5)
  end subroutine
end subroutine

program r40_all
  use r40_m_kind_type, only: set_i8
  use r40_m_spec
  use r40_m_gen
  use r40_m_rec_gen
  use r40_m_null_src, only: my_null => null
  use r40_m_null_init
  implicit none

  type :: cfg_t
    integer :: ik
    integer :: arr(2)
    character(len=5) :: s
  end type
  type(cfg_t), parameter :: cfg = cfg_t(8, [10, 20], 'hello')
  type(cfg_t), parameter :: cfgs(2) = [cfg_t(4, [1, 2], 'abcde'), cfg_t(8, [3, 4], 'fghij')]
  integer, parameter :: m_ik = cfg%ik
  integer, parameter :: m_e2 = cfg%arr(2)
  integer, parameter :: m_iks(2) = cfgs%ik
  character(len=5), parameter :: ps = 'hello'
  character(len=2), parameter :: t1 = ps(2:3)
  character(len=2), parameter :: t2 = 'hello'(2:3)
  character(len=2), parameter :: t3 = cfg%s(2:3)
  character(len=0), parameter :: t_empty = ps(4:2)

  integer(kind=cfg%ik) :: x8
  integer(8) :: v8
  integer :: f, g, h, x, y, i, a(3), b(3), c(3), blk_res, host_sf_res
  character(len=5) :: cs
  character(len=3) :: cf
  type(pbox_t) :: pb

  f(x) = x + i
  g(x) = x * 2
  h(x) = g(x) + y
  cf(cs) = cs(1:2) // '!'

  ! Bug 1a: INTRINSIC :: kind shadows module TYPE :: kind in both signature and body.
  call set_i8(v8)
  if (v8 /= 123456789012_8) stop 1

  ! Bug 3: constant derived member, constant array member index, constant substrings.
  if (kind(x8) /= 8 .or. m_ik /= 8 .or. m_e2 /= 20) stop 2
  if (any(m_iks /= [4, 8])) stop 3
  if (t1 /= 'el' .or. t2 /= 'el' .or. t3 /= 'el' .or. len(t_empty) /= 0) stop 4
  x8 = 987654321098_8
  if (x8 /= 987654321098_8) stop 5

  ! Bug 4: statement functions lexically bound (no dynamic capture in implied-DO, FORALL, DO CONCURRENT, BLOCK).
  i = 100
  a = [(f(i), i = 1, 3)]
  if (any(a /= [101, 102, 103])) stop 6
  forall (i = 1:3) b(i) = f(i)
  if (any(b /= [101, 102, 103])) stop 7
  do concurrent (integer :: i = 1:3)
    c(i) = f(i)
  end do
  if (any(c /= [101, 102, 103])) stop 8
  y = 100
  block
    character(len=4) :: y
    integer :: g
    y = 'abcd'
    g = 999
    blk_res = h(5)
    if (y /= 'abcd' .or. g /= 999) stop 9
  end block
  if (blk_res /= 110) stop 10
  if (cf('hello') /= 'he!') stop 11
  call r40_sf_host_check(host_sf_res)
  if (host_sf_res /= 12) stop 12

  ! Bug 6: specific + generic function coexistence & recursive generic function.
  if (foo(5) /= 10 .or. abs(foo(2.5) - 7.5) > 1.0e-5) stop 13
  if (rec_f(5) /= 120 .or. abs(rec_f(2.5) - 5.0) > 1.0e-5) stop 14

  ! Bug 8a: USE-renamed my_null() in module, derived component, and BLOCK pointer initializers.
  if (associated(mod_p) .or. associated(pb%q)) stop 15
  block
    integer, pointer :: bp => my_null()
    if (associated(bp)) stop 16
  end block

  stop 400
end program r40_all
"#;
    assert_eq!(run_all(exec_src), 400);
}
