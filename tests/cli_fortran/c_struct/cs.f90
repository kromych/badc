! Structures passed by value between C and BIND(C) Fortran procedures: each
! side sums the structure the other passes and spoils its own copy.
module cs
  use iso_c_binding
  implicit none
  type, bind(c) :: t_i
    integer(c_int) :: a
  end type
  type, bind(c) :: t_ii
    integer(c_int) :: a, b
  end type
  type, bind(c) :: t_iid
    integer(c_int) :: a, b
    real(c_double) :: d
  end type
  type, bind(c) :: t_ff
    real(c_float) :: x, y
  end type
  type, bind(c) :: t_f4
    real(c_float) :: x(4)
  end type
  type, bind(c) :: t_ddd
    real(c_double) :: x, y, z
  end type
  type, bind(c) :: t_d5
    real(c_double) :: x(5)
  end type
  type, bind(c) :: t_ia
    integer(c_int) :: a(10)
  end type
  type, bind(c) :: t_nest
    type(t_ii) :: p
    real(c_double) :: w
  end type
  type, bind(c) :: t_ch
    character(kind=c_char) :: s(6)
    integer(c_short) :: n
  end type
  type, bind(c) :: t_pad
    real(c_double) :: d
    character(kind=c_char) :: c
  end type
  type, bind(c) :: t_i4
    integer(c_int) :: a, b, c, d
  end type
  type :: holder
    type(t_ii) :: p
    type(t_d5) :: q
  end type
  type(t_i), parameter :: v_i = t_i(5)
  type(t_ii), parameter :: v_ii = t_ii(1, 2)
  type(t_iid), parameter :: v_iid = t_iid(1, 2, 3.5d0)
  type(t_ff), parameter :: v_ff = t_ff(1.5, 2.5)
  type(t_f4), parameter :: v_f4 = t_f4([1., 2., 3., 4.])
  type(t_ddd), parameter :: v_ddd = t_ddd(1.5d0, 2.5d0, 3.5d0)
  type(t_d5), parameter :: v_d5 = t_d5([1d0, 2d0, 3d0, 4d0, 5d0])
  type(t_ia), parameter :: v_ia = t_ia([1, 2, 3, 4, 5, 6, 7, 8, 9, 10])
  type(t_nest), parameter :: v_nest = t_nest(t_ii(1, 2), 3.5d0)
  type(t_ch), parameter :: v_ch = t_ch(['a', 'b', 'c', 'd', 'e', 'f'], 7_c_short)
  type(t_pad), parameter :: v_pad = t_pad(2.5d0, 'z')
  type(t_i4), parameter :: v_i4 = t_i4(1, 2, 3, 4)
  integer :: wrong_k = 0
  interface ck
    module procedure ck_i, ck_ii, ck_iid, ck_ff, ck_f4, ck_ddd, ck_d5, ck_ia, &
      ck_nest, ck_ch, ck_pad, ck_i4
  end interface
