//! Character data and string intrinsics.

use super::*;

#[test]
#[cfg(feature = "std")]
fn character_ops_and_internal_file_io() {
    let src = r#"
        program char_io
          implicit none
          character(len=32) :: buf
          character(len=12) :: s
          integer :: a, b
          s = '  hello  '
          if (len(s) /= 12) stop 91
          if (len_trim(s) /= 7) stop 92
          if (trim(adjustl(s)) /= 'hello') stop 93
          if (index(s, 'ell') /= 4) stop 94
          write(buf, '(I4, 1X, I4)') 19, 23
          read(buf, *) a, b
          stop a + b
        end program char_io
    "#;
    assert_eq!(run_all(src), 42);
}

#[test]
#[cfg(feature = "std")]
fn character_results_vector_subscripts_empty_bounds_and_list_directed_eof() {
    let src = r#"
module str_mod
  implicit none
  type :: rec_t
    integer :: v(3)
    integer :: tail
  end type rec_t
  type :: box_r_t
    real, allocatable :: items(:)
  end type box_r_t
contains
  function make_str(n) result(r)
    integer, intent(in) :: n
    character(len=n) :: r
    integer :: i
    do i = 1, n
      r(i:i) = achar(65 + mod(i - 1, 26))
    end do
  end function make_str

  function make_def_arr() result(r)
    character(len=:), allocatable :: r(:)
    allocate(character(len=4) :: r(2))
    r(1) = 'abcd'
    r(2) = 'wxyz'
  end function make_def_arr

  function make_dyn_arr(n) result(r)
    integer, intent(in) :: n
    character(len=n) :: r(2)
    r(1) = make_str(n)
    r(2) = make_str(n)
  end function make_dyn_arr

  function neg_i4(x) result(r)
    integer(4), value :: x
    integer(4) :: r
    r = -x
  end function neg_i4

  function is_pos_l1(x) result(r)
    integer(1), value :: x
    logical(1) :: r
    r = (x > 0_1)
  end function is_pos_l1

  function is_pos_l4(x) result(r)
    integer(2), value :: x
    logical(4) :: r
    r = (x > 0_2)
  end function is_pos_l4

  function opt_host(a, b, c) result(r)
    character(len=*), optional, intent(in) :: a
    character(len=*), optional, intent(in) :: b(:)
    character(len=:), allocatable, optional, intent(in) :: c
    integer :: r
    r = inner_chk()
  contains
    integer function inner_chk()
      inner_chk = 0
      if (present(a)) inner_chk = inner_chk + len(a)
      if (present(b)) inner_chk = inner_chk + size(b) * len(b)
      if (present(c)) inner_chk = inner_chk + len(c)
    end function inner_chk
  end function opt_host
end module str_mod

subroutine sum_f77(n, a, out)
  implicit none
  integer, intent(in) :: n
  integer, intent(in) :: a(n)
  integer, intent(out) :: out
  integer :: i
  out = 0
  do i = 1, n
    out = out + a(i)
  end do
end subroutine sum_f77

program str_results
  use str_mod
  implicit none
  integer, parameter :: p_arr(4) = [10, 20, 30, 40]
  integer :: v(4), idx(4), mat(2, 2), s_out, i, ios, x1, x2, keep_v
  integer, allocatable :: empty_a(:), empty_2d(:, :)
  character(len=:), allocatable :: s_dyn, arr_def(:)
  character(len=5), allocatable :: s_fixed
  character(len=6) :: src_s
  character(len=40) :: fbuf
  type(rec_t) :: rec
  type(box_r_t) :: br

  s_dyn = make_str(4)
  if (len(s_dyn) /= 4 .or. s_dyn /= 'ABCD') stop 1
  if (len(make_str(300)) /= 300) stop 2

  arr_def = make_def_arr()
  if (size(arr_def) /= 2 .or. len(arr_def) /= 4) stop 3
  if (arr_def(1) /= 'abcd' .or. arr_def(2) /= 'wxyz') stop 4

  if (len(make_dyn_arr(5)) /= 5) stop 5
  arr_def = make_dyn_arr(5)
  if (size(arr_def) /= 2 .or. arr_def(1) /= 'ABCDE') stop 6

  if (neg_i4(7) /= -7 .or. neg_i4(7) >= 0) stop 7
  if (.not. is_pos_l1(3_1) .or. is_pos_l1(-2_1)) stop 27
  if (.not. is_pos_l4(3_2) .or. is_pos_l4(-2_2)) stop 28

  mat = reshape([1, 2, 3, 4], [2, 2])
  idx = [4, 3, 2, 1]
  v = 0
  v(idx) = ([10, 20, 30, 40])(4:1:-1)
  if (v(1) /= 10 .or. v(4) /= 40) stop 8
  v = 0
  where ([.true., .false., .true., .true.])
    v(idx) = ([1, 2, 3, 4])(4:1:-1)
  end where
  if (v(4) /= 4 .or. v(3) /= 0 .or. v(2) /= 2 .or. v(1) /= 1) stop 9

  call sum_f77(4, transpose(mat + mat), s_out)
  if (s_out /= 20) stop 10
  call sum_f77(3, p_arr(1:3), s_out)
  if (s_out /= 60) stop 11

  br = box_r_t(([1, 2, 3, 4])(4:1:-1))
  if (size(br%items) /= 4 .or. nint(br%items(1)) /= 4 .or. nint(br%items(4)) /= 1) stop 12
  deallocate(br%items)

  s_fixed = 'hi'
  if (.not. allocated(s_fixed) .or. len(s_fixed) /= 5 .or. s_fixed /= 'hi   ') stop 13

  if (opt_host() /= 0) stop 14
  if (opt_host(a='xyz') /= 3) stop 15

  src_s = 'abcdef'
  i = 3
  arr_def = [ (src_s(1:i), s_out = 1, 2) ]
  if (size(arr_def) /= 2 .or. len(arr_def) /= 3 .or. arr_def(1) /= 'abc') stop 16
  if (len(['', '']) /= 0) stop 17

  allocate(empty_a(5:2))
  if (lbound(empty_a, 1) /= 1 .or. ubound(empty_a, 1) /= 0) stop 18
  allocate(empty_2d(3:1, 4:6))
  if (lbound(empty_2d, 1) /= 1 .or. ubound(empty_2d, 1) /= 0) stop 19
  if (lbound(empty_2d, 2) /= 4 .or. ubound(empty_2d, 2) /= 6) stop 20
  if (any(lbound(empty_2d) /= [1, 4]) .or. any(ubound(empty_2d) /= [0, 6])) stop 21

  fbuf = '12'
  keep_v = 99
  read(fbuf, *, iostat=ios) x1, keep_v
  if (x1 /= 12 .or. ios >= 0 .or. keep_v /= 99) stop 22

  fbuf = '77'
  keep_v = 88
  read(fbuf, '(I2 / I2)', iostat=ios) x1, keep_v
  if (x1 /= 77 .or. ios >= 0 .or. keep_v /= 88) stop 23

  open(unit=17, status='scratch')
  write(17, '(A)') '11'
  write(17, '(A)') ''
  write(17, '(A)') ''
  write(17, '(A)') '22'
  rewind(17)
  read(17, *) x1, x2
  close(17)
  if (x1 /= 11 .or. x2 /= 22) stop 24

  rec = rec_t([3, 4, 5], 6)
  write(fbuf, '(4(I0, :, ","))') rec
  if (trim(fbuf) /= '3,4,5,6') stop 25
  write(fbuf, *) rec%v
  if (fbuf /= '           3           4           5') stop 26

  stop 91
end program str_results
"#;
    assert_eq!(run_all(src), 91);
}

