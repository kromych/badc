//! POINTER and ALLOCATABLE semantics and association status.

use super::*;

#[test]
#[cfg(feature = "std")]
fn fixed_form_pointer_component_of_array_element() {
    let fixed_opts = CompileOptions {
        form: SourceForm::Fixed { line_length: 72 },
        ..CompileOptions::default()
    };
    let fixed_ptr = "      PROGRAM FP\n\
                      \x20     TYPE :: BOX\n\
                      \x20       INTEGER, POINTER :: P\n\
                      \x20     END TYPE\n\
                      \x20     TYPE(BOX) :: CALLER(2)\n\
                      \x20     INTEGER, TARGET :: X\n\
                      \x20     X = 42\n\
                      \x20     CALLER(1)%P => X\n\
                      \x20     IF (CALLER(1)%P .NE. 42) STOP 1\n\
                      \x20     STOP 11\n\
                      \x20     END\n";
    assert_eq!(run_all_opts(fixed_ptr, &fixed_opts), 11);
}

#[test]
#[cfg(feature = "std")]
fn allocatable_assignment_takes_right_hand_bounds() {
    assert_eq!(
        run_all(
            r#"
module bounds_mod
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
end module bounds_mod

module seq_mod
  use bounds_mod, only: pt1 => pt
  type :: pt
    sequence
    integer :: x
  end type
  type(pt1), parameter :: pa = pt1(11)
  type(pt),  parameter :: pb = pt(22)
  type(pt1), parameter :: parr(2) = merge(pa, pb, [.true., .false.])
  type(pt1), parameter :: psc = merge(pa, pb, .false.)
end module seq_mod

program alloc_bounds
  use bounds_mod
  use seq_mod, only: parr, psc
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

  ! 1. Statement function results converted in ALLOCATABLE constructor components.
  x = 3.7
  rb = rbox(trunc(x))
  if (.not. allocated(rb%v) .or. abs(rb%v - 3.0d0) > 1.0d-12) stop 1
  cb = cbox(rpart((1.5, 2.5)))
  if (.not. allocated(cb%z) .or. abs(real(cb%z) - 1.5d0) > 1.0d-12 .or. abs(aimag(cb%z)) > 1.0d-12) stop 2
  ival = 42
  rb2 = rbox(ival)
  if (.not. allocated(rb2%v) .or. abs(rb2%v - 42.0d0) > 1.0d-12) stop 3

  ! 2. Assignment to an ALLOCATABLE of another type takes the right side's bounds (1 for a call).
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

  ! 3. Constructor ALLOCATABLE array component bounds: 1 for a call, the variable's otherwise.
  ab = abox(get_ptr())
  if (.not. allocated(ab%a) .or. lbound(ab%a, 1) /= 1 .or. ubound(ab%a, 1) /= 3) stop 9
  if (ab%a(1) /= 10 .or. ab%a(3) /= 30) stop 10
  ab2 = abox(ia)
  if (.not. allocated(ab2%a) .or. lbound(ab2%a, 1) /= 5 .or. ubound(ab2%a, 1) /= 7) stop 11
  if (ab2%a(5) /= 1 .or. ab2%a(7) /= 3) stop 12

  ! 4. BACKSPACE over a scratch file of several records.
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

  ! 5. MERGE of derived values, SEQUENCE PARAMETERs, character function pointer, inquiries.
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
end program alloc_bounds
"#
        ),
        300
    );
}

