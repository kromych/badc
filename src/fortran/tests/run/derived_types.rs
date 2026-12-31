//! Derived types, components, constructors, and default initialization.

use super::*;

#[test]
#[cfg(feature = "std")]
fn allocatable_components_through_intrinsics_value_dummies_and_defined_assignment() {
    let src = r#"
module m_box
  implicit none
  type :: box
    integer, allocatable :: v(:)
    character(len=3), allocatable :: tag
  end type box

  type :: node
    integer :: id = 0
    type(node), allocatable :: next
  end type node

  type :: ebox
    integer :: v
    character(len=4) :: s
  end type ebox

  interface assignment(=)
    module procedure assign_ebox
    module procedure assign_ebox_char
  end interface

  integer, target :: g_arr(4) = [10, 20, 30, 40]
  integer :: g_ptr_calls = 0
contains
  function mk_box(a, b, t) result(r)
    integer, intent(in) :: a, b
    character(len=3), intent(in) :: t
    type(box) :: r
    r%v = [a, b]
    allocate(r%tag)
    r%tag = t
  end function mk_box

  function mk_box_arr(n) result(res)
    integer, intent(in) :: n
    type(box) :: res(n)
    integer :: i
    do i = 1, n
      res(i) = mk_box(i, i * 10, 'arr')
    end do
  end function mk_box_arr

  subroutine mutate_value_scalar(b, out_v)
    type(box), value :: b
    integer, intent(out) :: out_v
    b%v(1) = 999
    b%tag = 'ZZZ'
    out_v = b%v(1) + b%v(2)
  end subroutine mutate_value_scalar

  subroutine mutate_value_explicit(b, n, out_v)
    integer, intent(in) :: n
    type(box), value :: b(n)
    integer, intent(out) :: out_v
    b(1)%v(1) = 888
    deallocate(b(2)%v)
    out_v = b(1)%v(1)
  end subroutine mutate_value_explicit

  subroutine mutate_value_assumed(b, out_v)
    type(box), value :: b(:)
    integer, intent(out) :: out_v
    b(1)%v(2) = 777
    out_v = b(1)%v(2)
  end subroutine mutate_value_assumed

  subroutine opt_value_box(b, out_v)
    type(box), value, optional :: b
    integer, intent(out) :: out_v
    if (present(b)) then
      b%v(1) = 555
      out_v = b%v(1)
    else
      out_v = -1
    end if
  end subroutine opt_value_box

  function block_early_return(do_ret, n) result(r)
    logical, intent(in) :: do_ret
    integer, intent(in) :: n
    integer :: r
    r = 0
    if (.false.) then
      block
        type(box) :: never_arr(n)
        type(box) :: never_s
        never_s = mk_box(1, 2, 'bad')
        never_arr(1) = never_s
        r = -99
      end block
    end if
    block
      type(box) :: live_arr(n)
      type(box) :: live_s
      live_s = mk_box(5, 6, 'ok ')
      live_arr(1) = mk_box(7, 8, 'yes')
      r = live_s%v(1) + live_arr(1)%v(2)
      if (do_ret) return
      r = r + 100
    end block
  end function block_early_return

  function get_p(want_full) result(p)
    logical, intent(in) :: want_full
    integer, pointer :: p(:)
    g_ptr_calls = g_ptr_calls + 1
    if (want_full) then
      p => g_arr
    else
      p => g_arr(1:2)
    end if
  end function get_p

  elemental integer function add_opt_e(a, b)
    integer, intent(in) :: a
    integer, intent(in), optional :: b
    if (present(b)) then
      add_opt_e = a + b
    else
      add_opt_e = a * 10
    end if
  end function add_opt_e

  elemental logical function gt_opt_e(a, b)
    integer, intent(in) :: a
    integer, intent(in), optional :: b
    if (present(b)) then
      gt_opt_e = a > b
    else
      gt_opt_e = a > 2
    end if
  end function gt_opt_e

  subroutine where_opt_elem(a, m, out1, b)
    integer, intent(in) :: a(:)
    logical, intent(in) :: m(:)
    integer, intent(inout) :: out1(:)
    integer, intent(in), optional :: b(:)
    where (m)
      out1 = add_opt_e(a, b)
    elsewhere (gt_opt_e(a, b))
      out1 = -add_opt_e(a, b)
    end where
  end subroutine where_opt_elem

  elemental subroutine assign_ebox(lhs, rhs)
    type(ebox), intent(out) :: lhs
    type(ebox), intent(in) :: rhs
    lhs%v = rhs%v + 1
    lhs%s = rhs%s
  end subroutine assign_ebox

  elemental subroutine assign_ebox_char(lhs, rhs)
    type(ebox), intent(out) :: lhs
    character(len=*), intent(in) :: rhs
    lhs%v = len_trim(rhs)
    lhs%s = rhs
  end subroutine assign_ebox_char
end module m_box

program derived_alloc
  use m_box
  implicit none
  type(box) :: b1, b2, ba(4), bb(2), bpack(2), bunp(2), bsp(2, 2), bsh(3)
  type(box) :: bmat(2, 2), brsh(2, 2)
  type(box), allocatable :: bfrom(:), bto(:), bauto(:)
  type(node) :: root
  type(ebox) :: eb(4)
  integer :: idx(2), ov, i, j, k, a_mv(4), lim(3), tri(3, 3), m2(3, 3)
  integer :: wm(2, 3), wv(4), wout(4), widx(2)
  logical :: lmask(2), wmask(4)
  character(len=4) :: ctmp

  ! 1. Derived type with CHARACTER(LEN=3), ALLOCATABLE + intrinsics (MERGE/PACK/UNPACK/SPREAD/RESHAPE/SHIFT).
  b1 = mk_box(1, 2, 'abc')
  b2 = mk_box(3, 4, 'xyz')
  ba = [b1, b2, b1, b2]
  if (ba(1)%tag /= 'abc' .or. ba(2)%tag /= 'xyz' .or. ba(4)%v(2) /= 4) stop 1
  b1%tag = 'mut'
  b1%v(1) = -1
  if (ba(1)%tag /= 'abc' .or. ba(1)%v(1) /= 1) stop 2

  b1 = merge(ba(1), ba(2), .true.)
  b2 = merge(ba(1), ba(2), .false.)
  if (b1%v(1) /= 1 .or. b2%v(1) /= 3 .or. b2%tag /= 'xyz') stop 3

  bpack = pack(ba, [.true., .false., .false., .true.])
  if (bpack(1)%v(1) /= 1 .or. bpack(2)%v(1) /= 3) stop 4
  lmask = [.false., .true.]
  bunp = unpack([mk_box(9, 10, 'up ')], lmask, mk_box(7, 8, 'fld'))
  if (bunp(1)%v(1) /= 7 .or. bunp(2)%v(1) /= 9 .or. bunp(2)%tag /= 'up ') stop 5
  bsp = spread(ba(1:2), 2, 2)
  if (bsp(1, 2)%v(2) /= 2 .or. bsp(2, 2)%tag /= 'xyz') stop 6
  bmat = reshape(ba, [2, 2])
  brsh = reshape(ba, [2, 2], order=[2, 1])
  if (bmat(2, 1)%v(1) /= 3 .or. brsh(1, 2)%v(1) /= 3) stop 7
  bsh = cshift(ba(1:3), 1)
  if (bsh(1)%v(1) /= 3 .or. bsh(3)%v(1) /= 1) stop 8
  bsh = eoshift(ba(1:3), 1, boundary=mk_box(5, 6, 'bnd'))
  if (bsh(1)%v(1) /= 3 .or. bsh(3)%v(1) /= 5 .or. bsh(3)%tag /= 'bnd') stop 9

  ! 2. Scalar broadcast a = a(1) on a derived array with allocatable components.
  ba(1) = mk_box(41, 42, 'one')
  ba = ba(1)
  if (any([ba(1)%v(1), ba(2)%v(1), ba(3)%v(1), ba(4)%v(1)] /= 41)) stop 10
  ba(2)%v(1) = 99
  if (ba(1)%v(1) /= 41 .or. ba(3)%v(1) /= 41) stop 11
  idx = [3, 1]
  ba(idx) = ba(3)
  if (ba(1)%v(2) /= 42 .or. ba(3)%tag /= 'one') stop 12

  ! 3. Recursive derived type assigned from its own subcomponent, a = a%next.
  root%id = 1
  allocate(root%next)
  root%next%id = 2
  allocate(root%next%next)
  root%next%next%id = 3
  root = root%next
  if (root%id /= 2 .or. .not. allocated(root%next) .or. root%next%id /= 3) stop 13
  root = root%next
  if (root%id /= 3 .or. allocated(root%next)) stop 14

  ! 4. BLOCK-scoped derived locals (skipped branch, loop, early RETURN).
  if (block_early_return(.true., 3) /= 13) stop 15
  if (block_early_return(.false., 3) /= 113) stop 16
  do k = 1, 4
    block
      type(box) :: loop_b(2)
      loop_b(1) = mk_box(k, k + 1, 'lp ')
      loop_b(2) = loop_b(1)
      if (loop_b(2)%v(1) /= k) stop 17
    end block
  end do

  ! 5. VALUE derived dummy params (scalar, explicit, assumed, optional) deep-clone & cleanup.
  b1 = mk_box(11, 12, 'val')
  call mutate_value_scalar(b1, ov)
  if (ov /= 1011 .or. b1%v(1) /= 11 .or. b1%tag /= 'val') stop 18
  bb(1) = mk_box(21, 22, 'ex1')
  bb(2) = mk_box(23, 24, 'ex2')
  call mutate_value_explicit(bb, 2, ov)
  if (ov /= 888 .or. bb(1)%v(1) /= 21 .or. .not. allocated(bb(2)%v)) stop 19
  call mutate_value_assumed(bb, ov)
  if (ov /= 777 .or. bb(1)%v(2) /= 22) stop 20
  call opt_value_box(out_v=ov)
  if (ov /= -1) stop 21
  call opt_value_box(b1, ov)
  if (ov /= 555 .or. b1%v(1) /= 11) stop 22

  ! 6. ASSOCIATED(get_p(), target) evaluates pointer-function exactly ONCE.
  g_ptr_calls = 0
  if (.not. associated(get_p(.true.), g_arr)) stop 23
  if (g_ptr_calls /= 1) stop 24
  if (associated(get_p(.false.), g_arr)) stop 25
  if (g_ptr_calls /= 2) stop 26

  ! 7. WHERE / ELSEWHERE with absent & present OPTIONAL dummy array in elemental call.
  wmask = [.true., .false., .true., .false.]
  wout = 0
  call where_opt_elem([1, 2, 3, 4], wmask, wout)
  if (any(wout /= [10, 0, 30, -40])) stop 27
  wout = 0
  call where_opt_elem([1, 2, 3, 4], wmask, wout, [5, 1, 5, 5])
  if (any(wout /= [6, -3, 8, 0])) stop 28

  ! 8. Elemental defined assignment: overlapping slices, scalar char broadcast, vector LHS, WHERE vector LHS.
  do i = 1, 4
    eb(i)%v = i * 10
    eb(i)%s = 'aaaa'
  end do
  eb(2:4) = eb(1:3)
  if (eb(1)%v /= 10 .or. eb(2)%v /= 11 .or. eb(3)%v /= 21 .or. eb(4)%v /= 31) stop 29
  ctmp = 'hi  '
  eb = ctmp
  if (any([eb(1)%v, eb(2)%v, eb(3)%v, eb(4)%v] /= 2) .or. eb(3)%s /= 'hi  ') stop 30
  eb(1)%s = 'wxyz'
  eb = eb(1)%s
  if (eb(2)%s /= 'wxyz' .or. eb(4)%v /= 4) stop 31
  do i = 1, 4
    eb(i)%v = i
    eb(i)%s = 'init'
  end do
  idx = [4, 2]
  eb(idx) = [ebox(10, 'x   '), ebox(20, 'y   ')]
  if (eb(4)%v /= 11 .or. eb(2)%v /= 21 .or. eb(1)%v /= 1) stop 32
  where ([.true., .false.])
    eb(idx) = [ebox(50, 'p   '), ebox(60, 'q   ')]
  end where
  if (eb(4)%v /= 51 .or. eb(2)%v /= 21) stop 33

  ! 9. Triangular nested FORALL: snapshotted bounds & inner mask + derived/allocatable LHS.
  lim = [2, 3, 1]
  tri = 0
  m2 = reshape([1, 1, 1, 0, 1, 0, 0, 1, 0], [3, 3])
  forall (i = 1:3)
    forall (j = 1:lim(i), m2(i, j) == 1)
      m2(i, j) = 0
      tri(i, j) = i * 10 + j
    end forall
  end forall
  if (tri(1, 1) /= 11 .or. tri(1, 2) /= 0 .or. tri(2, 1) /= 21 .or. tri(2, 2) /= 22 .or. tri(2, 3) /= 23 .or. tri(3, 1) /= 31) stop 34

  ! Mutating lim(i) in stmt 1 must not change stmt 2 bounds.
  lim = [1, 2, 1]
  tri = 0
  forall (i = 1:3)
    forall (j = 1:lim(i))
      lim(i) = 100
      tri(i, j) = i + j
    end forall
  end forall
  if (tri(1, 1) /= 2 .or. tri(1, 2) /= 0 .or. tri(2, 2) /= 4 .or. tri(2, 3) /= 0 .or. tri(3, 1) /= 4) stop 35

  ! 10. WHERE + ELSEWHERE inside FORALL and vector-subscripted LHS inside FORALL WHERE.
  wm = reshape([1, -2, 0, 3, -4, 0], [2, 3])
  forall (i = 1:2)
    where (wm(i, :) > 0)
      wm(i, :) = wm(i, :) * 10
    elsewhere (wm(i, :) < 0)
      wm(i, :) = -wm(i, :)
    elsewhere
      wm(i, :) = 99
    end where
  end forall
  if (any(wm(1, :) /= [10, 99, 4]) .or. any(wm(2, :) /= [2, 30, 99])) stop 36

  wv = [1, 2, 3, 4]
  widx = [4, 2]
  forall (i = 1:1)
    where ([.true., .false.])
      wv(widx) = [77, 88]
    elsewhere
      wv(widx) = [55, 66]
    end where
  end forall
  if (any(wv /= [1, 66, 3, 77])) stop 37

  ! 11. Elemental array MVBITS with overlapping slices & vector-subscripted TO.
  a_mv = [1, 2, 4, 8]
  call mvbits(a_mv(1:3), 0, 8, a_mv(2:4), 0)
  if (any(a_mv /= [1, 1, 2, 4])) stop 38
  a_mv = [0, 0, 0, 0]
  call mvbits([9, 8], 0, 8, a_mv([4, 2]), 0)
  if (any(a_mv /= [0, 8, 0, 9])) stop 39

  ! 12. MOVE_ALLOC, ALLOCATE(SOURCE=[...]), and automatic derived array return (no leaks).
  allocate(bfrom(2), bto(2))
  bfrom = [mk_box(1, 2, 'f1 '), mk_box(3, 4, 'f2 ')]
  bto = [mk_box(5, 6, 't1 '), mk_box(7, 8, 't2 ')]
  call move_alloc(bfrom, bto)
  if (allocated(bfrom) .or. .not. allocated(bto) .or. bto(2)%v(1) /= 3) stop 40
  deallocate(bto)
  allocate(bto, source=[mk_box(9, 10, 's1 '), mk_box(11, 12, 's2 ')])
  if (bto(1)%tag /= 's1 ' .or. bto(2)%v(2) /= 12) stop 41
  bauto = mk_box_arr(3)
  if (size(bauto) /= 3 .or. bauto(3)%v(2) /= 30) stop 42

  stop 112
end program derived_alloc
"#;
    assert_eq!(run_all(src), 112);
}