#[test]
#[cfg(feature = "std")]
fn character_section_substrings_forall_and_move_alloc() {
    let src = r#"
module m_sections
  implicit none
  type :: pt_tag
    integer :: x
    integer :: y
    character(len=5) :: tag
  end type pt_tag

  type :: box_arr
    integer, allocatable :: v(:)
  end type box_arr

  type :: ptr_box
    integer, pointer :: p => null()
  end type ptr_box

  type :: aptr_box
    integer, pointer :: p(:) => null()
  end type aptr_box
contains
  subroutine upper_mid_assumed(s)
    character(len=*), intent(inout) :: s(:)
    integer :: k
    do k = 1, size(s)
      if (s(k) == 'bcd') s(k) = 'BCD'
    end do
  end subroutine upper_mid_assumed

  subroutine upper_mid_explicit(s)
    character(len=*), intent(inout) :: s(2)
    s(1) = '123'
    s(2) = '456'
  end subroutine upper_mid_explicit

  subroutine check_entry_dims(n, a, out_ok)
    integer, intent(inout) :: n
    integer, intent(inout) :: a(n, 2)
    integer, intent(out) :: out_ok
    integer :: b(n, 2)
    integer :: m_sz
    ! Mutate spec variable n after entry; a and b keep their entry bounds (3, 2).
    n = 1
    b = 0
    b(3, 2) = 77
    a(3, 2) = a(3, 2) + b(3, 2)
    out_ok = 0
    if (size(a, 1) == 3 .and. size(b, 1) == 3 .and. a(3, 2) == 83 .and. b(3, 2) == 77) then
      m_sz = 4
      block
        integer :: blk_arr(m_sz, 2)
        m_sz = 1
        blk_arr = 0
        blk_arr(4, 2) = 91
        if (size(blk_arr, 1) == 4 .and. blk_arr(4, 2) == 91) out_ok = 1
      end block
    end if
  end subroutine check_entry_dims
end module m_sections

program sections
  use m_sections
  implicit none
  character(len=5) :: sa(2)
  character(len=3) :: sc(2)
  character(len=4) :: zstr(2), vstr(3)
  character(len=5) :: dyn_cast(2)
  character(len=5), allocatable :: fix_c, unalloc_c
  character(len=:), allocatable :: def_c
  integer :: n, ok, mat(3, 2), fmat(2, 3), idx(2), i
  type(pt_tag) :: pts(3)
  type(box_arr) :: boxes(2)
  integer, target :: t1, t2, ta1(2), ta2(2)
  type(ptr_box) :: pbs(2)
  type(aptr_box) :: apbs(2)
  character(len=32) :: line

  ! 1. Character array-section substrings: RHS read, LHS write, overlap, component, and call copy-out.
  sa = ['abcde', 'fghij']
  sc = sa(:)(2:4)
  if (sc(1) /= 'bcd' .or. sc(2) /= 'ghi') stop 1
  sa(:)(2:4) = sa(:)(1:3)
  if (sa(1) /= 'aabce' .or. sa(2) /= 'ffghj') stop 2
  sa = ['abcde', 'fghij']
  call upper_mid_assumed(sa(:)(2:4))
  if (sa(1) /= 'aBCDe' .or. sa(2) /= 'fghij') stop 3
  call upper_mid_explicit(sa(:)(2:4))
  if (sa(1) /= 'a123e' .or. sa(2) /= 'f456j') stop 4
  pts = [pt_tag(1, -1, 'alpha'), pt_tag(2, 5, 'bravo'), pt_tag(3, 9, 'delta')]
  sc = pts(1:2)%tag(2:4)
  if (sc(1) /= 'lph' .or. sc(2) /= 'rav') stop 5

  ! 2. Bounds of an explicit-shape dummy, an automatic local, and a BLOCK local are fixed on entry.
  n = 3
  mat = reshape([1, 2, 3, 4, 5, 6], [3, 2])
  call check_entry_dims(n, mat, ok)
  if (ok /= 1 .or. n /= 1 .or. mat(3, 2) /= 83) stop 6

  ! 3. MOVE_ALLOC between fixed and deferred scalar CHARACTER allocatables.
  allocate(fix_c)
  fix_c = 'hello'
  call move_alloc(fix_c, def_c)
  if (allocated(fix_c) .or. .not. allocated(def_c)) stop 7
  if (len(def_c) /= 5 .or. def_c /= 'hello') stop 8
  call move_alloc(def_c, fix_c)
  if (allocated(def_c) .or. .not. allocated(fix_c) .or. fix_c /= 'hello') stop 9
  call move_alloc(unalloc_c, def_c)
  if (allocated(def_c)) stop 10

  ! 4. Zero-length constant substring in FORALL must not overwrite bytes.
  zstr = ['abcd', 'efgh']
  forall (i = 1:2)
    zstr(i)(4:2) = 'Z'
  end forall
  if (zstr(1) /= 'abcd' .or. zstr(2) /= 'efgh') stop 11

  ! 5. FORALL with allocatable-array components, vector-subscripted LHS, and pointer assignment.
  boxes(1)%v = [10, 20, 30]
  boxes(2)%v = [40, 50]
  forall (i = 1:2)
    boxes(i)%v = boxes(3 - i)%v
  end forall
  if (size(boxes(1)%v) /= 2 .or. any(boxes(1)%v /= [40, 50])) stop 12
  if (size(boxes(2)%v) /= 3 .or. any(boxes(2)%v /= [10, 20, 30])) stop 13

  idx = [3, 1]
  fmat(1, :) = [1, 2, 3]
  fmat(2, :) = [4, 5, 6]
  forall (i = 1:2)
    fmat(i, idx) = fmat(3 - i, idx)
  end forall
  if (any(fmat(1, :) /= [4, 2, 6]) .or. any(fmat(2, :) /= [1, 5, 3])) stop 14

  t1 = 11
  t2 = 22
  pbs(1)%p => t1
  pbs(2)%p => t2
  ta1 = [1, 2]
  ta2 = [3, 4]
  apbs(1)%p => ta1
  apbs(2)%p => ta2
  forall (i = 1:2)
    pbs(i)%p => pbs(3 - i)%p
    apbs(i)%p => apbs(3 - i)%p
  end forall
  if (pbs(1)%p /= 22 .or. pbs(2)%p /= 11) stop 15
  if (any(apbs(1)%p /= [3, 4]) .or. any(apbs(2)%p /= [1, 2])) stop 16

  ! 6. Component and substring of vector-subscripted array on LHS, WHERE, and READ.
  pts = [pt_tag(1, -1, 'alpha'), pt_tag(2, 5, 'bravo'), pt_tag(3, 9, 'delta')]
  pts(idx)%x = [100, 200]
  if (pts(3)%x /= 100 .or. pts(1)%x /= 200 .or. pts(2)%x /= 2) stop 17
  if (pts(3)%y /= 9 .or. pts(1)%y /= -1) stop 18
  where (pts(idx)%y > 0)
    pts(idx)%x = pts(idx)%x + 7
  end where
  if (pts(3)%x /= 107 .or. pts(1)%x /= 200) stop 19
  line = '333 444'
  read(line, *) pts(idx)%x
  if (pts(3)%x /= 333 .or. pts(1)%x /= 444 .or. pts(2)%x /= 2) stop 20
  vstr = ['aaaa', 'bbbb', 'cccc']
  vstr(idx)(2:3) = ['XY', 'ZW']
  if (vstr(3) /= 'cXYc' .or. vstr(1) /= 'aZWa' .or. vstr(2) /= 'bbbb') stop 21
  pts(idx)%tag(2:4) = ['111', '222']
  if (pts(3)%tag /= 'd111a' .or. pts(1)%tag /= 'a222a' .or. pts(2)%tag /= 'bravo') stop 23

  ! 7. Cast on dynamic-length CHARACTER array preserves dynamic element lengths.
  n = 3
  dyn_cast = [repeat('x', n), repeat('y', n)]
  if (dyn_cast(1) /= 'xxx  ' .or. dyn_cast(2) /= 'yyy  ') stop 22

  stop 72
end program sections
"#;
    assert_eq!(run_all(src), 72);
}

