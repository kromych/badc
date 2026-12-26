//! Formatted, list-directed, namelist, internal, and external I/O.

use super::*;

#[test]
#[cfg(feature = "linker")]
fn value_arrays_character_extrema_and_open_status() {
    let src = r#"
module m_bounds
  implicit none
  integer :: gx(6) = [1, 2, 3, 4, 5, 6]
  integer, target :: g_arr(-3:0) = [10, 20, 30, 40]
contains
  subroutine check_null_ptr(a, b, ok)
    integer, pointer, intent(in) :: a(:), b(:, :)
    integer, intent(out) :: ok
    integer, pointer :: ca(:), cb(:, :)
    ca => a
    cb => b
    if (.not. associated(ca) .and. .not. associated(cb)) then
      ok = 1
    else
      ok = 0
    end if
  end subroutine check_null_ptr

  subroutine val_no_copyout(a)
    integer, value :: a(3)
    a(1) = 99
    gx(1) = 777
  end subroutine val_no_copyout

  subroutine opt_val_no_copyout(a)
    integer, value, optional :: a(3)
    if (present(a)) then
      a(1) = 88
      gx(3) = 888
    end if
  end subroutine opt_val_no_copyout

  function fn_static_bounds() result(r)
    integer :: r(0:3)
    r = [10, 20, 30, 40]
  end function fn_static_bounds

  function fn_alloc_bounds() result(r)
    integer, allocatable :: r(:)
    allocate(r(-2:2))
    r = [1, 2, 3, 4, 5]
  end function fn_alloc_bounds

  function fn_ptr_bounds() result(r)
    integer, pointer :: r(:)
    r => g_arr
  end function fn_ptr_bounds

  subroutine param_depends_on_auto(n, x, out_sz, out_sum)
    integer, intent(in) :: n
    integer :: work(n)
    integer, value :: x(size(work))
    integer, intent(out) :: out_sz, out_sum
    work = 0
    out_sz = size(x)
    out_sum = sum(x)
    x(1) = -999
  end subroutine param_depends_on_auto
end module m_bounds

program open_status
  use m_bounds
  implicit none
  integer :: ok, sz, s_out, lbl, i, io_s
  integer :: a4(4), wa(3), wr(3), wr2(3)
  integer, allocatable :: aa(:), ab(:), ac(:)
  integer, pointer :: pq(:)
  character(len=4) :: cmax, cmin
  character(len=3) :: ca(3), cmat(2, 2), cdim(2), cemp(0), c_emx, c_emn
  character(len=3) :: ca_e(2)
  complex(8) :: z1, z2, z3
  character(len=12) :: tbuf, tbuf2
  integer :: fval

  call check_null_ptr(null(), null(), ok)
  if (ok /= 1) stop 1

  call val_no_copyout(gx(1:6:2))
  if (gx(1) /= 777) stop 2
  call opt_val_no_copyout(gx(1:6:2))
  if (gx(3) /= 888) stop 3

  cmax = max('cat', 'dog ', 'ant')
  cmin = min('cat', 'ant', 'dog')
  if (len(max('ab', 'xyz')) /= 3 .or. cmax /= 'dog ' .or. cmin /= 'ant ') stop 4
  ca_e = max(['aa', 'zz'], ['bbb', 'cc '])
  if (ca_e(1) /= 'bbb' .or. ca_e(2) /= 'zz ') stop 5
  ca = ['cat', 'ant', 'dog']
  if (maxval(ca) /= 'dog' .or. minval(ca) /= 'ant') stop 6
  if (maxloc(ca, 1) /= 3 .or. minloc(ca, 1) /= 2) stop 7
  ca = ['dog', 'ant', 'dog']
  if (maxloc(ca, 1) /= 1 .or. maxloc(ca, 1, back=.true.) /= 3) stop 8
  cmat = reshape(['cat', 'dog', 'ant', 'bee'], [2, 2])
  cdim = maxval(cmat, 1)
  if (cdim(1) /= 'dog' .or. cdim(2) /= 'bee') stop 9
  if (any(maxloc(cmat, 1) /= [2, 2])) stop 10
  c_emx = maxval(cemp)
  c_emn = minval(cemp)
  if (iachar(c_emx(1:1)) /= 0 .or. iachar(c_emn(1:1)) /= 255) stop 11

  z1 = (0.0d0, 0.0d0) ** 2.0d0
  z2 = (0.0d0, 0.0d0) ** (0.0d0, 0.0d0)
  z3 = (2.0d0, 0.0d0) ** (3.0d0, 0.0d0)
  if (abs(z1) > 1.0d-12 .or. abs(z2 - (1.0d0, 0.0d0)) > 1.0d-12 .or. abs(z3 - (8.0d0, 0.0d0)) > 1.0d-12) stop 12

  if (lbound(fn_static_bounds(), 1) /= 1 .or. ubound(fn_static_bounds(), 1) /= 4) stop 13
  if (lbound(fn_alloc_bounds(), 1) /= 1 .or. ubound(fn_alloc_bounds(), 1) /= 5) stop 14
  if (lbound(fn_ptr_bounds(), 1) /= 1 .or. ubound(fn_ptr_bounds(), 1) /= 4) stop 15
  pq => fn_ptr_bounds()
  if (lbound(pq, 1) /= -3 .or. ubound(pq, 1) /= 0) stop 16
  aa = fn_static_bounds()
  ab = fn_alloc_bounds()
  ac = fn_ptr_bounds()
  if (lbound(aa, 1) /= 1 .or. lbound(ab, 1) /= 1 .or. lbound(ac, 1) /= 1) stop 17

  a4 = [1, 2, 3, 4]
  call param_depends_on_auto(4, a4, sz, s_out)
  if (sz /= 4 .or. s_out /= 10 .or. a4(1) /= 1) stop 18

  wa = [0, 2, 5]
  wr = 0
  where (wa == 0)
    wr = -1
  elsewhere (10 / wa > 2)
    wr = 1
  end where
  if (any(wr /= [-1, 1, 0])) stop 19
  wr2 = 0
  where (wa /= 0)
    where (10 / wa > 2)
      wr2 = 9
    end where
  end where
  if (any(wr2 /= [0, 9, 0])) stop 20

  assign 20 to lbl
  i = 0
  go to lbl
  i = 99
20 if (i /= 0) stop 21

  write(tbuf, '(A, T6, A)') 'hi', 'x'
  if (tbuf /= 'hi   x      ') stop 22
  write(tbuf2, '(A, T2, A)') 'hello', 'Z'
  if (tbuf2 /= 'hZllo       ') stop 23

  open(unit=41, file='@status.txt@', status='replace')
  write(41, '(A, T6, A, /, A, T2, A)') 'hi', 'x', 'hello', 'Z'
  close(41)
  open(unit=41, file='@status.txt@')
  read(41, '(A)') tbuf
  read(41, '(A)') tbuf2
  close(41)
  if (tbuf /= 'hi   x      ' .or. tbuf2 /= 'hZllo       ') stop 24
  open(unit=42, file='@status.txt@', status='new', iostat=io_s)
  if (io_s == 0) stop 25
  open(unit=42, file='@missing.txt@', status='old', action='write', iostat=io_s)
  if (io_s == 0) stop 26
  open(unit=41, file='@status.txt@', status='old')
  close(41, status='delete')

  stop 94
end program open_status
"#;
    let dir = ScratchDir::new("value_arrays_character_extrema_and_open_status");
    let src = src
        .replace("@status.txt@", &dir.path("status.txt"))
        .replace("@missing.txt@", &dir.path("missing.txt"));
    assert_eq!(run_all(&src), 94);
}

/// An OPEN of a connected unit names the same file when FILE= is omitted or names it by
/// any path or hard link (F2018 12.5.6.1): the connection and position stay; STATUS= other
/// than OLD, or a differing FORM=, ACTION=, or RECL=, is IOSTAT 5002. As in gfortran 16,
/// POSITION= 'ASIS' and 'APPEND' leave the position and 'REWIND' rewinds.
#[test]
#[cfg(feature = "linker")]
fn open_of_a_connected_unit_keeps_the_connection_to_the_same_file() {
    let src = r#"
program reopen
  integer :: ios
  character(len=8) :: s
  open(10, file='@r@', status='old')
  read(10, '(A)') s
  if (s /= 'zero') stop 1
  open(10, iostat=ios)
  if (ios /= 0) stop 2
  write(10, '(A)') 'one'
  open(10, file='@r@', status='old', iostat=ios)
  if (ios /= 0) stop 3
  write(10, '(A)') 'two'
  open(10, file='@dotr@', iostat=ios)
  if (ios /= 0) stop 4
  write(10, '(A)') 'three'
  open(10, file='@link@', iostat=ios)
  if (ios /= 0) stop 5
  write(10, '(A)') 'four'
  open(10, file='@r@', status='replace', iostat=ios)
  if (ios /= 5002) stop 6
  open(10, file='@r@', form='unformatted', iostat=ios)
  if (ios /= 5002) stop 7
  open(10, file='@r@', action='read', iostat=ios)
  if (ios /= 5002) stop 8
  open(10, file='@r@', recl=100, iostat=ios)
  if (ios /= 5002) stop 9
  open(10, file='@r@', position='asis', iostat=ios)
  if (ios /= 0) stop 10
  write(10, '(A)') 'five'
  open(10, file='@other@', status='replace', iostat=ios)
  if (ios /= 0) stop 11
  write(10, '(A)') 'other'
  write(10, '(A)') 'more'
  close(10)
  open(10, file='@r@', status='old')
  read(10, '(A)') s
  if (s /= 'zero') stop 12
  read(10, '(A)') s
  if (s /= 'one') stop 13
  read(10, '(A)') s
  if (s /= 'two') stop 14
  read(10, '(A)') s
  if (s /= 'three') stop 15
  read(10, '(A)') s
  if (s /= 'four') stop 16
  read(10, '(A)') s
  if (s /= 'five') stop 17
  read(10, '(A)', iostat=ios) s
  if (ios >= 0) stop 18
  close(10)
  open(10, file='@other@', status='old')
  read(10, '(A)') s
  if (s /= 'other') stop 19
  open(10, file='@other@', position='append', iostat=ios)
  if (ios /= 0) stop 22
  write(10, '(A)') 'next'
  open(10, file='@other@', position='rewind', iostat=ios)
  if (ios /= 0) stop 23
  read(10, '(A)') s
  if (s /= 'other') stop 24
  open(10, position='append', iostat=ios)
  if (ios /= 0) stop 25
  read(10, '(A)') s
  if (s /= 'next') stop 26
  read(10, '(A)', iostat=ios) s
  if (ios >= 0) stop 27
  close(10)
  open(11, status='scratch')
  write(11, '(A)') 'tmp'
  open(11, status='scratch', iostat=ios)
  if (ios /= 0) stop 20
  rewind(11)
  read(11, '(A)') s
  if (s /= 'tmp') stop 21
end program
"#;
    let dir = ScratchDir::new("open_of_a_connected_unit_keeps_the_connection");
    std::fs::write(dir.path("r.txt"), "zero\n").expect("r.txt");
    std::fs::hard_link(dir.path("r.txt"), dir.path("link.txt")).expect("link.txt");
    let dot = dir.0.join(".").join("r.txt").to_string_lossy().into_owned();
    let src = src
        .replace("@r@", &dir.path("r.txt"))
        .replace("@dotr@", &dot)
        .replace("@link@", &dir.path("link.txt"))
        .replace("@other@", &dir.path("other.txt"));
    assert_eq!(run_all(&src), 0);
}