#[test]
#[cfg(feature = "std")]
fn pointer_components_of_function_results() {
    let src = r#"
module m_ptr_comps
  implicit none
  type :: sub_t
    integer :: val
  end type sub_t

  type :: box_t
    character(len=:), allocatable :: tag
    integer, pointer :: p => null()
    type(sub_t), pointer :: p_sub => null()
    integer, pointer :: p_arr(:) => null()
    character(len=:), pointer :: cs => null()
    integer :: arr(3)
    integer :: val
  end type box_t

  type :: awrap_t
    character(len=:), allocatable :: tag
    integer, allocatable :: a(:)
  end type awrap_t

  type :: wrap_t
    character(len=:), allocatable :: tag
    integer, allocatable :: x
  end type wrap_t

  type :: cwrap_t
    character(len=:), allocatable :: tag
    character(len=:), allocatable :: s
  end type cwrap_t

  integer, target :: g_x = 10
  type(sub_t), target :: g_sub = sub_t(20)
  integer, target :: g_arr(3) = [1, 2, 3]
  character(len=5), target :: g_str = 'hello'
  type(box_t), target :: g_box
  type(box_t), target :: g_boxes(3)
contains
  function make_box(assoc_flag) result(b)
    logical, intent(in) :: assoc_flag
    type(box_t) :: b
    b%tag = 'temp-tag-alloc'
    b%arr = [7, 8, 9]
    b%val = 42
    if (assoc_flag) then
      b%p => g_x
      b%p_sub => g_sub
      b%p_arr => g_arr
      b%cs => g_str
    else
      b%p => null()
      b%p_sub => null()
      b%p_arr => null()
      b%cs => null()
    end if
  end function make_box

  function make_awrap(do_alloc) result(w)
    logical, intent(in) :: do_alloc
    type(awrap_t) :: w
    w%tag = 'awrap-sibling'
    if (do_alloc) then
      allocate(w%a(-2:0))
      w%a = [10, 20, 30]
    end if
  end function make_awrap

  function make_wrap(do_alloc) result(w)
    logical, intent(in) :: do_alloc
    type(wrap_t) :: w
    w%tag = 'wrap-sibling'
    if (do_alloc) then
      allocate(w%x)
      w%x = 88
    end if
  end function make_wrap

  function make_cwrap() result(w)
    type(cwrap_t) :: w
    w%tag = 'cwrap-sibling'
    w%s = 'world'
  end function make_cwrap

  function f_box_ptr() result(bp)
    type(box_t), pointer :: bp
    bp => g_box
  end function f_box_ptr

  function f_arr_ptr() result(ap)
    integer, pointer :: ap(:)
    ap => g_arr
  end function f_arr_ptr

  function f_box_arr_ptr() result(bap)
    type(box_t), pointer :: bap(:)
    bap => g_boxes
  end function f_box_arr_ptr

  subroutine inc_i(v)
    integer, intent(inout) :: v
    v = v + 1
  end subroutine inc_i

  subroutine take_def_str(s, n_out)
    character(len=:), allocatable, intent(in) :: s
    integer, intent(out) :: n_out
    if (allocated(s)) then
      n_out = len(s)
    else
      n_out = -1
    end if
  end subroutine take_def_str

  elemental subroutine add_opt_i1(dst, opt_v)
    integer(1), intent(inout) :: dst
    integer(1), intent(in), optional :: opt_v
    if (present(opt_v)) then
      dst = dst + opt_v
    else
      dst = dst + 1_1
    end if
  end subroutine add_opt_i1

  elemental subroutine add_opt_i2(dst, opt_v)
    integer(2), intent(inout) :: dst
    integer(2), intent(in), optional :: opt_v
    if (present(opt_v)) then
      dst = dst + opt_v
    else
      dst = dst + 1_2
    end if
  end subroutine add_opt_i2

  elemental subroutine add_opt_i4(dst, opt_v)
    integer(4), intent(inout) :: dst
    integer(4), intent(in), optional :: opt_v
    if (present(opt_v)) then
      dst = dst + opt_v
    else
      dst = dst + 1_4
    end if
  end subroutine add_opt_i4

  elemental subroutine add_opt_r4(dst, opt_v)
    real(4), intent(inout) :: dst
    real(4), intent(in), optional :: opt_v
    if (present(opt_v)) then
      dst = dst + opt_v
    else
      dst = dst + 1.0_4
    end if
  end subroutine add_opt_r4

  elemental subroutine set_opt_l1(dst, opt_v)
    logical(1), intent(inout) :: dst
    logical(1), intent(in), optional :: opt_v
    if (present(opt_v)) then
      dst = opt_v
    else
      dst = .false._1
    end if
  end subroutine set_opt_l1
end module m_ptr_comps

subroutine inc_f77(a, n)
  integer :: n, a(n), i
  do i = 1, n
    a(i) = a(i) + 10
  end do
end subroutine inc_f77

program ptr_comps
  use m_ptr_comps
  implicit none
  integer, pointer :: q, pa(:)
  type(sub_t), pointer :: ps
  character(len=:), pointer :: cp
  type(box_t) :: bx
  type(wrap_t) :: wr
  type(cwrap_t) :: cw
  type(awrap_t) :: aw1, aw2
  integer, allocatable :: a_var(:)
  integer(1), allocatable :: a1(:)
  integer(2), allocatable :: a2(:)
  integer(4), allocatable :: a4(:)
  real(4), allocatable :: r4(:)
  logical(1), allocatable :: l1(:)
  integer :: i, slen

  ! 1. POINTER components of a derived function result (associated and null).
  g_x = 10
  bx = make_box(.true.)
  q => bx%p
  if (.not. associated(q, g_x)) stop 1
  q = 99
  if (g_x /= 99) stop 2
  bx%p = 77
  if (g_x /= 77) stop 3
  call inc_i(bx%p)
  if (g_x /= 78) stop 4
  if (make_box(.true.)%p /= 78) stop 4
  g_sub%val = 20
  bx%p_sub%val = 55
  if (g_sub%val /= 55) stop 5
  if (make_box(.true.)%p_sub%val /= 55) stop 5
  bx = make_box(.false.)
  q => bx%p
  if (associated(q)) stop 6

  ! 2. POINTER array, character, and derived components next to allocatable ones; allocatable array components of function results.
  g_arr = [1, 2, 3]
  bx = make_box(.true.)
  pa => bx%p_arr
  if (.not. associated(pa, g_arr)) stop 7
  pa(2) = 88
  if (g_arr(2) /= 88) stop 8
  if (any(make_box(.true.)%p_arr /= [1, 88, 3])) stop 8
  cp => bx%cs
  if (.not. associated(cp, g_str) .or. cp /= 'hello') stop 9
  if (make_box(.true.)%cs /= 'hello') stop 9
  ps => bx%p_sub
  if (.not. associated(ps, g_sub) .or. ps%val /= 55) stop 10
  bx = make_box(.false.)
  ps => bx%p_sub
  if (associated(ps)) stop 11
  cp => bx%cs
  if (associated(cp)) stop 12
  pa => bx%p_arr
  if (associated(pa)) stop 13

  do i = 1, 200
    bx = make_box(.true.)
    if (.not. associated(bx%cs, g_str)) stop 14
    bx = make_box(.false.)
    if (associated(bx%cs)) stop 15
    if (associated(bx%p_sub)) stop 16
  end do

  aw1 = awrap_t('w1', make_awrap(.false.)%a)
  if (allocated(aw1%a)) stop 17
  aw2 = awrap_t('w2', make_awrap(.true.)%a)
  if (.not. allocated(aw2%a)) stop 18
  if (lbound(aw2%a, 1) /= -2 .or. ubound(aw2%a, 1) /= 0) stop 19
  if (any(aw2%a /= [10, 20, 30])) stop 20
  a_var = make_awrap(.true.)%a
  if (lbound(a_var, 1) /= -2 .or. any(a_var /= [10, 20, 30])) stop 21

  ! 3. Optional scalar actual of kind 1, 2, and 4 aliasing the last element of the INTENT(INOUT) array.
  allocate(a1(4)); a1 = [1_1, 2_1, 3_1, 4_1]
  call add_opt_i1(a1, a1(4))
  if (any(a1 /= [5_1, 6_1, 7_1, 8_1])) stop 22
  allocate(a2(4)); a2 = [1_2, 2_2, 3_2, 4_2]
  call add_opt_i2(a2, a2(4))
  if (any(a2 /= [5_2, 6_2, 7_2, 8_2])) stop 23
  allocate(a4(4)); a4 = [1_4, 2_4, 3_4, 4_4]
  call add_opt_i4(a4, a4(4))
  if (any(a4 /= [5_4, 6_4, 7_4, 8_4])) stop 24
  allocate(r4(4)); r4 = [1.0_4, 2.0_4, 3.0_4, 4.0_4]
  call add_opt_r4(r4, r4(4))
  if (any(abs(r4 - [5.0_4, 6.0_4, 7.0_4, 8.0_4]) > 1.0e-5_4)) stop 25
  allocate(l1(4)); l1 = [.false._1, .true._1, .false._1, .true._1]
  call set_opt_l1(l1, l1(4))
  if (.not. all(l1)) stop 26

  ! 4. Components of function results as actuals and in ASSOCIATED and ALLOCATED, repeated.
  do i = 1, 200
    cw = make_cwrap()
    call take_def_str(cw%s, slen)
    if (slen /= 5) stop 27
    bx = make_box(.true.)
    if (.not. associated(bx%p)) stop 28
    if (.not. associated(bx%p, g_x)) stop 29
    if (.not. associated(bx%p_arr, g_arr)) stop 30
    bx = make_box(.false.)
    if (associated(bx%p)) stop 31
    wr = make_wrap(.true.)
    if (.not. allocated(wr%x)) stop 32
    wr = make_wrap(.false.)
    if (allocated(wr%x)) stop 33
    aw1 = make_awrap(.true.)
    if (.not. allocated(aw1%a)) stop 34
    aw1 = make_awrap(.false.)
    if (allocated(aw1%a)) stop 35
  end do

  ! 5. References through pointer function results and pointer components as definable actuals and assignment targets.
  g_box%tag = 'gbox'
  g_box%arr = [1, 2, 3]
  call inc_f77(f_box_ptr()%arr, 3)
  if (any(g_box%arr /= [11, 12, 13])) stop 36
  g_arr = [4, 5, 6]
  call inc_f77(f_arr_ptr(), 3)
  if (any(g_arr /= [14, 15, 16])) stop 37
  bx = make_box(.true.)
  call inc_f77(bx%p_arr, 3)
  if (any(g_arr /= [24, 25, 26])) stop 38
  g_box%p => g_x
  q => f_box_ptr()%p
  if (.not. associated(q, g_x)) stop 38
  f_box_ptr()%p = 123
  if (g_x /= 123) stop 38
  do i = 1, 3
    g_boxes(i)%tag = 'item'
    g_boxes(i)%arr = [i, i + 1, i + 2]
    g_boxes(i)%val = i * 10
  end do
  f_box_arr_ptr()(2)%val = 99
  f_box_arr_ptr()(2)%arr(1) = 123
  if (g_boxes(2)%val /= 99 .or. g_boxes(2)%arr(1) /= 123) stop 39

  stop 142
end program ptr_comps
"#;
    assert_eq!(run_all(src), 142);
}