#[test]
#[cfg(feature = "std")]
fn structure_constructors_convert_allocatable_components() {
    assert_eq!(
        run_all(
            r#"
module c_mod
  use iso_c_binding
  implicit none
contains
  integer(c_int) function c_add_impl(a, b) bind(c, name="bind_c_add")
    integer(c_int) :: a, b
    c_add_impl = a * 10 + b
  end function c_add_impl
end module c_mod

module reset_parent
  implicit none
  type :: st
    integer :: x = 42
    integer, allocatable :: v(:)
  end type st
  interface
    module subroutine reset_both(a, b, was_a, was_bv)
      integer, allocatable, intent(out) :: a(:)
      type(st), intent(out) :: b
      logical, intent(out) :: was_a, was_bv
    end subroutine reset_both
  end interface
end module reset_parent

submodule (reset_parent) reset_impl
contains
  module procedure reset_both
    was_a = allocated(a)
    was_bv = allocated(b%v)
  end procedure reset_both
end submodule reset_impl

module ctor_mod
  implicit none

  type :: box_s
    real(8), allocatable :: x
  end type box_s

  type :: box_a
    real(8), allocatable :: a(:)
  end type box_a

  type :: dbox
    integer, allocatable :: v(:)
  end type dbox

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
    type(dbox), intent(in) :: d
    integer, intent(in) :: k
    sum_dbox_elem = sum(d%v) + k
  end function sum_dbox_elem

  elemental integer function char_code_elem(c, k)
    character(len=*), intent(in) :: c
    integer, intent(in) :: k
    char_code_elem = ichar(c(1:1)) + k
  end function char_code_elem
end module ctor_mod

program ctor_conversions
  use c_mod
  use reset_parent
  use ctor_mod
  implicit none

  external :: ext_add
  integer, bind(c, name="bind_c_add") :: ext_add

  integer, allocatable :: iv, ia(:), sa(:)
  integer, pointer :: ip => null()
  integer, target :: it
  type(box_s) :: bs
  type(box_a) :: ba
  type(st) :: st_v
  type(dbox) :: db
  logical :: was_a, was_bv, lg
  integer :: r3(3), ios, err_cnt, iv_rd
  real :: rf_rd
  complex :: cz_rd
  character(len=4) :: c4
  character(len=32) :: buf

  ! 1. Structure constructor converting type and kind of ALLOCATABLE components.
  bs = box_s(iv)
  if (allocated(bs%x)) stop 1
  iv = 7
  bs = box_s(iv)
  if (.not. allocated(bs%x) .or. abs(bs%x - 7.0_8) > 1.0e-12_8) stop 2
  bs = box_s(make_int_a(.false., 11))
  if (allocated(bs%x)) stop 3
  bs = box_s(make_int_a(.true., 11))
  if (.not. allocated(bs%x) .or. abs(bs%x - 11.0_8) > 1.0e-12_8) stop 4
  ba = box_a(ia)
  if (allocated(ba%a)) stop 5
  ia = [3, 5]
  ba = box_a(ia)
  if (.not. allocated(ba%a) .or. size(ba%a) /= 2 .or. abs(sum(ba%a) - 8.0_8) > 1.0e-12_8) stop 6
  ba = box_a(make_int_arr_a(.false.))
  if (allocated(ba%a)) stop 7
  ba = box_a(make_int_arr_a(.true.))
  if (.not. allocated(ba%a) .or. size(ba%a) /= 3 .or. abs(sum(ba%a) - 12.0_8) > 1.0e-12_8) stop 8

  ! 2. Separate module procedure in a SUBMODULE inherits INTENT(OUT).
  allocate(sa(3)); sa = [1, 2, 3]
  st_v%x = 99
  st_v%v = [10, 20]
  call reset_both(sa, st_v, was_a, was_bv)
  if (was_a .or. was_bv .or. allocated(sa) .or. allocated(st_v%v) .or. st_v%x /= 42) stop 9

  ! 3. EXTERNAL and a separate type declaration with BIND(C) in PROGRAM and BLOCK.
  if (ext_add(3, 4) /= 34) stop 10
  block
    external :: blk_ext_add
    integer, bind(c, name="bind_c_add") :: blk_ext_add
    if (blk_ext_add(5, 6) /= 56) stop 11
  end block

  ! 4. Generic resolution with NULL() with and without MOLD.
  if (gen_opt(5, null()) /= 105) stop 12
  if (gen_opt(5.0, null()) /= 205) stop 13
  if (gen_ptr(null(ip)) /= -50) stop 14
  if (gen_ptr(7) /= 8) stop 15
  it = 7
  ip => it
  if (gen_ap(ip) /= 57 .or. gen_ap(iv) /= 17) stop 16

  ! 5. Elemental references copy parenthesized ALLOCATABLE, derived, and character actuals.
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

  ! 6. List-directed READ rejects blank COMPLEX parts and empty quoted strings,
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
  ! F2018 13.7.3: an L input field holds a T or an F; a blank one is no value.
  read(buf, '(L5)', iostat=ios) lg
  if (ios /= 5010 .or. .not. lg) stop 32

  stop 299
end program ctor_conversions
"#
        ),
        299
    );
}

