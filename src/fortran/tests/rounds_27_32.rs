//! Adversarial regression tests (Rounds 27-32) for the Fortran 90/77 frontend.

use super::*;
use alloc::string::String;

#[test]
fn adversarial_round27_sema_modfile_and_irgen() {
    let invalid_cases = [
        // P2-2: BIND(C) on internal subprogram, local/block TypeDecl, multi-entity NAME=.
        "program p\n  call inner()\ncontains\n  subroutine inner() bind(c)\n  end subroutine\nend program\n",
        "program p\n  integer, bind(c, name='bad label!') :: x\nend program\n",
        "program p\n  block\n    integer, bind(c) :: x\n  end block\nend program\n",
        "module m\n  use iso_c_binding\n  integer(c_int), bind(c, name='dup') :: a, b\nend module\n",
        "module m\n  procedure(), pointer, bind(c, name='dup') :: f, g\nend module\n",
        // P2-3: forbidden inline attrs on BLOCK TypeDecl.
        "program p\n  block\n    integer, intent(in) :: a\n  end block\nend program\n",
        "program p\n  block\n    integer, optional :: b\n  end block\nend program\n",
        "program p\n  block\n    integer, value :: c\n  end block\nend program\n",
        // P2-4: MODULE EXTERNAL attr conflicts and EXTERNAL+POINTER on dummy/result.
        "module m\n  integer, external, dimension(3) :: f\nend module\n",
        "module m\n  integer, external, allocatable :: f\nend module\n",
        "module m\n  integer, external, pointer :: f\nend module\n",
        "module m\n  integer, dimension(4) :: f\n  external :: f\nend module\n",
        "subroutine s(f)\n  external :: f\n  pointer :: f\nend subroutine\n",
        "function g() result(r)\n  external :: r\n  pointer :: r\nend function\n",
        // P2-5: statement function called with wrong arity.
        "program p\n  integer :: f, x\n  f(x) = x + 1\n  print *, f(1, 2)\nend program\n",
        // P2-7: DIGITS/MINEXPONENT/MAXEXPONENT on COMPLEX and inquiry arity/keywords.
        "program p\n  integer, parameter :: d = digits((1.0, 2.0))\nend program\n",
        "program p\n  integer, parameter :: d = minexponent((1.0, 2.0))\nend program\n",
        "program p\n  integer, parameter :: d = maxexponent((1.0, 2.0))\nend program\n",
        "program p\n  integer, parameter :: h = huge(1, 2)\nend program\n",
        "program p\n  integer, parameter :: h = huge(bogus=1)\nend program\n",
        "program p\n  print *, selected_int_kind(9, 1)\nend program\n",
        "program p\n  print *, selected_real_kind(bogus=9)\nend program\n",
        "program p\n  print *, ieee_support_nan(1, 2)\nend program\n",
        "program p\n  print *, ieee_support_nan('bad')\nend program\n",
        // P2-8: WRITE/READ/PRINT UNIT, REC, FMT, and vector-subscripted internal file.
        "program p\n  write(unit=.true., *) 1\nend program\n",
        "program p\n  write(unit=1.5, *) 1\nend program\n",
        "program p\n  integer :: a(2) = [1, 2]\n  write(unit=a, *) 1\nend program\n",
        "program p\n  write(10, rec='abc') 1\nend program\n",
        "program p\n  print 1.5, 42\nend program\n",
        "program p\n  write(*, .true.) 42\nend program\n",
        "program p\n  character(len=8) :: c(3)\n  integer :: idx(2) = [3, 1]\n  write(c(idx), *) 42\nend program\n",
        "program p\n  character(len=8) :: c(3) = '1'\n  integer :: idx(2) = [3, 1], x\n  read(c(idx), *) x\nend program\n",
        // P2-9: EntityInit::DataVals validation in MODULE, procedure, and BLOCK.
        "program p\n  integer :: n = 3\n  integer :: a / n /\nend program\n",
        "program p\n  integer :: b / 'hello' /\nend program\n",
        "program p\n  integer :: c / 1, 2, 3 /\nend program\n",
        "program p\n  integer :: a(3) / 1, 2 /\nend program\n",
        "module m\n  integer :: a / 'bad' /\nend module\n",
        "program p\n  block\n    integer :: c / 1, 2 /\n  end block\nend program\n",
        // P2-10: intrinsic arg presence and type checks.
        "program p\n  print *, sqrt(4)\nend program\n",
        "program p\n  print *, sin(1)\nend program\n",
        "program p\n  print *, mod('a', 'b')\nend program\n",
        "program p\n  print *, adjustl(42)\nend program\n",
        "program p\n  print *, conjg(1.0)\nend program\n",
        "program p\n  print *, cmplx((1.0, 2.0), 3.0)\nend program\n",
        "program p\n  complex, parameter :: z = cmplx((1.0, 2.0), 3.0)\nend program\n",
        "program p\n  print *, sin()\nend program\n",
        "program p\n  print *, mod(5)\nend program\n",
        "program p\n  print *, len()\nend program\n",
        "program p\n  print *, iand()\nend program\n",
        "program p\n  print *, atan2(1.0)\nend program\n",
        // P2-11: const_eval 0**(-1), const array index kw, RESHAPE PAD/SHAPE/ORDER.
        "program p\n  integer, parameter :: x = 0 ** (-1)\nend program\n",
        "program p\n  integer, parameter :: a(2) = [10, 20], x = a(bogus=1)\nend program\n",
        "program p\n  integer, parameter :: r(2, 2) = reshape([1, 2], [2, 2], pad=9)\nend program\n",
        "program p\n  integer, parameter :: r(2) = reshape([1, 2], [2], pad=['bad'])\nend program\n",
        "program p\n  integer, parameter :: s(1, 1) = reshape([2], [1, 1])\n  integer, parameter :: r(2) = reshape([1, 2], s)\nend program\n",
        // P2-12: assumed-size arrays in forbidden whole-array/shape/size/ubound contexts.
        "subroutine s(a)\n  integer :: a(*)\n  print *, shape(a)\nend subroutine\n",
        "subroutine s(a)\n  integer :: a(*)\n  print *, size(a)\nend subroutine\n",
        "subroutine s(a)\n  integer :: a(3, *)\n  print *, size(a, 2)\nend subroutine\n",
        "subroutine s(a)\n  integer :: a(*)\n  print *, ubound(a)\nend subroutine\n",
        "subroutine s(a)\n  integer :: a(3, *)\n  print *, ubound(a, 2)\nend subroutine\n",
        "subroutine s(a)\n  integer :: a(*)\n  print *, sum(a)\nend subroutine\n",
        "subroutine s(a)\n  integer :: a(*)\n  a = 1\nend subroutine\n",
        "subroutine s(a)\n  integer :: a(*)\n  print *, a\nend subroutine\n",
        "subroutine s(a)\n  integer :: a(*)\n  print *, a(1:)\nend subroutine\n",
        "module m\ncontains\n  subroutine take_as(x)\n    integer :: x(:)\n  end subroutine\n  subroutine s(a)\n    integer :: a(*)\n    call take_as(a)\n  end subroutine\nend module\n",
        // P2-13: subscripts on scalar variables in DATA and EQUIVALENCE.
        "program p\n  integer :: a\n  data a(1, 2) / 5 /\nend program\n",
        "program p\n  integer :: a, b\n  equivalence (a(99), b)\nend program\n",
        // P2-14a & 14b: INTENT/OPTIONAL/VALUE on non-dummies; (p) in defined operator.
        "module m\n  integer, intent(in) :: x\nend module\n",
        "module m\n  integer :: y\n  optional :: y\nend module\n",
        "module m\n  integer, value :: z\nend module\n",
        "program p\n  integer, intent(in) :: x\nend program\n",
        "function f() result(r)\n  integer, optional :: r\n  r = 1\nend function\n",
        "module m\n  type :: box\n    integer :: v\n  end type\n  interface operator(.peek.)\n    module procedure peek_p\n  end interface\ncontains\n  integer function peek_p(p)\n    type(box), pointer, intent(in) :: p\n    peek_p = p%v\n  end function\nend module\nprogram p\n  use m\n  type(box), target :: b = box(5)\n  type(box), pointer :: bp\n  bp => b\n  print *, .peek. (bp)\nend program\n",
    ];
    for (idx, src) in invalid_cases.iter().enumerate() {
        assert!(
            compile_source(src).is_err(),
            "round 27 invalid case #{idx} unexpectedly compiled:\n{src}"
        );
    }

    // P2-6: crafted .mod validation rejections.
    let bad_mods = [
        // Duplicate dummy param names.
        "!BADC_F90_MOD v1\nMODULE m_dup\nIMPLICIT NONE\nPROC f f __m_dup_MOD_f F 0 0 1 0 0 r I4\nPARAM x 0 0 0 0 0 - I4\nPARAM x 0 0 0 0 0 - I4\nENDPROC\n",
        // Function RESULT collides with dummy param.
        "!BADC_F90_MOD v1\nMODULE m_res\nIMPLICIT NONE\nPROC f f __m_res_MOD_f F 0 0 1 0 0 x I4\nPARAM x 0 0 0 0 0 - I4\nENDPROC\n",
        // Unknown param_char_lens key.
        "!BADC_F90_MOD v1\nMODULE m_cl\nIMPLICIT NONE\nPROC f f __m_cl_MOD_f S 0 0 1 0 0 - V\nPARAM x 0 0 0 0 0 - I4\nPCHAR ghost C 5\nENDPROC\n",
        // Non-allocatable non-pointer dummy with ArrayKind::Deferred.
        "!BADC_F90_MOD v1\nMODULE m_def\nIMPLICIT NONE\nPROC f f __m_def_MOD_f S 0 0 1 0 0 - V\nPARAM x 0 0 0 0 0 - I4 D(:)\nENDPROC\n",
        // ArrayKind::Deferred with explicit lower bound.
        "!BADC_F90_MOD v1\nMODULE m_lb\nIMPLICIT NONE\nVAR v __m_lb_MOD_v 1 0 I4 D(:2)\n",
        // ConstVal::Array of Character(Const(4)) with 2-byte Char element.
        "!BADC_F90_MOD v1\nMODULE m_ch\nIMPLICIT NONE\nCONST c A C4 1 1:1 1 C 2 4142\n",
    ];
    for (idx, text) in bad_mods.iter().enumerate() {
        assert!(
            modfile::deserialize_mod(text).is_none(),
            "round 27 crafted .mod #{idx} should be rejected"
        );
    }

    // Runtime execution verifying P3-1..P3-6 and P2-1/P2-3/P2-10/P2-11/P2-12/P2-14c.
    let exec_src = r#"
module r27_u1
  implicit none
  integer, parameter :: shared_x = 10
end module r27_u1

module r27_u2
  implicit none
  integer :: shared_x = 20
end module r27_u2

module r27_mod
  implicit none

  type :: r27_box
    integer, allocatable :: v(:)
  end type r27_box

  type :: r27_cell
    integer :: flag = -1
    integer :: val = 0
  end type r27_cell

  interface assignment(=)
    module procedure assign_cell_char, assign_cell_int
  end interface assignment(=)

contains
  pure subroutine assign_cell_char(lhs, rhs)
    type(r27_cell), intent(out) :: lhs
    character(len=*), optional, intent(in) :: rhs
    if (present(rhs)) then
      lhs%flag = 1
      lhs%val = len(rhs)
    else
      lhs%flag = 0
      lhs%val = -5
    end if
  end subroutine assign_cell_char

  pure subroutine assign_cell_int(lhs, rhs)
    type(r27_cell), intent(out) :: lhs
    integer, optional, intent(in) :: rhs
    if (present(rhs)) then
      lhs%flag = 2
      lhs%val = rhs
    else
      lhs%flag = 0
      lhs%val = -9
    end if
  end subroutine assign_cell_int

  ! P3-1: unspecified-INTENT readers and parenthesized (a) actual.
  subroutine inner_unspec(x, s)
    integer :: x(3)
    integer, intent(out) :: s
    s = sum(x)
  end subroutine inner_unspec

  subroutine outer_ro_unspec(a, s)
    integer, intent(in) :: a(:)
    integer, intent(out) :: s
    call inner_unspec(a, s)
  end subroutine outer_ro_unspec

  subroutine add_to_unspec(dst, src)
    integer :: dst(3), src(3)
    dst = dst + src
  end subroutine add_to_unspec

  subroutine inner_box_unspec(b, s)
    type(r27_box) :: b(2)
    integer, intent(out) :: s
    s = sum(b(1)%v) + sum(b(2)%v)
  end subroutine inner_box_unspec

  subroutine outer_box_unspec(b, s)
    type(r27_box), intent(in) :: b(:)
    integer, intent(out) :: s
    call inner_box_unspec(b, s)
  end subroutine outer_box_unspec

  ! P3-3a/b/c: ALLOCATABLE-returning functions (deferred char, const char, scalar, complex, derived, array).
  pure function make_def_char(k) result(r)
    integer, intent(in) :: k
    character(len=:), allocatable :: r
    if (k > 0) r = 'hi!'
  end function make_def_char

  pure function make_c5(ok) result(r)
    logical, intent(in) :: ok
    character(len=5), allocatable :: r
    if (ok) r = 'hello'
  end function make_c5

  pure function make_int(ok, v) result(r)
    logical, intent(in) :: ok
    integer, intent(in) :: v
    integer, allocatable :: r
    if (ok) r = v
  end function make_int

  function make_cmplx8(ok) result(r)
    logical, intent(in) :: ok
    complex(8), allocatable :: r
    if (ok) r = (3.0_8, 4.0_8)
  end function make_cmplx8

  function make_box_alloc(ok) result(r)
    logical, intent(in) :: ok
    type(r27_box), allocatable :: r
    if (ok) then
      allocate(r)
      allocate(r%v(2))
      r%v = [7, 8]
    end if
  end function make_box_alloc

  function make_alloc_arr(ok) result(r)
    logical, intent(in) :: ok
    integer, allocatable :: r(:)
    if (ok) r = [10, 20, 30]
  end function make_alloc_arr

  elemental subroutine set_opt_char(y, s)
    integer, intent(out) :: y
    character(len=*), intent(in), optional :: s
    if (present(s)) then
      y = 10 + len(s)
    else
      y = -1
    end if
  end subroutine set_opt_char

  elemental integer function get_opt_char(x, s)
    integer, intent(in) :: x
    character(len=*), intent(in), optional :: s
    if (present(s)) then
      get_opt_char = x + len(s)
    else
      get_opt_char = -x
    end if
  end function get_opt_char

  elemental integer function add_opt_int(opt_a, b)
    integer, intent(in), optional :: opt_a
    integer, intent(in) :: b
    if (present(opt_a)) then
      add_opt_int = opt_a + b
    else
      add_opt_int = -b
    end if
  end function add_opt_int

  integer function check_opt_c5(s)
    character(len=*), intent(in), optional :: s
    if (present(s)) then
      check_opt_c5 = len(s) * 10 + ichar(s(1:1))
    else
      check_opt_c5 = -2
    end if
  end function check_opt_c5

  integer function check_opt_int(x)
    integer, intent(in), optional :: x
    if (present(x)) then
      check_opt_int = x
    else
      check_opt_int = -3
    end if
  end function check_opt_int

  integer function check_alloc_in_int(x)
    integer, allocatable, intent(in) :: x
    if (allocated(x)) then
      check_alloc_in_int = x + 1
    else
      check_alloc_in_int = -4
    end if
  end function check_alloc_in_int

  integer function check_opt_cmplx8(z)
    complex(8), intent(in), optional :: z
    if (present(z)) then
      check_opt_cmplx8 = int(real(z)) * 10 + int(aimag(z))
    else
      check_opt_cmplx8 = -5
    end if
  end function check_opt_cmplx8

  integer function check_opt_box(b)
    type(r27_box), intent(in), optional :: b
    if (present(b)) then
      check_opt_box = sum(b%v)
    else
      check_opt_box = -6
    end if
  end function check_opt_box

  integer function check_opt_arr_as(a)
    integer, intent(in), optional :: a(:)
    if (present(a)) then
      check_opt_arr_as = sum(a)
    else
      check_opt_arr_as = -7
    end if
  end function check_opt_arr_as

  integer function check_opt_arr_exp(a)
    integer, intent(in), optional :: a(3)
    if (present(a)) then
      check_opt_arr_exp = sum(a)
    else
      check_opt_arr_exp = -8
    end if
  end function check_opt_arr_exp

  ! P3-4: TRANSFER zero-length dynamic character mold.
  integer function transfer_zero_dyn(n)
    integer, intent(in) :: n
    character(len=n) :: mold(1)
    transfer_zero_dyn = size(transfer(123, mold))
  end function transfer_zero_dyn

  ! P2-12: valid assumed-size operations (LBOUND, SIZE/UBOUND for dim < rank, explicit section).
  integer function check_assumed_size_valid(a)
    integer, intent(in) :: a(3, *)
    check_assumed_size_valid = lbound(a, 1) + size(a, 1) + ubound(a, 1) + sum(a(1:3, 1:2))
  end function check_assumed_size_valid
end module r27_mod

program r27_all
  use r27_u1
  use r27_u2
  use r27_mod
  implicit none

  ! P2-11: specific F77 intrinsic const-eval kinds and f64 precision.
  integer, parameter :: k_dsqrt = kind(dsqrt(2.0)), k_dabs = kind(dabs(-1.5))
  integer, parameter :: k_dconjg = kind(dconjg((1.0, 2.0))), k_alog = kind(alog(2.0_8))
  integer, parameter :: k_datan2 = kind(datan2(1.0, 2.0)), k_dmod = kind(dmod(5.0, 2.0))
  integer, parameter :: k_dsign = kind(dsign(1.0, -2.0))
  real(8), parameter :: p_sq2 = dsqrt(2.0_8)
  integer, parameter :: ro_c(3) = [10, 20, 30]

  integer, allocatable, target :: a_t(:), b_arr(:)
  integer, allocatable :: v_alloc
  integer, pointer :: pa(:) => null()
  character(len=:), allocatable, target :: s_t
  character(len=:), pointer :: ps => null()
  type(r27_box), target :: boxes(2)
  type(r27_box), allocatable, target :: bx_a(:)
  type(r27_box), pointer :: pbx(:) => null()
  integer, pointer :: pv(:) => null()
  type(r27_cell) :: cells(2)
  integer :: out2(2), a2(2), s, i, u, ios, rv, mat(3, 2), err_hit
  logical :: mask2(2)
  logical(1) :: l1_mask(2)
  character(len=0) :: mold0(1)
  character(len=16) :: st_v, pos_v, act_v, line_buf
  character(len=64) :: tmp_path
  procedure() :: fp_late => null()
  pointer :: fp_late

  ! 1. P2-1: multi-USE variable overrides earlier PARAMETER of same name.
  if (shared_x /= 20) stop 1
  shared_x = 35
  if (shared_x /= 35) stop 2

  ! 2. P2-11: specific F77 intrinsic const-eval kinds and f64 precision.
  if (k_dsqrt /= 8 .or. k_dabs /= 8 .or. k_dconjg /= 8 .or. k_alog /= 4) stop 3
  if (k_datan2 /= 8 .or. k_dmod /= 8 .or. k_dsign /= 8) stop 4
  if (abs(p_sq2 * p_sq2 - 2.0_8) > 1.0e-14_8) stop 5

  ! 3. P2-10: ALL/ANY preserve logical kind; IAND promotes mixed integer kinds.
  l1_mask = [.true._1, .true._1]
  if (kind(all(l1_mask)) /= 1 .or. kind(any(l1_mask)) /= 1) stop 6
  if (kind(iand(1_4, 3_8)) /= 8 .or. iand(5_4, 3_8) /= 1_8) stop 7

  ! 4. P2-12 & P2-14c & P2-3: valid assumed-size, late POINTER on PROCEDURE, BLOCK PROCEDURE+SAVE.
  mat = reshape([1, 2, 3, 4, 5, 6], [3, 2])
  if (check_assumed_size_valid(mat) /= 1 + 3 + 3 + 21) stop 8
  if (associated(fp_late)) stop 9
  block
    save
    procedure(real) :: ext_r
    procedure(real), pointer :: fp_blk
    save :: fp_blk
  end block

  ! 5. P3-1: .rodata PARAMETER -> INTENT(IN) assumed-shape -> unspecified-INTENT explicit-shape,
  !    parenthesized (a) actual, and TARGET derived array via unspecified-INTENT.
  call outer_ro_unspec(ro_c, s)
  if (s /= 60) stop 10
  b_arr = [1, 2, 3]
  call add_to_unspec(b_arr, (b_arr))
  if (any(b_arr /= [2, 4, 6])) stop 11
  allocate(boxes(1)%v(2), boxes(2)%v(2))
  boxes(1)%v = [3, 4]
  boxes(2)%v = [5, 6]
  pv => boxes(1)%v
  call outer_box_unspec(boxes, s)
  if (s /= 18 .or. .not. associated(pv, boxes(1)%v)) stop 12
  pv(1) = 44
  if (boxes(1)%v(1) /= 44) stop 13

  ! 6. P3-2: same-shape ALLOCATABLE, TARGET array & same-length deferred-char preserve pointers.
  a_t = [1, 2, 3]
  pa => a_t
  a_t = [10, 20, 30]
  if (.not. associated(pa, a_t) .or. any(pa /= [10, 20, 30])) stop 14
  a_t = a_t(3:1:-1)
  if (.not. associated(pa, a_t) .or. any(pa /= [30, 20, 10])) stop 15
  s_t = 'abc'
  ps => s_t
  s_t = 'xyz'
  if (.not. associated(ps, s_t) .or. ps /= 'xyz') stop 16
  s_t = s_t(2:3) // '!'
  if (.not. associated(ps, s_t) .or. ps /= 'yz!') stop 17
  allocate(bx_a(2))
  bx_a(1)%v = [1, 2]
  bx_a(2)%v = [3, 4]
  pbx => bx_a
  bx_a = [boxes(1), boxes(2)]
  if (.not. associated(pbx, bx_a) .or. pbx(1)%v(1) /= 44 .or. pbx(2)%v(2) /= 6) stop 18

  ! 7. P3-3a: unallocated deferred-char return through elemental, WHERE lazy, FORALL defined assign.
  a2 = [5, 9]
  mask2 = [.true., .false.]
  out2 = 0
  call set_opt_char(out2, make_def_char(0))
  if (any(out2 /= [-1, -1])) stop 19
  call set_opt_char(out2, make_def_char(1))
  if (any(out2 /= [13, 13])) stop 20
  out2 = 77
  where (mask2) out2 = get_opt_char(a2, make_def_char(0)) + 0
  if (out2(1) /= -5 .or. out2(2) /= 77) stop 21
  where (mask2) out2 = get_opt_char(a2, make_def_char(1)) + 0
  if (out2(1) /= 8 .or. out2(2) /= 77) stop 22
  forall (i = 0:1)
    cells(i + 1) = make_def_char(i)
  end forall
  if (cells(1)%flag /= 0 .or. cells(1)%val /= -5) stop 23
  if (cells(2)%flag /= 1 .or. cells(2)%val /= 3) stop 24

  ! 8. P3-3b: unallocated/allocated array ALLOCATABLE return to OPTIONAL & elemental.
  if (check_opt_arr_as(make_alloc_arr(.false.)) /= -7) stop 25
  if (check_opt_arr_as(make_alloc_arr(.true.)) /= 60) stop 26
  if (check_opt_arr_exp(make_alloc_arr(.false.)) /= -8) stop 27
  if (check_opt_arr_exp(make_alloc_arr(.true.)) /= 60) stop 28
  b_arr = add_opt_int(make_alloc_arr(.false.), [1, 2, 3])
  if (size(b_arr) /= 3 .or. any(b_arr /= [-1, -2, -3])) stop 29
  b_arr = add_opt_int(make_alloc_arr(.true.), [1, 2, 3])
  if (size(b_arr) /= 3 .or. any(b_arr /= [11, 22, 33])) stop 30

  ! 9. P3-3c: unallocated/allocated scalar ALLOCATABLE returns (char(5), int, complex(8), derived).
  if (check_opt_c5(make_c5(.false.)) /= -2) stop 31
  if (check_opt_c5(make_c5(.true.)) /= 50 + ichar('h')) stop 32
  if (make_c5(.true.) /= 'hello') stop 33
  if (check_opt_int(make_int(.false., 42)) /= -3) stop 34
  if (check_opt_int(make_int(.true., 42)) /= 42) stop 35
  if (check_alloc_in_int(v_alloc) /= -4) stop 36
  v_alloc = make_int(.true., 42)
  if (check_alloc_in_int(v_alloc) /= 43) stop 37
  if (make_int(.true., 19) + 1 /= 20) stop 38
  forall (i = 0:1)
    cells(i + 1) = make_int(i > 0, 55)
  end forall
  if (cells(1)%flag /= 0 .or. cells(1)%val /= -9) stop 39
  if (cells(2)%flag /= 2 .or. cells(2)%val /= 55) stop 40
  if (check_opt_cmplx8(make_cmplx8(.false.)) /= -5) stop 41
  if (check_opt_cmplx8(make_cmplx8(.true.)) /= 34) stop 42
  if (check_opt_box(make_box_alloc(.false.)) /= -6) stop 43
  if (check_opt_box(make_box_alloc(.true.)) /= 15) stop 44

  ! 10. P3-4: TRANSFER zero-length character mold with omitted SIZE.
  if (size(transfer(123, mold0)) /= 0) stop 45
  if (transfer_zero_dyn(0) /= 0) stop 46

  ! 11. P3-5: OPEN with runtime STATUS, ACTION, POSITION variables.
  tmp_path = '/tmp/badc_r27_runtime_open.txt'
  st_v = 'REPLACE'
  open(newunit=u, file=tmp_path, status=st_v, iostat=ios)
  if (ios /= 0) stop 47
  close(u, status='DELETE')
  st_v = 'OLD'
  open(newunit=u, file=tmp_path, status=st_v, iostat=ios)
  if (ios == 0) stop 48
  st_v = 'NEW'
  open(newunit=u, file=tmp_path, status=st_v, iostat=ios)
  if (ios /= 0) stop 49
  write(u, '(A)') 'first'
  close(u)
  st_v = 'NEW'
  open(newunit=u, file=tmp_path, status=st_v, iostat=ios)
  if (ios == 0) stop 50
  st_v = 'OLD'
  pos_v = 'APPEND'
  open(newunit=u, file=tmp_path, status=st_v, position=pos_v, iostat=ios)
  if (ios /= 0) stop 51
  write(u, '(A)') 'second'
  close(u)
  st_v = 'OLD'
  act_v = 'READ'
  open(newunit=u, file=tmp_path, status=st_v, action=act_v, iostat=ios)
  if (ios /= 0) stop 52
  read(u, '(A)') line_buf
  if (trim(line_buf) /= 'first') stop 53
  read(u, '(A)') line_buf
  if (trim(line_buf) /= 'second') stop 54
  close(u, status='DELETE')
  st_v = 'BOGUS'
  open(newunit=u, file=tmp_path, status=st_v, iostat=ios)
  if (ios == 0) stop 55

  ! 12. P3-6: READ ERR=label for unformatted unopened unit, formatted unopened unit, and parse error.
  err_hit = 0
  read(87, err=901) rv
  stop 56
901 err_hit = err_hit + 1
  read(87, *, err=902) rv
  stop 57
902 err_hit = err_hit + 1
  line_buf = 'not_an_int'
  read(line_buf, *, iostat=ios, err=903) rv
  stop 58
903 err_hit = err_hit + 1
  if (err_hit /= 3 .or. ios <= 0) stop 59

  stop 277
end program r27_all
"#;
    assert_eq!(run_all(exec_src), 277);
}

