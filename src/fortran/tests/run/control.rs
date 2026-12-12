//! Control flow: DO, IF, SELECT CASE, GO TO, BLOCK, and ASSOCIATE.

use super::*;

#[test]
#[cfg(feature = "std")]
fn arithmetic_loops_and_select_case() {
    let src = r#"
        program test_ctrl
          implicit none
          integer :: i, s, acc
          s = 0
          do i = 1, 10
             if (i == 4) cycle
             if (i == 9) exit
             s = s + i
          end do
          ! 1+2+3+5+6+7+8 = 32
          acc = 0
          do i = 10, 1, -3
             acc = acc + i
          end do
          ! 10 + 7 + 4 + 1 = 22
          select case (s)
          case (1:30)
             acc = acc + 100
          case (32)
             acc = acc + 10
          case default
             acc = acc + 200
          end select
          ! 32 + 22 + 10 = 64
          stop s + acc
        end program test_ctrl
    "#;
    assert_eq!(run_all(src), 64);
}

#[test]
#[cfg(feature = "std")]
fn implicit_type_ranges_keyword_construct_names_and_type_spec_allocate() {
    // Bare IMPLICIT type specifiers, a derived type-spec in ALLOCATE and array constructors,
    // `IF (c) then = v`, and construct names spelled as keywords.
    let src_fe = r#"
program keyword_names
  implicit integer (a-h)
  implicit real (o-z)
  implicit logical (l)
  implicit character (s)
  type :: pt
    integer :: x, y
  end type pt
  type(pt), allocatable :: p, arr(:)
  integer :: then, acc

  a = 10
  x = 2.5
  lflag = .true.
  s = 'Z'
  if (a /= 10 .or. nint(x * 2.0) /= 5 .or. .not. lflag .or. s /= 'Z') stop 1

  then = 0
  if (a > 5) then = 42
  if (then /= 42) stop 2

  acc = 0
  type: if (then == 42) then
    use: do i = 1, 3
      interface: block
        integer :: k
        k = i * 2
        acc = acc + k
      end block interface
    end do use
  end if type
  if (acc /= 12) stop 3

  allocate(pt :: p)
  p = pt(7, 8)
  if (p%x + p%y /= 15) stop 4
  deallocate(p)

  arr = [ pt :: pt(1, 2), pt(3, 4) ]
  if (size(arr) /= 2 .or. arr(2)%x + arr(2)%y /= 7) stop 5
  deallocate(arr)

  stop 81
end program keyword_names
"#;
    assert_eq!(run_all(src_fe), 81);
}