/// The connection modes (F2018 12.5.2, 12.6.2): an OPEN's are the unit's, a data transfer
/// statement's and then an edit descriptor's take precedence, a reopen merges the ones it
/// gives, and a value the specifier does not take is IOSTAT 5002. PAD='NO' ends a field
/// that runs past its record with an end of record. The results are gfortran 16's.
#[test]
#[cfg(feature = "linker")]
fn connection_modes_of_open_and_of_the_statement_apply() {
    let src = r#"
program modes
  implicit none
  integer :: i, j, k(3), ios
  real :: x
  complex :: z
  character(len=80) :: o, r(6)
  character(len=8) :: m, s
  character(len=2) :: c(3)
  namelist /g/ k, c
  open(10, status='scratch', blank='zero', decimal='comma')
  write(10, '(A)') ' 1 2 1,5'
  rewind(10)
  read(10, '(I4,F4.1)') i, x
  if (i /= 102 .or. x /= 1.5) stop 1
  rewind(10)
  read(10, '(BN,I4,F4.1)') i, x
  if (i /= 12 .or. x /= 1.5) stop 2
  rewind(10)
  read(10, '(I4,F4.1)', blank='null') i, x
  if (i /= 12 .or. x /= 1.5) stop 3
  rewind(10)
  write(10, '(F5.1)', decimal='point') 2.5
  rewind(10)
  read(10, '(A)') s
  if (s /= '  2.5') stop 23
  close(10)
  o = ' 1 2 1,5'
  read(o, '(I4,F4.1)', blank='zero', decimal='comma') i, x
  if (i /= 102 .or. x /= 1.5) stop 4
  write(o, '(F5.1,F5.1)', round='down', decimal='comma') 1.29, -1.21
  if (o /= '  1,2 -1,3') stop 5
  write(o, '(I3,F6.2,SS,I3)', sign='plus  ') 5, 1.5, 6
  if (o /= ' +5 +1.50  6') stop 6
  m = 'bogus'
  write(o, '(F5.1)', decimal=m, iostat=ios) 2.5
  if (ios /= 5002) stop 7
  m = 'COMMA'
  write(o, '(F5.1)', decimal=m) 2.5
  if (o /= '  2,5') stop 8
  open(11, status='scratch', pad='no')
  write(11, '(A)') '12'
  write(11, '(A)') '345'
  rewind(11)
  i = -1
  read(11, '(I5)', iostat=ios) i
  if (ios /= -2 .or. i /= -1) stop 9
  rewind(11)
  read(11, '(I5)', pad='yes') i
  if (i /= 12) stop 10
  rewind(11)
  read(11, '(I1,/,I5)', iostat=ios) i, j
  if (ios /= -2 .or. i /= 1) stop 11
  close(11)
  z = (1.5, -2.0)
  write(o, *, decimal='comma') 1.5, 2, z
  if (o /= '   1,50000000               2            (1,50000000;-2,00000000)') stop 12
  write(o, *, sign='plus') 2, -0.0
  if (o /= '          +2  -0.00000000') stop 13
  write(o, *, delim='apostrophe') 'a''b', 'c"d', 5
  if (o /= ' ''a''''b'' ''c"d''           5') stop 14
  write(o, *, delim='quote') 'a''b', 'c"d'
  if (o /= ' "a''b" "c""d"') stop 15
  write(o, *, delim='none') 'a''b', 'c"d', 5
  if (o /= ' a''bc"d           5') stop 16
  k = [1, 2, 2]
  c = ['ab', 'ab', 'cd']
  r = ''
  write(r, nml=g, decimal='comma')
  if (r(2) /= ' K=1          ; 2*2          ;') stop 17
  r = ''
  write(r, nml=g, delim='none')
  if (r(3) /= ' C= 2*abcd') stop 18
  r = ''
  write(r, nml=g, delim='apostrophe', sign='plus')
  if (r(2) /= ' K=+1         , 2*+2         ,' .or. r(3) /= ' C= 2*''ab'',''cd'',') stop 19
  open(12, status='scratch', sign='plus')
  write(12, '(F5.1)') 1.5
  open(12, decimal='comma')
  write(12, '(F5.1)') 2.5
  open(12, sign='suppress')
  write(12, '(F5.1)') 3.5
  rewind(12)
  read(12, '(A)') s
  if (s /= ' +1.5') stop 20
  read(12, '(A)') s
  if (s /= ' +2,5') stop 21
  read(12, '(A)') s
  if (s /= '  3,5') stop 22
  close(12)
end program
"#;
    assert_eq!(run_all(src), 0);
}

#[test]
#[cfg(feature = "linker")]
fn internal_file_arrays_tab_edits_backspace_and_inquire_size() {
    let src = r#"
module m_wrap
  implicit none
  type :: pt
    integer :: x
    integer :: y
  end type pt

  type :: leaf_box
    integer, allocatable :: v(:)
    character(len=:), allocatable :: tag
  end type leaf_box

  type :: wrap_box
    type(leaf_box) :: inner
    integer :: id
  end type wrap_box

  type :: box_int
    integer :: v
  end type box_int

  interface assignment(=)
    module procedure assign_box_int
  end interface

  integer, target :: g_neg(-3:0) = [10, 20, 30, 40]
  integer :: elem_eval_count = 0
contains
  elemental integer function safe_div(a, b)
    integer, intent(in) :: a, b
    safe_div = a / b
  end function safe_div

  elemental subroutine assign_box_int(lhs, rhs)
    type(box_int), intent(out) :: lhs
    integer, intent(in) :: rhs
    lhs%v = 100 / rhs
  end subroutine assign_box_int

  function fn_ptr_neg() result(r)
    integer, pointer :: r(:)
    r => g_neg
  end function fn_ptr_neg

  function make_wrap(id_in, a, b, s) result(w)
    integer, intent(in) :: id_in, a, b
    character(len=*), intent(in) :: s
    type(wrap_box) :: w
    w%id = id_in
    w%inner%v = [a, b]
    w%inner%tag = s
  end function make_wrap

  subroutine check_entry_char_len(n, ok)
    integer, intent(inout) :: n
    integer, intent(out) :: ok
    character(len=n), allocatable :: ca
    character(len=n), pointer :: cp
    character(len=4), target :: tgt
    integer :: m_len
    n = 1
    allocate(ca)
    ca = 'abcd'
    tgt = 'wxyz'
    cp => tgt
    ok = 0
    if (len(ca) == 4 .and. ca == 'abcd' .and. len(cp) == 4 .and. cp == 'wxyz') then
      m_len = 5
      block
        character(len=m_len), allocatable :: ba
        m_len = 2
        allocate(ba)
        ba = 'hello'
        if (len(ba) == 5 .and. ba == 'hello') ok = 1
      end block
    end if
  end subroutine check_entry_char_len

  subroutine alloc_and_drop(k)
    integer, intent(in) :: k
    type(wrap_box) :: local_w
    local_w = make_wrap(k, k, k + 1, 'tmp')
    if (local_w%inner%v(1) /= k) stop 91
  end subroutine alloc_and_drop

  subroutine read_g_assumed(buf, s)
    character(len=*), intent(in) :: buf
    character(len=*), intent(out) :: s
    read(buf, '(G6.0)') s
  end subroutine read_g_assumed
end module m_wrap

program internal_files
  use m_wrap
  implicit none
  integer :: n, ok, i, j, k, ios, sz1, sz2
  integer :: src_mv(3), dst_mv(3)
  integer, allocatable :: dst_al(:), aa(:), ab(:), ac(:)
  type(wrap_box) :: w1, w2, wa(2), wb(2)
  type(wrap_box), allocatable :: wp
  type(pt) :: pts(-2:0)
  integer :: xw(4), yw(4), tri(3, 3), fm(2, 3)
  type(box_int) :: bw(4)
  integer, target :: tarr(5)
  integer, pointer :: pq(:)
  character(len=4), target :: cs
  character(len=:), pointer :: cp
  character(len=16) :: lines(3), grid(2, 2)
  character(len=12) :: tb1, tb2, tb3, tb4
  character(len=4) :: s4, s4b
  character(len=2) :: s2
  character(len=6) :: del_st
  integer :: r1, r2, r3, n1, n2, n3, n4
  logical :: ex1, ex2, op1
  character(len=8) :: dt_d
  character(len=10) :: dt_t
  character(len=5) :: dt_z
  integer :: dt_v(8)

  ! 1. CHARACTER(LEN=n), ALLOCATABLE / POINTER keep the entry length after n changes.
  n = 4
  call check_entry_char_len(n, ok)
  if (ok /= 1 .or. n /= 1) stop 1

  ! 2. Elemental array MVBITS on explicit and allocatable arrays.
  src_mv = [15, 7, 3]
  dst_mv = [0, 0, 0]
  call mvbits(src_mv, 0, 2, dst_mv, 2)
  if (any(dst_mv /= [12, 12, 12])) stop 2
  allocate(dst_al(3))
  dst_al = 0
  call mvbits(src_mv, [0, 1, 0], [3, 2, 1], dst_al, [1, 2, 3])
  if (any(dst_al /= [14, 12, 8])) stop 3

  ! 3. Deep copy, self-assign, overwrite, array-of-derived, DEALLOCATE, and scope cleanup.
  w1 = make_wrap(1, 10, 20, 'alpha')
  w2 = w1
  w1%inner%v(1) = 999
  w1%inner%tag = 'mut'
  if (w2%inner%v(1) /= 10 .or. w2%inner%v(2) /= 20 .or. w2%inner%tag /= 'alpha') stop 4
  w2 = w2
  if (w2%inner%v(1) /= 10 .or. w2%inner%tag /= 'alpha') stop 5
  w2 = make_wrap(2, 30, 40, 'beta')
  if (w2%id /= 2 .or. w2%inner%v(2) /= 40 .or. w2%inner%tag /= 'beta') stop 6
  wa(1) = make_wrap(11, 1, 2, 'one')
  wa(2) = make_wrap(22, 3, 4, 'two')
  wb = wa
  wa(1)%inner%v(1) = -1
  if (wb(1)%inner%v(1) /= 1 .or. wb(2)%inner%tag /= 'two') stop 7
  allocate(wp)
  wp = make_wrap(3, 5, 6, 'heap')
  if (wp%inner%v(2) /= 6) stop 8
  deallocate(wp)
  do k = 1, 5
    call alloc_and_drop(k)
  end do

  ! 4. 1-based bounds on derived array component section and ALLOCATE SOURCE/MOLD=func().
  pts(-2) = pt(1, 10)
  pts(-1) = pt(2, 20)
  pts(0) = pt(3, 30)
  if (lbound(pts%x, 1) /= 1 .or. ubound(pts%x, 1) /= 3) stop 9
  aa = pts%x
  if (lbound(aa, 1) /= 1 .or. any(aa /= [1, 2, 3])) stop 10
  allocate(ab, source=fn_ptr_neg())
  allocate(ac, mold=fn_ptr_neg())
  if (lbound(ab, 1) /= 1 .or. ubound(ab, 1) /= 4 .or. any(ab /= [10, 20, 30, 40])) stop 11
  if (lbound(ac, 1) /= 1 .or. ubound(ac, 1) /= 4) stop 12

  ! 5. WHERE with lazy elemental function and elemental defined assignment.
  xw = [0, 2, 0, 5]
  yw = -1
  where (xw /= 0)
    yw = safe_div(10, xw)
  end where
  if (any(yw /= [-1, 5, -1, 2])) stop 13
  bw = box_int(-1)
  where (xw > 0)
    bw = xw
  end where
  if (bw(1)%v /= -1 .or. bw(2)%v /= 50 .or. bw(3)%v /= -1 .or. bw(4)%v /= 20) stop 14

  ! 6. Nested rectangular & triangular FORALL and WHERE inside FORALL.
  tri = 0
  forall (i = 1:3)
    forall (j = 1:i)
      tri(i, j) = i * 10 + j
    end forall
  end forall
  if (tri(1, 1) /= 11 .or. tri(1, 2) /= 0 .or. tri(3, 2) /= 32 .or. tri(3, 3) /= 33) stop 15
  fm = reshape([1, -2, 3, -4, 5, 6], [2, 3])
  forall (i = 1:2)
    where (fm(i, :) > 0)
      fm(i, :) = fm(i, :) * 10
    end where
  end forall
  if (any(fm(1, :) /= [10, 30, 50]) .or. any(fm(2, :) /= [-2, -4, 60])) stop 16

  ! 7. ASSOCIATED(ptr, target) for array pointers and scalar CHARACTER pointers.
  tarr = [1, 2, 3, 4, 5]
  pq => tarr
  if (.not. associated(pq, tarr)) stop 17
  pq => tarr(1:2)
  if (associated(pq, tarr)) stop 18
  pq => tarr(1:5:2)
  if (associated(pq, tarr)) stop 19
  pq => tarr(1:0)
  if (associated(pq, tarr)) stop 20
  cs = 'ABCD'
  cp => cs
  if (.not. associated(cp, cs)) stop 21
  cp => cs(1:2)
  if (associated(cp, cs)) stop 21
  cp => cs(2:4)
  if (associated(cp, cs)) stop 21
  cp => cs(2:1)
  if (associated(cp, cs)) stop 22

  ! 8. Internal file CHARACTER arrays (1D, strided, 2D) WRITE & READ + EOF.
  lines = 'XXXXXXXXXXXXXXXX'
  write(lines, '(I2/I2)') 11, 22
  if (lines(1)(1:2) /= '11' .or. lines(2)(1:2) /= '22' .or. lines(3) /= 'XXXXXXXXXXXXXXXX') stop 23
  r1 = 0; r2 = 0; r3 = 99
  read(lines, '(I2)') r1, r2
  if (r1 /= 11 .or. r2 /= 22) stop 24
  r1 = 0; r2 = 0
  read(lines(1:2), *) r1, r2
  if (r1 /= 11 .or. r2 /= 22) stop 25
  read(lines(1:2), '(I2)', iostat=ios) r1, r2, r3
  if (ios >= 0 .or. r3 /= 99) stop 26
  grid = '----------------'
  write(grid, '(I2)') 1, 2, 3, 4
  read(grid, '(I2)') n1, n2, n3, n4
  if (n1 /= 1 .or. n2 /= 2 .or. n3 /= 3 .or. n4 /= 4) stop 27

  ! 9. TLn, TRn, nX non-overwriting positioning + Gw.d on CHARACTER WRITE & READ.
  write(tb1, '(A, TL2, A)') 'ABCD', 'XY'
  write(tb2, '(A, T2, 2X, A)') 'ABCDEF', 'Z'
  write(tb3, '(A, T2, TR2, A)') 'ABCDEF', 'W'
  write(tb4, '(G6.0)') 'AB'
  if (tb1 /= 'ABXY        ' .or. tb2 /= 'ABCZEF      ') stop 28
  if (tb3 /= 'ABCWEF      ' .or. tb4 /= '    AB      ') stop 29
  tb1 = 'ABCD'
  read(tb1, '(A4, TL2, A2)') s4, s2
  if (s4 /= 'ABCD' .or. s2 /= 'CD') stop 30
  tb1 = '  PQRS'
  read(tb1, '(G6.0)') s4
  call read_g_assumed('  WXYZ', s4b)
  if (s4 /= 'PQRS' .or. s4b /= 'WXYZ') stop 31

  ! 10. List-directed READ null values.
  n1 = 10; n2 = 20; n3 = 30
  tb1 = '1, , 3'
  read(tb1, *) n1, n2, n3
  if (n1 /= 1 .or. n2 /= 20 .or. n3 /= 3) stop 32
  n1 = 10; n2 = 20; n3 = 30
  tb1 = ', 22, /'
  read(tb1, *) n1, n2, n3
  if (n1 /= 10 .or. n2 /= 22 .or. n3 /= 30) stop 33

  ! 11. BACKSPACE, INQUIRE(SIZE=), and CLOSE(STATUS='DELETE') (const & dynamic).
  open(unit=43, file='@io.txt@', status='replace')
  write(43, '(A, TL2, A)') 'ABCD', 'XY'
  write(43, '(A, T2, 2X, A)') 'ABCDEF', 'Z'
  rewind(43)
  read(43, '(A)') tb1
  read(43, '(A)') tb2
  backspace(43)
  read(43, '(A)') tb3
  backspace(43)
  backspace(43)
  read(43, '(A)') tb4
  if (tb1 /= 'ABXY        ' .or. tb2 /= 'ABCZEF      ') stop 34
  if (tb3 /= 'ABCZEF      ' .or. tb4 /= 'ABXY        ') stop 35
  inquire(unit=43, opened=op1, size=sz1)
  inquire(file='@io.txt@', exist=ex1, size=sz2)
  if (.not. op1 .or. .not. ex1 .or. sz1 /= 12 .or. sz2 /= 12) stop 36
  del_st = 'delete'
  close(43, status=del_st)
  inquire(file='@io.txt@', exist=ex2)
  if (ex2) stop 37

  ! 12. DATE_AND_TIME intrinsic.
  call date_and_time(date=dt_d, time=dt_t, zone=dt_z, values=dt_v)
  if (len_trim(dt_d) /= 8 .or. len_trim(dt_t) /= 10 .or. len_trim(dt_z) /= 5) stop 38
  if (dt_v(1) < 1970 .or. dt_v(2) < 1 .or. dt_v(2) > 12 .or. dt_v(3) < 1 .or. dt_v(3) > 31) stop 39
  if (dt_v(5) < 0 .or. dt_v(5) > 23 .or. dt_v(6) < 0 .or. dt_v(6) > 59 .or. dt_v(7) < 0 .or. dt_v(7) > 59) stop 40

  stop 103
end program internal_files
"#;
    let dir = ScratchDir::new("internal_file_arrays_tab_edits_backspace_and_inquire_size");
    let src = src.replace("@io.txt@", &dir.path("io.txt"));
    assert_eq!(run_all(&src), 103);
}

#[test]
#[cfg(feature = "linker")]
fn array_constructors_newunit_and_inquire_by_file() {
    let dir = ScratchDir::new("array_constructors_newunit_and_inquire_by_file");
    let src = r#"
module m_ctor_io
  implicit none
  type :: alloc_item
    integer :: id
    integer, allocatable :: v(:)
  end type alloc_item

  integer :: g_bump = 1
  integer :: g_bump_calls = 0
  integer :: g_grow_k = 0
  integer :: g_grow_calls = 0
  integer :: g_str_calls = 0
  integer :: g_log(8) = 0
  integer :: g_log_n = 0
contains
  integer function bump()
    g_bump_calls = g_bump_calls + 1
    bump = g_bump
    g_bump = g_bump + 100
  end function bump

  function grow() result(r)
    integer, allocatable :: r(:)
    g_grow_calls = g_grow_calls + 1
    g_grow_k = g_grow_k + 1
    allocate(r(g_grow_k))
    r = g_grow_k
  end function grow

  integer function record_call(v)
    integer, intent(in) :: v
    g_log_n = g_log_n + 1
    g_log(g_log_n) = v
    record_call = v * 10
  end function record_call

  function make_str(idx, n) result(s)
    integer, intent(in) :: idx, n
    character(len=n) :: s
    g_str_calls = g_str_calls + 1
    write(s, '(A1,I3.3)') 's', idx
  end function make_str

  function make_item(idx) result(it)
    integer, intent(in) :: idx
    type(alloc_item) :: it
    it%id = idx
    it%v = [idx, idx * 2]
  end function make_item
end module m_ctor_io

program ctor_io
  use m_ctor_io
  implicit none
  integer, allocatable :: a(:), emp(:)
  character(len=:), allocatable :: sa(:)
  character(len=0) :: zstr
  character(len=0), allocatable :: za(:)
  type(alloc_item), allocatable :: da(:)
  integer :: i, u1, u2, u3, x, y, ios
  logical :: op_u2, op_f, ex_after, op_after, op_u15
  character(len=1) :: v1
  character(len=256) :: v256
  integer :: n0, n0b, st0, st0b, ne, ne2, ste, ste2
  character(len=16) :: line

  ! 1. Implied-DO array constructors: bounds evaluated once, items of varying size, left-to-right order,
  !    dynamic CHARACTERs, derived types with allocatables, empty & zero-length constructors.
  g_bump = 1
  g_bump_calls = 0
  a = [(i, i = 1, bump())]
  if (g_bump_calls /= 1 .or. size(a) /= 1 .or. a(1) /= 1) stop 1

  g_grow_k = 0
  g_grow_calls = 0
  a = [(grow(), i = 1, 5)]
  if (g_grow_calls /= 5 .or. size(a) /= 15) stop 2
  if (any(a /= [1, 2, 2, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 5])) stop 3

  g_log = 0
  g_log_n = 0
  a = [(record_call(i), i = 1, 3), record_call(99)]
  if (g_log_n /= 4 .or. any(g_log(1:4) /= [1, 2, 3, 99])) stop 4
  if (any(a /= [10, 20, 30, 990])) stop 5

  g_str_calls = 0
  sa = [(make_str(i, 4), i = 1, 10)]
  if (g_str_calls /= 10 .or. size(sa) /= 10 .or. len(sa) /= 4) stop 6
  if (sa(1) /= 's001' .or. sa(10) /= 's010') stop 7

  da = [(make_item(i), i = 1, 12)]
  if (size(da) /= 12 .or. da(1)%id /= 1 .or. da(1)%v(2) /= 2) stop 8
  if (da(12)%id /= 12 .or. da(12)%v(1) /= 12 .or. da(12)%v(2) /= 24) stop 9

  emp = [(i, i = 1, 0)]
  if (size(emp) /= 0) stop 10
  zstr = ''
  za = [(zstr, i = 1, 4)]
  if (size(za) /= 4 .or. len(za) /= 0) stop 11

  ! 2. NEWUNIT assigns negative unit <= -2, disjoint from user unit 100, and rejects negative UNIT=.
  open(newunit=u1, status='scratch')
  if (u1 > -2) stop 12
  write(u1, *) 42
  open(unit=100, status='scratch')
  write(100, *) 99
  rewind(u1)
  read(u1, *) x
  rewind(100)
  read(100, *) y
  if (x /= 42 .or. y /= 99) stop 13
  open(unit=-10, status='scratch', iostat=ios)
  if (ios == 0) stop 14

  ! 3. INQUIRE(FILE=..., OPENED=...) across user units and NEWUNIT, plus CLOSE(STATUS='DELETE').
  open(newunit=u2, file='{newunit}', status='replace')
  if (u2 > -2 .or. u2 == u1) stop 15
  write(u2, '(A)') 'hello-unit'
  rewind(u2)
  read(u2, '(A)') line
  if (trim(line) /= 'hello-unit') stop 16
  inquire(unit=u2, opened=op_u2)
  inquire(file='{newunit}', opened=op_f)
  if (.not. op_u2 .or. .not. op_f) stop 17
  close(u2, status='delete')
  inquire(file='{newunit}', exist=ex_after, opened=op_after)
  if (ex_after .or. op_after) stop 18

  open(unit=15, file='{unit15}', status='replace')
  inquire(file='{unit15}', opened=op_u15)
  if (.not. op_u15) stop 19
  close(15, status='delete')
  inquire(file='{unit15}', opened=op_u15)
  if (op_u15) stop 20

  close(u1)
  close(100)
  open(newunit=u3, status='scratch')
  if (u3 /= u1) stop 21
  close(u3)

  ! 4. GET_COMMAND_ARGUMENT & GET_ENVIRONMENT_VARIABLE truncation STATUS = -1.
  call get_command_argument(0, value=v1, length=n0, status=st0)
  call get_command_argument(0, value=v256, length=n0b, status=st0b)
  if (n0 > 1 .and. st0 /= -1) stop 22
  if (n0 > 0 .and. n0 <= 256 .and. (st0b /= 0 .or. n0b /= n0)) stop 23

  call get_environment_variable('PATH', value=v1, length=ne, status=ste)
  if (ne > 1 .and. ste /= -1) stop 24
  call get_environment_variable('PATH', length=ne2, status=ste2)
  if (ne > 0 .and. (ste2 /= 0 .or. ne2 /= ne)) stop 25

  stop 152
end program ctor_io
"#
        .replace("{newunit}", &dir.path("newunit.txt"))
        .replace("{unit15}", &dir.path("unit15.txt"));
    assert_eq!(run_all(&src), 152);
}

#[test]
#[cfg(feature = "linker")]
fn append_position_update_streams_and_short_records() {
    let dir = ScratchDir::new("append_position_update_streams_and_short_records");
    let src = r#"
module m_ops
  implicit none
  type :: vec_t
    integer :: x
  end type vec_t
  type :: abox_t
    integer, allocatable :: v(:)
    character(len=:), allocatable :: s
  end type abox_t
  interface operator(+)
    module procedure pos_vec
  end interface operator(+)
  interface operator(==)
    module procedure eq_vec_arr
  end interface operator(==)
contains
  type(vec_t) function pos_vec(a)
    type(vec_t), intent(in) :: a
    pos_vec%x = a%x + 100
  end function pos_vec

  logical function eq_vec_arr(a, b)
    type(vec_t), intent(in) :: a(:), b(:)
    eq_vec_arr = (size(a) == size(b) .and. size(a) > 0)
  end function eq_vec_arr
end module m_ops

module m_k
  implicit none
  type :: k
    integer :: a
    integer :: b
  end type k
end module m_k

subroutine imp_arr_param(ka, lc, c1, c2, s)
  implicit double precision (a-h)
  implicit character(len=5) (c)
  dimension a(3), c(2)
  parameter (a = [1, 2, 3])
  parameter (c = ['ab', 'cd'])
  integer, intent(out) :: ka, lc
  character(len=5), intent(out) :: c1, c2
  double precision, intent(out) :: s
  ka = kind(a)
  lc = len(c)
  c1 = c(1)
  c2 = c(2)
  s = sum(a)
end subroutine imp_arr_param

subroutine host_use_shadow(res_a, res_b)
  implicit none
  integer, parameter :: k(2) = [10, 20]
  integer, intent(out) :: res_a, res_b
  call run_inner()
contains
  function mk_k() result(r)
    use m_k, only: k
    type(k) :: r
    r%a = 31
    r%b = 42
  end function mk_k

  subroutine run_inner()
    use m_k, only: k
    type(k) :: v
    v = mk_k()
    res_a = v%a
    res_b = v%b
  end subroutine run_inner
end subroutine host_use_shadow

program append_io
  use m_ops
  use ieee_arithmetic
  implicit none
  complex(4), parameter :: ez4(0) = (/ complex(4) :: /)
  complex(8), parameter :: ez8(0) = (/ complex(8) :: /)
  integer, parameter :: a0(0:2) = [10, 20, 30]
  integer, parameter :: b0(3) = a0 + 1
  integer, parameter :: c0(3) = -a0
  complex, parameter :: z0(3) = cmplx(a0, a0 + 1)
  integer, parameter :: m0(3) = merge(a0, a0 * 2, [.true., .false., .true.])
  character(len=4), parameter :: rp(2) = reshape(['abcd'], [2], pad=['x'])
  integer(1), parameter :: i1_min = -127_1 - 1_1
  integer(1), parameter :: i1_abs = abs(i1_min)
  real(4), parameter :: ca4 = abs((1.0_4, 2.0_4))
  type(vec_t), parameter :: v0 = vec_t(1)
  type(vec_t), parameter :: ev(0) = reshape([vec_t(1)], [0])
  type(vec_t) :: v1
  integer :: ka, lc, ra, rb, u, ios, v1i, v2i, v3i
  double precision :: ssum
  character(len=5) :: ic1, ic2
  character(len=16) :: l1, l2, l3
  character(len=3) :: aw1, aw2
  character(len=4) :: ib4
  character(len=1) :: ib1
  real(4) :: cs4
  real(8) :: cs8
  logical :: ex

  ! 1. Empty COMPLEX(4)/(8) array math preserves Complex kind.
  if (kind(sqrt(ez4)) /= 4 .or. kind(aimag(sqrt(ez4))) /= 4 .or. kind(exp(ez4)) /= 4) stop 1
  if (kind(log(ez4)) /= 4 .or. kind(sin(ez4)) /= 4 .or. kind(cos(ez4)) /= 4) stop 2
  if (kind(sqrt(ez8)) /= 8 .or. kind(aimag(sqrt(ez8))) /= 8) stop 3

  ! 2. Unary + and OPERATOR(==) on empty arrays resolve to user interfaces for PARAMETER derived types.
  v1 = +v0
  if (v1%x /= 101) stop 4
  if (ev == ev) stop 5

  ! 3. BLOCK local derived variable with ALLOCATABLE components initialized by a structure constructor.
  block
    type(abox_t) :: bx = abox_t([10, 20, 30], 'hello')
    if (.not. allocated(bx%v) .or. size(bx%v) /= 3 .or. bx%v(2) /= 20) stop 6
    if (.not. allocated(bx%s) .or. len(bx%s) /= 5 .or. bx%s /= 'hello') stop 7
  end block

  ! 4. Implicit F77 PARAMETER arrays preserve implicit element type and CHAR len.
  call imp_arr_param(ka, lc, ic1, ic2, ssum)
  if (ka /= 8 .or. lc /= 5 .or. ic1 /= 'ab   ' .or. ic2 /= 'cd   ' .or. abs(ssum - 6.0d0) > 1.0d-12) stop 8

  ! 5. Lower bound 1 of constant array operations, RESHAPE PAD conversion, ABS of INTEGER(1) and COMPLEX(4).
  if (lbound(a0 + 1, 1) /= 1 .or. lbound(-a0, 1) /= 1) stop 9
  if (lbound(cmplx(a0, a0 + 1), 1) /= 1 .or. lbound(merge(a0, a0, [.true., .false., .true.]), 1) /= 1) stop 10
  if (b0(1) /= 11 .or. c0(3) /= -30 .or. abs(aimag(z0(2)) - 21.0) > 1.0e-5 .or. m0(2) /= 40) stop 11
  if (len(rp(2)) /= 4 .or. rp(2) /= 'x   ') stop 12
  if (kind(i1_abs) /= 1 .or. i1_abs /= -128_1) stop 13
  if (abs(ca4 - abs(cmplx(1.0_4, 2.0_4, 4))) > 1.0e-6_4) stop 14

  ! 6. IEEE_COPY_SIGN result kind matches X (first argument), not Y.
  cs4 = ieee_copy_sign(2.0_4, -3.0_8)
  cs8 = ieee_copy_sign(2.0_8, -3.0_4)
  if (kind(ieee_copy_sign(2.0_4, -3.0_8)) /= 4 .or. abs(cs4 + 2.0_4) > 1.0e-6_4) stop 15
  if (kind(ieee_copy_sign(2.0_8, -3.0_4)) /= 8 .or. abs(cs8 + 2.0_8) > 1.0e-12_8) stop 16

  ! 7. Internal procedures whose USE of a type hides a host PARAMETER agree on the function result type.
  call host_use_shadow(ra, rb)
  if (ra /= 31 .or. rb /= 42) stop 17

  ! 8. OPEN(..., POSITION='APPEND'): BACKSPACE, a WRITE after REWIND ends the file at its record
  ! (F2018 12.3.4.3 p4), ACTION='READ' missing & EOF.
  open(newunit=u, file='{append}', status='replace')
  write(u, '(A)') 'first'
  write(u, '(A)') 'second'
  close(u)

  open(newunit=u, file='{append}', status='old', position='append', iostat=ios)
  if (ios /= 0) stop 18
  backspace(u)
  read(u, '(A)') l1
  if (trim(l1) /= 'second') stop 19
  write(u, '(A)') 'third'
  rewind(u)
  write(u, '(A)') 'HEAD!'
  rewind(u)
  read(u, '(A)') l1
  read(u, '(A)', iostat=ios) l2
  close(u)
  if (trim(l1) /= 'HEAD!' .or. ios /= -1) stop 20

  open(newunit=u, file='{missing}', action='read', position='append', iostat=ios)
  if (ios == 0) stop 21
  inquire(file='{missing}', exist=ex)
  if (ex) stop 22

  open(newunit=u, file='{append}', status='old', action='read', position='append', iostat=ios)
  if (ios /= 0) stop 23
  read(u, '(A)', iostat=ios) l1
  close(u, status='delete')
  if (ios /= -1) stop 24

  ! 9. Direct READ <-> WRITE switching on update streams (formatted and unformatted).
  open(newunit=u, status='scratch')
  write(u, '(A)') 'line1'
  write(u, '(A)') 'line2'
  write(u, '(A)') 'line3'
  rewind(u)
  read(u, '(A)') l1
  if (trim(l1) /= 'line1') stop 26
  write(u, '(A)') 'MOD2!'
  read(u, '(A)', iostat=ios) l3
  if (ios /= -1) stop 27
  rewind(u)
  read(u, '(A)') l1
  read(u, '(A)') l2
  read(u, '(A)', iostat=ios) l3
  close(u)
  if (trim(l1) /= 'line1' .or. trim(l2) /= 'MOD2!' .or. ios /= -1) stop 28

  open(newunit=u, status='scratch', form='unformatted')
  write(u) 11, 22, 33
  rewind(u)
  read(u) v1i
  if (v1i /= 11) stop 29
  write(u) 99
  read(u, iostat=ios) v3i
  if (ios /= -1) stop 30
  rewind(u)
  read(u) v1i, v2i, v3i
  if (v1i /= 11 .or. v2i /= 22 .or. v3i /= 33) stop 31
  read(u) v1i
  read(u, iostat=ios) v2i
  close(u)
  if (v1i /= 99 .or. ios /= -1) stop 34

  ! 10. Aw wider than the item pads a short record before taking the rightmost characters (external and internal).
  open(newunit=u, status='scratch')
  write(u, '(A)') 'ABCD'
  write(u, '(A)') 'A'
  rewind(u)
  read(u, '(A5)') aw1
  read(u, '(A5)') aw2
  close(u)
  if (aw1 /= 'CD ' .or. aw2 /= '   ') stop 32
  ib4 = 'ABCD'
  ib1 = 'A'
  read(ib4, '(A5)') aw1
  read(ib1, '(A5)') aw2
  if (aw1 /= 'CD ' .or. aw2 /= '   ') stop 33

  stop 181
end program append_io
"#
        .replace("{append}", &dir.path("append.txt"))
        .replace("{missing}", &dir.path("missing.txt"));
    assert_eq!(run_all(&src), 181);
}

/// INQUIRE(SIZE=), FLUSH, and BACKSPACE after a READ that left input buffered keep the
/// unit at the record after the one read; none of them calls `fflush` on input.
#[test]
#[cfg(feature = "linker")]
fn size_inquiry_flush_and_backspace_after_input_keep_the_position() {
    let src = r#"
program after_input
  implicit none
  integer :: u, sz
  character(len=8) :: ln
  open(newunit=u, status='scratch')
  write(u, '(A)') 'line1'
  write(u, '(A)') 'line2'
  write(u, '(A)') 'line3'
  write(u, '(A)') 'line4'
  rewind(u)
  read(u, '(A)') ln
  inquire(unit=u, size=sz)
  if (sz /= 24) stop 1
  read(u, '(A)') ln
  if (ln /= 'line2') stop 2
  flush(u)
  read(u, '(A)') ln
  if (ln /= 'line3') stop 3
  backspace(u)
  backspace(u)
  read(u, '(A)') ln
  if (ln /= 'line2') stop 4
  backspace(u)
  backspace(u)
  read(u, '(A)') ln
  if (ln /= 'line1') stop 5
  close(u)
  stop 60
end program after_input
"#;
    assert_eq!(run_all(src), 60);
}

/// A direct-access transfer reads and writes record REC= of a connection with record
/// length RECL= (F2018 12.3.3.3): records land at `(REC-1)*RECL` in any order, a record
/// between them reads as written by none, and formatted records are blank-filled with no
/// record terminator. A record past the end, an output or input list longer than the
/// record, REC= below 1, and ACCESS='DIRECT' without RECL= are errors.
#[test]
#[cfg(feature = "linker")]
fn direct_access_transfers_use_the_record_rec_names() {
    let src = r#"
program direct
  implicit none
  integer :: u, a, b, ios, sz
  character(len=6) :: s
  open(newunit=u, status='scratch', access='direct', recl=4)
  write(u, rec=3) 33
  write(u, rec=1) 11
  inquire(unit=u, size=sz)
  if (sz /= 12) stop 1
  read(u, rec=1) a
  read(u, rec=3) b
  if (a /= 11 .or. b /= 33) stop 2
  read(u, rec=2) a
  if (a /= 0) stop 3
  read(u, rec=4, iostat=ios) a
  if (ios == 0) stop 4
  write(u, rec=2, iostat=ios) 1, 2
  if (ios == 0) stop 5
  read(u, rec=3) b
  if (b /= 33) stop 6
  read(u, rec=1, iostat=ios) a, b
  if (ios == 0) stop 7
  write(u, rec=0, iostat=ios) 1
  if (ios == 0) stop 8
  close(u)
  open(newunit=u, status='scratch', access='direct', recl=6, form='formatted')
  write(u, '(A)', rec=2) 'ab'
  write(u, '(I3/I3)', rec=4) 7, 8
  inquire(unit=u, size=sz)
  if (sz /= 30) stop 9
  read(u, '(A)', rec=2) s
  if (s /= 'ab') stop 10
  read(u, '(I3)', rec=5) a
  if (a /= 8) stop 11
  read(u, '(I3/I3)', rec=4) a, b
  if (a /= 7 .or. b /= 8) stop 12
  write(u, '(A)', rec=1, iostat=ios) 'toolongvalue'
  if (ios == 0) stop 13
  read(u, '(A)', rec=6, iostat=ios) s
  if (ios == 0) stop 14
  read(u, '(I3/I3)', rec=5, iostat=ios) a, b
  if (ios == 0) stop 15
  close(u)
  open(newunit=u, status='scratch', access='direct', iostat=ios)
  if (ios == 0) stop 16
  stop 60
end program direct
"#;
    assert_eq!(run_all(src), 60);
}

/// A direct-access error that no IOSTAT= handles ends the program (F2018 12.11.2).
#[test]
#[cfg(feature = "linker")]
fn an_unhandled_direct_access_error_ends_the_program() {
    for transfer in [
        "write(u, rec=1) 1, 2",
        "read(u, rec=2) a",
        "read(u, '(I3)', rec=2) a",
    ] {
        let src = alloc::format!(
            "program p\n  integer :: u, a\n  open(newunit=u, status='scratch', access='direct', recl=4)\n  \
             write(u, rec=1) 5\n  {transfer}\n  stop 60\nend program p\n"
        );
        assert_eq!(run_all(&src), 2, "{transfer}");
    }
}

/// IOSTAT=, IOMSG=, ERR=, and END= on each statement (F2018 12.11): a condition defines
/// IOSTAT= and IOMSG= and branches to its label; IOMSG= keeps its value when none occurs.
/// A file that cannot be opened gives errno and its text, as gfortran 16 does; the other
/// IOSTAT= values and messages are badc's: gfortran 16 gives "Bad value during integer
/// read", "Bad integer for item 1 in list input", and 5002 with "Non-existing record
/// number" for the missing record.
#[test]
#[cfg(feature = "linker")]
fn io_conditions_define_iostat_and_iomsg_and_branch() {
    let src = r#"
program p
  implicit none
  integer :: ios, k
  character(80) :: msg
  character(8) :: m, o
  msg = 'unchanged'
  open(10, file='/nonexistent/dir/x', status='old', err=1, iomsg=msg, iostat=ios)
  stop 1
1 if (ios /= 2 .or. msg /= "cannot open file '/nonexistent/dir/x': No such file or directory") stop 2
  msg = 'unchanged'
  open(11, status='scratch', iostat=ios, iomsg=msg)
  if (ios /= 0 .or. msg /= 'unchanged') stop 3
  write(11, '(A)') 'abc'
  rewind(11, iostat=ios, iomsg=msg, err=9)
  if (ios /= 0 .or. msg /= 'unchanged') stop 4
  read(11, '(I3)', iostat=ios, iomsg=msg) k
  if (ios /= 5010 .or. msg /= 'bad value in an input field') stop 5
  rewind(11)
  read(11, *, err=2, iomsg=msg) k
  stop 6
2 if (msg /= 'bad value in list input') stop 7
  read(11, *, end=3, iomsg=msg) k
  stop 8
3 if (msg /= 'end of file') stop 9
  m = 'bogus'
  write(o, '(F5.1)', decimal=m, err=4, iomsg=msg) 1.0
  stop 10
4 if (msg /= 'Bad DECIMAL parameter in data transfer statement') stop 11
  open(12, status='scratch', access='direct', recl=4)
  read(12, rec=3, err=5, iostat=ios, iomsg=msg) k
  stop 12
5 if (ios /= 1 .or. msg /= 'record does not exist') stop 13
  close(12, iostat=ios, iomsg=msg, err=9)
  if (ios /= 0) stop 14
  stop
9 stop 15
end program p
"#;
    assert_eq!(run_all(src), 0);
}

/// A condition that neither its label nor IOSTAT= handles ends the program with status 2
/// (F2018 12.11.2, 12.11.3): END= handles no error and ERR= no end of file.
#[test]
#[cfg(feature = "linker")]
fn an_unhandled_io_condition_ends_the_program() {
    for stmt in [
        "open(10, file='/nonexistent/dir/x', status='old')",
        "read(11, *, end=9) k",
        "read(12, err=9) k",
        "read(12) k",
        "read(13, '(I3)', err=9) k",
        "read(11, '(A)')\n  read(11, '(I3)', err=9) k",
    ] {
        let src = alloc::format!(
            "program p\n  integer :: k\n  open(11, status='scratch')\n  write(11, '(A)') 'abc'\n  \
             rewind(11)\n  open(12, status='scratch', form='unformatted')\n  \
             open(13, status='scratch')\n  {stmt}\n  stop 60\n9 stop 61\nend program p\n"
        );
        assert_eq!(run_all(&src), 2, "{stmt}");
    }
}

/// Formatted output follows F2018 13.7 under a constant or a run-time format: B, O, Z,
/// E, D, EN, kP, G, G0, the sign, rounding and decimal modes, field overflow, infinities,
/// reversion, tabs, and the record bounds of an internal file (F2018 12.4).
#[test]
#[cfg(feature = "linker")]
fn formatted_output_edits_each_value_as_its_descriptor_says() {
    let src = r#"
program edits
  implicit none
  character(len=24) :: b, r(3)
  character(len=40) :: long
  character(len=6) :: short, two(2)
  character(len=20) :: f
  character(len=4) :: fa(3) = ['(I1,', 'zzzz', ' I4)']
  character(len=3) :: fg(3, 2)
  integer :: ios
  real(8) :: x = 1234.5678d0, inf, zero = 0
  inf = 1 / zero
  write(b, '(B8.8,O5,Z5)') 5, 8, 255
  if (b /= '00000101   10   FF') stop 1
  write(b, '(SP,I4,F6.2,SS,I3)') 5, 1.5d0, 7
  if (b /= '  +5 +1.50  7') stop 2
  write(b, '(E12.4,D12.4)') x, x
  if (b /= '  0.1235E+04  0.1235D+04') stop 3
  write(b, '(EN12.4,1PE12.4)') -0.000123456d0, x
  if (b /= '************  1.2346E+03') stop 4
  write(b, '(2PF10.2,E12.4E3)') x, x
  if (b /= ' 123456.78 12.346E+002') stop 5
  write(b, '(G12.4,DC,F8.2)') x, x
  if (b /= '   1235.     1234,57') stop 6
  write(b, '(RU,F8.2,RD,F8.2)') 1.005d0, 1.005d0
  if (b /= '    1.01    1.00') stop 7
  write(b, '(3F5.2)') 0.125d0, 0.375d0, 2.5d0
  if (b /= ' 0.12 0.38 2.50') stop 8
  write(b, '(G0)') 0.1d0
  if (b /= '0.10000000000000001') stop 9
  write(b, '(G0)') 1d100
  if (b /= '0.10000000000000000E+101') stop 10
  write(b, '(F10.3,F3.1,F2.1,ES9.1)') inf, -inf, inf, inf - inf
  if (b /= '  Infinity*****      NaN') stop 11
  write(r, '(I5,(I3,I2))') 1, 2, 3, 4, 5, 6
  if (r(1) /= '    1  2 3' .or. r(2) /= '  4 5' .or. r(3) /= '  6') stop 12
  f = '(SP,I3,(I3))'
  write(r, f) 1, 2, 3
  if (r(1) /= ' +1 +2' .or. r(2) /= ' +3') stop 13
  write(b, '(A,T10,A,TL3,A)') 'abc', 'def', 'X'
  if (b /= 'abc      Xef') stop 14
  write(long, '(ES30.22,1X,Z0)') 5d-324, 1.5
  if (long /= '  4.9406564584124654417657-324 3FC00000') stop 15
  f = '(I3,'
  write(b, f, iostat=ios) 5
  if (ios /= 5006) stop 16
  f = '(5X)'
  write(b, f, iostat=ios) 5
  if (ios /= 5006) stop 17
  f = '(F8.2)'
  write(b, f, iostat=ios) 5
  if (ios /= 5006) stop 18
  write(short, '(SP,I4,F6.2)', iostat=ios) 5, 1.5d0
  if (ios /= -2 .or. short(1:4) /= '  +5') stop 19
  write(short, '(I3,/)', iostat=ios) 1
  if (ios /= -1 .or. short(1:3) /= '  1') stop 20
  write(two, '(I3,/,I3)', iostat=ios) 1, 2
  if (ios /= 0 .or. two(1) /= '  1' .or. two(2) /= '  2') stop 21
  write(long, '(E40.3E20)') 1.5d0
  if (long /= '             0.150E+00000000000000000001') stop 22
  write(long, '(EX0.3,1X,EX0.0,1X,EX0.0)') 1.5d0, -0.75d0, transfer(1_8, 1d0)
  if (long /= '0X1.800P+0 -0X1.8P-1 0X1.P-1074') stop 23
  write(b, fa(1:3:2)) 6, 7
  if (b /= '6   7') stop 24
  fg = reshape(['(I2', ',  ', 'X, ', 'I3)', '   ', '   '], [3, 2])
  write(b, fg) 3, 4
  if (b /= ' 3   4') stop 25
  open(10, status='scratch')
  f = '(I3)'
  write(10, f, iostat=ios) 'x'
  write(10, '(A)') 'z'
  rewind(10)
  read(10, '(A)') b
  if (ios /= 5006 .or. b /= 'z') stop 26
  close(10)
end program
"#;
    assert_eq!(run_all(src), 0);
}

/// Formatted input follows F2018 13.7 under a constant or a run-time format: I, B, O,
/// Z, F, E, D, G, L and A fields, BN/BZ, DC, kP, the implied decimal point, directed
/// rounding, IEEE exceptional and hexadecimal values, positioning, records, reversion,
/// the end of the file, and the IOSTAT= value of each error.
#[test]
#[cfg(feature = "linker")]
fn formatted_input_reads_each_field_as_its_descriptor_says() {
    let src = r#"
program reads
  implicit none
  character(len=60) :: b
  character(len=8) :: lines(3) = ['  1   2 ', '  3   4 ', '  5   6 ']
  character(len=20) :: f
  character(len=5) :: c
  character(len=2) :: two = '12'
  integer :: i, j, k(4), ios
  real(8) :: x, w
  real(4) :: y
  complex(8) :: z
  logical :: l
  b = '  12  -7 1.5   T hello'
  read(b, '(2I4,F4.1,L4,1X,A5)') i, j, x, l, c
  if (i /= 12 .or. j /= -7 .or. x /= 1.5d0 .or. .not. l .or. c /= 'hello') stop 1
  b = '12345 1 2 1,5'
  read(b, '(F5.2,BZ,I4,DC,F4.1)') x, i, y
  if (x /= 123.45d0 .or. i /= 102 .or. y /= 1.5) stop 2
  b = '0.1'
  read(b, '(RU,F3.1)') y
  read(b, '(RD,F3.1)') x
  write(b, '(Z8.8,1X,Z16.16)') y, x
  if (b /= '3DCCCCCD 3FB9999999999999') stop 3
  b = '2.4703282292062328e-324 2.4703282292062327e-324'
  read(b, '(2E24.0)') x, w
  write(b, '(Z16.16,1X,Z16.16)') x, w
  if (b /= '0000000000000001 0000000000000000') stop 4
  b = '0X1.8P1  -Inf  NaN'
  read(b, '(F7.0,F6.0,F5.0)') x, z
  if (x /= 3 .or. real(z) > -huge(x) .or. aimag(z) == aimag(z)) stop 5
  b = '1.5E1 1.5+1 1.5'
  read(b, '(2P,F5.1,F6.1,F4.1)') x, z
  if (x /= 15 .or. real(z) /= 15 .or. aimag(z) /= 0.015d0) stop 6
  b = '101ff3FC00000    '
  read(b, '(B3,Z2,Z8,F4.1)') i, j, y, x
  if (i /= 5 .or. j /= 255 .or. y /= 1.5 .or. x /= 0) stop 7
  b = 'ab12cd34  .T 42abcdefg'
  read(b, '(T7,I2,TL6,I2,T9,G4.0,G3.0,A7)') i, j, l, k(1), c
  if (i /= 34 .or. j /= 12 .or. .not. l .or. k(1) /= 42 .or. c /= 'cdefg') stop 8
  read(two, '(I5,A)') i, c
  if (i /= 12 .or. c /= ' ') stop 9
  read(lines, '(2I4)') i, j, k
  if (i /= 1 .or. j /= 2 .or. any(k /= [3, 4, 5, 6])) stop 10
  read(lines, '(I4/I4)') i, j
  if (i /= 1 .or. j /= 3) stop 11
  k = 0
  read(lines, '(I4)', iostat=ios) k
  if (ios /= -1 .or. any(k(1:3) /= [1, 3, 5])) stop 12
  read(lines, '(I4)', end=13) k
  stop 13
13 f = '(F6.0)'
  b = '  1e+2'
  read(b, f) x
  if (x /= 100) stop 14
  b = '12x'
  read(b, '(I3)', err=15) i
  stop 15
15 b = '99999999999'
  read(b, '(I11)', iostat=ios) i
  if (ios /= 5011) stop 16
  f = '(I0)'
  read(b, f, iostat=ios) i
  if (ios /= 5006) stop 17
  f = '("x",I1)'
  read(b, f, iostat=ios) i
  if (ios /= 5006) stop 18
  read(b, '(F3.0)', iostat=ios) i
  if (ios /= 5006) stop 19
  b = '-'
  read(b, '(F3.0)') x
  read(b, '(I3)', iostat=ios) i
  if (x /= 0 .or. ios /= 5010) stop 20
  open(10, status='scratch')
  write(10, '(A)') ' 1.25 2.5', '7', '8'
  rewind(10)
  read(10, '(F5.2,F4.1/I1)') z, i
  read(10, '(I1)') j
  if (z /= (1.25d0, 2.5d0) .or. i /= 7 .or. j /= 8) stop 21
  read(10, '(I1)', iostat=ios) i
  if (ios /= -1) stop 22
  close(10)
end program
"#;
    assert_eq!(run_all(src), 0);
}

/// A `READ` takes a record of any length, in every path: formatted and list-directed
/// input from an internal file, an internal file array, and a unit, namelist input,
/// and formatted direct access.
#[test]
#[cfg(feature = "linker")]
fn a_read_takes_a_record_of_any_length() {
    let src = r#"
program long_records
  implicit none
  call check(4095, 0)
  call check(4096, 20)
  call check(20000, 40)
contains
  subroutine check(n, c)
    integer, intent(in) :: n, c
    character(len=:), allocatable :: rec, recs(:)
    character(len=40) :: f1, f2
    integer :: u, v, w
    namelist /nl/ v
    rec = repeat(' ', n - 5) // '12345'
    allocate(character(len=n) :: recs(2))
    recs(1) = rec
    recs(2) = repeat(' ', n - 5) // '67890'
    write(f1, '(A,I0,A)') '(', n - 5, 'X,I5)'
    write(f2, '(A,I0,A,I0,A)') '(', n - 5, 'X,I5/', n - 5, 'X,I5)'
    v = 0
    read(rec, f1) v
    if (v /= 12345) stop c + 1
    v = 0
    read(rec, *) v
    if (v /= 12345) stop c + 2
    v = 0; w = 0
    read(recs, f2) v, w
    if (v /= 12345 .or. w /= 67890) stop c + 3
    v = 0; w = 0
    read(recs, *) v, w
    if (v /= 12345 .or. w /= 67890) stop c + 4
    open(newunit=u, status='scratch')
    write(u, '(A)') rec, recs(2), '&nl v = ' // repeat(' ', n - 15) // '13579 /'
    rewind(u)
    v = 0; w = 0
    read(u, f2) v, w
    if (v /= 12345 .or. w /= 67890) stop c + 5
    rewind(u)
    v = 0; w = 0
    read(u, *) v, w
    if (v /= 12345 .or. w /= 67890) stop c + 6
    read(u, nml=nl)
    if (v /= 13579) stop c + 7
    close(u)
    open(newunit=u, status='scratch', access='direct', form='formatted', recl=n)
    write(u, f1, rec=1) 12345
    write(u, f1, rec=2) 67890
    v = 0; w = 0
    read(u, f2, rec=1) v, w
    if (v /= 12345 .or. w /= 67890) stop c + 8
    close(u)
  end subroutine
end program
"#;
    assert_eq!(run_all(src), 0);
}

/// List-directed and namelist input read a character value of any length, quoted or
/// not, from an internal file, an internal file array, and a unit.
#[test]
#[cfg(feature = "linker")]
fn list_directed_and_namelist_input_read_a_value_of_any_length() {
    let src = r#"
program long_values
  implicit none
  call check(255, 0)
  call check(256, 20)
  call check(5000, 40)
contains
  subroutine check(n, c)
    integer, intent(in) :: n, c
    character(len=:), allocatable :: s, rec, nml_rec, recs(:)
    character(len=5000) :: t
    integer :: u, k
    namelist /nl/ t
    s = repeat('x', n - 1) // 'y'
    rec = "'" // s // "'"
    nml_rec = '&nl t=' // rec // ' /'
    t = ''
    read(rec, *) t
    if (t /= s) stop c + 1
    t = ''
    read(s, *) t
    if (t /= s) stop c + 2
    allocate(character(len=n + 2) :: recs(2))
    recs(1) = ' 7'
    recs(2) = rec
    t = ''
    read(recs, *) k, t
    if (k /= 7 .or. t /= s) stop c + 3
    t = ''
    read(nml_rec, nml=nl)
    if (t /= s) stop c + 4
    open(newunit=u, status='scratch')
    write(u, '(A)') rec, nml_rec
    rewind(u)
    t = ''
    read(u, *) t
    if (t /= s) stop c + 5
    t = ''
    read(u, nml=nl)
    if (t /= s) stop c + 6
    close(u)
  end subroutine
end program
"#;
    assert_eq!(run_all(src), 0);
}

/// A value of list-directed or namelist input is read as an I, F or L field of its
/// length (F2018 13.10.3.1): an integer outside its kind is a bad value, IOSTAT 5010, and
/// a real converts exactly in its own kind, not through binary64 for real(4).
#[test]
#[cfg(feature = "linker")]
fn list_and_namelist_values_convert_exactly_in_their_kind() {
    let src = r#"
program list_values
  implicit none
  integer(1) :: i1
  integer(2) :: i2
  integer(4) :: i4
  integer(8) :: i8
  real(4) :: x
  real(8) :: y
  complex(8) :: z
  logical :: l
  integer :: ios
  character(len=60) :: s
  namelist /nl/ i4, y
  s = '127'
  read(s, *, iostat=ios) i1
  if (ios /= 0 .or. i1 /= 127) stop 1
  s = '128'
  read(s, *, iostat=ios) i1
  if (ios /= 5010) stop 2
  s = '-128'
  read(s, *, iostat=ios) i1
  if (ios /= 0 .or. i1 /= -128) stop 3
  s = '-129'
  read(s, *, iostat=ios) i1
  if (ios /= 5010) stop 4
  s = '32768'
  read(s, *, iostat=ios) i2
  if (ios /= 5010) stop 5
  s = '-32768'
  read(s, *, iostat=ios) i2
  if (ios /= 0 .or. i2 /= -32767 - 1) stop 6
  s = '2147483648'
  read(s, *, iostat=ios) i4
  if (ios /= 5010) stop 7
  s = '-2147483648'
  read(s, *, iostat=ios) i4
  if (ios /= 0 .or. i4 /= -2147483647 - 1) stop 8
  s = '99999999999'
  read(s, *, iostat=ios) i4
  if (ios /= 5010) stop 9
  s = '9223372036854775807'
  read(s, *, iostat=ios) i8
  if (ios /= 0 .or. i8 /= huge(i8)) stop 10
  s = '9223372036854775808'
  read(s, *, iostat=ios) i8
  if (ios /= 5010) stop 11
  s = '12x'
  read(s, *, iostat=ios) i4
  if (ios /= 5010) stop 12
  s = '1.5'
  read(s, *, iostat=ios) i4
  if (ios /= 5010) stop 13
  s = '1.00000005960464477625'
  read(s, *) x
  if (transfer(x, 0) /= int(z'3F800001')) stop 14
  s = '9007199254740993'
  read(s, *) y
  if (transfer(y, 0_8) /= int(z'4340000000000000', 8)) stop 15
  s = '9007199254740993.000000000000000001'
  read(s, *) y
  if (transfer(y, 0_8) /= int(z'4340000000000001', 8)) stop 16
  s = '1.5d2 2.5q1'
  read(s, *) y, x
  if (y /= 150 .or. x /= 25) stop 17
  s = '1+2'
  read(s, *) y
  if (y /= 100) stop 18
  s = '. -'
  read(s, *, iostat=ios) y
  if (ios /= 5010) stop 19
  s = '.true. F'
  read(s, *) l
  if (.not. l) stop 20
  s = 'x'
  read(s, *, iostat=ios) l
  if (ios /= 5010) stop 21
  s = '( 1.5 , -2.5 ) (1,2)'
  read(s, *) z
  if (z /= (1.5d0, -2.5d0)) stop 22
  s = '(1.5 2.5)'
  read(s, *, iostat=ios) z
  if (ios /= 5010) stop 23
  s = '&nl i4=99999999999 /'
  read(s, nml=nl, iostat=ios)
  if (ios /= 5010) stop 24
  s = '&nl i4=-7, y=0.1 /'
  read(s, nml=nl)
  if (i4 /= -7 .or. y /= 0.1d0) stop 25
  s = '12x'
  read(s, *, err=26) i4
  stop 26
26 open(10, status='scratch')
  read(10, *, end=27) i4
  stop 27
27 rewind(10)
  read(10, *, iostat=ios) i4
  if (ios /= -1) stop 28
  close(10)
end program
"#;
    assert_eq!(run_all(src), 0);
}

/// List-directed output in gfortran's layout (F2018 13.10.4 leaves it to the
/// processor): a blank begins the record and precedes each value but a character
/// value after another, an integer fills the width of its kind's range, a real is
/// 1PG editing with 9 or 17 digits, and a record too short for the values is an
/// end-of-record condition.
#[test]
#[cfg(feature = "linker")]
fn list_directed_output_takes_gfortrans_layout() {
    let src = r#"
program list_out
  use, intrinsic :: ieee_arithmetic
  implicit none
  character(len=120) :: s
  character(len=20) :: t
  integer :: ios
  write(s, *) 5006
  if (s /= '        5006') stop 1
  write(s, *) 5_1, -5_2, -9223372036854775807_8 - 1
  if (s /= '    5     -5 -9223372036854775808') stop 2
  write(s, *) 1.5, 1.0e10, -0.1
  if (s /= '   1.50000000       1.00000000E+10 -0.100000001') stop 3
  write(s, *) 0.1d0, -1d-5
  if (s /= '  0.10000000000000001       -1.0000000000000001E-005') stop 4
  write(s, *) (1.5, -2.5), (0.0d0, 1d100)
  if (s /= '            (1.50000000,-2.50000000)         (0.0000000000000000,1.00000000000000002E+100)') stop 5
  write(s, *) .true., 'ab', 'cd', 7, 'e'
  if (s /= ' T abcd           7 e') stop 6
  write(s, *) ieee_value(1.0, ieee_negative_inf), ieee_value(1d0, ieee_quiet_nan)
  if (s /= '        -Infinity                       NaN') stop 7
  write(s, *) 1.5, 2
  if (s /= '   1.50000000               2') stop 8
  write(t, *, iostat=ios) 1, 2
  if (ios /= -2) stop 9
end program list_out
"#;
    assert_eq!(run_all(src), 0);
}

/// A bad value or an end of file in list-directed input that no IOSTAT=, ERR= or END=
/// handles ends the program (F2018 12.11).
#[test]
#[cfg(feature = "linker")]
fn an_unhandled_condition_in_list_input_ends_the_program() {
    let bad = "program p\n  character(len=4) :: s = '12x'\n  integer :: i\n  read(s, *) i\n  \
               stop 60\nend program p\n";
    assert_eq!(run_all(bad), 2);
    let end = "program p\n  integer :: i\n  open(10, status='scratch')\n  read(10, *) i\n  \
               stop 61\nend program p\n";
    assert_eq!(run_all(end), 2);
}

/// An end of file that no IOSTAT= or END= handles ends the program (F2018 12.11.3).
#[test]
#[cfg(feature = "linker")]
fn an_unhandled_end_of_file_in_a_formatted_read_ends_the_program() {
    let src = "program p\n  character(len=4) :: s(1) = ['1']\n  integer :: i, j\n  \
               read(s, '(I1/I1)') i, j\n  stop 60\nend program p\n";
    assert_eq!(run_all(src), 2);
}

/// A format given at run time is checked by the grammar the compile-time check uses, for
/// output and for input.
#[test]
#[cfg(feature = "linker")]
fn a_format_given_at_run_time_follows_the_constant_format_grammar() {
    let mut src = String::from(
        "program corpus\n  implicit none\n  character(len=80) :: f\n  character(len=20) :: b\n  integer :: ios, k\n",
    );
    for (n, (spec, valid)) in FORMAT_CORPUS.iter().enumerate() {
        let spec = spec.replace('\'', "''");
        src += &format!(
            "  f = '{spec}'\n  write(b, f, iostat=ios)\n  if ((ios == 0) .neqv. .{valid}.) stop {}\n",
            n + 1
        );
    }
    src += "  b = '  5'\n  f = '(1PI3)'\n  read(b, f, iostat=ios) k\n  if (ios /= 5006) stop 998\n\
            f = '(1P,I3)'\n  read(b, f, iostat=ios) k\n  if (ios /= 0 .or. k /= 5) stop 999\n\
            end program\n";
    let rc = run_all(&src);
    assert_eq!(rc, 0, "{:?}", FORMAT_CORPUS.get(rc.max(1) as usize - 1));
}

/// An unlimited format item `*( ... )` (F2018 R1305, 13.4) repeats for as long as items are
/// left, under a constant and a run-time format, for output and input; it starts a record
/// only where a `/` asks, while reversion of a counted group starts one each time.
#[test]
#[cfg(feature = "linker")]
fn an_unlimited_format_item_repeats_while_items_are_left() {
    let src = r#"
program unlimited
  implicit none
  integer :: a(5) = [1, 2, 3, 4, 5], b(5), ios
  character(len=24) :: s, r(3)
  character(len=20) :: f
  write(s, '(A,*(I3))') 'x', a
  if (s /= 'x  1  2  3  4  5') stop 1
  write(s, '(*(I0, :, ","))') a
  if (s /= '1,2,3,4,5') stop 2
  write(r, '(*(1X,2I3/))') a
  if (any(r /= [character(24) :: '   1  2', '   3  4', '   5'])) stop 3
  write(r, '(*(1X,2I3/))') a(1:4)
  if (any(r /= [character(24) :: '   1  2', '   3  4', ''])) stop 4
  f = '(A, 2(I2), *(I4))'
  write(s, f) 'y', a
  if (s /= 'y 1 2   3   4   5') stop 5
  write(s, '(*(2I2))') a
  if (s /= ' 1 2 3 4 5') stop 6
  write(r, '(2I2)') a
  if (any(r /= [character(24) :: ' 1 2', ' 3 4', ' 5'])) stop 7
  write(s, '(*(I3))')
  if (s /= '') stop 8
  s = ' 1 2 3 4 5 6'
  read(s, '(*(I2))') b
  if (any(b /= a)) stop 9
  r = [character(24) :: ' 9 8', ' 7 6', ' 5']
  f = '(*(2I2/))'
  read(r, f) b
  if (any(b /= [9, 8, 7, 6, 5])) stop 10
  read(r, '(2I2)') b
  if (any(b /= [9, 8, 7, 6, 5])) stop 11
  f = '(*(5X))'
  write(s, f, iostat=ios) 1
  if (ios /= 5006) stop 12
  f = '(2*(I3))'
  write(s, f, iostat=ios) 1
  if (ios /= 5006) stop 13
  f = '(*I3)'
  write(s, f, iostat=ios) 1
  if (ios /= 5006) stop 14
  write(s, 100) a
  if (s /= ' 1 2 3 4 5') stop 15
100 format(*(I2))
end program
"#;
    assert_eq!(run_all(src), 0);
}

/// Each number of a format reaches 2147483647. A field of width w > 0 that its digit
/// count or exponent width cannot fit in is asterisks (F2018 13.7.2.1), and a scale
/// factor scales exactly: by 10^k on output, 10^-k on input with no exponent. A field
/// longer than 2^28 characters is an allocation failure, IOSTAT 5014.
#[test]
#[cfg(feature = "linker")]
fn format_numbers_reach_the_largest_default_integer() {
    let src = r#"
program limits
  implicit none
  integer :: a(3) = [1, 2, 3], ios, i
  character(len=12) :: b
  real(8) :: x
  write(b, '(999999999I3)') a
  if (b /= '  1  2  3') stop 1
  write(b, '(2147483647(I2))') a
  if (b /= ' 1 2 3') stop 2
  write(b, '(I2147483647)', iostat=ios) 7
  if (ios /= -2) stop 3
  write(b, '(T2147483647,I1)', iostat=ios) 7
  if (ios /= -2) stop 4
  write(b, '(-2147483647P,F6.2)') 1.5d0
  if (b /= '  0.00') stop 5
  write(b, '(RU,-2147483647P,F6.2)') 1.5d0
  if (b /= '  0.01') stop 6
  write(b, '(2147483647P,F6.2)') 1.5d0
  if (b /= '******') stop 7
  write(b, '(2147483647P,E10.2)', iostat=ios) 1.5d0
  if (ios /= 5006) stop 8
  write(b, '(E10.2E2147483647)') 1.5d0
  if (b /= '**********') stop 9
  b = '15'
  read(b, '(2147483647P,F4.0)') x
  if (x /= 0) stop 10
  read(b, '(-2147483647P,F4.0)') x
  if (.not. (x > huge(x))) stop 11
  write(b, '(F0.300000000)', iostat=ios) 1.5d0
  if (ios /= 5014) stop 12
  write(b, '(I0.300000000)', iostat=ios) 7
  if (ios /= 5014) stop 13
end program
"#;
    assert_eq!(run_all(src), 0);
}

/// Namelist output takes gfortran's layout (F2018 13.11.4 leaves it to the processor): an
/// object per record, repeated values as `r*value`, a record ended after the value that
/// brings the name and values on it past 5, delimited character values, derived-type
/// components and array elements named with their subscripts, record breaks of a scalar
/// internal file as blanks, and the end of an internal file as IOSTAT -2 or -1.
#[test]
#[cfg(feature = "linker")]
fn namelist_output_takes_gfortrans_layout() {
    let src = r#"
program nml_out
  implicit none
  type u
    integer :: p(2)
    character(len=2) :: s
  end type
  type t
    real :: a
    type(u) :: w(2)
  end type
  type(t) :: v(0:1)
  integer :: n(4) = [1, 1, 2, 2], q(5) = [1, 2, 3, 4, 5], e(0), k = 5, ios, i
  real :: x(7) = [1., 2., 2., 3., 4., 5., 6.]
  real :: wi(2)
  complex :: z(2) = [(1., 2.), (1., 2.)]
  logical :: l(3) = [.true., .true., .false.]
  character(len=3) :: c(2) = ['a"b', 'cd ']
  character(len=120) :: r(14), one
  character(len=20) :: few(2)
  character(len=40) :: short
  namelist /g/ n, q, x, z, l, c, e
  namelist /h/ v
  namelist /m/ k
  namelist /p/ wi
  v(0) = t(1.5, [u([1, 1], 'ab'), u([2, 3], 'cd')])
  v(1) = v(0)
  v(1)%w(2)%p = 7
  r = ''
  write(r, nml=g)
  if (r(1) /= ' &G') stop 1
  if (r(2) /= ' N= 2*1          , 2*2          ,') stop 2
  if (r(3) /= ' Q=1          ,2          ,3          ,4          ,5          ,') stop 3
  if (r(4) /= '') stop 4
  if (r(5) /= ' X=  1.00000000    , 2*2.00000000      ,  3.00000000    ,  4.00000000    ,  5.00000000    ,') stop 5
  if (r(6) /= '   6.00000000    ,') stop 6
  if (r(7) /= ' Z= 2*(1.00000000,2.00000000),') stop 7
  if (r(8) /= ' L= 2*T,F,') stop 8
  if (r(9) /= ' C="a""b","cd ",') stop 9
  if (r(10) /= ' E=') stop 10
  if (r(11) /= ' /') stop 11
  if (r(12) /= '') stop 12
  if (r(13) /= '') stop 13
  if (r(14) /= '') stop 14
  r = ''
  write(r, nml=h)
  if (r(1) /= ' &H') stop 15
  if (r(2) /= ' V(0)%A=  1.50000000    ,') stop 16
  if (r(3) /= ' V(0)%W(1)%P= 2*1          ,') stop 17
  if (r(4) /= ' V(0)%W(1)%S="ab",') stop 18
  if (r(5) /= ' V(0)%W(2)%P=2          ,3          ,') stop 19
  if (r(6) /= ' V(0)%W(2)%S="cd",') stop 20
  if (r(7) /= ' V(1)%A=  1.50000000    ,') stop 21
  if (r(8) /= ' V(1)%W(1)%P= 2*1          ,') stop 22
  if (r(9) /= ' V(1)%W(1)%S="ab",') stop 23
  if (r(10) /= ' V(1)%W(2)%P= 2*7          ,') stop 24
  if (r(11) /= ' V(1)%W(2)%S="cd",') stop 25
  if (r(12) /= ' /') stop 26
  write(one, nml=m)
  if (one /= ' &M  K=5          ,  /') stop 27
  wi = -huge(wi)
  wi = wi * 10
  write(one, nml=p)
  if (one /= ' &P  WI= 2*       -Infinity,  /') stop 30
  write(short, nml=g, iostat=ios)
  if (ios /= -2) stop 28
  few = ''
  write(few, nml=m, iostat=ios)
  if (ios /= -2) stop 29
end program
"#;
    assert_eq!(run_all(src), 0);
}

/// The end of a program -- its last statement, STOP, and the EXIT intrinsic -- closes
/// the units it connected, and FLUSH of a unit with no file flushes `stdout`, while the
/// process holds the lock of a stream the program does not own. The C library's other
/// streams are not walked: `fflush(NULL)` waits on that lock.
#[test]
#[cfg(all(unix, feature = "linker", feature = "optimizer"))]
fn program_end_closes_its_units_and_leaves_other_streams() {
    use core::ffi::c_void;
    unsafe extern "C" {
        fn tmpfile() -> *mut c_void;
        fn flockfile(f: *mut c_void);
        fn funlockfile(f: *mut c_void);
        fn fclose(f: *mut c_void) -> i32;
    }
    let dir = ScratchDir::new("program_end_closes_its_units_and_leaves_other_streams");
    let src = r#"
module m_end
  implicit none
contains
  subroutine finish(u, how)
    integer, intent(in) :: u, how
    write(u, '(A)') 'kept'
    flush(6)
    if (how == 1) stop 7
    if (how == 2) call exit(3)
  end subroutine
end module

program p
  use m_end
  implicit none
  integer :: u
  open(newunit=u, file='@out@', status='replace')
  call finish(u, @how@)
end program
"#;
    for (how, want) in [(0, 0), (1, 7), (2, 3)] {
        let out = dir.path(&format!("out{how}.txt"));
        let src = src
            .replace("@out@", &out)
            .replace("@how@", &how.to_string());
        let prog = compile_source(&src).expect("compile");
        let held = unsafe { tmpfile() };
        assert!(!held.is_null(), "tmpfile");
        unsafe { flockfile(held) };
        let (done, ended) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut ignore_diag = |_: &crate::diag::Diagnostic| {};
            let status = crate::jit_run_with_options(
                &prog,
                &[String::from("p")],
                crate::NativeOptions::new(),
                &mut ignore_diag,
            );
            let _ = done.send(status.map_err(|e| format!("{e}")));
        });
        let status = ended.recv_timeout(std::time::Duration::from_secs(20));
        unsafe {
            funlockfile(held);
            fclose(held);
        }
        let status = status.expect("the program's end waited on a stream it does not own");
        assert_eq!(status.expect("JIT"), want, "variant {how}");
        let text = std::fs::read_to_string(&out).expect("unit file");
        assert_eq!(text, "kept\n", "variant {how}");
    }
}

/// BACKSPACE and INQUIRE(SIZE=) on Windows import `ftell` from msvcrt.dll, not `_ftelli64`.
#[test]
fn windows_backspace_and_inquire_size_import_msvcrt_ftell() {
    let src = concat!(
        "program win_ftell\n",
        "  integer :: u, sz1, sz2\n",
        "  open(newunit=u, file='t.tmp', status='replace')\n",
        "  write(u, '(A)') 'abc'\n",
        "  backspace(u)\n",
        "  inquire(unit=u, size=sz1)\n",
        "  inquire(file='t.tmp', size=sz2)\n",
        "  close(u, status='delete')\n",
        "  if (sz1 /= sz2) stop 1\n",
        "end program win_ftell\n",
    );
    let (hir, _) = analyze_source_with_options(src, &CompileOptions::default()).expect("analysis");
    for tgt in [Target::WindowsX64, Target::WindowsAarch64] {
        let prog = lower_to_program(&hir, tgt, LowerOptions::default());
        let mut saw_ftell = false;
        for d in &prog.dylibs {
            for b in &d.bindings {
                assert_ne!(b.real_symbol, "_ftelli64", "{tgt:?} imports _ftelli64");
                if b.local_name == "ftell" {
                    assert_eq!(d.path, "msvcrt.dll");
                    assert_eq!(b.real_symbol, "ftell");
                    assert_eq!(
                        b.return_type_tag,
                        Some(crate::badc_codegen::types::Ty::Int as i64)
                    );
                    saw_ftell = true;
                }
            }
        }
        assert!(saw_ftell, "expected ftell binding for {tgt:?}");
    }
}

/// Formatted OPEN on Windows opens the file in binary mode and not inherited
/// by a child process: "w+bN", not "w+".
#[test]
fn windows_formatted_open_uses_binary_mode() {
    let src = "program p\n  integer :: u\n  open(newunit=u, file='t.tmp', status='replace')\n  close(u, status='delete')\nend program p\n";
    let (hir, _) = analyze_source_with_options(src, &CompileOptions::default()).expect("analysis");
    let prog = lower_to_program(&hir, Target::WindowsX64, LowerOptions::default());
    assert!(prog.data.windows(5).any(|w| w == b"w+bN\0"), "no w+bN mode");
    assert!(!prog.data.windows(3).any(|w| w == b"w+\0"), "w+ mode");
}

/// The runtime's C library calls bind as the target's headers bind each name, and a
/// name they bind to no library, `fclose` on Windows, is an external function the link
/// takes from badc's C library.
#[test]
fn a_c_library_call_binds_as_the_headers_bind_it() {
    let src = "program p\n  integer :: sz\n  inquire(file='t.tmp', size=sz)\nend program p\n";
    let (hir, _) = analyze_source_with_options(src, &CompileOptions::default()).expect("analysis");
    for tgt in Target::ALL {
        let prog = lower_to_program(&hir, tgt, LowerOptions::default());
        let bound = (prog.dylibs.iter())
            .flat_map(|d| d.bindings.iter().map(move |b| (d, b)))
            .find(|(_, b)| b.local_name == "fclose")
            .map(|(d, b)| (d.path.as_str(), b.real_symbol.as_str()));
        let export = tgt.c_library_binding("fclose");
        assert_eq!(bound, export.map(|e| (e.path, e.symbol)), "{tgt:?}");
        let external = (prog.extern_function_imports.iter()).any(|(_, n)| n == "fclose");
        assert_eq!(external, export.is_none(), "{tgt:?}");
    }
}

/// A sequential WRITE ends the file at the record it writes (F2018 12.3.4.3 p4), after a
/// READ, a REWIND, or a BACKSPACE, formatted or unformatted; so do ENDFILE (12.8.3) and a
/// formatted stream WRITE (12.3.4.4 p6). Unformatted stream output leaves the rest.
#[test]
#[cfg(feature = "linker")]
fn a_sequential_write_ends_the_file_at_its_record() {
    let src = r#"
program p
  implicit none
  character(8) :: s
  character(4) :: u
  integer :: n
  call fill('formatted')
  read(10, '(A)') s
  write(10, '(A)') 'X'
  if (.not. ends(2, 'X')) stop 1
  call fill('formatted')
  write(10, '(A)') 'Y'
  if (.not. ends(1, 'Y')) stop 2
  call fill('formatted')
  read(10, '(A)') s
  read(10, '(A)') s
  backspace(10)
  write(10, '(A)') 'Z'
  if (.not. ends(2, 'Z')) stop 3
  call fill('formatted')
  read(10, '(A)') s
  endfile(10)
  if (.not. ends(1, 'aaaa')) stop 4
  call fill('unformatted')
  read(10) u
  write(10) 'XXXX'
  rewind(10)
  read(10) u
  read(10) u
  if (u /= 'XXXX') stop 5
  read(10, iostat=n) u
  if (n /= -1) stop 6
  close(10)
  open(10, file='@tr@', access='stream', status='replace')
  write(10) 'abcdefgh'
  rewind(10)
  write(10) 'XY'
  inquire(10, size=n)
  if (n /= 8) stop 7
  close(10)
  open(10, file='@tr@', access='stream', form='formatted', status='replace')
  write(10, '(A)') 'abcdefgh'
  rewind(10)
  write(10, '(A)') 'XY'
  inquire(10, size=n)
  if (n /= 3) stop 8
  stop 60
contains
  subroutine fill(form)
    character(*), intent(in) :: form
    open(10, file='@tr@', form=form, status='replace')
    if (form == 'formatted') then
      write(10, '(A)') 'aaaa'
      write(10, '(A)') 'bbbb'
      write(10, '(A)') 'cccc'
    else
      write(10) 'aaaa'
      write(10) 'bbbb'
      write(10) 'cccc'
    end if
    rewind(10)
  end subroutine
  logical function ends(n, last)
    integer, intent(in) :: n
    character(*), intent(in) :: last
    integer :: k, ios
    character(8) :: t
    rewind(10)
    ends = .false.
    do k = 1, n
      read(10, '(A)', iostat=ios) t
      if (ios /= 0) return
    end do
    read(10, '(A)', iostat=ios) s
    ends = t == last .and. ios == -1
    close(10)
  end function
end program p
"#;
    let dir = ScratchDir::new("a_sequential_write_ends_the_file_at_its_record");
    assert_eq!(run_all(&src.replace("@tr@", &dir.path("tr.dat"))), 60);
}

/// List-directed and namelist input take the repeats `r*c` and `r*` (F2018 13.10.3.1),
/// and namelist input the null values of consecutive commas (13.11.3.4), as gfortran 16
/// reads them.
#[test]
#[cfg(feature = "linker")]
fn list_input_takes_repeats_and_nulls() {
    let src = r#"
program list_repeats
  implicit none
  integer :: a(6), b(4), d(5), ios
  real :: x
  complex :: z(3)
  character(4) :: c(3)
  character(80) :: t
  namelist /g/ b
  namelist /h/ d, x
  ! r*c is r copies of c, and r* is r null values (F2018 13.10.3.1).
  a = -1
  t = '3*7 2*, 9'
  read(t, *, iostat=ios) a
  if (ios /= 0 .or. any(a /= [7, 7, 7, -1, -1, 9])) stop 1
  c = 'x'
  t = "2*'ab' 1*cd"
  read(t, *, iostat=ios) c
  if (ios /= 0 .or. any(c /= ['ab  ', 'ab  ', 'cd  '])) stop 2
  z = (0, 0)
  t = '2*(1.5,-2) 1*'
  read(t, *, iostat=ios) z
  if (ios /= 0 .or. any(z /= [(1.5, -2.), (1.5, -2.), (0., 0.)])) stop 3
  a = -1
  t = '2*4 /'
  read(t, *, iostat=ios) a
  if (ios /= 0 .or. any(a /= [4, 4, -1, -1, -1, -1])) stop 4
  ! Namelist input takes the same forms, and consecutive commas, or a comma after the
  ! equals sign, are null values (13.11.3.4).
  b = -1
  t = '&g b=2*5, 1*, 8 /'
  read(t, nml=g, iostat=ios)
  if (ios /= 0 .or. any(b /= [5, 5, -1, 8])) stop 5
  d = -1
  x = 0
  t = '&h d=,1,,3, x=2.5 /'
  read(t, nml=h, iostat=ios)
  if (ios /= 0 .or. any(d /= [-1, 1, -1, 3, -1]) .or. x /= 2.5) stop 6
  d = -1
  t = '&h x=1*, d=3*2 /'
  read(t, nml=h, iostat=ios)
  if (ios /= 0 .or. any(d /= [2, 2, 2, -1, -1]) .or. x /= 2.5) stop 7
  stop 23
end program list_repeats
"#;
    assert_eq!(run_all(src), 23);
}

/// List-directed and namelist input take the DECIMAL= and ROUND= modes of the statement
/// over those of the connection (F2018 12.5.2): in the decimal mode COMMA a value has a
/// decimal comma and a semicolon separates values (13.10.2), and a real value is rounded
/// by the mode, as gfortran 16 reads them.
#[test]
#[cfg(feature = "linker")]
fn list_input_takes_the_decimal_and_round_modes() {
    let src = r#"
program list_modes
  implicit none
  real :: a, b, v(3)
  real(8), parameter :: tenth = 0.1d0
  integer :: i, j, k(2), u, ios
  complex :: z
  logical :: l
  character(40) :: s, m
  character(60) :: msg
  character(4) :: c
  namelist /g/ a, i, v, z, c, k
  s = '1,5; 2,25 ;7'
  read(s, *, decimal='comma') a, b, i
  if (a /= 1.5 .or. b /= 2.25 .or. i /= 7) stop 1
  a = -1; b = -1; i = -1; j = -1
  s = '2*0,5;; 4 / 9'
  read(s, *, decimal='comma') a, b, i, j
  if (a /= 0.5 .or. b /= 0.5 .or. i /= -1 .or. j /= 4) stop 2
  s = '(1,5 ; -2,5) ;t'
  read(s, *, decimal='comma') z, l
  if (z /= (1.5, -2.5) .or. .not. l) stop 3
  s = '0.1 -0.1'
  read(s, *, round='up') a, b
  if (real(a, 8) <= tenth .or. real(b, 8) <= -tenth) stop 4
  read(s, *, round='down') a, b
  if (real(a, 8) >= tenth .or. real(b, 8) >= -tenth) stop 5
  m = 'comma'
  s = '7,5'
  read(s, *, decimal=m) a
  if (a /= 7.5) stop 6
  m = 'bogus'
  read(s, *, decimal=m, iostat=ios, iomsg=msg) a
  if (ios /= 5002 .or. msg /= 'Bad DECIMAL parameter in data transfer statement') stop 7
  open(newunit=u, status='scratch', decimal='comma', round='up')
  write(u, '(A)') '0,1'
  write(u, '(A)') "&g a=0,5; i=3; v=2*1,5;3,25; z=(1,5;2,5); c='x;y'; k(2)=9 /"
  write(u, '(A)') '1.5, 2.5'
  rewind(u)
  read(u, *) a
  if (real(a, 8) <= tenth) stop 8
  k = -1
  read(u, nml=g)
  if (a /= 0.5 .or. i /= 3 .or. any(v /= [1.5, 1.5, 3.25])) stop 9
  if (z /= (1.5, 2.5) .or. c /= 'x;y' .or. any(k /= [-1, 9])) stop 10
  read(u, *, decimal='point') a, b
  if (a /= 1.5 .or. b /= 2.5) stop 11
  close(u)
  stop 24
end program list_modes
"#;
    assert_eq!(run_all(src), 24);
}

/// A data transfer or file positioning statement refers to a connected unit (F2018
/// 12.5.4 p2): on a unit that is not, other than the preconnected 0, 5, and 6, it is an
/// error condition, and a WRITE writes nothing.
#[test]
#[cfg(feature = "linker")]
fn a_statement_on_a_unit_that_is_not_connected_is_an_error() {
    let src = r#"
program unconnected
  implicit none
  integer :: ios, k
  character(40) :: m
  k = 22
  m = ''
  write(k, *, iostat=ios, iomsg=m) 1
  if (ios /= 1 .or. m /= 'unit not connected') stop 1
  write(22, '(I3)', iostat=ios) 1
  if (ios /= 1) stop 2
  write(22, iostat=ios) 1
  if (ios /= 1) stop 3
  backspace(22, iostat=ios)
  if (ios /= 1) stop 4
  endfile(22, iostat=ios)
  if (ios /= 1) stop 5
  rewind(22, iostat=ios)
  if (ios /= 1) stop 6
  flush(22, iostat=ios)
  if (ios /= 1) stop 7
  read(22, *, iostat=ios) k
  if (ios /= 1) stop 8
  rewind(6, iostat=ios)
  if (ios /= 0) stop 9
  flush(6, iostat=ios)
  if (ios /= 0) stop 10
  write(6, '(A)', iostat=ios) 'out'
  if (ios /= 0) stop 11
  stop 26
end program unconnected
"#;
    assert_eq!(run_all(src), 26);
}

/// A connection for reading only takes no WRITE or ENDFILE, and one for writing only no
/// READ (F2018 12.5.6.4): each is an error condition, IOSTAT 5007 as in gfortran, and a
/// file read from stays as it was.
#[test]
#[cfg(feature = "linker")]
fn a_connection_takes_only_the_transfers_its_action_allows() {
    let src = r#"
program read_only
  implicit none
  integer :: ios
  character(40) :: m, c
  open(10, file='@ro.txt@', status='replace')
  write(10, '(A)') 'abc'
  close(10)
  open(10, file='@ro.txt@', status='old', action='read')
  m = ''
  write(10, '(A)', iostat=ios, iomsg=m) 'x'
  if (ios /= 5007 .or. m /= 'unit connected for reading only') stop 1
  write(10, *, iostat=ios) 1
  if (ios /= 5007) stop 2
  endfile(10, iostat=ios, iomsg=m)
  if (ios /= 5007 .or. m /= 'unit connected for reading only') stop 3
  rewind(10, iostat=ios)
  if (ios /= 0) stop 4
  m = ''
  read(10, '(A)', iostat=ios) m
  if (ios /= 0 .or. m /= 'abc') stop 5
  read(10, '(A)', iostat=ios) m
  if (ios /= -1) stop 6
  close(10, iostat=ios)
  if (ios /= 0) stop 7
  open(11, file='@new.txt@', status='new', action='write')
  m = ''
  read(11, '(A)', iostat=ios, iomsg=m) c
  if (ios /= 5007 .or. m /= 'unit connected for writing only') stop 9
  read(11, *, iostat=ios) c
  if (ios /= 5007) stop 10
  close(11)
  open(11, file='@new.txt@', status='new', iostat=ios, iomsg=m)
  if (ios == 0 .or. m(1:17) /= "cannot open file ") stop 8
  open(11, file='@new.txt@', status='old')
  close(11, status='delete')
  stop 27
end program read_only
"#;
    let dir = ScratchDir::new("a_connection_takes_only_the_transfers_its_action_allows");
    let src = src
        .replace("@ro.txt@", &dir.path("ro.txt"))
        .replace("@new.txt@", &dir.path("new.txt"));
    assert_eq!(run_all(&src), 27);
}

/// A sequential unformatted record is held between two 4-byte lengths, as gfortran writes
/// it: a READ takes one record (F2018 12.6.4.5.2 p2, 12.3.4.4 p5), an input list longer
/// than the record is an error condition (12.6.4.5.2 p5), and BACKSPACE steps over one
/// record (12.8.2).
#[test]
#[cfg(feature = "linker")]
fn sequential_unformatted_records_carry_their_length() {
    let src = r#"
program unformatted_records
  implicit none
  integer :: u, ios, a, b, n
  integer :: big(3000), back(3000)
  character(8) :: c
  character(40) :: m
  real(8) :: x
  big = [(n, n = 1, 3000)]
  open(newunit=u, file='@rec@', status='replace', form='unformatted')
  write(u) 1, 2
  write(u) 3
  write(u)
  write(u) 'abcdefgh', 2.5d0
  write(u) big
  inquire(unit=u, size=n)
  if (n /= 16 + 12 + 8 + 24 + 12008) stop 1

  ! A READ takes one record, whatever its list leaves of it.
  rewind(u)
  read(u) a
  read(u) b
  if (a /= 1 .or. b /= 3) stop 2
  read(u)
  read(u) c
  if (c /= 'abcdefgh') stop 3
  read(u) back
  if (any(back /= big)) stop 4

  ! BACKSPACE steps over one record of any length, and not past the initial point.
  backspace(u)
  backspace(u)
  read(u) c, x
  if (c /= 'abcdefgh' .or. x /= 2.5d0) stop 5
  backspace(u)
  backspace(u)
  backspace(u)
  read(u) a
  if (a /= 3) stop 6
  backspace(u)
  backspace(u)
  backspace(u)
  read(u) a, b
  if (a /= 1 .or. b /= 2) stop 7

  ! An input list longer than its record is an error condition.
  read(u, iostat=ios, iomsg=m) a, b
  if (ios /= 5016 .or. m /= 'input list longer than the record') stop 8
  rewind(u)
  read(u) a, b
  read(u) a
  read(u)
  read(u) c, x
  read(u) back
  read(u, iostat=ios) a
  if (ios /= -1) stop 9
  close(u)

  ! A length that is negative, as gfortran's subrecords have, or that the record does not
  ! repeat, is an error condition.
  open(newunit=u, file='@rec@', status='replace', form='unformatted', access='stream')
  write(u) -4, 7, -4
  close(u)
  open(newunit=u, file='@rec@', status='old', form='unformatted')
  read(u, iostat=ios, iomsg=m) a
  if (ios /= 1 .or. m /= 'record split into subrecords') stop 10
  close(u)
  open(newunit=u, file='@rec@', status='replace', form='unformatted', access='stream')
  write(u) 4, 7, 8
  close(u)
  open(newunit=u, file='@rec@', status='old', form='unformatted')
  read(u, iostat=ios, iomsg=m) a
  if (ios /= 1 .or. m /= 'incomplete record') stop 11
  close(u, status='delete')
  stop 74
end program unformatted_records
"#;
    let dir = ScratchDir::new("sequential_unformatted_records_carry_their_length");
    assert_eq!(run_all(&src.replace("@rec@", &dir.path("rec.dat"))), 74);
}

/// A sequential READ that ends the file and ENDFILE leave the file after its endfile record
/// (F2018 12.3.4.4 p1, 12.8.3); BACKSPACE then positions before that record (12.8.2), so a
/// READ ends the file again and a WRITE adds the next record.
#[test]
#[cfg(feature = "linker")]
fn backspace_after_the_endfile_record_stays_at_the_end() {
    let src = r#"
program endfile_position
  implicit none
  integer :: u, ios, k
  character(8) :: c
  open(newunit=u, status='scratch')
  write(u, '(A)') 'l1'
  write(u, '(A)') 'l2'
  rewind(u)
  read(u, '(A)') c
  endfile(u)
  backspace(u)
  read(u, '(A)', iostat=ios) c
  if (ios /= -1) stop 1
  backspace(u)
  write(u, '(A)') 'l3'
  rewind(u)
  read(u, '(A)') c
  if (c /= 'l1') stop 2
  read(u, '(A)') c
  if (c /= 'l3') stop 3
  read(u, '(A)', iostat=ios) c
  if (ios /= -1) stop 4
  flush(u)
  backspace(u)
  read(u, '(A)', iostat=ios) c
  if (ios /= -1) stop 5
  backspace(u)
  backspace(u)
  read(u, '(A)') c
  if (c /= 'l3') stop 6
  close(u)

  open(newunit=u, status='scratch', form='unformatted')
  write(u) 7
  rewind(u)
  read(u) k
  read(u, iostat=ios) k
  if (ios /= -1) stop 7
  backspace(u)
  read(u, iostat=ios) k
  if (ios /= -1) stop 8
  backspace(u)
  write(u) 8
  rewind(u)
  read(u) k
  if (k /= 7) stop 9
  read(u) k
  if (k /= 8) stop 10
  close(u)
  stop 71
end program endfile_position
"#;
    assert_eq!(run_all(src), 71);
}