contains
  real(c_double) function ck_i(s)
    type(t_i), intent(in) :: s
    ck_i = s%a
  end function
  real(c_double) function ck_ii(s)
    type(t_ii), intent(in) :: s
    ck_ii = s%a + 10d0 * s%b
  end function
  real(c_double) function ck_iid(s)
    type(t_iid), intent(in) :: s
    ck_iid = s%a + 10d0 * s%b + 100d0 * s%d
  end function
  real(c_double) function ck_ff(s)
    type(t_ff), intent(in) :: s
    ck_ff = s%x + 10d0 * s%y
  end function
  real(c_double) function ck_f4(s)
    type(t_f4), intent(in) :: s
    ck_f4 = s%x(1) + 10d0 * s%x(2) + 100d0 * s%x(3) + 1000d0 * s%x(4)
  end function
  real(c_double) function ck_ddd(s)
    type(t_ddd), intent(in) :: s
    ck_ddd = s%x + 10d0 * s%y + 100d0 * s%z
  end function
  real(c_double) function ck_d5(s)
    type(t_d5), intent(in) :: s
    ck_d5 = sum(s%x * [1d0, 10d0, 100d0, 1000d0, 10000d0])
  end function
  real(c_double) function ck_ia(s)
    type(t_ia), intent(in) :: s
    integer :: i
    ck_ia = 0
    do i = 1, 10
      ck_ia = ck_ia + i * s%a(i)
    end do
  end function
  real(c_double) function ck_nest(s)
    type(t_nest), intent(in) :: s
    ck_nest = ck_ii(s%p) + 100d0 * s%w
  end function
  real(c_double) function ck_ch(s)
    type(t_ch), intent(in) :: s
    integer :: i
    ck_ch = 1000d0 * s%n
    do i = 1, 6
      ck_ch = ck_ch + i * ichar(s%s(i))
    end do
  end function
  real(c_double) function ck_pad(s)
    type(t_pad), intent(in) :: s
    ck_pad = s%d + 10d0 * ichar(s%c)
  end function
  real(c_double) function ck_i4(s)
    type(t_i4), intent(in) :: s
    ck_i4 = s%a + 10d0 * s%b + 100d0 * s%c + 1000d0 * s%d
  end function

  type(t_ii) function mk_ii(a, b)
    integer, intent(in) :: a, b
    mk_ii = t_ii(a, b)
  end function
  type(t_d5) function mk_d5(x)
    real(c_double), intent(in) :: x
    mk_d5 = t_d5([x, x, x, x, x])
  end function

  real(c_double) function f_i(k, s, z) bind(c, name='f_i')
    integer(c_int), value :: k
    type(t_i), value :: s
    real(c_double), value :: z
    f_i = 1000d0 * k + ck(s) + z
    s%a = -99
  end function
  real(c_double) function f_ii(k, s, z) bind(c, name='f_ii')
    integer(c_int), value :: k
    type(t_ii), value :: s
    real(c_double), value :: z
    f_ii = 1000d0 * k + ck(s) + z
    s%a = -99
  end function
  real(c_double) function f_iid(k, s, z) bind(c, name='f_iid')
    integer(c_int), value :: k
    type(t_iid), value :: s
    real(c_double), value :: z
    f_iid = 1000d0 * k + ck(s) + z
    s%d = -99
  end function
  real(c_double) function f_ff(k, s, z) bind(c, name='f_ff')
    integer(c_int), value :: k
    type(t_ff), value :: s
    real(c_double), value :: z
    f_ff = 1000d0 * k + ck(s) + z
    s%y = -99
  end function
  real(c_double) function f_f4(k, s, z) bind(c, name='f_f4')
    integer(c_int), value :: k
    type(t_f4), value :: s
    real(c_double), value :: z
    f_f4 = 1000d0 * k + ck(s) + z
    s%x = -99
  end function
  real(c_double) function f_ddd(k, s, z) bind(c, name='f_ddd')
    integer(c_int), value :: k
    type(t_ddd), value :: s
    real(c_double), value :: z
    f_ddd = 1000d0 * k + ck(s) + z
    s%z = -99
  end function
  real(c_double) function f_d5(k, s, z) bind(c, name='f_d5')
    integer(c_int), value :: k
    type(t_d5), value :: s
    real(c_double), value :: z
    f_d5 = 1000d0 * k + ck(s) + z
    s%x = -99
  end function
  real(c_double) function f_ia(k, s, z) bind(c, name='f_ia')
    integer(c_int), value :: k
    type(t_ia), value :: s
    real(c_double), value :: z
    f_ia = 1000d0 * k + ck(s) + z
    s%a = -99
  end function
  real(c_double) function f_nest(k, s, z) bind(c, name='f_nest')
    integer(c_int), value :: k
    type(t_nest), value :: s
    real(c_double), value :: z
    f_nest = 1000d0 * k + ck(s) + z
    s%p%b = -99
  end function
  real(c_double) function f_ch(k, s, z) bind(c, name='f_ch')
    integer(c_int), value :: k
    type(t_ch), value :: s
    real(c_double), value :: z
    f_ch = 1000d0 * k + ck(s) + z
    s%s = 'x'
  end function
  real(c_double) function f_pad(k, s, z) bind(c, name='f_pad')
    integer(c_int), value :: k
    type(t_pad), value :: s
    real(c_double), value :: z
    f_pad = 1000d0 * k + ck(s) + z
    s%c = 'x'
  end function
  real(c_double) function f_i4(k, s, z) bind(c, name='f_i4')
    integer(c_int), value :: k
    type(t_i4), value :: s
    real(c_double), value :: z
    f_i4 = 1000d0 * k + ck(s) + z
    s%d = -99
  end function
  real(c_double) function f_many5(a1, a2, a3, a4, a5, s, t) bind(c, name='f_many5')
    integer(c_int), value :: a1, a2, a3, a4, a5, t
    type(t_i4), value :: s
    f_many5 = a1 + 2 * a2 + 3 * a3 + 4 * a4 + 5 * a5 + 100d0 * ck(s) + 1d6 * t
    s%a = -99
  end function
  real(c_double) function f_many7(a1, a2, a3, a4, a5, a6, a7, s, t) bind(c, name='f_many7')
    integer(c_int), value :: a1, a2, a3, a4, a5, a6, a7, t
    type(t_i4), value :: s
    f_many7 = a1 + 2 * a2 + 3 * a3 + 4 * a4 + 5 * a5 + 6 * a6 + 7 * a7 + 100d0 * ck(s) &
      + 1d6 * t
    s%a = -99
  end function
  real(c_double) function f_manyd7(d1, d2, d3, d4, d5, d6, d7, s, t) bind(c, name='f_manyd7')
    real(c_double), value :: d1, d2, d3, d4, d5, d6, d7, t
    type(t_f4), value :: s
    f_manyd7 = d1 + 2 * d2 + 3 * d3 + 4 * d4 + 5 * d5 + 6 * d6 + 7 * d7 + 100d0 * ck(s) &
      + 1d6 * t
    s%x = -99
  end function
  type(t_i) function g_i(k) bind(c, name='g_i')
    integer(c_int), value :: k
    g_i = v_i
    if (k /= 7) wrong_k = wrong_k + 1
  end function
  type(t_ii) function g_ii(k) bind(c, name='g_ii')
    integer(c_int), value :: k
    g_ii = v_ii
    if (k /= 7) wrong_k = wrong_k + 1
  end function
  type(t_iid) function g_iid(k) bind(c, name='g_iid')
    integer(c_int), value :: k
    g_iid = v_iid
    if (k /= 7) wrong_k = wrong_k + 1
  end function
  type(t_ff) function g_ff(k) bind(c, name='g_ff')
    integer(c_int), value :: k
    g_ff = v_ff
    if (k /= 7) wrong_k = wrong_k + 1
  end function
  type(t_f4) function g_f4(k) bind(c, name='g_f4')
    integer(c_int), value :: k
    g_f4 = v_f4
    if (k /= 7) wrong_k = wrong_k + 1
  end function
  type(t_ddd) function g_ddd(k) bind(c, name='g_ddd')
    integer(c_int), value :: k
    g_ddd = v_ddd
    if (k /= 7) wrong_k = wrong_k + 1
  end function
  type(t_d5) function g_d5(k) bind(c, name='g_d5')
    integer(c_int), value :: k
    g_d5 = v_d5
    if (k /= 7) wrong_k = wrong_k + 1
  end function
  type(t_ia) function g_ia(k) bind(c, name='g_ia')
    integer(c_int), value :: k
    g_ia = v_ia
    if (k /= 7) wrong_k = wrong_k + 1
  end function
  type(t_nest) function g_nest(k) bind(c, name='g_nest')
    integer(c_int), value :: k
    g_nest = v_nest
    if (k /= 7) wrong_k = wrong_k + 1
  end function
  type(t_ch) function g_ch(k) bind(c, name='g_ch')
    integer(c_int), value :: k
    g_ch = v_ch
    if (k /= 7) wrong_k = wrong_k + 1
  end function
  type(t_pad) function g_pad(k) bind(c, name='g_pad')
    integer(c_int), value :: k
    g_pad = v_pad
    if (k /= 7) wrong_k = wrong_k + 1
  end function
  type(t_i4) function g_i4(k) bind(c, name='g_i4')
    integer(c_int), value :: k
    g_i4 = v_i4
    if (k /= 7) wrong_k = wrong_k + 1
  end function