#[test]
#[cfg(feature = "std")]
fn assumed_length_allocatable_dummies_and_zero_length_characters() {
    let src = r#"
module m_assumed
  use iso_c_binding, only: c_loc, c_f_pointer, c_ptr
  implicit none
  type :: zrec
    integer :: a
    character(len=0) :: z(2)
    integer :: b
  end type zrec
  type :: pair_t
    integer :: a, b
  end type pair_t
  character(len=0) :: mod_z(3)
  integer :: mod_guard = 12345
  abstract interface
    integer function iop(x)
      integer, intent(in) :: x
    end function iop
  end interface
contains
  subroutine alloc_star_scalar(s, n_out)
    character(len=*), allocatable, intent(inout) :: s
    integer, intent(out) :: n_out
    n_out = len(s)
    if (.not. allocated(s)) allocate(s)
    s = 'abc'
  end subroutine alloc_star_scalar

  subroutine alloc_star_array(a, n_out)
    character(len=*), allocatable, intent(inout) :: a(:)
    integer, intent(out) :: n_out
    n_out = len(a)
    if (.not. allocated(a)) allocate(a(2))
    a(1) = 'hi'
    a(2) = 'yo'
  end subroutine alloc_star_array

  subroutine ptr_star_array(p, n_out)
    character(len=*), pointer, intent(in) :: p(:)
    integer, intent(out) :: n_out
    n_out = len(p)
  end subroutine ptr_star_array

  subroutine spec_order_params(dst, src, n, c_dst, c_src, ok)
    integer, intent(in) :: n
    integer, intent(in) :: src(n)
    integer, intent(out) :: dst(size(src)), ok
    character(len=*), intent(in) :: c_src
    character(len=len(c_src)), intent(out) :: c_dst
    integer :: b
    integer :: a(n)
    dimension :: b(size(a))
    a = src
    b = a + 1
    dst = b
    c_dst = c_src
    ok = 0
    block
      integer :: qb
      integer :: qa(n)
      dimension :: qb(size(qa))
      qa = src * 2
      qb = qa + 3
      if (size(dst) == n .and. len(c_dst) == len(c_src) .and. qb(n) == src(n) * 2 + 3) ok = 1
    end block
  end subroutine spec_order_params

  subroutine spec_order_assumed(dst, src, lb_out)
    integer, intent(in) :: src(0:)
    integer, intent(out) :: dst(lbound(src, 1):ubound(src, 1)), lb_out
    dst = src + 10
    lb_out = lbound(dst, 1)
  end subroutine spec_order_assumed

  subroutine host_dyn_capture(a, n, out_val)
    integer, intent(inout) :: n
    integer, intent(inout) :: a(n, 2)
    integer, intent(out) :: out_val
    n = 100
    call child_read()
  contains
    subroutine child_read()
      out_val = a(2, 2) + size(a, 1) * 100
    end subroutine child_read
  end subroutine host_dyn_capture

  integer function read_scalar_ptr_in(p)
    integer, pointer, intent(in) :: p
    if (associated(p)) then
      read_scalar_ptr_in = p
    else
      read_scalar_ptr_in = -999
    end if
  end function read_scalar_ptr_in

  integer function read_char_ptr_in(p)
    character(len=:), pointer, intent(in) :: p
    if (associated(p)) then
      read_char_ptr_in = len(p) * 10 + iachar(p(1:1))
    else
      read_char_ptr_in = -1
    end if
  end function read_char_ptr_in

  integer function opt_pptr_callee(fp)
    procedure(iop), pointer, optional, intent(in) :: fp
    if (present(fp)) then
      opt_pptr_callee = fp(5)
    else
      opt_pptr_callee = -77
    end if
  end function opt_pptr_callee

  integer function opt_pptr_fwd(f)
    procedure(iop), optional :: f
    opt_pptr_fwd = opt_pptr_callee(f)
  end function opt_pptr_fwd

  integer function plus3(x)
    integer, intent(in) :: x
    plus3 = x + 3
  end function plus3

  subroutine check_lbound_assumed_size(a, b, lb1, lb2)
    integer, intent(in) :: a(0:*), b(3, -5:*)
    integer, intent(out) :: lb1, lb2(2)
    lb1 = lbound(a, 1)
    lb2 = lbound(b)
  end subroutine check_lbound_assumed_size

  subroutine check_dyn_alloc_source(n, got_len, got_ok)
    integer, intent(in) :: n
    integer, intent(out) :: got_len, got_ok
    character(len=n), allocatable :: a(:)
    character(len=n), target :: raw(2)
    character(len=n), pointer :: fp(:)
    type(c_ptr) :: cp
    allocate(a(2), source='hi')
    got_len = len(a)
    got_ok = 0
    raw = ['alpha', 'bravo']
    cp = c_loc(raw(1))
    call c_f_pointer(cp, fp, [2])
    if (a(1) == 'hi   ' .and. a(2) == 'hi   ' .and. len(fp) == n .and. fp(2) == 'bravo') then
      got_ok = 1
    end if
  end subroutine check_dyn_alloc_source
end module m_assumed

program assumed_len
  use m_assumed
  implicit none
  character(len=5), allocatable :: s5, a5(:)
  character(len=5), pointer :: p5(:)
  integer :: n_out, ok, lb_out, src_v(3), dst_v(3), as_dst(0:2)
  character(len=4) :: c_dst
  integer :: mat(3, 2), n, cap_out
  integer, target :: t_sc, t_arr(3)
  type(pair_t), target :: t_pr
  character(len=4), target :: t_ch
  type(zrec) :: zr
  character(len=0), allocatable :: z_alloc(:)
  character(len=5) :: bcast_s(3), vb_s(3), wb_s(3)
  type(pair_t) :: prs(3)
  character(len=:), allocatable :: def_a(:)
  integer :: wa(4), wb(4), widx(3), lb1, lb2(2), a_as(4), b_as(3, 2)
  integer :: d_len, d_ok

  call alloc_star_scalar(s5, n_out)
  if (n_out /= 5 .or. .not. allocated(s5) .or. s5 /= 'abc  ') stop 1
  call alloc_star_array(a5, n_out)
  if (n_out /= 5 .or. .not. allocated(a5) .or. a5(1) /= 'hi   ' .or. a5(2) /= 'yo   ') stop 2
  p5 => null()
  call ptr_star_array(p5, n_out)
  if (n_out /= 5) stop 3

  src_v = [4, 5, 6]
  call spec_order_params(dst_v, src_v, 3, c_dst, 'WXYZ', ok)
  if (ok /= 1 .or. any(dst_v /= [5, 6, 7]) .or. c_dst /= 'WXYZ') stop 4
  call spec_order_assumed(as_dst, src_v, lb_out)
  if (lb_out /= 0 .or. any(as_dst /= [14, 15, 16])) stop 5

  n = 3
  mat = reshape([1, 2, 3, 4, 5, 6], [3, 2])
  call host_dyn_capture(mat, n, cap_out)
  if (n /= 100 .or. cap_out /= 305) stop 6

  t_sc = 41
  t_arr = [10, 20, 30]
  t_pr = pair_t(7, 8)
  t_ch = 'ABCD'
  if (read_scalar_ptr_in(t_sc) /= 41) stop 7
  if (read_scalar_ptr_in(t_arr(2)) /= 20) stop 8
  if (read_scalar_ptr_in(t_pr%b) /= 8) stop 9
  if (read_scalar_ptr_in(null()) /= -999) stop 10
  if (read_char_ptr_in(t_ch) /= 40 + iachar('A')) stop 11
  if (read_char_ptr_in(null()) /= -1) stop 12
  if (opt_pptr_fwd() /= -77 .or. opt_pptr_fwd(plus3) /= 8) stop 13

  mod_z = ''
  if (mod_guard /= 12345 .or. len(mod_z) /= 0) stop 14
  zr = zrec(11, ['', ''], 22)
  if (zr%a /= 11 .or. zr%b /= 22 .or. len(zr%z) /= 0) stop 15
  allocate(z_alloc(4))
  z_alloc = ''
  if (len(z_alloc) /= 0 .or. size(z_alloc) /= 4) stop 16

  bcast_s = ['abcde', 'fghij', 'klmno']
  bcast_s = bcast_s(2)(3:4)
  if (any(bcast_s /= 'hi   ')) stop 17
  vb_s = ['abcde', 'fghij', 'klmno']
  widx = [2, 1, 3]
  vb_s(widx) = vb_s(2)(2:4)
  if (any(vb_s /= 'ghi  ')) stop 18
  wb_s = ['abcde', 'fghij', 'klmno']
  where ([.true., .true., .false.])
    wb_s = wb_s(1)(2:4)
  end where
  if (wb_s(1) /= 'bcd  ' .or. wb_s(2) /= 'bcd  ' .or. wb_s(3) /= 'klmno') stop 19
  prs = [pair_t(1, 2), pair_t(3, 4), pair_t(5, 6)]
  prs = prs(2)
  if (any(prs%a /= 3) .or. any(prs%b /= 4)) stop 20

  allocate(character(len=3) :: def_a(-2:-1))
  def_a = ['abc', 'def']
  def_a = ['xyz', 'uvw']
  if (lbound(def_a, 1) /= -2 .or. len(def_a) /= 3) stop 21
  def_a = ['hello', 'world']
  if (lbound(def_a, 1) /= 1 .or. len(def_a) /= 5 .or. def_a(2) /= 'world') stop 22

  wa = [1, 2, 3, 4]
  wb = [2, 0, 5, 0]
  widx = [4, 2, 1]
  where (wb(1:3) /= 0)
    wa(widx) = 10 / wb(1:3)
  end where
  if (wa(4) /= 5 .or. wa(2) /= 2 .or. wa(1) /= 2 .or. wa(3) /= 3) stop 23

  a_as = [1, 2, 3, 4]
  b_as = 0
  call check_lbound_assumed_size(a_as, b_as, lb1, lb2)
  if (lb1 /= 0 .or. lb2(1) /= 1 .or. lb2(2) /= -5) stop 24

  call check_dyn_alloc_source(5, d_len, d_ok)
  if (d_len /= 5 .or. d_ok /= 1) stop 25

  stop 82
end program assumed_len
"#;
    assert_eq!(run_all(src), 82);
}