#[test]
fn adversarial_round28_sema_modfile_and_irgen() {
    let invalid_cases: &[(&str, &str)] = &[
        // P2-2: array-of-derived component preserves ArrayKind::AssumedSize.
        (
            "p2_2_member_assumed_size_shape",
            r#"
subroutine s(pts)
  type :: pt
    integer :: x
  end type
  type(pt) :: pts(*)
  print *, shape(pts%x)
end subroutine
"#,
        ),
        (
            "p2_2_member_assumed_size_assign",
            r#"
subroutine s(pts)
  type :: pt
    integer :: x
  end type
  type(pt) :: pts(*)
  pts%x = 0
end subroutine
"#,
        ),
        // P2-3: assumed-size missed sites (pointer target, ALLOCATE SOURCE/MOLD, intrinsic sub, StructCtor, const_eval).
        (
            "p2_3_ptr_target_assumed_size",
            r#"
subroutine s(a)
  integer, target :: a(3, *)
  integer, pointer :: p(:, :)
  p => a
end subroutine
"#,
        ),
        (
            "p2_3_associated_assumed_size",
            r#"
subroutine s(a)
  integer, target :: a(3, *)
  integer, pointer :: p(:, :)
  logical :: ok
  ok = associated(p, a)
end subroutine
"#,
        ),
        (
            "p2_3_allocate_source_assumed_size",
            r#"
subroutine s(a)
  integer :: a(3, *)
  integer, allocatable :: b(:, :)
  allocate(b, source=a)
end subroutine
"#,
        ),
        (
            "p2_3_allocate_mold_assumed_size",
            r#"
subroutine s(a)
  integer :: a(3, *)
  integer, allocatable :: b(:, :)
  allocate(b, mold=a)
end subroutine
"#,
        ),
        (
            "p2_3_intrinsic_sub_assumed_size",
            r#"
subroutine s(r)
  real :: r(*)
  call random_number(r)
end subroutine
"#,
        ),
        (
            "p2_3_struct_ctor_assumed_size",
            r#"
subroutine s(a)
  type :: t
    integer :: v(3)
  end type
  integer :: a(3, *)
  type(t) :: x
  x = t(a(1, :))
end subroutine
"#,
        ),
        (
            "p2_3_const_eval_assumed_size_section",
            r#"
subroutine s(a)
  integer :: a(3, *)
  integer, parameter :: n = size(a(1:2, :), 1)
end subroutine
"#,
        ),
        (
            "p2_3_const_eval_assumed_size_1d_slice",
            r#"
subroutine s(a)
  integer :: a(*)
  integer, parameter :: n = size(a(:))
end subroutine
"#,
        ),
        // P2-5: coerce_data_vals_init rejects oversized padded character array without OOM.
        (
            "p2_5_char_datavals_oom_guard",
            r#"
module m_r28_oom
  character(len=1000000) :: a(50000) /50000*'x'/
end module
"#,
        ),
        // P2-6: const_eval arg validation, types, F77 specific signatures, scalar PARAMETER collision.
        (
            "p2_6_len_bogus_kw",
            "program p\ninteger, parameter :: a = len('abc', bogus=1)\nend program",
        ),
        (
            "p2_6_size_bogus_kw",
            "program p\ninteger, parameter :: a = size([1, 2], bogus=9)\nend program",
        ),
        (
            "p2_6_iand_extra_arg",
            "program p\ninteger, parameter :: a = iand(1, 2, 3)\nend program",
        ),
        (
            "p2_6_merge_extra_arg",
            "program p\ninteger, parameter :: a = merge(1, 2, .true., 99)\nend program",
        ),
        (
            "p2_6_char_bad_kind",
            "program p\ncharacter, parameter :: c = char(65, kind=99)\nend program",
        ),
        (
            "p2_6_selected_real_kind_empty",
            "program p\ninteger, parameter :: k = selected_real_kind()\nend program",
        ),
        (
            "p2_6_nint_int_arg",
            "program p\ninteger, parameter :: n = nint(5)\nend program",
        ),
        (
            "p2_6_floor_int_arg",
            "program p\ninteger, parameter :: n = floor(5)\nend program",
        ),
        (
            "p2_6_ceiling_int_arg",
            "program p\ninteger, parameter :: n = ceiling(5)\nend program",
        ),
        (
            "p2_6_int_logical_arg",
            "program p\ninteger, parameter :: n = int(.true.)\nend program",
        ),
        (
            "p2_6_ifix_two_args",
            "program p\ninteger, parameter :: n = ifix(1.5, 8)\nend program",
        ),
        (
            "p2_6_ifix_int_arg",
            "program p\ninteger, parameter :: n = ifix(1)\nend program",
        ),
        (
            "p2_6_float_two_args",
            "program p\nreal, parameter :: r = float(1, 8)\nend program",
        ),
        (
            "p2_6_float_real_arg",
            "program p\nreal, parameter :: r = float(1.5)\nend program",
        ),
        (
            "p2_6_idnint_two_args",
            "program p\ninteger, parameter :: n = idnint(1.5_8, 8)\nend program",
        ),
        (
            "p2_6_scalar_param_intrinsic_collision",
            r#"
program p
  real, parameter :: abs = 42.0
  real, parameter :: x = abs(-1.0)
end program
"#,
        ),
        // P2-8: ALLOCATE deferred-length CHARACTER without type-spec, SOURCE=, or MOLD=.
        (
            "p2_8_alloc_def_char_scalar_bare",
            r#"
program p
  character(len=:), allocatable :: s
  allocate(s)
end program
"#,
        ),
        (
            "p2_8_alloc_def_char_array_bare",
            r#"
program p
  character(len=:), allocatable :: a(:)
  allocate(a(5))
end program
"#,
        ),
        // P2-9: PROCEDURE with VALUE attribute rejected in procedures & signatures.
        (
            "p2_9_proc_value_dummy",
            r#"
subroutine s(f)
  procedure(), value :: f
end subroutine
"#,
        ),
        (
            "p2_9_proc_value_local",
            r#"
program p
  procedure(), value :: f
end program
"#,
        ),
        // P2-10: BIND(C) on MODULE PARAMETER and invalid local/BLOCK EXTERNAL BIND(C).
        (
            "p2_10_mod_param_bind_c",
            r#"
module m_r28_pb
  integer, parameter, bind(c, name="k") :: k = 1
end module
"#,
        ),
        (
            "p2_10_local_ext_bad_bind_c_name",
            r#"
program p
  integer, external, bind(c, name="123!") :: f
end program
"#,
        ),
        (
            "p2_10_local_ext_multi_bind_c_name",
            r#"
program p
  integer, external, bind(c, name="f") :: f, g
end program
"#,
        ),
        (
            "p2_10_block_ext_multi_bind_c_name",
            r#"
program p
  block
    integer, external, bind(c, name="f") :: f, g
  end block
end program
"#,
        ),
        // P2-12: StructCtor missing required component (plain & non-defaulted pointer).
        (
            "p2_12_struct_ctor_missing_plain",
            r#"
program p
  type :: pt
    integer :: x, y
  end type
  type(pt) :: a
  a = pt(1)
end program
"#,
        ),
        (
            "p2_12_struct_ctor_missing_ptr",
            r#"
program p
  type :: pt
    integer :: x
    integer, pointer :: p
  end type
  type(pt) :: a
  a = pt(1)
end program
"#,
        ),
        // P2-13: Module PROCEDURE, POINTER + EXTERNAL conflict (both orders).
        (
            "p2_13_mod_proc_ptr_then_ext",
            r#"
module m_r28_pe1
  procedure(), pointer :: p
  external :: p
end module
"#,
        ),
        (
            "p2_13_mod_ext_then_proc_ptr",
            r#"
module m_r28_pe2
  external :: p
  procedure(), pointer :: p
end module
"#,
        ),
        // P2-14: Duplicate CONTAINS & CONTAINS colliding with local entity.
        (
            "p2_14_mod_dup_contains",
            r#"
module m_r28_dc
contains
  subroutine f()
  end subroutine
  subroutine f()
  end subroutine
end module
"#,
        ),
        (
            "p2_14_mod_contains_var_collision",
            r#"
module m_r28_cv
  integer :: x
contains
  subroutine x()
  end subroutine
end module
"#,
        ),
        (
            "p2_14_int_dup_contains",
            r#"
program p
contains
  subroutine f()
  end subroutine
  subroutine f()
  end subroutine
end program
"#,
        ),
        (
            "p2_14_int_contains_local_collision",
            r#"
program p
  integer :: f
  f = 1
contains
  subroutine f()
  end subroutine
end program
"#,
        ),
        (
            "p2_14_int_contains_dummy_collision",
            r#"
subroutine s(f)
  integer :: f
  f = 1
contains
  subroutine f()
  end subroutine
end subroutine
"#,
        ),
    ];

    for (name, src) in invalid_cases {
        assert!(
            compile_source(src).is_err(),
            "Round 28 invalid case `{name}` should have failed semantic analysis"
        );
    }

    let exec_src = r#"
module r28_c_exports
  use iso_c_binding
  implicit none
  integer, save :: c_sub_hits = 0
contains
  integer(c_int) function r28_c_add_impl(a, b) bind(c, name="r28_c_add")
    integer(c_int) :: a, b
    r28_c_add_impl = a + b + 10
  end function r28_c_add_impl

  subroutine r28_c_sub_impl(x) bind(c, name="r28_c_sub")
    integer(c_int) :: x
    c_sub_hits = c_sub_hits + x
  end subroutine r28_c_sub_impl
end module r28_c_exports

integer function r28_ext_f(x)
  implicit none
  integer, intent(in) :: x
  r28_ext_f = x * 3 + 1
end function r28_ext_f

integer function r28_ext_g(x)
  implicit none
  integer, intent(in) :: x
  r28_ext_g = x * 5 + 2
end function r28_ext_g

module r28_mod
  implicit none

  type :: r28_pt
    integer :: x, y
  end type r28_pt

  type :: r28_def_pt
    integer :: x = 77
    integer, allocatable :: v(:)
  end type r28_def_pt

  type :: r28_box_i
    integer, allocatable :: v
  end type r28_box_i

  type :: r28_box_c5
    character(len=5), allocatable :: s
  end type r28_box_c5

  type :: r28_box_def
    character(len=:), allocatable :: s
  end type r28_box_def

  type :: r28_box_d
    type(r28_def_pt), allocatable :: d
  end type r28_box_d

  type :: r28_cell
    integer :: v = -1
  end type r28_cell

  type :: r28_holder
    integer :: v = -1
  end type r28_holder

  type :: r28_aholder
    integer :: v = -1
  end type r28_aholder

  interface assignment(=)
    module procedure assign_cell_elem, assign_holder_arr, assign_aholder_alloc
  end interface assignment(=)

contains
  ! P2-1: LEN on assumed-size CHARACTER array.
  integer function char_assumed_len(s)
    character(len=*), intent(in) :: s(*)
    char_assumed_len = len(s)
  end function char_assumed_len

  ! P3-1: scalar ALLOCATABLE plain derived return (no allocatable components).
  function make_pt(ok) result(r)
    logical, intent(in) :: ok
    type(r28_pt), allocatable :: r
    if (ok) then
      allocate(r)
      r = r28_pt(10, 20)
    end if
  end function make_pt

  subroutine read_pt(p, out)
    type(r28_pt), intent(in) :: p
    integer, intent(out) :: out
    out = p%x + p%y
  end subroutine read_pt

  integer function check_opt_pt(p)
    type(r28_pt), optional, intent(in) :: p
    if (present(p)) then
      check_opt_pt = p%x * 100 + p%y
    else
      check_opt_pt = -11
    end if
  end function check_opt_pt

  ! P3-2 & P3-3: FORALL elemental & non-elemental defined assignments.
  elemental subroutine assign_cell_elem(lhs, rhs)
    type(r28_cell), intent(out) :: lhs
    integer, optional, intent(in) :: rhs
    if (present(rhs)) then
      lhs%v = rhs + 1
    else
      lhs%v = 99
    end if
  end subroutine assign_cell_elem

  pure subroutine assign_holder_arr(lhs, rhs)
    type(r28_holder), intent(out) :: lhs
    integer, optional, intent(in) :: rhs(:)
    if (present(rhs)) then
      lhs%v = sum(rhs)
    else
      lhs%v = 77
    end if
  end subroutine assign_holder_arr

  pure subroutine assign_aholder_alloc(lhs, rhs)
    type(r28_aholder), intent(out) :: lhs
    integer, pointer, intent(in) :: rhs(:)
    if (associated(rhs)) then
      lhs%v = 100
    else
      lhs%v = 55
    end if
  end subroutine assign_aholder_alloc

  ! P3-4 & P3-5: scalar ALLOCATABLE components & returns.
  function make_box_i(ok) result(b)
    logical, intent(in) :: ok
    type(r28_box_i) :: b
    if (ok) b%v = 42
  end function make_box_i

  function make_int_a(ok, val) result(r)
    logical, intent(in) :: ok
    integer, intent(in) :: val
    integer, allocatable :: r
    if (ok) r = val
  end function make_int_a

  function make_c5_a(ok) result(r)
    logical, intent(in) :: ok
    character(len=5), allocatable :: r
    if (ok) r = 'hello'
  end function make_c5_a

  function make_def_a(ok) result(r)
    logical, intent(in) :: ok
    character(len=:), allocatable :: r
    if (ok) r = 'world'
  end function make_def_a

  function make_def_pt_a(ok) result(r)
    logical, intent(in) :: ok
    type(r28_def_pt), allocatable :: r
    if (ok) then
      allocate(r)
      r%x = 88
      r%v = [4, 5]
    end if
  end function make_def_pt_a

  integer function check_opt_int(x)
    integer, optional, intent(in) :: x
    if (present(x)) then
      check_opt_int = x
    else
      check_opt_int = -7
    end if
  end function check_opt_int

  ! P3-7: TRANSPOSE non-aliasing copy into assumed-shape INTENT(INOUT).
  subroutine copy_mat(dst, src)
    integer, intent(inout) :: dst(:, :)
    integer, intent(in) :: src(:, :)
    integer :: i, j
    do j = 1, size(dst, 2)
      do i = 1, size(dst, 1)
        dst(i, j) = src(i, j)
      end do
    end do
  end subroutine copy_mat

  ! P3-9: INTENT(OUT) entry deallocation & default init.
  subroutine reset_alloc_arr(a, st)
    integer, allocatable, intent(out) :: a(:)
    integer, intent(out) :: st
    if (allocated(a)) then
      st = -99
      return
    end if
    allocate(a(3), stat=st)
    if (st == 0) a = [1, 2, 3]
  end subroutine reset_alloc_arr

  subroutine reset_alloc_opt(a, st)
    integer, allocatable, optional, intent(out) :: a
    integer, intent(out) :: st
    if (present(a)) then
      if (allocated(a)) then
        st = -88
        return
      end if
      allocate(a, stat=st)
      if (st == 0) a = 123
    else
      st = 44
    end if
  end subroutine reset_alloc_opt

  subroutine reset_derived_scalar(d, was_alloc)
    type(r28_def_pt), intent(out) :: d
    logical, intent(out) :: was_alloc
    was_alloc = allocated(d%v)
  end subroutine reset_derived_scalar

  subroutine reset_derived_arr(da, any_alloc, sum_x)
    type(r28_def_pt), intent(out) :: da(:)
    logical, intent(out) :: any_alloc
    integer, intent(out) :: sum_x
    any_alloc = allocated(da(1)%v) .or. allocated(da(2)%v)
    sum_x = da(1)%x + da(2)%x
  end subroutine reset_derived_arr

  subroutine reset_derived_exp(da, any_alloc, sum_x)
    type(r28_def_pt), intent(out) :: da(2)
    logical, intent(out) :: any_alloc
    integer, intent(out) :: sum_x
    any_alloc = allocated(da(1)%v) .or. allocated(da(2)%v)
    sum_x = da(1)%x + da(2)%x
  end subroutine reset_derived_exp

  ! P3-10: Parenthesized actual arguments must not alias.
  subroutine clobber_scalar(dst, src)
    integer, intent(out) :: dst
    integer, intent(in) :: src
    dst = 999
    dst = dst + src
  end subroutine clobber_scalar

  subroutine clobber_exp_arr(dst, src)
    integer, intent(out) :: dst(3)
    integer, intent(in) :: src(3)
    dst = 100
    dst = dst + src
  end subroutine clobber_exp_arr

  subroutine clobber_as_arr(dst, src)
    integer, intent(out) :: dst(:)
    integer, intent(in) :: src(:)
    dst = 200
    dst = dst + src
  end subroutine clobber_as_arr

  subroutine clobber_char(dst, src)
    character(len=*), intent(out) :: dst
    character(len=*), intent(in) :: src
    dst = 'zzzz'
    dst = src(1:2) // dst(3:4)
  end subroutine clobber_char

  subroutine clobber_box(dst, src, out_s)
    type(r28_def_pt), intent(inout) :: dst
    type(r28_def_pt), intent(in) :: src
    integer, intent(out) :: out_s
    deallocate(dst%v)
    allocate(dst%v(2))
    dst%v = [50, 60]
    out_s = sum(src%v) + sum(dst%v)
  end subroutine clobber_box

  elemental subroutine elem_clobber(dst, src)
    integer, intent(out) :: dst
    integer, intent(in) :: src
    dst = 300
    dst = dst + src
  end subroutine elem_clobber
end module r28_mod

program r28_all
  use ieee_arithmetic
  use r28_c_exports
  use r28_mod
  implicit none

  integer :: r28_ext_f(4), r28_ext_g_val, sin(3)
  integer, parameter :: r28_ext_g = 10
  integer, external, bind(c, name="r28_c_add") :: c_add
  procedure(), bind(c, name="r28_c_sub") :: c_sub
  character(len=6) :: ch_arr(2)
  logical(1) :: l1a(2), l1b(2), l1m(2, 2)
  logical(8) :: l8a(2)
  real :: rx
  integer :: s, i, st, nseed, ios, err_cnt, mat(2, 2), a3(3), u
  integer, allocatable :: a_unalloc(:), a_alloc(:), s_arr(:), s_scal
  integer, pointer :: p_arr(:) => null()
  type(r28_cell) :: cells(3)
  integer :: idx(2)
  type(r28_holder) :: holders(2)
  type(r28_aholder) :: aholders(2)
  type(r28_box_i) :: bi
  type(r28_box_c5) :: bc5
  type(r28_box_def) :: bdef
  type(r28_box_d) :: bd
  type(r28_def_pt) :: dp, dpa(2)
  type(r28_pt) :: pt_rd
  real(8) :: r1, r2, r3, r4
  real :: rf
  logical :: lg, flag
  complex :: cz
  character(len=4) :: c4
  character(len=32) :: buf

  ! 1. P2-1: LEN on assumed-size CHARACTER array.
  ch_arr = 'abcdef'
  if (char_assumed_len(ch_arr) /= 6) stop 1

  ! 2. P2-4: BLOCK EXTERNAL / INTRINSIC shadowing outer arrays & PARAMETER.
  r28_ext_f = 42
  sin = 99
  block
    integer, external :: r28_ext_f, r28_ext_g
    intrinsic :: sin
    if (r28_ext_f(4) /= 13) stop 2
    if (r28_ext_g(4) /= 22) stop 3
    if (abs(sin(0.0)) > 1.0e-6) stop 4
  end block
  if (r28_ext_f(1) /= 42 .or. r28_ext_g /= 10 .or. sin(1) /= 99) stop 5

  ! 3. P2-7: IEEE_SUPPORT_* with non-variable expressions.
  rx = 1.0
  if (.not. ieee_support_nan(cos(rx))) stop 6
  if (.not. ieee_support_inf(rx + 2.0)) stop 7

  ! 4. P2-10: local & BLOCK EXTERNAL BIND(C) and bare PROCEDURE() BIND(C).
  if (c_add(3, 4) /= 17) stop 8
  call c_sub(5)
  block
    integer, external, bind(c, name="r28_c_add") :: blk_add
    if (blk_add(1, 2) /= 13) stop 9
  end block
  if (c_sub_hits /= 5) stop 10

  ! 5. P2-11: DOT_PRODUCT & MATMUL LOGICAL result kind.
  l1a = [.true._1, .false._1]
  l1b = [.true._1, .true._1]
  l1m = reshape([.true._1, .false._1, .false._1, .true._1], [2, 2])
  l8a = [.true._8, .true._8]
  if (kind(dot_product(l1a, l1b)) /= 1 .or. .not. dot_product(l1a, l1b)) stop 11
  if (kind(matmul(l1m, l1a)) /= 1) stop 12
  if (kind(dot_product(l1a, l8a)) /= 8) stop 13

  ! 6. P2-12: StructCtor omitting defaulted & allocatable components succeeds.
  dp = r28_def_pt()
  if (dp%x /= 77 .or. allocated(dp%v)) stop 14

  ! 7. P3-1: scalar ALLOCATABLE plain derived return (no allocatable components).
  if (make_pt(.true.)%x /= 10 .or. make_pt(.true.)%y /= 20) stop 15
  call read_pt(make_pt(.true.), s)
  if (s /= 30) stop 16
  if (check_opt_pt(make_pt(.false.)) /= -11) stop 17
  if (check_opt_pt(make_pt(.true.)) /= 1020) stop 18
  open(newunit=u, status='SCRATCH', form='UNFORMATTED')
  write(u) make_pt(.true.)
  rewind(u)
  read(u) pt_rd
  close(u)
  if (pt_rd%x /= 10 .or. pt_rd%y /= 20) stop 19

  ! 8. P3-2: FORALL Case 1 vector-subscripted LHS with unallocated array RHS.
  idx = [3, 1]
  forall (i = 1:1)
    cells(idx) = a_unalloc
  end forall
  if (cells(1)%v /= 99 .or. cells(2)%v /= -1 .or. cells(3)%v /= 99) stop 20

  ! 9. P3-3: FORALL Case 2 non-elemental defined assign with assumed-shape OPTIONAL & NULL() to ALLOCATABLE OPTIONAL.
  forall (i = 1:2)
    holders(i) = a_unalloc
  end forall
  if (holders(1)%v /= 77 .or. holders(2)%v /= 77) stop 21
  a_alloc = [4, 5, 6]
  forall (i = 1:2)
    holders(i) = a_alloc
  end forall
  if (holders(1)%v /= 15 .or. holders(2)%v /= 15) stop 22
  forall (i = 1:2)
    holders(i) = null(p_arr)
  end forall
  if (holders(1)%v /= 77 .or. holders(2)%v /= 77) stop 23
  forall (i = 1:2)
    aholders(i) = null(p_arr)
  end forall
  if (aholders(1)%v /= 55 .or. aholders(2)%v /= 55) stop 23

  ! 10. P3-4: unallocated scalar ALLOCATABLE component of temp derived passed to OPTIONAL.
  if (check_opt_int(make_box_i(.false.)%v) /= -7) stop 24
  if (check_opt_int(make_box_i(.true.)%v) /= 42) stop 25
  if (check_opt_int(r28_box_i(null())%v) /= -7) stop 26

  ! 11. P3-5: StructCtor initializing scalar ALLOCATABLE component from ALLOCATABLE-returning function.
  bi = r28_box_i(make_int_a(.false., 9))
  if (allocated(bi%v)) stop 27
  bi = r28_box_i(make_int_a(.true., 9))
  if (.not. allocated(bi%v) .or. bi%v /= 9) stop 28
  bc5 = r28_box_c5(make_c5_a(.false.))
  if (allocated(bc5%s)) stop 29
  bc5 = r28_box_c5(make_c5_a(.true.))
  if (.not. allocated(bc5%s) .or. bc5%s /= 'hello') stop 30
  bdef = r28_box_def(make_def_a(.false.))
  if (allocated(bdef%s)) stop 31
  bdef = r28_box_def(make_def_a(.true.))
  if (.not. allocated(bdef%s) .or. bdef%s /= 'world') stop 32
  bd = r28_box_d(make_def_pt_a(.false.))
  if (allocated(bd%d)) stop 33
  bd = r28_box_d(make_def_pt_a(.true.))
  if (.not. allocated(bd%d) .or. bd%d%x /= 88 .or. sum(bd%d%v) /= 9) stop 34

  ! 12. P3-6: READ ERR=/IOSTAT= for REAL, LOGICAL, and COMPLEX tokens.
  err_cnt = 0
  buf = 'not_a_real'
  read(buf, *, iostat=ios, err=801) rf
  stop 35
801 if (ios > 0) err_cnt = err_cnt + 1
  buf = 'not_a_bool'
  read(buf, *, iostat=ios, err=802) lg
  stop 36
802 if (ios > 0) err_cnt = err_cnt + 1
  buf = 'not_a_cmplx'
  read(buf, *, iostat=ios, err=803) cz
  stop 37
803 if (ios > 0) err_cnt = err_cnt + 1
  buf = '(1.5, bad)'
  read(buf, *, iostat=ios, err=804) cz
  stop 38
804 if (ios > 0) err_cnt = err_cnt + 1
  if (err_cnt /= 4) stop 39
  buf = ' ( 2.5 , -3.5 ) '
  read(buf, *, iostat=ios) cz
  if (ios /= 0 .or. abs(real(cz) - 2.5) > 1.0e-5 .or. abs(aimag(cz) + 3.5) > 1.0e-5) stop 40
  buf = '     '
  rf = 9.0
  read(buf, '(F5.1)', iostat=ios) rf
  if (ios /= 0 .or. rf /= 0.0) stop 41

  ! 13. P3-7: TRANSPOSE value semantics without aliasing corruption.
  mat = reshape([1, 2, 3, 4], [2, 2])
  call copy_mat(mat, transpose(mat))
  if (any(mat /= reshape([1, 3, 2, 4], [2, 2]))) stop 42

  ! 14. P3-8: RANDOM_SEED 64-bit round-trip reproducibility (default INTEGER).
  call random_seed(size=nseed)
  if (nseed /= 2) stop 43
  allocate(s_arr(nseed))
  call random_seed(get=s_arr)
  call random_number(r1)
  call random_number(r2)
  call random_seed(put=s_arr)
  call random_number(r3)
  call random_number(r4)
  if (r1 /= r3 .or. r2 /= r4) stop 44
  ! Repeat after advancing state to cover both odd and even 64-bit states.
  do i = 1, 5
    call random_seed(get=s_arr)
    call random_number(r1)
    call random_seed(put=s_arr)
    call random_number(r2)
    if (r1 /= r2) stop 45
  end do

  ! 15. P3-9: INTENT(OUT) entry deallocation & derived default init.
  a_alloc = [9, 9, 9, 9, 9]
  call reset_alloc_arr(a_alloc, st)
  if (st /= 0 .or. size(a_alloc) /= 3 .or. any(a_alloc /= [1, 2, 3])) stop 46
  call reset_alloc_opt(st=st)
  if (st /= 44) stop 47
  allocate(s_scal)
  s_scal = 5
  call reset_alloc_opt(s_scal, st)
  if (st /= 0 .or. s_scal /= 123) stop 48
  dp%x = 12
  dp%v = [1, 2]
  call reset_derived_scalar(dp, flag)
  if (flag .or. dp%x /= 77 .or. allocated(dp%v)) stop 49
  dpa(1)%x = 1; dpa(1)%v = [10]
  dpa(2)%x = 2; dpa(2)%v = [20]
  call reset_derived_arr(dpa, flag, s)
  if (flag .or. s /= 154 .or. allocated(dpa(1)%v) .or. allocated(dpa(2)%v)) stop 50
  dpa(1)%x = 3; dpa(1)%v = [30]
  dpa(2)%x = 4; dpa(2)%v = [40]
  call reset_derived_exp(dpa, flag, s)
  if (flag .or. s /= 154 .or. allocated(dpa(1)%v) .or. allocated(dpa(2)%v)) stop 51

  ! 16. P3-10: Parenthesized actual arguments do not alias (scalar, arrays, char, derived, elemental).
  s = 10
  call clobber_scalar(s, (s))
  if (s /= 1009) stop 52
  a3 = [1, 2, 3]
  call clobber_exp_arr(a3, (a3))
  if (any(a3 /= [101, 102, 103])) stop 53
  a3 = [4, 5, 6]
  call clobber_as_arr(a3, (a3))
  if (any(a3 /= [204, 205, 206])) stop 54
  c4 = 'abcd'
  call clobber_char(c4, (c4))
  if (c4 /= 'abzz') stop 55
  dp%v = [7, 8]
  call clobber_box(dp, (dp), s)
  if (s /= 15 + 110 .or. sum(dp%v) /= 110) stop 56
  a3 = [7, 8, 9]
  call elem_clobber(a3, (a3))
  if (any(a3 /= [307, 308, 309])) stop 57

  stop 288
end program r28_all
"#;
    assert_eq!(run_all(exec_src), 288);
}