end module

module cs_c
  use cs
  implicit none
  interface
    real(c_double) function c_i(k, s, z) bind(c)
      import
      integer(c_int), value :: k
      type(t_i), value :: s
      real(c_double), value :: z
    end function
    real(c_double) function c_ii(k, s, z) bind(c)
      import
      integer(c_int), value :: k
      type(t_ii), value :: s
      real(c_double), value :: z
    end function
    real(c_double) function c_iid(k, s, z) bind(c)
      import
      integer(c_int), value :: k
      type(t_iid), value :: s
      real(c_double), value :: z
    end function
    real(c_double) function c_ff(k, s, z) bind(c)
      import
      integer(c_int), value :: k
      type(t_ff), value :: s
      real(c_double), value :: z
    end function
    real(c_double) function c_f4(k, s, z) bind(c)
      import
      integer(c_int), value :: k
      type(t_f4), value :: s
      real(c_double), value :: z
    end function
    real(c_double) function c_ddd(k, s, z) bind(c)
      import
      integer(c_int), value :: k
      type(t_ddd), value :: s
      real(c_double), value :: z
    end function
    real(c_double) function c_d5(k, s, z) bind(c)
      import
      integer(c_int), value :: k
      type(t_d5), value :: s
      real(c_double), value :: z
    end function
    real(c_double) function c_ia(k, s, z) bind(c)
      import
      integer(c_int), value :: k
      type(t_ia), value :: s
      real(c_double), value :: z
    end function
    real(c_double) function c_nest(k, s, z) bind(c)
      import
      integer(c_int), value :: k
      type(t_nest), value :: s
      real(c_double), value :: z
    end function
    real(c_double) function c_ch(k, s, z) bind(c)
      import
      integer(c_int), value :: k
      type(t_ch), value :: s
      real(c_double), value :: z
    end function
    real(c_double) function c_pad(k, s, z) bind(c)
      import
      integer(c_int), value :: k
      type(t_pad), value :: s
      real(c_double), value :: z
    end function
    real(c_double) function c_i4(k, s, z) bind(c)
      import
      integer(c_int), value :: k
      type(t_i4), value :: s
      real(c_double), value :: z
    end function
    real(c_double) function c_many5(a1, a2, a3, a4, a5, s, t) bind(c)
      import
      integer(c_int), value :: a1, a2, a3, a4, a5, t
      type(t_i4), value :: s
    end function
    real(c_double) function c_many7(a1, a2, a3, a4, a5, a6, a7, s, t) bind(c)
      import
      integer(c_int), value :: a1, a2, a3, a4, a5, a6, a7, t
      type(t_i4), value :: s
    end function
    real(c_double) function c_manyd7(d1, d2, d3, d4, d5, d6, d7, s, t) bind(c)
      import
      real(c_double), value :: d1, d2, d3, d4, d5, d6, d7, t
      type(t_f4), value :: s
    end function
    integer(c_int) function c_drive() bind(c)
      import
    end function
    type(t_i) function c_mk_i(k) bind(c)
      import
      integer(c_int), value :: k
    end function
    type(t_ii) function c_mk_ii(k) bind(c)
      import
      integer(c_int), value :: k
    end function
    type(t_iid) function c_mk_iid(k) bind(c)
      import
      integer(c_int), value :: k
    end function
    type(t_ff) function c_mk_ff(k) bind(c)
      import
      integer(c_int), value :: k
    end function
    type(t_f4) function c_mk_f4(k) bind(c)
      import
      integer(c_int), value :: k
    end function
    type(t_ddd) function c_mk_ddd(k) bind(c)
      import
      integer(c_int), value :: k
    end function
    type(t_d5) function c_mk_d5(k) bind(c)
      import
      integer(c_int), value :: k
    end function
    type(t_ia) function c_mk_ia(k) bind(c)
      import
      integer(c_int), value :: k
    end function
    type(t_nest) function c_mk_nest(k) bind(c)
      import
      integer(c_int), value :: k
    end function
    type(t_ch) function c_mk_ch(k) bind(c)
      import
      integer(c_int), value :: k
    end function
    type(t_pad) function c_mk_pad(k) bind(c)
      import
      integer(c_int), value :: k
    end function
    type(t_i4) function c_mk_i4(k) bind(c)
      import
      integer(c_int), value :: k
    end function
  end interface
  abstract interface
    type(t_ii) function mk_ii_fn(k) bind(c)
      import
      integer(c_int), value :: k
    end function
    real(c_double) function ii_fn(k, s, z) bind(c)
      import
      integer(c_int), value :: k
      type(t_ii), value :: s
      real(c_double), value :: z
    end function
  end interface