#[test]
#[cfg(feature = "std")]
fn constant_constructor_defaults_and_construct_index_scoping() {
    assert_eq!(
        run_all(
            r#"
module m_self_gen
  implicit none
  integer :: mv = 77
  interface foo
    module procedure foo, foo_r
  end interface
contains
  integer(8) function foo(x)
    integer, intent(in) :: x
    integer(kind=kind(foo)) :: tmp
    if (kind(tmp) /= 8) stop 92
    tmp = x + 1
    foo = tmp
  end function
  real function foo_r(x)
    real, intent(in) :: x
    foo_r = x + 2.0
  end function
  subroutine check_host_ido_len(n, res_len, j_after)
    integer, intent(in) :: n
    integer, intent(out) :: res_len, j_after
    integer :: j
    character(len=sum([(j, j = 1, n)])) :: buf
    j = 99
    buf = 'x'
    call inner_read()
    j_after = j
  contains
    subroutine inner_read()
      res_len = len(buf)
    end subroutine
  end subroutine
end module

program ctor_defaults
  use m_self_gen
  implicit none

  ! Constant structure constructor with nested CHARACTER and array default components.
  type :: inner
    integer :: x = 7
    integer :: k(3) = 5
    character(len=5) :: s = 'ab'
    character(len=4) :: u
  end type
  type :: outer
    type(inner) :: in
    type(inner) :: a(2)
  end type
  type(outer), parameter :: p = outer()
  integer, parameter :: n_arr = size([p%a%x])
  integer, parameter :: a2x = p%a(2)%x
  integer, parameter :: k_sz = size(p%in%k)
  integer, parameter :: k_sum = p%in%k(1) + p%in%k(2) + p%in%k(3)
  integer, parameter :: slen_p = len(p%in%s)
  integer, parameter :: ulen_p = len(p%in%u)
  logical, parameter :: s_ok = (p%in%s // '!' == 'ab   !')

  ! The target of a pointer component of an INTENT(IN) dummy is definable.
  type :: pbox
    integer, pointer :: p => null()
  end type
  integer, target :: tgt = 5
  type(pbox) :: pb

  ! Substring of a character component of a derived array.
  type :: sbox
    character(len=5) :: s
  end type
  type(sbox) :: sarr(2)
  character(len=2) :: sub_res(2)

  ! A construct index hides a derived type, procedure, generic, and module variable.
  type :: i
    integer :: v
  end type
  type(i) :: ti
  integer :: ac(3), dc(3), fa(3), k_host, out_len, j_after

  ! Constant structure constructor checks.
  if (n_arr /= 2 .or. a2x /= 7 .or. k_sz /= 3 .or. k_sum /= 15) stop 1
  if (slen_p /= 5 .or. ulen_p /= 4 .or. .not. s_ok) stop 2

  ! Pointer component target through an INTENT(IN) dummy.
  pb%p => tgt
  call mutate_ptr_target(pb)
  if (tgt /= 99) stop 3

  ! kind(foo) inside function foo that is also generic name foo.
  if (foo(41) /= 42) stop 4

  ! arr%s(2:3).
  sarr(1)%s = 'abcde'
  sarr(2)%s = '12345'
  sub_res = sarr%s(2:3)
  if (sub_res(1) /= 'bc' .or. sub_res(2) /= '23') stop 5

  ! Implied-DO, DO CONCURRENT, and FORALL indices hide host entities, which then return.
  ac = [(int(i, kind=kind(i)), i = 1, 3)]
  if (any(ac /= [1, 2, 3])) stop 6
  ti = i(55)
  if (ti%v /= 55) stop 7

  dc = 0
  do concurrent (integer :: mv = 1:3)
    dc(mv) = mv * 2
  end do
  if (any(dc /= [2, 4, 6]) .or. mv /= 77) stop 8

  fa = 0
  forall (integer :: f_outer = 1:3) fa(f_outer) = f_outer * 3
  if (any(fa /= [3, 6, 9]) .or. f_outer(5) /= 50) stop 9

  ! A host character length with an implied-DO does not alias the host local.
  k_host = 4
  call check_host_ido_len(k_host, out_len, j_after)
  if (out_len /= 10 .or. j_after /= 99) stop 10

  stop 420
contains
  subroutine mutate_ptr_target(x)
    type(pbox), intent(in) :: x
    integer, pointer :: r
    x%p = 99
    r => x%p
    if (r /= 99) stop 91
  end subroutine

  pure integer function f_outer(x)
    integer, intent(in) :: x
    f_outer = x * 10
  end function
end program ctor_defaults
"#
        ),
        420
    );
}

#[test]
#[cfg(feature = "std")]
fn deep_component_chains_and_vector_subscripted_components() {
    // Types a0..a16 and d0..d17, each containing the previous one.
    let mut deep_defs = String::new();
    deep_defs.push_str("  type :: a0\n    integer, allocatable :: v(:)\n  end type\n");
    deep_defs.push_str("  type :: d0\n    integer :: v\n  end type\n");
    for i in 1..=16 {
        deep_defs.push_str(&format!(
            "  type :: a{i}\n    type(a{}) :: f\n  end type\n",
            i - 1
        ));
        deep_defs.push_str(&format!(
            "  type :: d{i}\n    type(d{}) :: f\n  end type\n",
            i - 1
        ));
    }
    deep_defs.push_str("  type :: d17\n    integer :: y = 99\n    type(d16) :: a\n  end type\n");
    let mut data_targets = String::new();
    for i in 1..=200 {
        if i > 1 {
            data_targets.push_str(", ");
        }
        data_targets.push_str(&format!("da({i})"));
    }
    let src = format!(
        r#"
module m_deep
  implicit none
  type :: pt
    integer :: x
    integer :: pad
  end type
{deep_defs}
contains
  elemental subroutine inc_it(x)
    integer, intent(inout) :: x
    x = x + 10
  end subroutine

  elemental integer function elem_opt(x, opt)
    integer, intent(in) :: x
    integer, intent(in), optional :: opt
    if (present(opt)) then
      elem_opt = x + opt
    else
      elem_opt = x * 10
    end if
  end function

  integer function check_opt_arr(a)
    integer, intent(in), optional :: a(:)
    if (present(a)) then
      check_opt_arr = sum(a)
    else
      check_opt_arr = -7
    end if
  end function

  integer function check_opt_exp(a, n)
    integer, intent(in) :: n
    integer, intent(in), optional :: a(n)
    if (present(a)) then
      check_opt_exp = sum(a)
    else
      check_opt_exp = -9
    end if
  end function

  integer function check_opt_char(s)
    character(len=*), intent(in), optional :: s
    if (present(s)) then
      check_opt_char = len(s)
    else
      check_opt_char = -5
    end if
  end function

  subroutine param_inquiry(a, i, j, out_n, out_k)
    integer, intent(in) :: a(10, 20), i, j
    integer, intent(out) :: out_n, out_k
    integer, parameter :: n = size(a(i + 1, :))
    integer, parameter :: k = kind(a(i + 1, j))
    out_n = n
    out_k = k
  end subroutine

  subroutine test_deep_zero(ok)
    logical, intent(out) :: ok
    type(a16) :: x
    type(d17) :: v
    ok = (.not. allocated(x%f%f%f%f%f%f%f%f%f%f%f%f%f%f%f%f%v)) .and. (v%y == 99)
    allocate(x%f%f%f%f%f%f%f%f%f%f%f%f%f%f%f%f%v(2))
    x%f%f%f%f%f%f%f%f%f%f%f%f%f%f%f%f%v = [3, 4]
    if (sum(x%f%f%f%f%f%f%f%f%f%f%f%f%f%f%f%f%v) /= 7) ok = .false.
  end subroutine
end module

program deep_components
  use m_deep
  implicit none
  integer, parameter :: big(16384) = [(i, i = 1, 16384)]
  integer :: i, da(200)
  data {data_targets} /200 * 3/
  type(pt) :: pts(4)
  integer :: idx(2)
  logical :: mask2(2)
  integer, pointer :: p(:), q(:)
  integer, allocatable :: uarr(:), uscal
  integer, pointer :: parr(:), pscal
  character(len=:), allocatable :: ustr
  character(len=5) :: s5
  integer :: m1020(10, 20), on, ok_k, ev(2)
  logical :: deep_ok

  ! Components nested 17 levels deep: unallocated at the innermost level, default-initialized at the outermost.
  call test_deep_zero(deep_ok)
  if (.not. deep_ok) stop 1

  ! Compound subscript expressions in PARAMETER inquiries.
  m1020 = 0
  call param_inquiry(m1020, 2, 3, on, ok_k)
  if (on /= 20 .or. ok_k /= 4) stop 2

  ! A substring with a huge constant upper bound in a statement that does not run.
  s5 = 'hello'
  if (.false.) print *, s5(1:1000000000)

  ! A large PARAMETER array and a DATA statement with many targets.
  if (big(16384) /= 16384 .or. sum(da) /= 600) stop 3

  ! Elemental INTENT(INOUT) on a vector-subscripted component of an array of structures (unmasked and in WHERE).
  do i = 1, 4
    pts(i)%x = i
    pts(i)%pad = 100 + i
  end do
  idx = [2, 4]
  call inc_it(pts(idx)%x)
  if (pts(1)%x /= 1 .or. pts(2)%x /= 12 .or. pts(3)%x /= 3 .or. pts(4)%x /= 14) stop 4
  if (pts(1)%pad /= 101 .or. pts(2)%pad /= 102 .or. pts(3)%pad /= 103 .or. pts(4)%pad /= 104) stop 5
  mask2 = [.false., .true.]
  where (mask2)
    pts(idx)%x = elem_opt(pts(idx)%x)
  end where
  if (pts(2)%x /= 12 .or. pts(4)%x /= 140 .or. pts(4)%pad /= 104) stop 6

  ! MVBITS to a vector-subscripted component of an array of structures.
  do i = 1, 4
    pts(i)%x = 0
    pts(i)%pad = 200 + i
  end do
  call mvbits(15, 0, 4, pts(idx)%x, 0)
  if (pts(1)%x /= 0 .or. pts(2)%x /= 15 .or. pts(3)%x /= 0 .or. pts(4)%x /= 15) stop 7
  if (pts(1)%pad /= 201 .or. pts(2)%pad /= 202 .or. pts(3)%pad /= 203 .or. pts(4)%pad /= 204) stop 8

  ! ALLOCATE(p, SOURCE=p) and ALLOCATE(p(1:5), q, MOLD=p) read SOURCE and MOLD before allocating.
  allocate(p(1:3))
  p = [10, 20, 30]
  allocate(p, source=p)
  if (size(p) /= 3 .or. p(1) /= 10 .or. p(2) /= 20 .or. p(3) /= 30) stop 9
  allocate(p(1:5), q, mold=p)
  if (size(p) /= 5 .or. size(q) /= 3) stop 10
  deallocate(p, q)

  ! Unallocated ALLOCATABLE and disassociated POINTER actuals to nonallocatable, nonpointer OPTIONAL dummies are absent.
  nullify(parr, pscal)
  if (check_opt_arr(uarr) /= -7 .or. check_opt_arr(parr) /= -7) stop 11
  if (check_opt_exp(uarr, 2) /= -9 .or. check_opt_exp(parr, 2) /= -9) stop 12
  if (check_opt_char(ustr) /= -5) stop 13
  ev = elem_opt([3, 4], uscal)
  if (ev(1) /= 30 .or. ev(2) /= 40) stop 14
  ev = elem_opt([3, 4], pscal)
  if (ev(1) /= 30 .or. ev(2) /= 40) stop 15
  ev = elem_opt([3, 4], uarr)
  if (ev(1) /= 30 .or. ev(2) /= 40) stop 16
  allocate(uarr(2), uscal, parr(2), pscal)
  uarr = [5, 6]
  uscal = 2
  parr = [7, 8]
  pscal = 3
  allocate(character(len=4) :: ustr)
  ustr = 'abcd'
  if (check_opt_arr(uarr) /= 11 .or. check_opt_arr(parr) /= 15) stop 17
  if (check_opt_exp(uarr, 2) /= 11 .or. check_opt_exp(parr, 2) /= 15) stop 18
  if (check_opt_char(ustr) /= 4) stop 19
  ev = elem_opt([3, 4], uscal)
  if (ev(1) /= 5 .or. ev(2) /= 6) stop 20
  ev = elem_opt([3, 4], parr)
  if (ev(1) /= 10 .or. ev(2) /= 12) stop 21
  deallocate(uarr, uscal, parr, pscal, ustr)

  stop 222
end program deep_components
"#
    );
    assert_eq!(run_all(&src), 222);
}

/// The right side of a defined assignment is the second argument as an
/// expression in parentheses: what the subroutine does to the first argument
/// does not change it.
#[test]
#[cfg(feature = "linker")]
fn a_defined_assignment_takes_the_value_of_its_right_side() {
    let src = r#"
module m
  type pair
    integer :: a = 0, b = 0
    integer, allocatable :: list(:)
  end type
  interface assignment(=)
    module procedure swap, turn
  end interface
contains
  subroutine swap(l, r)
    type(pair), intent(inout) :: l
    type(pair), intent(in) :: r
    l%a = r%b
    l%b = r%a
    if (allocated(l%list)) deallocate(l%list)
    if (allocated(r%list)) then
      allocate(l%list(size(r%list)))
      l%list = r%list + 1
    end if
  end subroutine
  subroutine turn(l, r)
    type(pair), intent(inout) :: l(:)
    type(pair), intent(in) :: r(:)
    integer :: i
    do i = 1, size(r)
      l(i)%a = r(size(r) + 1 - i)%a
    end do
  end subroutine
end module
program p
  use m
  type(pair) :: z, v(3)
  type(pair), target :: t
  type(pair), pointer :: q
  z%a = 1
  z%b = 2
  allocate(z%list(3))
  z%list = [4, 5, 6]
  z = z
  if (z%a /= 2 .or. z%b /= 1) stop 1
  if (any(z%list /= [5, 6, 7])) stop 2
  v(2)%a = 7
  v(2) = v(2)
  if (v(2)%a /= 0 .or. v(2)%b /= 7) stop 3
  v%a = [1, 2, 3]
  v = v
  if (any(v%a /= [3, 2, 1])) stop 6
  q => t
  t%a = 8
  q = t
  if (t%a /= 0 .or. t%b /= 8) stop 4
  t = q
  if (t%a /= 8 .or. t%b /= 0) stop 5
  stop 42
end program
"#;
    assert_eq!(run_all(src), 42);
}

/// As above, where the two sides are different names: of members of an
/// EQUIVALENCE group, of an object and a dummy argument with the TARGET
/// attribute, or of an associate name and its selector.
#[test]
#[cfg(feature = "linker")]
fn a_defined_assignment_between_two_names_of_one_object() {
    let src = r#"
module m
  type pair
    sequence
    integer :: a, b
  end type
  type(pair), target :: g
  interface assignment(=)
    module procedure swap
  end interface
contains
  subroutine swap(l, r)
    type(pair), intent(inout) :: l
    type(pair), intent(in) :: r
    l%a = r%b
    l%b = r%a
  end subroutine
  subroutine expect(x, code)
    type(pair), intent(inout) :: x
    integer, intent(in) :: code
    if (x%a /= 2 .or. x%b /= 1) then
      print *, 'case', code, x%a, x%b
      stop 1
    end if
    x%a = 1
    x%b = 2
  end subroutine
  subroutine group
    type(pair) :: x, y, u, v
    equivalence (x, y), (u, v)
    save u
    x%a = 1
    x%b = 2
    x = y
    call expect(x, 1)
    call inner
    call expect(x, 2)
    u%a = 1
    u%b = 2
    u = v
    call expect(u, 3)
  contains
    subroutine inner
      y = x
    end subroutine
  end subroutine
  subroutine targets(x, y)
    type(pair), target, intent(inout) :: x, y
    x = y
  end subroutine
  subroutine with_module(x)
    type(pair), target, intent(inout) :: x
    x = g
  end subroutine
  subroutine to_module(x)
    type(pair), target, intent(inout) :: x
    call inner
  contains
    subroutine inner
      g = x
    end subroutine
  end subroutine
  subroutine with_host
    type(pair), target :: h
    h%a = 1
    h%b = 2
    call inner(h)
    call expect(h, 4)
  contains
    subroutine inner(x)
      type(pair), target, intent(inout) :: x
      x = h
    end subroutine
  end subroutine
end module
program p
  use m
  call group
  g%a = 1
  g%b = 2
  call targets(g, g)
  call expect(g, 5)
  call with_module(g)
  call expect(g, 6)
  call to_module(g)
  call expect(g, 7)
  call with_host
  associate (n => g)
    n = g
  end associate
  call expect(g, 8)
  stop 42
end program
"#;
    assert_eq!(run_all(src), 42);
}