#[test]
#[cfg(feature = "std")]
fn label_jumps_out_of_block_forall_masks_and_unpack() {
    let src = concat!(
        r#"
module m_dyn
  implicit none
  type :: box_alloc
    integer, allocatable :: val
  end type box_alloc
contains
  subroutine check_dyn_char_dummy(s, sv, n, out_len, out_val)
    integer, intent(inout) :: n
    character(len=n), intent(inout) :: s
    character(len=n), value :: sv
    integer, intent(out) :: out_len
    character(len=6), intent(out) :: out_val
    ! Mutating n inside callee must not change LEN(s) or LEN(sv) evaluated on entry.
    n = 99
    out_len = len(s) * 100 + len(sv)
    s = 'xy'
    out_val = sv
  end subroutine check_dyn_char_dummy

  subroutine check_local_scalar_arr_init(k, out_sum)
    integer, intent(in) :: k
    integer, intent(out) :: out_sum
    integer :: a(4) = k + 3
    out_sum = sum(a)
  end subroutine check_local_scalar_arr_init

  elemental integer function add_opt(a, b)
    integer, intent(in) :: a
    integer, intent(in), optional :: b
    if (present(b)) then
      add_opt = a + b
    else
      add_opt = a * 10
    end if
  end function add_opt

  elemental integer function add_opt_first(a, b)
    integer, intent(in), optional :: a
    integer, intent(in) :: b
    if (present(a)) then
      add_opt_first = a + b
    else
      add_opt_first = b * 100
    end if
  end function add_opt_first

  subroutine wrap_elem_opt_scalar(x, y, out)
    integer, intent(in) :: x(:)
    integer, intent(in), optional :: y
    integer, intent(out) :: out(:)
    out = add_opt(x, y)
  end subroutine wrap_elem_opt_scalar

  subroutine wrap_elem_opt_array(x, y, out1, out2)
    integer, intent(in) :: x(:)
    integer, intent(in), optional :: y(:)
    integer, intent(out) :: out1(:), out2(:)
    out1 = add_opt(x, y)
    out2 = add_opt_first(y, x)
  end subroutine wrap_elem_opt_array

  subroutine forall_dyn_char(n, arr)
    integer, intent(in) :: n
    character(len=n), intent(inout) :: arr(3)
    integer :: i
    forall (i = 1:3)
      arr(i) = arr(4 - i)
    end forall
  end subroutine forall_dyn_char
end module m_dyn

program block_exits
  use m_dyn
  implicit none
  integer :: n, out_len, s_sum, i, acc, val_read
  character(len=6) :: s6, sv6, out_val
  character(len=3) :: carr(3)
  integer :: m1(3), m2(3), a_in(3), b_in(3), mat(3, 2)
  logical :: mask(4), umask(2, 2)
  integer :: fa(4), fb(4)
  real(8) :: ufield(2, 2), ures(2, 2), ures2(2, 2)
  type(box_alloc) :: boxes(3)
  character(len=256) :: wide_buf
  character(len=4) :: short_a, short_b
  character(len=4) :: pfx = 'ab  '
  character(len=32) :: u8_buf

  ! 1. CHARACTER(LEN=n) dummy length (non-VALUE and VALUE) evaluated once on entry.
  n = 4
  s6 = 'abcdef'
  sv6 = '123456'
  call check_dyn_char_dummy(s6, sv6, n, out_len, out_val)
  if (n /= 99 .or. out_len /= 404) stop 1
  if (s6 /= 'xy  ef' .or. out_val /= '1234  ') stop 2

  ! 2. Non-constant scalar initializer broadcast for local array.
  call check_local_scalar_arr_init(5, s_sum)
  if (s_sum /= 32) stop 3

  ! 3. Arithmetic IF and computed GO TO with character temporaries in a long loop.
  acc = 0
  do i = 1, 5000
    if (len_trim(trim(pfx) // 'x') - 3) 10, 20, 30
 10 stop 4
 20 acc = acc + 1
    go to (40, 50), len_trim(trim(pfx) // 'y') - 2
 30 stop 5
 40 acc = acc + 1
    cycle
 50 stop 6
  end do
  if (acc /= 10000) stop 7

  ! 4. Label jumps (GO TO, computed GO TO, arithmetic IF, READ END=) exiting BLOCK unwind resources.
  open(unit=31, status='scratch')
  write(31, '(I4)') 42
  acc = 0
  do i = 1, 200
    rewind(31)
    block
      integer, allocatable :: tmp(:)
      integer :: auto_arr(16)
      allocate(tmp(16))
      tmp = i
      auto_arr = i
      if (mod(i, 4) == 0) goto 100
      if (mod(i, 4) == 1) goto (100, 100), 1
      if (mod(i, 4) == 2) then
        if (0) 100, 100, 100
      end if
      read(31, '(I4)', end=100) val_read
      read(31, '(I4)', end=100) val_read
      stop 8
    end block
100 acc = acc + 1
  end do
  close(31)
  if (acc /= 200) stop 9

  ! 5. FORALL: single mask evaluation across multi-stmt body, dynamic char, allocatable LHS, array LHS.
  mask = [.true., .false., .true., .false.]
  fa = [1, 2, 3, 4]
  fb = [10, 20, 30, 40]
  forall (i = 1:4, mask(i))
    mask(i) = .false.
    fa(i) = fa(i) + 100
    fb(i) = fb(i) + fa(i)
  end forall
  if (any(fa /= [101, 2, 103, 4]) .or. any(fb /= [111, 20, 133, 40])) stop 10

  carr = ['aaa', 'bbb', 'ccc']
  call forall_dyn_char(3, carr)
  if (carr(1) /= 'ccc' .or. carr(2) /= 'bbb' .or. carr(3) /= 'aaa') stop 11

  forall (i = 1:3)
    boxes(i)%val = i * 10
  end forall
  if (boxes(1)%val /= 10 .or. boxes(2)%val /= 20 .or. boxes(3)%val /= 30) stop 12
  do i = 1, 3
    deallocate(boxes(i)%val)
  end do

  mat(1, :) = [1, 2]
  mat(2, :) = [3, 4]
  mat(3, :) = [5, 6]
  forall (i = 1:3)
    mat(i, :) = mat(4 - i, :)
  end forall
  if (any(mat(1, :) /= [5, 6]) .or. any(mat(2, :) /= [3, 4]) .or. any(mat(3, :) /= [1, 2])) stop 13

  ! 6. OPTIONAL scalar and array dummies forwarded to ELEMENTAL procedure (present & absent).
  a_in = [1, 2, 3]
  b_in = [4, 5, 6]
  call wrap_elem_opt_scalar(a_in, 7, m1)
  if (any(m1 /= [8, 9, 10])) stop 14
  call wrap_elem_opt_scalar(a_in, out=m1)
  if (any(m1 /= [10, 20, 30])) stop 15
  call wrap_elem_opt_array(a_in, b_in, m1, m2)
  if (any(m1 /= [5, 7, 9]) .or. any(m2 /= [5, 7, 9])) stop 16
  call wrap_elem_opt_array(a_in, out1=m1, out2=m2)
  if (any(m1 /= [10, 20, 30]) .or. any(m2 /= [100, 200, 300])) stop 17

  ! 7. UNPACK with array and scalar FIELD.
  umask = reshape([.true., .false., .false., .true.], [2, 2])
  ufield = reshape([11.0_8, 22.0_8, 33.0_8, 44.0_8], [2, 2])
  ures = unpack([1.5_8, 2.5_8], umask, ufield)
  if (abs(ures(1, 1) - 1.5_8) > 1.0e-12_8 .or. abs(ures(2, 1) - 22.0_8) > 1.0e-12_8) stop 18
  if (abs(ures(1, 2) - 33.0_8) > 1.0e-12_8 .or. abs(ures(2, 2) - 2.5_8) > 1.0e-12_8) stop 19
  ures2 = unpack([1.5_8, 2.5_8], umask, 7.0_8)
  if (abs(ures2(2, 1) - 7.0_8) > 1.0e-12_8 .or. abs(ures2(1, 2) - 7.0_8) > 1.0e-12_8) stop 20

  ! 8. Wide formatted WRITE (> 128 bytes) does not truncate.
  write(wide_buf, '(I200)') 42
  if (len_trim(wide_buf) /= 200 .or. wide_buf(199:200) /= '42') stop 21

  ! 9. Aw formatted READ when w > LEN(var) on short records (ISO F90 9.4.4.4.2 & 10.5.2).
  open(unit=32, status='scratch')
  write(32, '(A)') 'abc'
  write(32, '(A)') 'abcde'
  rewind(32)
  read(32, '(A6)') short_a
  read(32, '(A6)') short_b
  close(32)
  if (short_a /= 'c   ' .or. short_b /= 'cde ') stop 22

  ! 10. UTF-8 literal in FORMAT preserves multibyte UTF-8 sequence.
  write(u8_buf, "('caf"#,
        "\u{00e9}",
        r#"=', I0)") 7
  if (len_trim(u8_buf) /= 7 .or. u8_buf(1:3) /= 'caf' .or. u8_buf(6:7) /= '=7') stop 23
  if (iachar(u8_buf(4:4)) /= 195 .or. iachar(u8_buf(5:5)) /= 169) stop 24

  stop 63
end program block_exits
"#
    );
    assert_eq!(run_all(src), 63);
}

/// INTRINSIC and EXTERNAL statements in a BLOCK declare procedures named like the enclosing
/// main program.
#[test]
#[cfg(feature = "std")]
fn block_intrinsic_and_external_statements_hide_main_program_name() {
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
subroutine twin(v)
  integer, intent(out) :: v
  v = 77
end subroutine
program twin
  implicit none
  integer :: v
  v = 0
  block
    external :: twin
    call twin(v)
  end block
  if (v /= 77) stop 1
  stop 13
end program twin
"#
        ),
        13
    );
}

#[test]
#[cfg(feature = "std")]
fn block_shadows_active_do_variable_and_character_case_ranges() {
    assert_eq!(
        run_all(
            r#"
subroutine check_dim_kw(u, v, kout)
  real, intent(in) :: u, v
  integer, intent(out) :: kout
  integer, parameter :: k_dim = kind(dim(x=u, y=v))
  kout = k_dim
end subroutine check_dim_kw

program shadow_and_case
  implicit none
  character(len=0), parameter :: empty_rep = repeat('', huge(1_8))
  character(len=0), parameter :: zero_rep = repeat('abc', 0)
  character(len=3, kind=1) :: ck1
  integer :: i, s, dk, sc
  if (len(empty_rep) /= 0 .or. len(zero_rep) /= 0) stop 1
  ck1 = char(65, kind=1) // 'bc'
  if (ck1 /= 'Abc') stop 2
  call check_dim_kw(3.0, 1.0, dk)
  if (dk /= 4) stop 3
  ! Active DO variable may still be shadowed inside BLOCK.
  s = 0
  do i = 1, 4
    block
      integer :: i
      i = 10
      s = s + i
    end block
    s = s + i
  end do
  if (s /= 50) stop 4
  ! SELECT CASE with character ranges and blank padding.
  sc = 0
  select case ('b ')
  case ('z':'a')
    sc = -1
  case ('a')
    sc = 1
  case ('b':'c')
    sc = 2
  end select
  if (sc /= 2) stop 5
  stop 500
end program shadow_and_case
"#
        ),
        500
    );
}

#[test]
#[cfg(feature = "std")]
fn block_scopes_generic_constructors_and_named_exit() {
    let src = r#"
module m_p1
  implicit none
  integer :: a
  integer, parameter :: n = 4
  dimension :: a(0:n-1)
  parameter (a = 7)
  integer, parameter :: sz = size(a)
end module m_p1

module m_gparent
  implicit none
  interface foo
    module procedure foo_impl
  end interface
  interface
    module function run_foo(x) result(r)
      integer, intent(in) :: x
      integer :: r
    end function run_foo
  end interface
contains
  integer function foo_impl(x)
    integer, intent(in) :: x
    foo_impl = x + 100
  end function foo_impl
end module m_gparent

submodule (m_gparent) m_gchild
contains
  module function run_foo(x) result(r)
    integer, intent(in) :: x
    integer :: r
    r = foo(x)
  end function run_foo

  integer function foo(x)
    integer, intent(in) :: x
    foo = x + 1
  end function foo
end submodule m_gchild

module m_c1
  integer :: cx = 42
end module m_c1

module m_c2
  use m_c1
  common /noclobber/ cx
end module m_c2

subroutine imp_param(out_len, out_k, out_ok)
  implicit character*5 (c), logical(1) (l)
  integer, intent(out) :: out_len, out_k, out_ok
  parameter (c = 'hi', l = .true.)
  out_len = len(c)
  out_k = kind(l)
  if (c == 'hi   ' .and. l) then
    out_ok = 1
  else
    out_ok = 0
  end if
end subroutine imp_param

program block_scopes
  use m_p1
  use m_gparent
  use m_c1
  implicit none
  type :: box
    integer :: x
  end type box

  integer :: pa
  integer, parameter :: pn = 4
  dimension :: pa(0:pn-1)
  parameter (pa = 9)
  integer, parameter :: psz = size(pa)

  real :: rc = (3.5, 4.5)
  real(8) :: dc
  data dc / (2.25d0, 9.0d0) /

  integer :: iter, b_hits(2), sig_r(4), imp_len, imp_k, imp_ok
  integer :: loop_acc, blk_v

  ! 1. Type declaration, DIMENSION, then PARAMETER statement in a module, the program, and a function result.
  if (sz /= 4 .or. lbound(a, 1) /= 0 .or. a(0) /= 7 .or. a(3) /= 7) stop 1
  if (psz /= 4 .or. lbound(pa, 1) /= 0 .or. pa(0) /= 9 .or. pa(3) /= 9) stop 2
  sig_r = make_p1_arr()
  if (any(sig_r /= 5)) stop 3

  ! 2. A slash initializer `/4*10/` on a BLOCK array keeps its value across executions of the BLOCK,
  !    and a PARAMETER statement after DIMENSION in a BLOCK.
  b_hits = 0
  do iter = 1, 2
    block
      integer :: ba /4*10/
      integer, parameter :: bn = 4
      dimension :: ba(bn)
      integer :: bp
      integer, parameter :: bpn = 4
      dimension :: bp(0:bpn-1)
      parameter (bp = 3)
      integer, parameter :: bpsz = size(bp)
      if (bpsz /= 4 .or. lbound(bp, 1) /= 0 .or. bp(3) /= 3) stop 4
      ba(1) = ba(1) + 1
      b_hits(iter) = ba(1)
    end block
  end do
  if (b_hits(1) /= 11 .or. b_hits(2) /= 12) stop 5

  ! 3. A submodule procedure hides the generic INTERFACE of its parent of the same name.
  if (run_foo(10) /= 11 .or. foo(10) /= 110) stop 6

  ! 4. COMMON in a module naming a use-associated variable leaves that variable intact.
  if (cx /= 42) stop 7

  ! 5. A generic interface in a BLOCK extends the structure constructor box and the host generic foo.
  block
    interface box
      procedure :: make_box
    end interface
    interface foo
      procedure :: foo_r8
    end interface
    type(box) :: b1, b2
    b1 = box(1, 2)
    b2 = box(9)
    if (b1%x /= 3 .or. b2%x /= 9) stop 8
    if (foo(2.5d0) /= 25 .or. foo(10) /= 110) stop 9
  end block

  ! 6. A COMPLEX initializer of a REAL(4) or REAL(8) variable gives its real part.
  if (abs(rc - 3.5) > 1.0e-6 .or. abs(dc - 2.25d0) > 1.0d-12) stop 10

  ! 7. PARAMETER statements convert to implicit CHARACTER*5 and LOGICAL(1) types.
  call imp_param(imp_len, imp_k, imp_ok)
  if (imp_len /= 5 .or. imp_k /= 1 .or. imp_ok /= 1) stop 11

  ! 8. EXIT of a named BLOCK and CYCLE of the enclosing DO from inside a BLOCK.
  loop_acc = 0
  outer: do iter = 1, 4
    blk: block
      blk_v = iter
      if (iter == 2) cycle outer
      if (iter == 4) exit blk
      loop_acc = loop_acc + blk_v
    end block blk
  end do outer
  if (loop_acc /= 4) stop 12

  stop 161
contains
  function make_p1_arr()
    integer :: ca
    integer, parameter :: cn = 4
    dimension :: ca(0:cn-1)
    parameter (ca = 5)
    integer :: make_p1_arr(size(ca))
    make_p1_arr = ca(0)
  end function make_p1_arr

  type(box) function make_box(x1, x2)
    integer, intent(in) :: x1, x2
    make_box = box(x1 + x2)
  end function make_box

  integer function foo_r8(x)
    real(8), intent(in) :: x
    foo_r8 = int(x * 10.0d0)
  end function foo_r8
end program block_scopes
"#;
    assert_eq!(run_all(src), 161);
}