end module

program main
  use cs_c
  implicit none
  integer :: wrong = 0
  type(t_i) :: i = t_i(5)
  type(t_ii) :: ii = t_ii(1, 2), arr2(3)
  type(t_iid) :: iid = t_iid(1, 2, 3.5d0)
  type(t_ff) :: ff = t_ff(1.5, 2.5)
  type(t_f4) :: f4 = t_f4([1., 2., 3., 4.])
  type(t_ddd) :: ddd = t_ddd(1.5d0, 2.5d0, 3.5d0)
  type(t_d5) :: d5 = t_d5([1d0, 2d0, 3d0, 4d0, 5d0]), arr5(2)
  type(t_ia) :: ia
  type(t_nest) :: nest = t_nest(t_ii(1, 2), 3.5d0)
  type(t_ch) :: ch = t_ch(['a', 'b', 'c', 'd', 'e', 'f'], 7_c_short)
  type(t_pad) :: pad = t_pad(2.5d0, 'z')
  type(t_i4) :: i4 = t_i4(1, 2, 3, 4)
  type(holder) :: h
  procedure(ii_fn), pointer :: pii
  procedure(mk_ii_fn), pointer :: pmk
  integer :: k, c_wrong

  ia%a = [(k, k = 1, 10)]
  call expect(1, c_i(3, i, 0.5d0), 3000.5d0 + ck(i))
  call expect(2, c_ii(3, ii, 0.5d0), 3000.5d0 + ck(ii))
  call expect(3, c_iid(3, iid, 0.5d0), 3000.5d0 + ck(iid))
  call expect(4, c_ff(3, ff, 0.5d0), 3000.5d0 + ck(ff))
  call expect(5, c_f4(3, f4, 0.5d0), 3000.5d0 + ck(f4))
  call expect(6, c_ddd(3, ddd, 0.5d0), 3000.5d0 + ck(ddd))
  call expect(7, c_d5(3, d5, 0.5d0), 3000.5d0 + ck(d5))
  call expect(8, c_ia(3, ia, 0.5d0), 3000.5d0 + ck(ia))
  call expect(9, c_nest(3, nest, 0.5d0), 3000.5d0 + ck(nest))
  call expect(10, c_ch(3, ch, 0.5d0), 3000.5d0 + ck(ch))
  call expect(11, c_pad(3, pad, 0.5d0), 3000.5d0 + ck(pad))
  call expect(12, c_i4(3, i4, 0.5d0), 3000.5d0 + ck(i4))
  call expect(13, c_many5(1, 2, 3, 4, 5, i4, 6), 6432155d0)
  call expect(14, c_many7(1, 2, 3, 4, 5, 6, 7, i4, 8), 8432240d0)
  call expect(15, c_manyd7(1d0, 2d0, 3d0, 4d0, 5d0, 6d0, 7d0, f4, 8d0), 8432240d0)
  call expect(16, ck(i) + ck(ii) + ck(iid) + ck(ff) + ck(f4) + ck(ddd), 5121d0)
  call expect(17, ck(d5) + ck(ia) + ck(nest) + ck(ch) + ck(pad), 65406.5d0)

  ! Actual arguments that are not variables, for a structure passed as its bytes
  ! on most targets and one passed by reference or in memory on most.
  arr2 = [t_ii(3, 4), t_ii(5, 6), t_ii(7, 8)]
  arr5 = [t_d5([1d0, 1d0, 1d0, 1d0, 1d0]), t_d5([2d0, 2d0, 2d0, 2d0, 2d0])]
  h = holder(t_ii(9, 1), t_d5([3d0, 3d0, 3d0, 3d0, 3d0]))
  call expect(20, c_ii(1, arr2(2), 0d0), 1065d0)
  call expect(21, c_ii(1, h%p, 0d0), 1019d0)
  call expect(22, c_ii(1, mk_ii(2, 3), 0d0), 1032d0)
  call expect(23, c_ii(1, t_ii(4, 5), 0d0), 1054d0)
  call expect(24, c_ii(1, (ii), 0d0), 1021d0)
  call expect(25, c_d5(1, arr5(2), 0d0), 1000d0 + 22222d0)
  call expect(26, c_d5(1, h%q, 0d0), 1000d0 + 33333d0)
  call expect(27, c_d5(1, mk_d5(4d0), 0d0), 1000d0 + 44444d0)
  call expect(28, c_d5(1, t_d5([5d0, 5d0, 5d0, 5d0, 5d0]), 0d0), 1000d0 + 55555d0)
  call expect(29, c_d5(1, (d5), 0d0), 1000d0 + 54321d0)
  call expect(30, ck(arr2(2)) + ck(h%p) + ck(ii) + ck(arr5(2)) + ck(h%q) + ck(d5), &
    65d0 + 19d0 + 21d0 + 22222d0 + 33333d0 + 54321d0)
  pii => c_ii
  call expect(31, pii(1, ii, 0d0), 1021d0)
  call via_dummy(c_ii)

  ! Results returned as C returns the structure, from C, through a procedure
  ! pointer, and to C.
  call expect(40, ck(c_mk_i(7)), ck(v_i))
  call expect(41, ck(c_mk_ii(7)), ck(v_ii))
  call expect(42, ck(c_mk_iid(7)), ck(v_iid))
  call expect(43, ck(c_mk_ff(7)), ck(v_ff))
  call expect(44, ck(c_mk_f4(7)), ck(v_f4))
  call expect(45, ck(c_mk_ddd(7)), ck(v_ddd))
  call expect(46, ck(c_mk_d5(7)), ck(v_d5))
  call expect(47, ck(c_mk_ia(7)), ck(v_ia))
  call expect(48, ck(c_mk_nest(7)), ck(v_nest))
  call expect(49, ck(c_mk_ch(7)), ck(v_ch))
  call expect(50, ck(c_mk_pad(7)), ck(v_pad))
  call expect(51, ck(c_mk_i4(7)), ck(v_i4))
  pmk => c_mk_ii
  call expect(52, ck(pmk(7)), ck(v_ii))
  ! A result passed on by value without a variable in between, and its components
  ! read through an associate name.
  call expect(54, c_ii(1, c_mk_ii(7), 0d0) + c_d5(2, c_mk_d5(7), 0d0), 1021d0 + 56321d0)
  call expect(55, f_ii(1, pmk(7), 0d0) + f_d5(2, c_mk_d5(7), 0d0), 1021d0 + 56321d0)
  associate (r => c_mk_ii(7), q => c_mk_d5(7), n => c_mk_nest(7))
    call expect(56, r%b + 10d0 * q%x(5) + 100d0 * n%p%b + n%w, 2d0 + 50d0 + 200d0 + 3.5d0)
  end associate
  c_wrong = c_drive()
  call expect(53, real(wrong_k, c_double), 0d0)
  print '(a,i0,a,i0)', 'c=', c_wrong, ' f=', wrong
contains
  subroutine via_dummy(f)
    procedure(ii_fn) :: f
    call expect(32, f(1, t_ii(4, 5), 0d0), 1054d0)
  end subroutine
  subroutine expect(id, got, want)
    integer, intent(in) :: id
    real(c_double), intent(in) :: got, want
    if (got /= want) then
      print '(a,i0,a,g0,a,g0)', 'Fortran: wrong ', id, ': ', got, ', not ', want
      wrong = wrong + 1
    end if
  end subroutine
end program