#[test]
fn adversarial_round29_sema_modfile_and_irgen() {
    let invalid_cases: &[(&str, &str)] = &[
        // P2-5: BLOCK non-pointer PROCEDURE(type) shadows outer var_types.
        (
            "p2_5_block_proc_typed_shadows_outer_var_size",
            r#"
program p
  integer(8) :: foo(10)
  block
    procedure(real) :: foo
    integer, parameter :: n = size(foo)
  end block
end program
"#,
        ),
        (
            "p2_5_block_proc_typed_shadows_outer_var_kind",
            r#"
program p
  integer(8) :: foo(10)
  block
    procedure(real) :: foo
    integer, parameter :: k = kind(foo(1))
  end block
end program
"#,
        ),
        // P2-7: Remaining assumed-size escapes.
        (
            "p2_7_assumed_size_vector_subscript",
            r#"
subroutine s(a, b)
  integer :: a(*), b(5)
  print *, b(a)
end subroutine
"#,
        ),
        (
            "p2_7_assumed_size_local_init",
            r#"
subroutine s(a)
  integer :: a(*)
  integer :: x(3) = a
  print *, x
end subroutine
"#,
        ),
        (
            "p2_7_assumed_size_block_init",
            r#"
subroutine s(a)
  integer :: a(*)
  block
    integer :: x(3) = a
    print *, x
  end block
end subroutine
"#,
        ),
        (
            "p2_7_const_eval_assumed_size_binary",
            r#"
subroutine s(a, b)
  integer :: a(*), b(5)
  integer, parameter :: n = size(a + b)
end subroutine
"#,
        ),
        (
            "p2_7_const_eval_assumed_size_unary",
            r#"
subroutine s(a)
  integer :: a(*)
  integer, parameter :: k = kind(-a)
end subroutine
"#,
        ),
        (
            "p2_7_const_eval_assumed_size_array_ctor",
            r#"
subroutine s(a)
  integer :: a(*)
  integer, parameter :: k = kind([a])
end subroutine
"#,
        ),
        (
            "p2_7_const_eval_assumed_size_vec_sub",
            r#"
subroutine s(a, b)
  integer :: a(*), b(5)
  integer, parameter :: k = kind(b(a))
end subroutine
"#,
        ),
        // P2-8: Deferred/non-const CHARACTER length on EXTERNAL / PROCEDURE(type).
        (
            "p2_8_mod_ext_deferred_char",
            r#"
module m_r29_dc1
  character(len=:), external :: f
end module
"#,
        ),
        (
            "p2_8_mod_proc_deferred_char",
            r#"
module m_r29_dc2
  procedure(character(len=:)) :: f
end module
"#,
        ),
        (
            "p2_8_mod_ext_dyn_char",
            r#"
module m_r29_dc3
  integer :: n
  character(len=n), external :: f
end module
"#,
        ),
        (
            "p2_8_local_ext_deferred_char",
            r#"
program p
  character(len=:), external :: f
end program
"#,
        ),
        (
            "p2_8_local_proc_deferred_char",
            r#"
program p
  procedure(character(len=:)) :: f
end program
"#,
        ),
        (
            "p2_8_block_ext_deferred_char",
            r#"
program p
  block
    character(len=:), external :: f
  end block
end program
"#,
        ),
        (
            "p2_8_block_proc_deferred_char",
            r#"
program p
  block
    procedure(character(len=:)) :: f
  end block
end program
"#,
        ),
        // P2-9: CONTAINS collision bypasses.
        (
            "p2_9_mod_module_sub_var_collision",
            r#"
module m_r29_c1
  integer :: foo
contains
  module subroutine foo()
  end subroutine
end module
"#,
        ),
        (
            "p2_9_mod_ext_contains_collision",
            r#"
module m_r29_c2
  integer, external :: f
contains
  subroutine f()
  end subroutine
end module
"#,
        ),
        (
            "p2_9_prog_attr_only_contains_collision",
            r#"
program p
  dimension f(5)
  f = 1
contains
  subroutine f()
  end subroutine
end program
"#,
        ),
        (
            "p2_9_mod_iface_contains_collision",
            r#"
module m_r29_c3
  interface
    subroutine foo()
    end subroutine
  end interface
contains
  subroutine foo()
  end subroutine
end module
"#,
        ),
        (
            "p2_9_prog_iface_contains_collision",
            r#"
program p
  interface
    subroutine foo()
    end subroutine
  end interface
contains
  subroutine foo()
  end subroutine
end program
"#,
        ),
        // P2-10: BLOCK PROCEDURE, POINTER + EXTERNAL/INTRINSIC conflict.
        (
            "p2_10_block_proc_ptr_then_ext",
            r#"
program p
  abstract interface
    subroutine s()
    end subroutine
  end interface
  block
    procedure(s), pointer :: fp
    external :: fp
  end block
end program
"#,
        ),
        (
            "p2_10_block_ext_then_proc_ptr",
            r#"
program p
  abstract interface
    subroutine s()
    end subroutine
  end interface
  block
    external :: fp
    procedure(s), pointer :: fp
  end block
end program
"#,
        ),
        (
            "p2_10_block_param_then_ext",
            r#"
program p
  block
    integer, parameter :: x = 1
    external :: x
  end block
end program
"#,
        ),
        (
            "p2_10_block_param_then_intr",
            r#"
program p
  block
    integer, parameter :: x = 1
    intrinsic :: x
  end block
end program
"#,
        ),
    ];

    for (name, src) in invalid_cases {
        assert!(
            compile_source(src).is_err(),
            "Round 29 invalid case `{name}` should have failed semantic analysis"
        );
    }

    // P2-3: Module with CHARACTER(len=5), EXTERNAL dummy serializes to a valid .mod file.
    let mod_src = r#"
module r29_mod_pchar
  implicit none
contains
  subroutine caller(f, n)
    character(len=5), external :: f
    integer, intent(out) :: n
    n = len(f())
  end subroutine caller
end module r29_mod_pchar
"#;
    let parsed_mod = parse(mod_src, SourceForm::Free).expect("parse r29_mod_pchar");
    let (_, ifaces) = analyze_units(
        &[SourceUnit {
            file_name: String::from("r29_mod_pchar.f90"),
            external_only: false,
            file: parsed_mod,
        }],
        SemaOptions::default(),
    )
    .expect("sema r29_mod_pchar");
    let iface = ifaces
        .iter()
        .find(|m| m.name == "r29_mod_pchar")
        .expect("r29_mod_pchar interface");
    let ser = serialize_mod(iface);
    assert!(
        deserialize_mod(&ser).is_some(),
        "r29_mod_pchar .mod must round-trip cleanly:\n{ser}"
    );

    let exec_src = r#"
module r29_c_mod
  use iso_c_binding
  implicit none
contains
  integer(c_int) function r29_c_add_impl(a, b) bind(c, name="r29_c_add")
    integer(c_int) :: a, b
    r29_c_add_impl = a * 10 + b
  end function r29_c_add_impl
end module r29_c_mod

module r29_submod_parent
  implicit none
  type :: r29_st
    integer :: x = 42
    integer, allocatable :: v(:)
  end type r29_st
  interface
    module subroutine reset_both(a, b, was_a, was_bv)
      integer, allocatable, intent(out) :: a(:)
      type(r29_st), intent(out) :: b
      logical, intent(out) :: was_a, was_bv
    end subroutine reset_both
  end interface
end module r29_submod_parent

submodule (r29_submod_parent) r29_submod_impl
contains
  module procedure reset_both
    was_a = allocated(a)
    was_bv = allocated(b%v)
  end procedure reset_both
end submodule r29_submod_impl

module r29_mod
  implicit none

  type :: r29_box_s
    real(8), allocatable :: x
  end type r29_box_s

  type :: r29_box_a
    real(8), allocatable :: a(:)
  end type r29_box_a

  type :: r29_dbox
    integer, allocatable :: v(:)
  end type r29_dbox

  integer, allocatable :: g_arr(:)
  integer, allocatable :: g_scal

  interface gen_opt
    module procedure gen_opt_int, gen_opt_real
  end interface gen_opt

  interface gen_ptr
    module procedure gen_ptr_val, gen_ptr_ptr
  end interface gen_ptr

  interface gen_ap
    module procedure gen_ap_alloc, gen_ap_ptr
  end interface gen_ap

contains
  function make_int_a(ok, v) result(r)
    logical, intent(in) :: ok
    integer, intent(in) :: v
    integer, allocatable :: r
    if (ok) r = v
  end function make_int_a

  function make_int_arr_a(ok) result(r)
    logical, intent(in) :: ok
    integer, allocatable :: r(:)
    if (ok) r = [2, 4, 6]
  end function make_int_arr_a

  integer function gen_opt_int(x, opt)
    integer, intent(in) :: x
    real, optional, intent(in) :: opt(:)
    if (present(opt)) then
      gen_opt_int = x + int(sum(opt))
    else
      gen_opt_int = x + 100
    end if
  end function gen_opt_int

  integer function gen_opt_real(x, opt)
    real, intent(in) :: x
    real, optional, intent(in) :: opt(:)
    if (present(opt)) then
      gen_opt_real = int(x) + int(sum(opt))
    else
      gen_opt_real = int(x) + 200
    end if
  end function gen_opt_real

  integer function gen_ptr_val(x)
    integer, intent(in) :: x
    gen_ptr_val = x + 1
  end function gen_ptr_val

  integer function gen_ptr_ptr(p)
    integer, pointer, intent(in) :: p
    if (associated(p)) then
      gen_ptr_ptr = p + 50
    else
      gen_ptr_ptr = -50
    end if
  end function gen_ptr_ptr

  integer function gen_ap_alloc(a)
    integer, allocatable, intent(inout) :: a
    if (allocated(a)) then
      gen_ap_alloc = a + 10
    else
      gen_ap_alloc = -10
    end if
  end function gen_ap_alloc

  integer function gen_ap_ptr(p)
    integer, pointer, intent(inout) :: p
    if (associated(p)) then
      gen_ap_ptr = p + 50
    else
      gen_ap_ptr = -50
    end if
  end function gen_ap_ptr

  impure elemental integer function mutate_and_read(x)
    integer, intent(in) :: x
    mutate_and_read = x
    if (allocated(g_arr)) g_arr = 999
  end function mutate_and_read

  impure elemental integer function mutate_and_read_scal(idx, s)
    integer, intent(in) :: idx, s
    mutate_and_read_scal = idx + s
    if (allocated(g_scal)) g_scal = 888
  end function mutate_and_read_scal

  integer function clobber_g_arr()
    if (allocated(g_arr)) deallocate(g_arr)
    clobber_g_arr = 1
  end function clobber_g_arr

  elemental integer function add2_elem(x, y)
    integer, intent(in) :: x, y
    add2_elem = x + y
  end function add2_elem

  elemental integer function sum_dbox_elem(d, k)
    type(r29_dbox), intent(in) :: d
    integer, intent(in) :: k
    sum_dbox_elem = sum(d%v) + k
  end function sum_dbox_elem

  elemental integer function char_code_elem(c, k)
    character(len=*), intent(in) :: c
    integer, intent(in) :: k
    char_code_elem = ichar(c(1:1)) + k
  end function char_code_elem
end module r29_mod

program r29_all
  use r29_c_mod
  use r29_submod_parent
  use r29_mod
  implicit none

  external :: r29_ext_add
  integer, bind(c, name="r29_c_add") :: r29_ext_add

  integer, allocatable :: iv, ia(:), sa(:)
  integer, pointer :: ip => null()
  integer, target :: it
  type(r29_box_s) :: bs
  type(r29_box_a) :: ba
  type(r29_st) :: st_v
  type(r29_dbox) :: db
  logical :: was_a, was_bv, lg
  integer :: r3(3), ios, err_cnt, iv_rd
  real :: rf_rd
  complex :: cz_rd
  character(len=4) :: c4
  character(len=32) :: buf

  ! 1. P2-1 & P3-R29-3: StructCtor cross-type/kind ALLOCATABLE scalar & array (var + fn).
  bs = r29_box_s(iv)
  if (allocated(bs%x)) stop 1
  iv = 7
  bs = r29_box_s(iv)
  if (.not. allocated(bs%x) .or. abs(bs%x - 7.0_8) > 1.0e-12_8) stop 2
  bs = r29_box_s(make_int_a(.false., 11))
  if (allocated(bs%x)) stop 3
  bs = r29_box_s(make_int_a(.true., 11))
  if (.not. allocated(bs%x) .or. abs(bs%x - 11.0_8) > 1.0e-12_8) stop 4
  ba = r29_box_a(ia)
  if (allocated(ba%a)) stop 5
  ia = [3, 5]
  ba = r29_box_a(ia)
  if (.not. allocated(ba%a) .or. size(ba%a) /= 2 .or. abs(sum(ba%a) - 8.0_8) > 1.0e-12_8) stop 6
  ba = r29_box_a(make_int_arr_a(.false.))
  if (allocated(ba%a)) stop 7
  ba = r29_box_a(make_int_arr_a(.true.))
  if (.not. allocated(ba%a) .or. size(ba%a) /= 3 .or. abs(sum(ba%a) - 12.0_8) > 1.0e-12_8) stop 8

  ! 2. P2-2: SUBMODULE separate MODULE PROCEDURE inherits INTENT(OUT).
  allocate(sa(3)); sa = [1, 2, 3]
  st_v%x = 99
  st_v%v = [10, 20]
  call reset_both(sa, st_v, was_a, was_bv)
  if (was_a .or. was_bv .or. allocated(sa) .or. allocated(st_v%v) .or. st_v%x /= 42) stop 9

  ! 3. P2-4: Separate EXTERNAL + TypeDecl BIND(C) in PROGRAM and BLOCK.
  if (r29_ext_add(3, 4) /= 34) stop 10
  block
    external :: blk_ext_add
    integer, bind(c, name="r29_c_add") :: blk_ext_add
    if (blk_ext_add(5, 6) /= 56) stop 11
  end block

  ! 4. P2-6: Generic overload resolution with moldless NULL() and NULL(MOLD).
  if (gen_opt(5, null()) /= 105) stop 12
  if (gen_opt(5.0, null()) /= 205) stop 13
  if (gen_ptr(null(ip)) /= -50) stop 14
  if (gen_ptr(7) /= 8) stop 15
  it = 7
  ip => it
  if (gen_ap(ip) /= 57 .or. gen_ap(iv) /= 17) stop 16

  ! 5. P3-R29-1 & P3-R29-Simp 1: eval_elemental_call_masked force_copy on ALLOCATABLE/derived/char.
  allocate(g_arr(3)); g_arr = [10, 20, 30]
  r3 = mutate_and_read((g_arr))
  if (any(r3 /= [10, 20, 30]) .or. any(g_arr /= [999, 999, 999])) stop 17
  allocate(g_scal); g_scal = 50
  r3 = mutate_and_read_scal([1, 2, 3], (g_scal))
  if (any(r3 /= [51, 52, 53]) .or. g_scal /= 888) stop 18
  g_arr = [10, 20, 30]
  r3 = add2_elem((g_arr), clobber_g_arr())
  if (any(r3 /= [11, 21, 31]) .or. allocated(g_arr)) stop 19
  db%v = [3, 4]
  r3 = sum_dbox_elem((db), [1, 2, 3])
  if (any(r3 /= [8, 9, 10])) stop 20
  c4 = 'ABCD'
  r3 = char_code_elem((c4), [1, 2, 3])
  if (any(r3 /= [ichar('A') + 1, ichar('A') + 2, ichar('A') + 3])) stop 21

  ! 6. P3-R29-2: List-directed READ rejects blank COMPLEX components and empty quoted strings,
  !    while fixed-width formatted blank fields remain valid.
  err_cnt = 0
  buf = '(1.0, )'
  read(buf, *, iostat=ios, err=901) cz_rd
  stop 22
901 if (ios > 0) err_cnt = err_cnt + 1
  buf = '( , )'
  read(buf, *, iostat=ios, err=902) cz_rd
  stop 23
902 if (ios > 0) err_cnt = err_cnt + 1
  buf = '(, 2.0)'
  read(buf, *, iostat=ios, err=903) cz_rd
  stop 24
903 if (ios > 0) err_cnt = err_cnt + 1
  buf = "''"
  read(buf, *, iostat=ios, err=904) rf_rd
  stop 25
904 if (ios > 0) err_cnt = err_cnt + 1
  buf = "''"
  read(buf, *, iostat=ios, err=905) iv_rd
  stop 26
905 if (ios > 0) err_cnt = err_cnt + 1
  buf = "''"
  read(buf, *, iostat=ios, err=906) lg
  stop 27
906 if (ios > 0) err_cnt = err_cnt + 1
  buf = "'   '"
  read(buf, *, iostat=ios, err=907) cz_rd
  stop 28
907 if (ios > 0) err_cnt = err_cnt + 1
  if (err_cnt /= 7) stop 29
  buf = '     '
  iv_rd = 9; rf_rd = 9.0; lg = .true.
  read(buf, '(I5)', iostat=ios) iv_rd
  if (ios /= 0 .or. iv_rd /= 0) stop 30
  read(buf, '(F5.1)', iostat=ios) rf_rd
  if (ios /= 0 .or. rf_rd /= 0.0) stop 31
  read(buf, '(L5)', iostat=ios) lg
  if (ios /= 0 .or. lg) stop 32

  stop 299
end program r29_all
"#;
    assert_eq!(run_all(exec_src), 299);
}