#[test]
#[cfg(feature = "std")]
fn allocate_mold_and_pointer_results_to_optional_dummies() {
    let src = r#"
module m_mold
  implicit none
  integer :: touch_cnt = 0
  integer, target :: g_t = 77
  integer, target :: g_arr(3) = [10, 20, 30]

  type :: alloc_box
    integer, allocatable :: x
    character(len=:), allocatable :: c
  end type alloc_box

  type :: item
    integer :: tag = 0
    integer, allocatable :: v(:)
  end type item

  type :: row_item
    integer :: tag = 0
    integer, allocatable :: v(:)
  end type row_item

  interface assignment(=)
    module procedure assign_item_elem
    module procedure assign_row_1d
  end interface
contains
  function make_empty_box() result(b)
    type(alloc_box) :: b
  end function make_empty_box

  function null_iptr() result(p)
    integer, pointer :: p
    p => null()
  end function null_iptr

  function some_iptr() result(p)
    integer, pointer :: p
    p => g_t
  end function some_iptr

  function null_aptr() result(p)
    integer, pointer :: p(:)
    p => null()
  end function null_aptr

  function some_aptr() result(p)
    integer, pointer :: p(:)
    p => g_arr
  end function some_aptr

  integer function opt_scal(x)
    integer, intent(in), optional :: x
    if (present(x)) then
      opt_scal = x
    else
      opt_scal = -10
    end if
  end function opt_scal

  integer function opt_ashape(a)
    integer, intent(in), optional :: a(:)
    if (present(a)) then
      opt_ashape = sum(a)
    else
      opt_ashape = -20
    end if
  end function opt_ashape

  integer function opt_eshape(a)
    integer, intent(in), optional :: a(3)
    if (present(a)) then
      opt_eshape = a(1) + a(2) + a(3)
    else
      opt_eshape = -30
    end if
  end function opt_eshape

  elemental integer function elem_opt(x, opt)
    integer, intent(in) :: x
    integer, intent(in), optional :: opt
    if (present(opt)) then
      elem_opt = x + opt
    else
      elem_opt = x * 10
    end if
  end function elem_opt

  integer function check_cstar_ptr(p)
    character(len=*), pointer, intent(in) :: p
    if (associated(p)) then
      check_cstar_ptr = 1000 + len(p)
    else
      check_cstar_ptr = len(p)
    end if
  end function check_cstar_ptr

  integer function check_cstar_arr_ptr(p)
    character(len=*), pointer, intent(in) :: p(:)
    if (associated(p)) then
      check_cstar_arr_ptr = 1000 + len(p)
    else
      check_cstar_arr_ptr = len(p)
    end if
  end function check_cstar_arr_ptr

  subroutine test_dyn_char_null_and_transfer(n, out_null_len, out_sz, out_len, out_ok)
    integer, intent(in) :: n
    integer, intent(out) :: out_null_len, out_sz, out_len, out_ok
    character(len=n), pointer :: cp => null()
    character(len=n), allocatable :: cmold(:)
    character(len=n), allocatable :: tres(:)
    out_null_len = check_cstar_ptr(null(cp))
    tres = transfer('ABCDEF', cmold)
    out_sz = size(tres)
    out_len = len(tres)
    if (out_sz == 3 .and. out_len == 2 .and. tres(1) == 'AB' .and. tres(2) == 'CD' .and. tres(3) == 'EF') then
      out_ok = 1
    else
      out_ok = 0
    end if
  end subroutine test_dyn_char_null_and_transfer

  elemental subroutine assign_item_elem(lhs, rhs)
    type(item), intent(out) :: lhs
    type(item), intent(in) :: rhs
    lhs%tag = rhs%tag + 100
    if (allocated(rhs%v)) then
      allocate(lhs%v(size(rhs%v)))
      lhs%v = rhs%v
    end if
  end subroutine assign_item_elem

  subroutine assign_row_1d(lhs, rhs)
    type(row_item), intent(out) :: lhs(:)
    type(row_item), intent(in) :: rhs(:)
    integer :: k
    do k = 1, size(lhs)
      lhs(k)%tag = rhs(k)%tag + 1000
      if (allocated(rhs(k)%v)) then
        allocate(lhs(k)%v(size(rhs(k)%v)))
        lhs(k)%v = rhs(k)%v * 2
      end if
    end do
  end subroutine assign_row_1d

  elemental subroutine touch(x)
    integer, intent(inout) :: x
    x = x + 1
  end subroutine touch

  subroutine call_touch_opt(a)
    integer, intent(inout), optional :: a(:)
    call touch(a)
  end subroutine call_touch_opt
end module m_mold

program mold_and_optional
  use m_mold
  implicit none
  ! Type of empty implied-DO array constructors and the kind of mixed-kind LOGICAL items.
  character(len=3), parameter :: a0(0) = [('abc', i = 1, 0)]
  integer, parameter :: k_d0 = kind([(1.0d0, i = 1, 0)])
  integer, parameter :: k_log = kind([.true._1, .false._4])
  ! Valid DATA pointer NULL().
  integer, pointer :: dp_s, dp_a(:)
  data dp_s / null() /, dp_a / null() /

  integer :: i, out_nl, out_sz, out_len, out_ok
  integer, allocatable :: u_i, x_i, arr_i(:), u_arr(:)
  character(len=5), allocatable :: u_c5
  character(len=:), allocatable :: c_out
  character(len=5), pointer :: c5p => null(), c5ap(:) => null()
  integer :: out3(3), w3(3)
  type(item) :: items(5)
  type(row_item) :: rows(3, 2)
  integer :: vidx(2)

  ! 1. A BLOCK variable named `null` as pointer target, empty constructors, ALLOCATED(SCALAR=...), and DATA pointer NULL().
  block
    integer, target :: null = 42
    integer, pointer :: q_var => null
    if (.not. associated(q_var) .or. q_var /= 42) stop 1
  end block
  if (size(a0) /= 0 .or. len(a0) /= 3 .or. k_d0 /= 8 .or. k_log /= 4) stop 2
  if (associated(dp_s) .or. associated(dp_a)) stop 3
  if (allocated(scalar=u_i)) stop 4

  ! 2. ALLOCATE with MOLD= an unallocated scalar and an unallocated component of a function result.
  allocate(x_i, mold=u_i)
  if (.not. allocated(scalar=x_i)) stop 5
  x_i = 19
  if (x_i /= 19) stop 6
  deallocate(x_i)
  allocate(arr_i(3), mold=u_i)
  arr_i = [4, 5, 6]
  if (sum(arr_i) /= 15) stop 7
  deallocate(arr_i)
  allocate(c_out, mold=u_c5)
  if (len(c_out) /= 5) stop 8
  deallocate(c_out)
  allocate(x_i, mold=make_empty_box()%x)
  if (.not. allocated(x_i)) stop 9
  deallocate(x_i)
  allocate(c_out, mold=make_empty_box()%c)
  if (.not. allocated(c_out)) stop 10
  deallocate(c_out)

  ! 3. Disassociated and associated pointer function results to OPTIONAL dummies.
  if (opt_scal(null_iptr()) /= -10 .or. opt_scal(some_iptr()) /= 77) stop 11
  if (opt_ashape(null_aptr()) /= -20 .or. opt_ashape(some_aptr()) /= 60) stop 12
  if (opt_eshape(null_aptr()) /= -30 .or. opt_eshape(some_aptr()) /= 60) stop 13
  out3 = elem_opt([1, 2, 3], null_iptr())
  if (any(out3 /= [10, 20, 30])) stop 14
  out3 = elem_opt([1, 2, 3], some_iptr())
  if (any(out3 /= [78, 79, 80])) stop 15
  out3 = elem_opt([1, 2, 3], null_aptr())
  if (any(out3 /= [10, 20, 30])) stop 16
  out3 = elem_opt([1, 2, 3], some_aptr())
  if (any(out3 /= [11, 22, 33])) stop 17
  w3 = -1
  where ([.true., .false., .true.]) w3 = elem_opt([1, 2, 3], null_aptr())
  if (any(w3 /= [10, -1, 30])) stop 18

  ! 4. LEN of NULL(char_mold) and TRANSFER with an unallocated dynamic-length CHARACTER MOLD.
  if (check_cstar_ptr(null(c5p)) /= 5) stop 19
  if (check_cstar_arr_ptr(null(c5ap)) /= 5) stop 20
  call test_dyn_char_null_and_transfer(2, out_nl, out_sz, out_len, out_ok)
  if (out_nl /= 2 .or. out_sz /= 3 .or. out_len /= 2 .or. out_ok /= 1) stop 21

  ! 5. FORALL with elemental, whole-array, and WHERE-masked defined ASSIGNMENT(=).
  do i = 1, 5
    items(i)%tag = i
    allocate(items(i)%v(2))
    items(i)%v = [i, i * 10]
  end do
  forall (i = 2:5)
    items(i) = items(i - 1)
  end forall
  if (items(1)%tag /= 1 .or. items(2)%tag /= 101 .or. items(3)%tag /= 102 .or. items(5)%tag /= 104) stop 22
  if (any(items(5)%v /= [4, 40])) stop 23
  ! WHERE inside FORALL with vector-subscript LHS & defined assignment.
  vidx = [4, 2]
  forall (i = 1:1)
    where ([.true., .false.])
      items(vidx) = items([1, 5])
    end where
  end forall
  if (items(4)%tag /= 101 .or. items(2)%tag /= 101) stop 24
  ! Whole-array non-elemental defined assignment inside FORALL.
  do i = 1, 3
    rows(i, 1)%tag = i
    rows(i, 2)%tag = i + 10
    allocate(rows(i, 1)%v(1), rows(i, 2)%v(1))
    rows(i, 1)%v = [i]
    rows(i, 2)%v = [i + 10]
  end do
  forall (i = 1:3)
    rows(i, :) = rows(4 - i, :)
  end forall
  if (rows(1, 1)%tag /= 1003 .or. rows(3, 1)%tag /= 1001 .or. rows(2, 2)%tag /= 1012) stop 25
  if (rows(1, 1)%v(1) /= 6 .or. rows(3, 2)%v(1) /= 22) stop 26

  ! 6. ELEMENTAL subroutine with an unallocated ALLOCATABLE or absent OPTIONAL array (0 iterations).
  call touch(u_arr)
  call call_touch_opt()

  stop 244
end program mold_and_optional
"#;
    assert_eq!(run_all(src), 244);
}