#[test]
#[cfg(feature = "std")]
fn deferred_length_character_arrays_reallocated_by_assignment() {
    let dir = ScratchDir::new("deferred_length_character_arrays_reallocated_by_assignment");
    let src = r#"
module m_cbox
  implicit none
  type :: cbox_t
    character(len=:), allocatable :: arr(:)
  end type cbox_t
end module m_cbox

subroutine block_datavals(ok)
  integer, intent(out) :: ok
  integer, parameter :: n = 3, k = 4
  ok = 0
  block
    integer :: a(n) /3*42/
    integer :: b(n) /10, 20, 30/
    character(len=k) :: c(2) /'ab', 'cd'/
    character(len=k) :: d /'aa', 'bb', 'cc', 'dd'/
    integer, parameter :: m = 2
    dimension :: d(m, m)
    if (any(a /= 42)) stop 11
    if (any(b /= [10, 20, 30])) stop 12
    if (c(1) /= 'ab  ' .or. c(2) /= 'cd  ') stop 13
    if (d(1, 1) /= 'aa  ' .or. d(2, 1) /= 'bb  ') stop 14
    if (d(1, 2) /= 'cc  ' .or. d(2, 2) /= 'dd  ') stop 15
    ok = 1
  end block
end subroutine block_datavals

program char_realloc
  use m_cbox
  implicit none
  integer, save :: p = 99
  integer :: ps, ok, i, u, sz
  integer, parameter :: ea(0) = (/ integer :: /)
  complex(8), parameter :: ez(0) = (/ complex(8) :: /)
  character(len=3), parameter :: ec(0) = (/ character(len=3) :: /)
  integer, parameter :: k_add = kind(ea + 1.0d0)
  integer, parameter :: k_dble = kind(dble(ea))
  integer, parameter :: k_i8 = kind(int(ea, 8))
  integer, parameter :: k_eq = kind(ea == 0)
  integer, parameter :: k_absz = kind(abs(ez))
  integer, parameter :: k_imz = kind(aimag(ez))
  integer, parameter :: l_cat = len(ec // 'xy')
  real(8), parameter :: h_dble = huge(dble(ea))
  character(len=:), allocatable :: ca(:), cz(:)
  type(cbox_t) :: cb(2)
  character(len=16) :: line

  ! 1. PARAMETER statements in a BLOCK on names of host variables leave the host variables intact.
  ps = 77
  block
    integer :: p
    integer, parameter :: n = 3
    dimension :: p(n)
    parameter (p = 7)
    if (any(p /= [7, 7, 7])) stop 1
  end block
  if (p /= 99) stop 2
  block
    save
    integer :: ps
    integer, parameter :: m = 3
    dimension :: ps(m)
    parameter (ps = 8)
    if (any(ps /= [8, 8, 8])) stop 3
  end block
  if (ps /= 77) stop 4

  ! 2. Slash initializers on BLOCK numeric and CHARACTER arrays, including a later DIMENSION of rank 2.
  call block_datavals(ok)
  if (ok /= 1) stop 5

  ! 3. Elemental operations on empty PARAMETER arrays have the kind and length of their result type.
  if (k_add /= 8 .or. k_dble /= 8 .or. k_i8 /= 8 .or. k_eq /= 4) stop 6
  if (k_absz /= 8 .or. k_imz /= 8 .or. l_cat /= 5 .or. h_dble < 1.0d300) stop 7

  ! 4. Binary-mode formatted OPEN + BACKSPACE + INQUIRE(SIZE=).
  open(newunit=u, file='{backspace}', status='replace')
  write(u, '(A)') 'ABXY'
  write(u, '(A)') 'ABCZEF'
  backspace(u)
  read(u, '(A)') line
  inquire(unit=u, size=sz)
  close(u, status='delete')
  if (trim(line) /= 'ABCZEF' .or. sz /= 12) stop 8

  ! 5. Scalar CHARACTER assignment to allocated CHARACTER(LEN=:), ALLOCATABLE array reallocates length
  !    while preserving bounds (direct, self-aliasing, zero-len, zero-size, and FORALL).
  allocate(character(len=2) :: ca(-1:1))
  ca = 'hello'
  if (len(ca) /= 5 .or. lbound(ca, 1) /= -1 .or. ubound(ca, 1) /= 1) stop 20
  if (ca(-1) /= 'hello' .or. ca(0) /= 'hello' .or. ca(1) /= 'hello') stop 21
  ca = trim(ca(0)(1:3))
  if (len(ca) /= 3 .or. lbound(ca, 1) /= -1 .or. ca(-1) /= 'hel' .or. ca(1) /= 'hel') stop 22
  ca = ''
  if (.not. allocated(ca) .or. len(ca) /= 0 .or. lbound(ca, 1) /= -1) stop 23
  ca = 'world!'
  if (len(ca) /= 6 .or. lbound(ca, 1) /= -1 .or. ca(0) /= 'world!') stop 24

  allocate(character(len=2) :: cz(1:0))
  cz = 'abcdef'
  if (.not. allocated(cz) .or. size(cz) /= 0 .or. len(cz) /= 6) stop 25

  allocate(character(len=2) :: cb(1)%arr(-2:-1))
  cb(1)%arr = 'ab'
  allocate(character(len=5) :: cb(2)%arr(0:1))
  cb(2)%arr = 'vwxyz'
  forall (i = 1:2)
    cb(i)%arr = cb(3 - i)%arr(lbound(cb(3 - i)%arr, 1))
  end forall
  if (len(cb(1)%arr) /= 5 .or. lbound(cb(1)%arr, 1) /= -2 .or. cb(1)%arr(-2) /= 'vwxyz') stop 26
  if (len(cb(2)%arr) /= 2 .or. lbound(cb(2)%arr, 1) /= 0 .or. cb(2)%arr(1) /= 'ab') stop 27

  stop 171
end program char_realloc
"#
        .replace("{backspace}", &dir.path("backspace.txt"));
    assert_eq!(run_all(&src), 171);
}