#[test]
fn adversarial_round30_sema_modfile_and_irgen() {
    let invalid_cases: &[(&str, &str)] = &[
        (
            "p2_2a_mod_dim_contains",
            "module m\n  dimension :: foo(10)\ncontains\n  subroutine foo()\n  end subroutine\nend module\n",
        ),
        (
            "p2_2a_mod_common_contains",
            "module m\n  common /blk/ foo\ncontains\n  subroutine foo()\n  end subroutine\nend module\n",
        ),
        (
            "p2_2b_proc_ptr_contains",
            "program p\n  procedure(real), pointer :: foo\ncontains\n  subroutine foo()\n  end subroutine\nend program\n",
        ),
        (
            "p2_3a_assumed_size_paren_call",
            "subroutine s(a)\n  integer :: a(*)\n  call foo((a))\nend subroutine\n",
        ),
        (
            "p2_3a_assumed_size_paren_size_const",
            "subroutine s(a)\n  integer :: a(2, *)\n  integer, parameter :: n = size((a), 1)\nend subroutine\n",
        ),
        (
            "p2_3b_assumed_size_member_call",
            "subroutine s(pts)\n  type :: pt\n    integer :: x\n  end type\n  type(pt) :: pts(*)\n  call foo(pts%x)\nend subroutine\n",
        ),
        (
            "p2_3b_assumed_size_member_lbound",
            "subroutine s(pts)\n  type :: pt\n    integer :: x\n  end type\n  type(pt) :: pts(*)\n  integer :: n\n  n = lbound(pts%x, 1)\nend subroutine\n",
        ),
        (
            "p2_4_complexlit_array",
            "program p\n  complex :: z\n  integer :: a(2) = [1, 2]\n  z = (a, 1.0)\nend program\n",
        ),
        (
            "p2_4_complexlit_char_logical",
            "program p\n  complex :: z\n  z = ('hi', .true.)\nend program\n",
        ),
        (
            "p2_4_complexlit_nested_complex",
            "program p\n  complex :: z\n  z = ((1.0, 2.0), 3.0)\nend program\n",
        ),
        (
            "p2_5_iface_ext_deferred_char",
            "program p\n  interface\n    subroutine s1(f)\n      character(len=:), external :: f\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "p2_5_iface_proc_deferred_char",
            "program p\n  interface\n    subroutine s2(f)\n      procedure(character(len=:)) :: f\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "p2_5_iface_proc_unknown_type",
            "program p\n  interface\n    subroutine s3(f)\n      procedure(type(no_such_t)) :: f\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "p2_6a_prog_ext_intr",
            "program p\n  external :: f\n  intrinsic :: f\nend program\n",
        ),
        (
            "p2_6a_prog_inline_ext_intr",
            "program p\n  integer, external, intrinsic :: f\nend program\n",
        ),
        (
            "p2_6a_mod_ext_intr",
            "module m\n  external :: f\n  intrinsic :: f\nend module\n",
        ),
        (
            "p2_6a_blk_ext_intr",
            "program p\n  block\n    external :: f\n    intrinsic :: f\n  end block\nend program\n",
        ),
        (
            "p2_6b_prog_intr_proc_ptr",
            "program p\n  intrinsic :: sin\n  procedure(real), pointer :: sin\nend program\n",
        ),
        (
            "p2_6b_prog_proc_ptr_intr",
            "program p\n  procedure(real), pointer :: sin\n  intrinsic :: sin\nend program\n",
        ),
        (
            "p2_6b_prog_intr_dim",
            "program p\n  intrinsic :: sin\n  dimension :: sin(5)\nend program\n",
        ),
        (
            "p2_6b_prog_ext_init",
            "program p\n  integer, external :: f = 1\nend program\n",
        ),
        (
            "p2_6b_prog_intr_param",
            "program p\n  integer, parameter, intrinsic :: sin = 1\nend program\n",
        ),
        (
            "p2_6b_prog_var_nonptr_proc",
            "program p\n  integer :: f = 1\n  procedure(real) :: f\nend program\n",
        ),
        (
            "p2_6b_prog_dup_nonptr_proc",
            "program p\n  procedure(real) :: f\n  procedure(real) :: f\nend program\n",
        ),
        (
            "p2_6b_prog_var_iface",
            "program p\n  integer :: f = 1\n  interface\n    subroutine f()\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "p2_6c_mod_intr_dim",
            "module m\n  intrinsic :: sin\n  dimension :: sin(5)\nend module\n",
        ),
        (
            "p2_6c_mod_intr_param",
            "module m\n  intrinsic :: sin\n  parameter (sin = 1)\nend module\n",
        ),
        (
            "p2_6c_mod_var_nonptr_proc",
            "module m\n  integer :: f = 1\n  procedure(real) :: f\nend module\n",
        ),
        (
            "p2_6c_mod_dup_ext_typedecl",
            "module m\n  integer, external :: f\n  real, external :: f\nend module\n",
        ),
        (
            "p2_6c_mod_type_ext",
            "module m\n  type :: f\n    integer :: x\n  end type\n  real, external :: f\nend module\n",
        ),
        (
            "p2_6c_mod_var_iface",
            "module m\n  integer :: f = 1\n  interface\n    subroutine f()\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "p2_6d_blk_dup_ext_typedecl",
            "program p\n  block\n    integer, external :: f\n    real, external :: f\n  end block\nend program\n",
        ),
        (
            "p2_6d_blk_var_nonptr_proc",
            "program p\n  block\n    integer :: f = 1\n    procedure(real) :: f\n  end block\nend program\n",
        ),
        (
            "p2_6d_blk_intr_dim",
            "program p\n  block\n    intrinsic :: sin\n    dimension :: sin(5)\n  end block\nend program\n",
        ),
        (
            "p2_6d_blk_type_ext",
            "program p\n  block\n    type :: t\n      integer :: x\n    end type\n    external :: t\n  end block\nend program\n",
        ),
        (
            "p2_8_present_paren",
            "subroutine s(opt)\n  integer, optional :: opt\n  logical :: ok\n  ok = present((opt))\nend subroutine\n",
        ),
        (
            "p2_8_allocated_paren",
            "subroutine s(a)\n  integer, allocatable :: a\n  logical :: ok\n  ok = allocated(array=(a))\nend subroutine\n",
        ),
        (
            "p2_8_associated_paren",
            "subroutine s(p)\n  integer, pointer :: p\n  logical :: ok\n  ok = associated((p))\nend subroutine\n",
        ),
        (
            "p2_8_null_paren",
            "subroutine s(p)\n  integer, pointer :: p\n  p => null(mold=(p))\nend subroutine\n",
        ),
    ];
    for (tag, bad) in invalid_cases {
        let file = parse(bad, SourceForm::Free).unwrap_or_else(|e| panic!("parse {tag}: {e:?}"));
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

    let mod_src = r#"
module m_r30_p1
  implicit none
  abstract interface
    function fn_iface(n)
      integer, intent(in) :: n
      character(len=n) :: fn_iface
    end function
    integer function f_match(x)
      integer, intent(in) :: x
    end function
  end interface
  procedure(fn_iface), pointer :: fp => null()
  procedure(f_match), pointer :: x => null()
end module m_r30_p1

module m_r30_s1
  implicit none
  type :: pt
    sequence
    integer :: x
  end type
end module m_r30_s1

module m_r30_s2
  use m_r30_s1, only: pt1 => pt
  type :: pt
    sequence
    integer :: x
  end type
  type(pt1), parameter :: a = pt1(1)
  type(pt),  parameter :: b = pt(2)
  type(pt1), parameter :: arr(2) = merge(a, b, [.true., .false.])
  type(pt1), parameter :: sc = merge(a, b, .false.)
end module m_r30_s2
"#;
    let mf = parse(mod_src, SourceForm::Free).expect("parse mod_src");
    let (_hir, mods) = analyze_units(
        &[SourceUnit {
            file_name: String::from("r30_mods.f90"),
            external_only: false,
            file: mf,
        }],
        SemaOptions::default(),
    )
    .expect("sema mod_src");
    for mname in ["m_r30_p1", "m_r30_s2"] {
        let iface = mods.iter().find(|m| m.name == mname).expect(mname);
        let text = crate::fortran::modfile::serialize_mod(iface);
        assert!(
            crate::fortran::modfile::deserialize_mod(&text).is_some(),
            "{mname}.mod failed round-trip:\n{text}"
        );
    }

    let exec_src = r#"
module m_r30_rt
  implicit none
  type :: pt
    sequence
    integer :: x
  end type
  type :: rbox
    real(8), allocatable :: v
  end type
  type :: cbox
    complex(8), allocatable :: z
  end type
  type :: abox
    integer, allocatable :: a(:)
  end type
  type :: dwrap
    integer, allocatable :: v(:)
  end type
  abstract interface
    function fn_c(n)
      integer, intent(in) :: n
      character(len=n) :: fn_c
    end function
  end interface
  procedure(fn_c), pointer :: gfp => null()
  integer, target :: g_src(5:7) = [10, 20, 30]
contains
  function make_str(n) result(s)
    integer, intent(in) :: n
    character(len=n) :: s
    s = repeat('Z', n)
  end function
  function get_ptr() result(p)
    integer, pointer :: p(:)
    p => g_src
  end function
  subroutine check_pts(pts, ok)
    type(pt), intent(in) :: pts(*)
    integer, intent(out) :: ok
    integer :: s(2)
    s = pts(1:2)%x
    if (pts(1)%x == 11 .and. s(1) == 11 .and. s(2) == 22) then
      ok = 1
    else
      ok = 0
    end if
  end subroutine
  subroutine check_inq(opt, a, p, ok)
    integer, optional, intent(in) :: opt
    integer, allocatable, intent(in) :: a
    integer, pointer, intent(in) :: p
    integer, intent(out) :: ok
    if (present(opt) .and. allocated(a) .and. associated(p)) then
      ok = 1
    else
      ok = 0
    end if
  end subroutine
end module m_r30_rt

module m_r30_seq2
  use m_r30_rt, only: pt1 => pt
  type :: pt
    sequence
    integer :: x
  end type
  type(pt1), parameter :: pa = pt1(11)
  type(pt),  parameter :: pb = pt(22)
  type(pt1), parameter :: parr(2) = merge(pa, pb, [.true., .false.])
  type(pt1), parameter :: psc = merge(pa, pb, .false.)
end module m_r30_seq2

program r30_all
  use m_r30_rt
  use m_r30_seq2, only: parr, psc
  implicit none
  integer :: trunc
  real :: x, rpart
  complex :: c
  type(rbox) :: rb, rb2
  type(cbox) :: cb
  type(abox) :: ab, ab2
  type(dwrap) :: dw1, dw2, dwm
  type(pt) :: pts_v(2)
  integer, allocatable :: ia(:), ia2(:), sa
  real(8), allocatable :: ra(:)
  integer, target :: tv
  integer, pointer :: tp
  integer :: ok, ival, u
  character(len=8) :: ln1, ln2, ln3
  character(len=3) :: s3

  trunc(x) = x
  rpart(c) = c

  ! 1. P3-1: Statement function Cast in StructCtor allocatable components.
  x = 3.7
  rb = rbox(trunc(x))
  if (.not. allocated(rb%v) .or. abs(rb%v - 3.0d0) > 1.0d-12) stop 1
  cb = cbox(rpart((1.5, 2.5)))
  if (.not. allocated(cb%z) .or. abs(real(cb%z) - 1.5d0) > 1.0d-12 .or. abs(aimag(cb%z)) > 1.0d-12) stop 2
  ival = 42
  rb2 = rbox(ival)
  if (.not. allocated(rb2%v) .or. abs(rb2%v - 42.0d0) > 1.0d-12) stop 3

  ! 2. P3-2: Cross-type allocatable array assignment preserves RHS LBOUND (and forces 1 for Call).
  allocate(ia(5:7))
  ia = [1, 2, 3]
  ra = ia
  if (lbound(ra, 1) /= 5 .or. ubound(ra, 1) /= 7) stop 4
  if (abs(ra(5) - 1.0d0) > 1.0d-12 .or. abs(ra(7) - 3.0d0) > 1.0d-12) stop 5
  allocate(ia2(-2:0))
  ia2 = [4, 5, 6]
  ra = ia2
  if (lbound(ra, 1) /= 5 .or. ubound(ra, 1) /= 7 .or. abs(ra(5) - 4.0d0) > 1.0d-12) stop 6
  deallocate(ia2)
  allocate(ia2(-2:2))
  ia2 = [10, 20, 30, 40, 50]
  ra = ia2
  if (lbound(ra, 1) /= -2 .or. ubound(ra, 1) /= 2 .or. abs(ra(-2) - 10.0d0) > 1.0d-12) stop 7
  ra = get_ptr()
  if (lbound(ra, 1) /= 1 .or. ubound(ra, 1) /= 3 .or. abs(ra(1) - 10.0d0) > 1.0d-12) stop 8

  ! 3. P3-3: StructCtor allocatable array component forces LBOUND=1 for Call, preserves var LBOUND.
  ab = abox(get_ptr())
  if (.not. allocated(ab%a) .or. lbound(ab%a, 1) /= 1 .or. ubound(ab%a, 1) /= 3) stop 9
  if (ab%a(1) /= 10 .or. ab%a(3) /= 30) stop 10
  ab2 = abox(ia)
  if (.not. allocated(ab2%a) .or. lbound(ab2%a, 1) /= 5 .or. ubound(ab2%a, 1) /= 7) stop 11
  if (ab2%a(5) /= 1 .or. ab2%a(7) /= 3) stop 12

  ! 4. P3-4: BACKSPACE multi-line scratch file.
  open(newunit=u, status='scratch')
  write(u, '(A)') 'line1'
  write(u, '(A)') 'line2'
  write(u, '(A)') 'line3'
  backspace(u)
  read(u, '(A)') ln3
  if (trim(ln3) /= 'line3') stop 13
  backspace(u)
  backspace(u)
  read(u, '(A)') ln2
  if (trim(ln2) /= 'line2') stop 14
  backspace(u)
  backspace(u)
  read(u, '(A)') ln1
  if (trim(ln1) /= 'line1') stop 15
  close(u)

  ! 5. P3-Simp 1 + P2-1 + P2-3 + P2-7 + P2-8 runtime checks.
  dw1 = dwrap([1, 2])
  dw2 = dwrap([9, 8, 7])
  dwm = merge(dw1, dw2, .false.)
  if (.not. allocated(dwm%v) .or. size(dwm%v) /= 3 .or. dwm%v(1) /= 9) stop 16
  if (merge(10, 20, .true.) /= 10 .or. merge(10, 20, .false.) /= 20) stop 17
  if (parr(1)%x /= 11 .or. parr(2)%x /= 22 .or. psc%x /= 22) stop 18
  gfp => make_str
  s3 = gfp(3)
  if (s3 /= 'ZZZ') stop 19
  pts_v = [pt(11), pt(22)]
  call check_pts(pts_v, ok)
  if (ok /= 1) stop 20
  allocate(sa)
  sa = 5
  tv = 7
  tp => tv
  call check_inq(1, sa, tp, ok)
  if (ok /= 1) stop 21
  tp => null(tp)
  if (associated(tp)) stop 22

  stop 300
end program r30_all
"#;
    assert_eq!(run_all(exec_src), 300);
}

#[test]
fn adversarial_round31_sema_modfile_and_irgen() {
    let invalid_cases: &[(&str, &str)] = &[
        (
            "p2_1_assoc_paren_ptr",
            "program p\n  integer, pointer :: a, b\n  logical :: ok\n  ok = associated(a, (b))\nend program\n",
        ),
        (
            "p2_1_assoc_char_len_mismatch",
            "program p\n  character(len=4), pointer :: cp\n  character(len=5), target :: cs\n  logical :: ok\n  ok = associated(cp, cs)\nend program\n",
        ),
        (
            "p2_2_alt_return_extra",
            "module m\ncontains\n  subroutine s(x)\n    integer, intent(in) :: x\n  end subroutine\nend module\nprogram p\n  use m\n  call s(1, *10)\n10 continue\nend program\n",
        ),
        (
            "p2_2_alt_return_missing",
            "subroutine s(x, *, *)\n  integer, intent(in) :: x\nend subroutine\nprogram p\n  call s(1, *10)\n10 continue\nend program\n",
        ),
        (
            "p2_2_alt_return_generic_mismatch",
            "module m\n  interface g\n    module procedure s0\n  end interface\ncontains\n  subroutine s0(x)\n    integer, intent(in) :: x\n  end subroutine\nend module\nprogram p\n  use m\n  call g(1, *10)\n10 continue\nend program\n",
        ),
        (
            "p2_2_alt_return_intrinsic_sub",
            "program p\n  real :: r\n  call random_number(r, *10)\n10 continue\nend program\n",
        ),
        (
            "p2_3_intr_ptr_shape",
            "program p\n  intrinsic :: shape\n  procedure(), pointer :: fp\n  fp => shape\nend program\n",
        ),
        (
            "p2_3_intr_ptr_reshape",
            "program p\n  intrinsic :: reshape\n  procedure(), pointer :: fp\n  fp => reshape\nend program\n",
        ),
        (
            "p2_3_intr_ptr_associated",
            "program p\n  intrinsic :: associated\n  procedure(), pointer :: fp\n  fp => associated\nend program\n",
        ),
        (
            "p2_3_intr_arg_max",
            "program p\n  intrinsic :: max\n  call take_fn(max)\ncontains\n  subroutine take_fn(f)\n    external :: f\n  end subroutine\nend program\n",
        ),
        (
            "p2_4_mod_proc_ptr_in_generic",
            "module m\n  abstract interface\n    subroutine si(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\n  procedure(si), pointer :: pp => null()\n  interface g\n    procedure :: pp\n  end interface\nend module\n",
        ),
        (
            "p2_4_prog_proc_ptr_in_generic",
            "program p\n  abstract interface\n    subroutine si(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\n  procedure(si), pointer :: pp => null()\n  interface g\n    procedure :: pp\n  end interface\nend program\n",
        ),
        (
            "p2_4_blk_proc_ptr_in_generic",
            "program p\n  abstract interface\n    subroutine si(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\n  block\n    procedure(si), pointer :: pp => null()\n    interface g\n      procedure :: pp\n    end interface\n  end block\nend program\n",
        ),
        (
            "p2_5_iface_imp_none_dummy",
            "module m\n  interface\n    subroutine s(x)\n      implicit none\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "p2_5_iface_imp_none_result",
            "module m\n  interface\n    function f()\n      implicit none\n    end function\n  end interface\nend module\n",
        ),
        (
            "p2_5_iface_intr_dummy",
            "module m\n  interface\n    subroutine s(g)\n      real, intrinsic :: g\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "p2_5_iface_intr_result",
            "module m\n  interface\n    function f()\n      real, intrinsic :: f\n    end function\n  end interface\nend module\n",
        ),
        (
            "p2_5_iface_ext_and_intr",
            "module m\n  interface\n    subroutine s()\n      real, external, intrinsic :: h\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "p2_5_proc_intr_dummy",
            "module m\ncontains\n  subroutine s(g)\n    real, intrinsic :: g\n  end subroutine\nend module\n",
        ),
        (
            "p2_5_proc_intr_result",
            "module m\ncontains\n  function f()\n    real, intrinsic :: f\n  end function\nend module\n",
        ),
        (
            "p2_6_1_blk_var_iface",
            "program p\n  block\n    integer :: b\n    interface\n      subroutine b()\n      end subroutine\n    end interface\n  end block\nend program\n",
        ),
        (
            "p2_6_1_mod_dup_iface_body",
            "module m\n  interface\n    subroutine f()\n    end subroutine\n    subroutine f()\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "p2_6_1_prog_proc_iface_conflict",
            "program p\n  procedure(real) :: f\n  interface\n    real function f()\n    end function\n  end interface\nend program\n",
        ),
        (
            "p2_6_2_mod_type_dim",
            "module m\n  type :: t\n    integer :: x\n  end type\n  dimension :: t(3)\nend module\n",
        ),
        (
            "p2_6_2_prog_type_dim",
            "program p\n  type :: t\n    integer :: x\n  end type\n  dimension :: t(3)\nend program\n",
        ),
        (
            "p2_6_2_blk_type_dim",
            "program p\n  block\n    type :: t\n      integer :: x\n    end type\n    dimension :: t(3)\n  end block\nend program\n",
        ),
        (
            "p2_6_3_mod_alloc_f77_param",
            "module m\n  allocatable :: p(:)\n  parameter (p = 1)\nend module\n",
        ),
        (
            "p2_6_3_prog_param_save",
            "program p\n  integer, parameter, save :: k = 1\nend program\n",
        ),
        (
            "p2_6_3_blk_param_target",
            "program p\n  block\n    integer, parameter, target :: k = 1\n  end block\nend program\n",
        ),
        (
            "p2_6_4_mod_ext_save",
            "module m\n  external :: f\n  save :: f\nend module\n",
        ),
        (
            "p2_6_4_mod_ext_common",
            "module m\n  external :: f\n  common /c/ f\nend module\n",
        ),
        (
            "p2_6_4_prog_ext_data",
            "program p\n  external :: f\n  data f /1.0/\nend program\n",
        ),
        (
            "p2_6_4_blk_proc_save",
            "program p\n  block\n    procedure(real) :: ext_r\n    save :: ext_r\n  end block\nend program\n",
        ),
        (
            "p2_6_4_prog_intr_target",
            "program p\n  intrinsic :: sin\n  target :: sin\nend program\n",
        ),
        (
            "p2_6_5_mod_ext_and_proc",
            "module m\n  external :: g\n  procedure(real) :: g\nend module\n",
        ),
        (
            "p2_6_5_prog_ext_and_proc",
            "program p\n  external :: g\n  procedure(real) :: g\nend program\n",
        ),
        (
            "p2_6_5_blk_ext_and_proc",
            "program p\n  block\n    external :: g\n    procedure(real) :: g\n  end block\nend program\n",
        ),
    ];
    for (tag, bad) in invalid_cases {
        let file = parse(bad, SourceForm::Free).unwrap_or_else(|e| panic!("parse {tag}: {e:?}"));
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

    let exec_src = r#"
module m_r31
  implicit none
  type :: rbox
    real(8), allocatable :: a(:)
  end type
  interface alt_gen
    module procedure alt_0, alt_1, alt_2
  end interface
  integer, target :: g_itgt(5:7) = [10, 20, 30]
contains
  subroutine alt_0(x, out)
    integer, intent(in) :: x
    integer, intent(out) :: out
    out = x + 100
  end subroutine
  subroutine alt_1(x, out, *)
    integer, intent(in) :: x
    integer, intent(out) :: out
    out = x + 200
    if (x > 0) return 1
  end subroutine
  subroutine alt_2(x, out, *, *)
    integer, intent(in) :: x
    integer, intent(out) :: out
    out = x + 300
    if (x == 2) return 2
    if (x == 1) return 1
  end subroutine
  function get_iptr() result(p)
    integer, pointer :: p(:)
    p => g_itgt
  end function
  function make_i4(flag) result(r)
    logical, intent(in) :: flag
    integer(4), allocatable :: r
    if (flag) then
      allocate(r)
      r = 17
    end if
  end function
  function make_iarr(flag) result(r)
    logical, intent(in) :: flag
    integer(4), allocatable :: r(:)
    if (flag) then
      allocate(r(5:7))
      r = [4, 5, 6]
    end if
  end function
  subroutine chk_s(x, tag)
    real(8), value, optional :: x
    integer, intent(out) :: tag
    if (present(x)) then
      tag = nint(x)
    else
      tag = -1
    end if
  end subroutine
  subroutine chk_a(x, tag)
    real(8), value, optional :: x(:)
    integer, intent(out) :: tag
    if (present(x)) then
      tag = size(x) * 100 + nint(sum(x))
    else
      tag = -2
    end if
  end subroutine
  subroutine chk_e(x, tag)
    real(8), value, optional :: x(3)
    integer, intent(out) :: tag
    if (present(x)) then
      tag = nint(x(1) + x(2) + x(3))
    else
      tag = -3
    end if
  end subroutine
  subroutine fwd_opt(opt_i, opt_v, opt_a, t1, t2, t3, t4)
    integer(4), optional :: opt_i
    integer(4), value, optional :: opt_v
    integer(4), optional :: opt_a(:)
    integer, intent(out) :: t1, t2, t3, t4
    call chk_s(opt_i, t1)
    call chk_s(opt_v, t2)
    call chk_a(opt_a, t3)
    call chk_e(opt_a, t4)
  end subroutine
  elemental real(8) function ef_opt(u, y)
    real(8), intent(in) :: u
    real(8), value, optional :: y
    if (present(y)) then
      ef_opt = u + y
    else
      ef_opt = u * 10.0d0
    end if
  end function
end module m_r31

program r31_all
  use m_r31
  implicit none
  intrinsic :: dabs
  abstract interface
    real(8) function r8_fn(x)
      real(8), intent(in) :: x
    end function
  end interface
  procedure(r8_fn), pointer :: fn_p
  type(rbox) :: b(2)
  integer(4), allocatable :: sa, arr(:)
  integer(4), pointer :: sp => null(), pa(:) => null()
  real(8), pointer :: rp => null(), rpa(:) => null()
  integer(4), target :: stgt = 9, atgt(3) = [2, 3, 4]
  character(len=:), pointer :: cp_def
  character(len=5), target :: cs5 = 'hello'
  real(8) :: a(3), r(3)
  logical :: m(3)
  integer :: i, t1, t2, t3, t4, out, hit, u, iv
  character(len=8) :: lines(2)

  ! 1. P3-1: FORALL allocatable array assignment with cross-type Cast preserves RHS LBOUND.
  allocate(arr(5:7))
  arr = [1, 2, 3]
  forall (i = 1:2)
    b(i)%a = arr
  end forall
  if (lbound(b(1)%a, 1) /= 5 .or. ubound(b(1)%a, 1) /= 7) stop 1
  if (abs(b(1)%a(5) - 1.0d0) > 1.0d-12 .or. abs(b(2)%a(7) - 3.0d0) > 1.0d-12) stop 2
  deallocate(b(1)%a, b(2)%a)
  forall (i = 1:2)
    b(i)%a = get_iptr()
  end forall
  if (lbound(b(1)%a, 1) /= 1 .or. ubound(b(1)%a, 1) /= 3 .or. abs(b(1)%a(1) - 10.0d0) > 1.0d-12) stop 3
  deallocate(arr)

  ! 2. P3-2: Cross-type Cast on VALUE, OPTIONAL actuals (absent/unallocated/null vs present).
  call chk_s(sa, t1)
  call chk_s(sp, t2)
  call chk_s(null(rp), t3)
  call chk_s(make_i4(.false.), t4)
  if (t1 /= -1 .or. t2 /= -1 .or. t3 /= -1 .or. t4 /= -1) stop 4

  call chk_a(arr, t1)
  call chk_a(pa, t2)
  call chk_a(null(rpa), t3)
  call chk_a(make_iarr(.false.), t4)
  if (t1 /= -2 .or. t2 /= -2 .or. t3 /= -2 .or. t4 /= -2) stop 5

  call chk_e(arr, t1)
  call chk_e(pa, t2)
  call chk_e(null(rpa), t3)
  call chk_e(make_iarr(.false.), t4)
  if (t1 /= -3 .or. t2 /= -3 .or. t3 /= -3 .or. t4 /= -3) stop 6

  call fwd_opt(t1=t1, t2=t2, t3=t3, t4=t4)
  if (t1 /= -1 .or. t2 /= -1 .or. t3 /= -2 .or. t4 /= -3) stop 7

  a = [1.0d0, 2.0d0, 3.0d0]
  m = [.true., .false., .true.]
  r = ef_opt(a, sa)
  if (abs(r(1) - 10.0d0) > 1.0d-12 .or. abs(r(3) - 30.0d0) > 1.0d-12) stop 8
  r = ef_opt(a, arr)
  if (abs(r(2) - 20.0d0) > 1.0d-12) stop 9
  r = 0.0d0
  where (m) r = ef_opt(a, sa)
  if (abs(r(1) - 10.0d0) > 1.0d-12 .or. abs(r(2)) > 1.0d-12 .or. abs(r(3) - 30.0d0) > 1.0d-12) stop 10

  allocate(sa)
  sa = 12
  sp => stgt
  allocate(arr(5:7))
  arr = [1, 2, 3]
  pa => atgt
  call chk_s(sa, t1)
  call chk_s(sp, t2)
  call chk_s(make_i4(.true.), t3)
  if (t1 /= 12 .or. t2 /= 9 .or. t3 /= 17) stop 11
  call chk_a(arr, t1)
  call chk_a(pa, t2)
  call chk_a(make_iarr(.true.), t3)
  if (t1 /= 306 .or. t2 /= 309 .or. t3 /= 315) stop 12
  call chk_e(arr, t1)
  call chk_e(pa, t2)
  call chk_e(make_iarr(.true.), t3)
  if (t1 /= 6 .or. t2 /= 9 .or. t3 /= 15) stop 13
  call fwd_opt(sa, sp, arr, t1, t2, t3, t4)
  if (t1 /= 12 .or. t2 /= 9 .or. t3 /= 306 .or. t4 /= 6) stop 14
  r = ef_opt(a, sa)
  if (abs(r(1) - 13.0d0) > 1.0d-12 .or. abs(r(3) - 15.0d0) > 1.0d-12) stop 15
  r = ef_opt(a, arr)
  if (abs(r(1) - 2.0d0) > 1.0d-12 .or. abs(r(3) - 6.0d0) > 1.0d-12) stop 16
  r = 0.0d0
  where (m) r = ef_opt(a, arr)
  if (abs(r(1) - 2.0d0) > 1.0d-12 .or. abs(r(2)) > 1.0d-12 .or. abs(r(3) - 6.0d0) > 1.0d-12) stop 17

  ! 3. P2-2 valid generic alternate-return disambiguation.
  call alt_gen(5, out)
  if (out /= 105) stop 18
  hit = 0
  call alt_gen(5, out, *101)
  stop 19
101 hit = hit + 1
  if (out /= 205) stop 20
  call alt_gen(2, out, *102, *103)
  stop 21
102 stop 22
103 hit = hit + 2
  if (out /= 302 .or. hit /= 3) stop 23

  ! 4. P2-1 + P2-3 + P3-Simp 2 valid paths.
  cp_def => cs5
  if (.not. associated(cp_def, cs5) .or. .not. associated(sp, stgt)) stop 24
  fn_p => dabs
  if (abs(fn_p(-6.5d0) - 6.5d0) > 1.0d-12) stop 25
  lines(1) = 'bad'
  lines(2) = '123'
  hit = 0
  block
    integer, allocatable :: blk_tmp(:)
    allocate(blk_tmp(4))
    read(lines, *, err=201) iv
    stop 26
  end block
201 hit = hit + 1
  open(newunit=u, status='scratch')
  read(u, *, end=202) iv
  stop 27
202 hit = hit + 2
  close(u)
  if (hit /= 3) stop 28

  stop 311
end program r31_all
"#;
    assert_eq!(run_all(exec_src), 311);
}

#[test]
fn adversarial_round32_sema_modfile_and_irgen() {
    let invalid_cases: &[(&str, &str)] = &[
        // P2-1: Positional alternate-return and keyword ordering.
        (
            "p2_1_alt_wrong_pos",
            r#"
program p
  call s(*10, 42)
  stop
10 continue
contains
  subroutine s(x, *)
    integer, intent(in) :: x
    if (x > 0) return 1
  end subroutine
end program
"#,
        ),
        (
            "p2_1_alt_after_kw",
            r#"
program p
  call s(x=42, *10)
  stop
10 continue
contains
  subroutine s(x, *)
    integer, intent(in) :: x
    if (x > 0) return 1
  end subroutine
end program
"#,
        ),
        (
            "p2_1_alt_omitted_before_alt",
            r#"
program p
  call s(*10)
  stop
10 continue
contains
  subroutine s(x, *)
    integer, intent(in), optional :: x
    if (present(x)) return 1
  end subroutine
end program
"#,
        ),
        (
            "p2_1_alt_generic_mismatch",
            r#"
program p
  interface g
    subroutine s1(x, *)
      integer, intent(in) :: x
    end subroutine
  end interface
  call g(*10, 1)
  stop
10 continue
end program
"#,
        ),
        (
            "p2_1_generic_pos_after_kw",
            r#"
program p
  interface g
    subroutine s1(x, y)
      integer, intent(in) :: x, y
    end subroutine
  end interface
  call g(y=2, 1)
end program
"#,
        ),
        // P2-3a: BLOCK reverse-order conflicts with INTERFACE bodies.
        (
            "p2_3a_block_iface_before_var",
            r#"
program p
  block
    interface
      subroutine f()
      end subroutine
    end interface
    integer :: f
  end block
end program
"#,
        ),
        (
            "p2_3a_block_iface_before_param",
            r#"
program p
  block
    interface
      subroutine f()
      end subroutine
    end interface
    integer, parameter :: f = 1
  end block
end program
"#,
        ),
        (
            "p2_3a_block_iface_before_proc_ptr",
            r#"
program p
  block
    interface
      subroutine f()
      end subroutine
    end interface
    procedure(f), pointer :: f
  end block
end program
"#,
        ),
        (
            "p2_3a_block_iface_before_ext",
            r#"
program p
  block
    interface
      subroutine f()
      end subroutine
    end interface
    external :: f
  end block
end program
"#,
        ),
        (
            "p2_3a_block_iface_before_intr",
            r#"
program p
  block
    interface
      subroutine f()
      end subroutine
    end interface
    intrinsic :: f
  end block
end program
"#,
        ),
        (
            "p2_3a_block_iface_before_save",
            r#"
program p
  block
    interface
      subroutine f()
      end subroutine
    end interface
    save :: f
  end block
end program
"#,
        ),
        (
            "p2_3a_block_iface_before_dim",
            r#"
program p
  block
    interface
      subroutine f()
      end subroutine
    end interface
    dimension :: f(5)
  end block
end program
"#,
        ),
        (
            "p2_3a_block_iface_before_data",
            r#"
program p
  block
    interface
      subroutine f()
      end subroutine
    end interface
    data f /1/
  end block
end program
"#,
        ),
        // P2-3b: EXTERNAL + INTERFACE body in all 3 scopes.
        (
            "p2_3b_mod_ext_iface_body",
            r#"
module m
  real, external :: f
  interface
    integer function f()
    end function
  end interface
end module
"#,
        ),
        (
            "p2_3b_proc_ext_iface_body",
            r#"
program p
  external :: f
  interface
    subroutine f()
    end subroutine
  end interface
end program
"#,
        ),
        (
            "p2_3b_block_ext_iface_body",
            r#"
program p
  block
    external :: f
    interface
      subroutine f()
      end subroutine
    end interface
  end block
end program
"#,
        ),
        // P2-3c: INTERFACE body / PROCEDURE colliding with proc_name or result_name.
        (
            "p2_3c_iface_collides_sub",
            r#"
subroutine s()
  interface
    subroutine s()
    end subroutine
  end interface
end subroutine
"#,
        ),
        (
            "p2_3c_proc_collides_sub",
            r#"
subroutine s()
  procedure() :: s
end subroutine
"#,
        ),
        (
            "p2_3c_iface_collides_result",
            r#"
function f() result(r)
  interface
    subroutine r()
    end subroutine
  end interface
  r = 1.0
end function
"#,
        ),
        (
            "p2_3c_proc_ptr_collides_func_with_result",
            r#"
function f() result(r)
  real :: r
  procedure(real), pointer :: f
  r = 1.0
end function
"#,
        ),
        (
            "p2_3c_non_ptr_proc_collides_result",
            r#"
function f() result(r)
  procedure(real) :: r
  r = 1.0
end function
"#,
        ),
        // P2-3d: Non-dummy EXTERNAL array/pointer inside INTERFACE body.
        (
            "p2_3d_iface_body_ext_ptr",
            r#"
module m
  interface
    subroutine s()
      real, external, pointer :: h
    end subroutine
  end interface
end module
"#,
        ),
        (
            "p2_3d_iface_body_ext_dim",
            r#"
module m
  interface
    subroutine s()
      real, external, dimension(3) :: g
    end subroutine
  end interface
end module
"#,
        ),
        // P2-3e: Executable-body DATA targeting derived type or procedure.
        (
            "p2_3e_body_data_type",
            r#"
program p
  type :: t
    integer :: a
  end type
  continue
  data t /1/
end program
"#,
        ),
        (
            "p2_3e_body_data_contains",
            r#"
program p
  continue
  data foo /1/
contains
  subroutine foo()
  end subroutine
end program
"#,
        ),
        (
            "p2_3e_body_data_iface",
            r#"
program p
  interface
    subroutine foo()
    end subroutine
  end interface
  continue
  data foo /1/
end program
"#,
        ),
        // P2-3f: POINTER+TARGET and SAVE on dummy/result.
        (
            "p2_3f_mod_ptr_target_inline",
            r#"
module m
  integer, pointer, target :: p
end module
"#,
        ),
        (
            "p2_3f_mod_ptr_target_standalone",
            r#"
module m
  pointer :: p
  target :: p
end module
"#,
        ),
        (
            "p2_3f_mod_proc_ptr_target",
            r#"
module m
  abstract interface
    subroutine s()
    end subroutine
  end interface
  procedure(s), pointer, target :: fp
end module
"#,
        ),
        (
            "p2_3f_proc_ptr_target",
            r#"
program p
  integer, pointer :: x
  target :: x
end program
"#,
        ),
        (
            "p2_3f_block_ptr_target",
            r#"
program p
  block
    integer, pointer, target :: x
  end block
end program
"#,
        ),
        (
            "p2_3f_iface_ptr_target",
            r#"
module m
  interface
    subroutine s(x)
      integer, pointer, target :: x
    end subroutine
  end interface
end module
"#,
        ),
        (
            "p2_3f_save_on_dummy",
            r#"
subroutine s(x)
  integer, save :: x
  x = 1
end subroutine
"#,
        ),
        (
            "p2_3f_save_on_result",
            r#"
function f() result(r)
  integer :: r
  save :: r
  r = 1
end function
"#,
        ),
        (
            "p2_3f_iface_save_on_dummy",
            r#"
module m
  interface
    subroutine s(x)
      integer, save :: x
    end subroutine
  end interface
end module
"#,
        ),
        // P2-4: CALL on non-subroutines.
        (
            "p2_4_call_local_var",
            r#"
program p
  integer :: x
  x = 1
  call x()
end program
"#,
        ),
        (
            "p2_4_call_param",
            r#"
program p
  integer, parameter :: k = 1
  call k()
end program
"#,
        ),
        (
            "p2_4_call_derived_type",
            r#"
program p
  type :: t
    integer :: a
  end type
  call t()
end program
"#,
        ),
        (
            "p2_4_call_intrinsic_fn",
            r#"
program p
  intrinsic :: sin
  call sin(1.0)
end program
"#,
        ),
        (
            "p2_4_call_stmt_func",
            r#"
program p
  integer :: sf, x
  sf(x) = x + 1
  call sf(1)
end program
"#,
        ),
        // P2-5: Implicit variable shadowing non-variable entities.
        (
            "p2_5_assign_func_with_result",
            r#"
function f(x) result(r)
  integer :: x, r
  f = x + 1
  r = 0
end function
"#,
        ),
        (
            "p2_5_assign_subroutine_name",
            r#"
subroutine s()
  s = 1
end subroutine
"#,
        ),
        (
            "p2_5_assign_derived_type",
            r#"
program p
  type :: t
    integer :: a
  end type
  t = 5
end program
"#,
        ),
        (
            "p2_5_assign_external",
            r#"
program p
  external :: sub
  sub = 5
end program
"#,
        ),
        (
            "p2_5_assign_intrinsic",
            r#"
program p
  intrinsic :: sin
  sin = 5.0
end program
"#,
        ),
        (
            "p2_5_assign_contains_proc",
            r#"
program p
  foo = 5
contains
  subroutine foo()
  end subroutine
end program
"#,
        ),
        (
            "p2_5_assign_stmt_func",
            r#"
program p
  sf(x) = x + 1.0
  sf = 2.0
end program
"#,
        ),
        // P2-6: IMPLICIT NONE undeclared function calls & INTRINSIC sub as fn.
        (
            "p2_6_implicit_none_typo_fn",
            r#"
program p
  implicit none
  integer :: arr(5), x
  x = ar(1)
end program
"#,
        ),
        (
            "p2_6_implicit_none_untyped_ext",
            r#"
program p
  implicit none
  external :: f
  real :: x
  x = f(1)
end program
"#,
        ),
        (
            "p2_6_implicit_none_untyped_dummy_proc",
            r#"
subroutine s(f)
  implicit none
  external :: f
  real :: x
  x = f(1)
end subroutine
"#,
        ),
        (
            "p2_6_implicit_none_untyped_proc_ptr",
            r#"
program p
  implicit none
  procedure(), pointer :: fp
  real :: x
  x = fp(1)
end program
"#,
        ),
        (
            "p2_6_intrinsic_sub_as_fn",
            r#"
program p
  intrinsic :: random_number
  real :: x, y
  x = random_number(y)
end program
"#,
        ),
        // P2-7: Derived-type component attributes, non-TypeDecl stmts, BIND(C)+SEQUENCE.
        (
            "p2_7_bind_c_and_sequence",
            r#"
program p
  type, bind(c) :: t
    sequence
    integer :: a
  end type
end program
"#,
        ),
        (
            "p2_7_comp_param_attr",
            r#"
program p
  type :: t
    integer, parameter :: k = 5
  end type
end program
"#,
        ),
        (
            "p2_7_comp_intent_attr",
            r#"
program p
  type :: t
    integer, intent(in) :: i
  end type
end program
"#,
        ),
        (
            "p2_7_comp_external_attr",
            r#"
program p
  type :: t
    integer, external :: f
  end type
end program
"#,
        ),
        (
            "p2_7_comp_contiguous_non_ptr",
            r#"
program p
  type :: t
    integer, contiguous :: a(3)
  end type
end program
"#,
        ),
        (
            "p2_7_comp_common_stmt",
            r#"
program p
  type :: t
    integer :: a
    common /blk/ c
  end type
end program
"#,
        ),
    ];

    for (name, src) in invalid_cases {
        assert!(
            compile_source(src).is_err(),
            "Round 32 invalid case `{name}` should have failed semantic analysis"
        );
    }

    // P2-Simp 3: intrinsic subroutine with `*label` emits exactly one diagnostic.
    let intr_alt_err = compile_source(
        r#"
program p
  real :: x
  call random_number(x, *10)
10 continue
end program
"#,
    )
    .expect_err("random_number with *10 must fail");
    assert_eq!(
        intr_alt_err.len(),
        1,
        "expected 1 error, got: {intr_alt_err:?}"
    );

    // P2-2: Generic INTERFACE body in MODULE is exported as a visible specific procedure in .mod.
    let mod_src = r#"
module r32_gen_mod
  implicit none
  interface my_gen
    integer function r32_ext_sum(a)
      integer, intent(in) :: a(:)
    end function
  end interface
end module r32_gen_mod
"#;
    let parsed_mod = parse(mod_src, SourceForm::Free).expect("parse r32_gen_mod");
    let (_, ifaces) = analyze_units(
        &[SourceUnit {
            file_name: String::from("r32_gen_mod.f90"),
            external_only: false,
            file: parsed_mod,
        }],
        SemaOptions::default(),
    )
    .expect("analyze r32_gen_mod");
    let m = ifaces
        .iter()
        .find(|i| i.name == "r32_gen_mod")
        .expect("r32_gen_mod");
    assert!(
        m.procs.contains_key("r32_ext_sum"),
        "specific body in generic INTERFACE must be exported in .mod"
    );
    let ser = serialize_mod(m);
    let decoded = deserialize_mod(&ser).expect("decode r32_gen_mod");
    assert!(decoded.procs.contains_key("r32_ext_sum"));

    let exec_src = r#"
integer function r32_ext_sum(a)
  implicit none
  integer, intent(in) :: a(:)
  r32_ext_sum = sum(a) + size(a) * 10
end function r32_ext_sum

subroutine r32_blk_add(x, y)
  implicit none
  integer, intent(in) :: x
  integer, intent(out) :: y
  y = x * 3 + 1
end subroutine r32_blk_add

module r32_mod
  use ieee_arithmetic
  implicit none
  type :: r32_box
    integer :: v = -1
    integer :: clen = -1
  end type
  interface my_gen
    integer function r32_ext_sum(a)
      integer, intent(in) :: a(:)
    end function
  end interface
  interface alt_pos_gen
    module procedure alt_s1, alt_s2
  end interface
  interface assignment(=)
    module procedure assign_box_elem_i, assign_box_arr_opt, assign_box_ptr_opt, assign_box_char_opt
  end interface
contains
  subroutine alt_s1(x, *, out)
    integer, intent(in) :: x
    integer, intent(out) :: out
    out = x + 100
    return 1
  end subroutine

  subroutine alt_s2(*, x, out)
    integer, intent(in) :: x
    integer, intent(out) :: out
    out = x + 200
    return 1
  end subroutine

  elemental subroutine assign_box_elem_i(lhs, rhs)
    type(r32_box), intent(out) :: lhs
    integer, intent(in), optional :: rhs
    if (present(rhs)) then
      lhs%v = rhs + 10
    else
      lhs%v = 0
    end if
    lhs%clen = 0
  end subroutine

  subroutine assign_box_arr_opt(lhs, rhs)
    type(r32_box), intent(out) :: lhs
    integer, intent(in), optional :: rhs(:)
    if (present(rhs)) then
      lhs%v = sum(rhs) + size(rhs) * 100
    else
      lhs%v = -7
    end if
    lhs%clen = 0
  end subroutine

  subroutine assign_box_ptr_opt(lhs, rhs)
    type(r32_box), intent(out) :: lhs
    real(8), pointer, intent(in), optional :: rhs(:)
    if (present(rhs)) then
      if (associated(rhs)) then
        lhs%v = int(sum(rhs)) + 1000
      else
        lhs%v = 500
      end if
    else
      lhs%v = -9
    end if
    lhs%clen = 0
  end subroutine

  subroutine assign_box_char_opt(lhs, rhs)
    type(r32_box), intent(out) :: lhs
    character(len=*), intent(in), optional :: rhs
    if (present(rhs)) then
      lhs%v = iachar(rhs(1:1))
      lhs%clen = len(rhs)
    else
      lhs%v = -5
      lhs%clen = 0
    end if
  end subroutine

  subroutine run_forall_ref(a, opt_x, opt_c, opt_arr, opt_p)
    type(r32_box), intent(inout) :: a(2)
    integer, intent(in), optional :: opt_x
    character(len=*), intent(in), optional :: opt_c
    integer, intent(in), optional :: opt_arr(:)
    real(8), pointer, intent(in), optional :: opt_p(:)
    integer :: i
    forall (i = 1:2)
      a(i) = opt_x
    end forall
    if (present(opt_x)) then
      if (any(a%v /= opt_x + 10)) stop 1
    else
      if (any(a%v /= 0)) stop 2
    end if
    forall (i = 1:2)
      a(i) = opt_c
    end forall
    if (present(opt_c)) then
      if (any(a%v /= iachar('Z')) .or. any(a%clen /= 3)) stop 3
    else
      if (any(a%v /= -5)) stop 4
    end if
    forall (i = 1:2)
      a(i) = opt_arr
    end forall
    if (present(opt_arr)) then
      if (any(a%v /= 306)) stop 5
    else
      if (any(a%v /= -7)) stop 6
    end if
    forall (i = 1:2)
      a(i) = opt_p
    end forall
    if (present(opt_p)) then
      if (associated(opt_p)) then
        if (any(a%v /= 1006)) stop 7
      else
        if (any(a%v /= 500)) stop 8
      end if
    else
      if (any(a%v /= -9)) stop 9
    end if
  end subroutine

  subroutine run_forall_val(a, opt_x)
    type(r32_box), intent(inout) :: a(2)
    integer, value, optional :: opt_x
    integer :: i
    forall (i = 1:2)
      a(i) = opt_x
    end forall
    if (present(opt_x)) then
      if (any(a%v /= opt_x + 10)) stop 10
    else
      if (any(a%v /= 0)) stop 11
    end if
  end subroutine

  subroutine run_forall_elem_arr(a, opt_arr)
    type(r32_box), intent(inout) :: a(2, 2)
    integer, intent(in), optional :: opt_arr(2)
    integer :: i
    forall (i = 1:2)
      a(i, :) = opt_arr
    end forall
    if (present(opt_arr)) then
      if (a(1, 1)%v /= 15 .or. a(2, 2)%v /= 17) stop 12
    else
      if (any(a%v /= 0)) stop 13
    end if
  end subroutine

  subroutine chk_char_ptr(p, exp_assoc, exp_len, exp_str)
    character(len=:), pointer, intent(in) :: p
    logical, intent(in) :: exp_assoc
    integer, intent(in) :: exp_len
    character(len=*), intent(in) :: exp_str
    if (associated(p) .neqv. exp_assoc) stop 20
    if (exp_assoc) then
      if (len(p) /= exp_len .or. p /= exp_str) stop 21
    end if
  end subroutine

  subroutine chk_char_ptr_opt(p, exp_pres, exp_assoc, exp_len)
    character(len=:), pointer, intent(in), optional :: p
    logical, intent(in) :: exp_pres, exp_assoc
    integer, intent(in) :: exp_len
    if (present(p) .neqv. exp_pres) stop 22
    if (exp_pres) then
      if (associated(p) .neqv. exp_assoc) stop 23
      if (exp_assoc .and. len(p) /= exp_len) stop 24
    end if
  end subroutine

  subroutine fwd_char_alloc(s, exp_pres)
    character(len=5), allocatable, target, intent(in), optional :: s
    logical, intent(in) :: exp_pres
    call chk_char_ptr_opt(s, exp_pres, exp_pres, 5)
  end subroutine

  subroutine test_dyn_char_alloc(n)
    integer, intent(in) :: n
    character(len=n), allocatable, target :: ds
    allocate(ds)
    ds = 'abcd'
    call chk_char_ptr(ds, .true., 4, 'abcd')
    deallocate(ds)
  end subroutine

  real function ret_seven()
    ret_seven = 7.0
  end function

  function get_fp() result(r)
    procedure(real), pointer :: r
    r => ret_seven
  end function
end module r32_mod

program r32_all
  use r32_mod
  use ieee_arithmetic
  implicit none
  type(r32_box) :: a(2), a2(2, 2)
  integer :: arr(3), ea(2), out, hit, bv
  real(8), target :: rt(3)
  real(8), pointer :: rp(:)
  character(len=5), allocatable, target :: ca
  character(len=5), target :: ct
  character(len=5), pointer :: cp
  real(4) :: f4(2), m4, f4_2d(2, 2), r4(2), z4, ninf4, pinf4
  real(8) :: f8(2), m8, f8_2d(2, 2), r8(2), z8, ninf8, pinf8
  logical :: mf(2)
  procedure(real), pointer :: fp

  ! 1. P2-1: Positional alternate-return overload disambiguation.
  hit = 0
  call alt_pos_gen(5, *101, out)
  stop 30
101 hit = hit + 1
  if (out /= 105) stop 31
  call alt_pos_gen(*102, 5, out)
  stop 32
102 hit = hit + 2
  if (out /= 205 .or. hit /= 3) stop 33

  ! 2. P2-2: Direct call to specific procedure inside generic INTERFACE.
  arr = [1, 2, 3]
  if (r32_ext_sum(arr) /= 36 .or. my_gen(arr) /= 36) stop 34

  ! 3. P2-3a: Forward-referenced INTERFACE body in BLOCK generic INTERFACE.
  bv = 0
  block
    interface g_blk
      procedure :: r32_blk_add
    end interface
    interface
      subroutine r32_blk_add(x, y)
        integer, intent(in) :: x
        integer, intent(out) :: y
      end subroutine
    end interface
    call g_blk(10, bv)
    if (bv /= 31) stop 35
    call r32_blk_add(4, bv)
    if (bv /= 13) stop 36
  end block

  ! 4. P2-3c: Valid function returning PROCEDURE, POINTER via RESULT.
  fp => get_fp()
  if (abs(fp() - 7.0) > 1.0e-6) stop 37

  ! 5. P3-1: FORALL defined assignment with absent and present OPTIONAL RHS.
  call run_forall_ref(a)
  call run_forall_val(a)
  call run_forall_val(a, 14)
  rt = [1.0d0, 2.0d0, 3.0d0]
  nullify(rp)
  call run_forall_ref(a, 9, 'ZXY', arr, rp)
  rp => rt
  call run_forall_ref(a, 9, 'ZXY', arr, rp)
  ea = [5, 7]
  call run_forall_elem_arr(a2)
  call run_forall_elem_arr(a2, ea)

  ! 6. P3-2: Non-deferred CHARACTER ALLOCATABLE/POINTER to CHARACTER(len=:), POINTER, INTENT(IN).
  allocate(ca)
  ca = 'hello'
  call chk_char_ptr(ca, .true., 5, 'hello')
  call fwd_char_alloc(ca, .true.)
  call fwd_char_alloc(exp_pres=.false.)
  deallocate(ca)
  ct = 'world'
  cp => ct
  call chk_char_ptr(cp, .true., 5, 'world')
  nullify(cp)
  call chk_char_ptr(cp, .false., 0, '')
  call test_dyn_char_alloc(4)

  ! 7. P3-3: MAXVAL/MINVAL on REAL(4)/REAL(8) arrays with -Inf/+Inf (full, DIM, empty/masked).
  z4 = 0.0
  ninf4 = -1.0 / z4
  pinf4 = 1.0 / z4
  z8 = 0.0d0
  ninf8 = -1.0d0 / z8
  pinf8 = 1.0d0 / z8

  f4 = ninf4
  m4 = maxval(f4)
  if (ieee_is_finite(m4) .or. m4 > 0.0) stop 40
  f4 = pinf4
  m4 = minval(f4)
  if (ieee_is_finite(m4) .or. m4 < 0.0) stop 41

  f8 = ninf8
  m8 = maxval(f8)
  if (ieee_is_finite(m8) .or. m8 > 0.0d0) stop 42
  mf = [.false., .false.]
  if (maxval(f8, mask=mf) /= -huge(0.0d0)) stop 43
  f8 = pinf8
  m8 = minval(f8)
  if (ieee_is_finite(m8) .or. m8 < 0.0d0) stop 44
  if (minval(f8, mask=mf) /= huge(0.0d0)) stop 45

  f4_2d(:, 1) = ninf4
  f4_2d(:, 2) = [ninf4, -2.5]
  r4 = maxval(f4_2d, dim=1)
  if (ieee_is_finite(r4(1)) .or. abs(r4(2) + 2.5) > 1.0e-6) stop 46

  f8_2d(:, 1) = pinf8
  f8_2d(:, 2) = [pinf8, 3.25d0]
  r8 = minval(f8_2d, dim=1)
  if (ieee_is_finite(r8(1)) .or. abs(r8(2) - 3.25d0) > 1.0d-12) stop 47

  stop 320
end program r32_all
"#;
    assert_eq!(run_all(exec_src), 320);
}
