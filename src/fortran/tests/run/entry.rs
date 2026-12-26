//! ENTRY statements (F2018 15.6.2.6): each procedure a subprogram defines runs its
//! body from its own statement with its own dummies, results, and binding labels.

use super::*;

#[test]
fn debug_names_follow_the_subprogram_and_its_entry_headings() {
    let prog = compile_source(
        "subroutine first()\nreturn\nentry second()\nend subroutine first\n\
         subroutine ordinary()\nend subroutine ordinary\n",
    )
    .unwrap();
    let names = &prog.debug_names;
    assert_eq!(
        names.values().filter(|name| *name == "first").count(),
        2,
        "{names:?}"
    );
    for expected in ["second", "ordinary"] {
        assert!(names.values().any(|name| name == expected), "{names:?}");
    }
}

#[test]
#[cfg(feature = "linker")]
fn subroutine_entries_share_the_body_and_its_saved_state() {
    let src = r#"
subroutine setv(x)
  integer :: x
  x = 1
  return
entry setv2(x)
  x = 2
end subroutine setv
subroutine counter(k)
  integer :: k, total
  integer :: calls = 0
  data total /100/
  save
  calls = calls + 1
  total = total + k
  return
entry peek(k)
  calls = calls + 1
  k = total * 1000 + calls
end subroutine counter
subroutine s(a, b)
  integer :: a, b, c
  a = b + 1
  return
entry t(b, c)
  c = b * 10
  return
entry u(c, a)
  a = c + 100
end subroutine s
program p
  integer :: x, y, z, v
  call setv2(y)
  if (y /= 2) stop 1
  call setv(y)
  if (y /= 1) stop 2
  call peek(v)
  if (v /= 100001) stop 3
  call counter(5)
  call counter(7)
  call peek(v)
  if (v /= 112004) stop 4
  x = 0; y = 5; z = 0
  call s(x, y)
  if (x /= 6 .or. y /= 5) stop 5
  call t(y, z)
  if (z /= 50) stop 6
  call u(z, x)
  if (x /= 150) stop 7
  stop 41
end program p
"#;
    assert_eq!(run_all(src), 41);
}

/// Results of the same type are one variable; results of other types listed in
/// 15.6.2.6p3 share their storage.
#[test]
#[cfg(feature = "linker")]
fn function_entries_return_one_result_variable_or_its_storage() {
    let src = r#"
integer function f(x)
  integer :: x, g
  f = x + 1
  return
entry g(x)
  g = x * 10
end function f
function fr(x) result(r)
  integer, intent(in) :: x
  integer :: r, s
  r = 0
  go to 10
entry gr(x) result(s)
  s = 1000
10 r = r + x
end function fr
function fi(n)
  integer :: fi, n
  real :: fx
  double precision :: fd
  logical :: fl
  complex :: fc
  fi = n + 1
  return
entry fx(n)
  fx = n * 1.5
  return
entry fd(n)
  fd = n * 0.25d0
  return
entry fl(n)
  fl = n > 2
  return
entry fc(n)
  fc = cmplx(n, -n)
end function fi
recursive function iseven(n) result(r)
  integer, intent(in) :: n
  logical :: r, s, isodd
  if (n == 0) then
    r = .true.
  else
    r = isodd(n - 1)
  end if
  return
entry isodd(n) result(s)
  if (n == 0) then
    s = .false.
  else
    s = iseven(n - 1)
  end if
end function iseven
program p
  integer :: f, g, fr, gr, fi
  real :: fx
  double precision :: fd
  logical :: fl, iseven, isodd
  complex :: fc
  if (f(4) /= 5 .or. g(4) /= 40) stop 1
  if (fr(5) /= 5 .or. gr(5) /= 1005) stop 2
  if (fi(3) /= 4 .or. fx(3) /= 4.5 .or. fd(3) /= 0.75d0) stop 3
  if (.not. fl(3) .or. fl(1)) stop 4
  if (fc(2) /= (2.0, -2.0)) stop 5
  if (.not. iseven(10) .or. isodd(10) .or. iseven(7) .or. .not. isodd(7)) stop 6
  stop 42
end program p
"#;
    assert_eq!(run_all(src), 42);
}

/// Hidden lengths follow their dummies by name, past the argument registers, and a
/// character result's own hidden words reach the shared result.
#[test]
#[cfg(feature = "linker")]
fn character_entries_take_their_lengths_by_name() {
    let src = r#"
function cf(n)
  character(len=8) :: cf, cg
  integer :: n
  cf = 'first'
  if (n > 1) cf = 'big'
  return
entry cg(n)
  write (cg, '(a,i3)') 'g=', n
end function cf
function af(n)
  character(len=*) :: af, ag
  integer :: n
  af = repeat('a', n)
  return
entry ag(n)
  ag = repeat('b', n) // 'z'
end function af
subroutine s(c1, c2, a1, a2, a3, a4, a5, a6, a7, a8, a9, out)
  character(len=*) :: c1, c2
  integer :: a1, a2, a3, a4, a5, a6, a7, a8, a9
  character(len=*) :: out
  out = c1 // '|' // c2
  write (out(len_trim(out) + 1:), '(a,i0)') ':', a1 + a2 + a3 + a4 + a5 + a6 + a7 + a8 + a9
  return
entry t(a9, a8, a7, a6, a5, a4, a3, a2, a1, c2, out, c1)
  write (out, '(i0,a,a,a,i0,a,i0)') a1, c1, c2, '/', len(c1), '/', len(c2)
  out = trim(out) // '@' // char(48 + a9)
end subroutine s
function xf(x1, x2, x3, x4, x5, x6, x7, x8, x9, tag)
  character(len=12) :: xf, xg
  integer :: x1, x2, x3, x4, x5, x6, x7, x8, x9
  character(len=*) :: tag
  write (xf, '(a,i0)') tag, x1 + x9
  return
entry xg(tag, x9, x8, x7, x6, x5, x4, x3, x2, x1)
  write (xg, '(i0,a,i0)') x1 * 10 + x9, tag, len(tag)
end function xf
program p
  character(len=8) :: cf, cg
  character(len=6) :: af, ag
  character(len=40) :: o
  character(len=12) :: xf, xg
  if (cf(1) /= 'first' .or. cg(7) /= 'g=  7') stop 1
  if (af(3) /= 'aaa' .or. ag(2) /= 'bbz') stop 2
  call s('ab', 'xyz', 1, 2, 3, 4, 5, 6, 7, 8, 9, o)
  if (o /= 'ab|xyz:45') stop 3
  call t(9, 8, 7, 6, 5, 4, 3, 2, 1, 'second', o, 'first')
  if (o /= '1firstsecond/5/6@9') stop 4
  if (xf(1, 2, 3, 4, 5, 6, 7, 8, 9, 'q') /= 'q10') stop 5
  if (xg('tg', 9, 8, 7, 6, 5, 4, 3, 2, 1) /= '19tg2') stop 6
  stop 43
end program p
"#;
    assert_eq!(run_all(src), 43);
}

/// A dummy of another entry is not present (15.6.2.6p10): through `setk`, which has no
/// `n`, neither `a` nor `tmp` may be referenced, so their bounds are not evaluated.
/// gfortran evaluates them there and faults.
#[test]
#[cfg(feature = "linker")]
fn dummies_of_other_entries_are_absent() {
    let src = r#"
module m
  implicit none
contains
  subroutine s(x, y)
    real, intent(inout) :: x
    real, intent(in), optional :: y
    real, intent(in), optional :: z
    if (present(y)) then
      x = x + y
    else
      x = x + 1000.0
    end if
    return
  entry t(z, x)
    if (present(z)) then
      x = x * z
    else
      x = -x
    end if
  end subroutine s
end module m
subroutine fill(a)
  integer :: n
  common /sz/ n
  real :: a(n), b(n)
  integer :: m
  a = 1.0
  return
entry fill2(b, m)
  b = real(m)
  b(n) = -1.0
end subroutine fill
subroutine work(n, a)
  integer :: n, k
  real :: a(n), tmp(n)
  tmp = 2.0
  a = tmp * real(n)
  return
entry setk(k)
  k = 77
end subroutine work
program p
  use m
  implicit none
  real :: a, v(4), w(3)
  integer :: n, k
  common /sz/ n
  a = 1.0
  call s(a)
  if (a /= 1001.0) stop 1
  call s(a, 2.0)
  if (a /= 1003.0) stop 2
  call t(x=a)
  if (a /= -1003.0) stop 3
  call t(3.0, a)
  if (a /= -3009.0) stop 4
  n = 4
  call fill(v)
  if (any(v /= 1.0)) stop 5
  call fill2(v, 7)
  if (any(v /= [7.0, 7.0, 7.0, -1.0])) stop 6
  call work(3, w)
  if (any(w /= 6.0)) stop 7
  call setk(k)
  if (k /= 77) stop 8
  stop 44
end program p
"#;
    assert_eq!(run_all(src), 44);
}

#[test]
#[cfg(feature = "linker")]
fn alternate_returns_through_entries() {
    let src = r#"
subroutine pick(i, *, *)
  integer :: i, j
  if (i == 1) return 1
  if (i == 2) return 2
  return
entry pick2(*, j)
  if (j > 0) return 1
  return 2
end subroutine pick
program p
  integer :: hits
  hits = 0
  call pick(1, *10, *20)
  stop 1
10 hits = hits + 1
  call pick(2, *11, *21)
  stop 2
11 stop 3
21 hits = hits + 10
  call pick(3, *12, *22)
  hits = hits + 100
  call pick2(*30, 5)
  stop 4
12 stop 5
20 stop 6
22 stop 7
30 call pick2(*40, -5)
  hits = hits + 1000
  if (hits /= 1111) stop 8
  stop 45
40 stop 9
end program p
"#;
    assert_eq!(run_all(src), 45);
}

/// A BIND(C) entry has its own binding label and takes VALUE dummies, a derived type
/// and LOGICAL(C_BOOL) among them, as C passes them.
#[test]
#[cfg(feature = "linker")]
fn bind_c_entries_take_values_as_c_passes_them() {
    let src = r#"
module mb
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
end module mb
function plus(x) bind(c, name='c_plus')
  use iso_c_binding
  integer(c_int), value :: x
  integer(c_int) :: plus, minus
  plus = x + 1
  return
entry minus(x) bind(c, name='c_minus')
  minus = x - 1
end function plus
program p
  use mb
  implicit none
  interface
    integer(c_int) function c_plus(x) bind(c)
      import :: c_int
      integer(c_int), value :: x
    end function c_plus
    integer(c_int) function c_minus(x) bind(c)
      import :: c_int
      integer(c_int), value :: x
    end function c_minus
    real(c_double) function c_area(p, flag) bind(c)
      import :: pt, c_bool, c_double
      type(pt), value :: p
      logical(c_bool), value :: flag
    end function c_area
    real(c_double) function c_scale(f, q) bind(c)
      import :: pt, c_double
      real(c_double), value :: f
      type(pt), value :: q
    end function c_scale
  end interface
  type(pt) :: a
  a = pt(3, 4, 0.5d0)
  if (c_plus(10) /= 11 .or. c_minus(10) /= 9) stop 1
  if (c_area(a, .false._c_bool) /= 6d0 .or. c_area(a, .true._c_bool) /= -6d0) stop 2
  if (c_scale(2.0d0, a) /= 10d0 .or. a%x /= 3) stop 3
  stop 46
end program p
"#;
    assert_eq!(run_all(src), 46);
}

/// VALUE copies, INTENT(OUT) deallocation and default initialization, TARGET, and
/// assumed-shape bounds are those of the procedure called.
#[test]
#[cfg(feature = "linker")]
fn entry_dummies_are_set_up_by_the_procedure_called() {
    let src = r#"
module mv
  implicit none
  type :: t
    integer :: v = 3
  end type t
  integer, pointer :: keep => null()
contains
  subroutine s(n, a)
    integer, value :: n
    integer, allocatable, intent(out) :: a(:)
    integer, value :: k
    integer, intent(out) :: r
    n = n + 1
    allocate (a(n))
    a = n
    return
  entry e(k, a, r)
    r = merge(1, 0, allocated(a))
    k = k * 2
    allocate (a(k))
    a = -k
  end subroutine s
  subroutine si(a)
    type(t), intent(out) :: a
    type(t), intent(out) :: b
    a%v = a%v + 1
    return
  entry ei(b)
    b%v = b%v + 5
  end subroutine si
  subroutine st(x)
    integer, target :: x
    real :: a(:)
    real :: b(*)
    integer :: n
    keep => x
    return
  entry et(a)
    a = a + 1.0
    if (lbound(a, 1) /= 1 .or. ubound(a, 1) /= 3 .or. size(a) /= 3) stop 20
    return
  entry eu(b, n)
    b(n) = 42.0
  end subroutine st
end module mv
program p
  use mv
  implicit none
  integer, allocatable :: v(:)
  integer, target :: tv
  integer :: n, r, i
  type(t) :: x
  real :: arr(10)
  n = 2
  call s(n, v)
  if (n /= 2 .or. size(v) /= 3 .or. any(v /= 3)) stop 1
  call e(n, v, r)
  if (n /= 2 .or. r /= 0 .or. size(v) /= 4 .or. any(v /= -4)) stop 2
  x%v = 9
  call si(x)
  if (x%v /= 4) stop 3
  x%v = 100
  call ei(x)
  if (x%v /= 8) stop 4
  tv = 3
  call st(tv)
  tv = 8
  if (keep /= 8) stop 5
  arr = [(real(i), i = 1, 10)]
  call et(arr(2:10:3))
  if (any(arr /= [1., 3., 3., 4., 6., 6., 7., 9., 9., 10.])) stop 6
  call eu(arr, 10)
  if (arr(10) /= 42.0) stop 7
  stop 47
end program p
"#;
    assert_eq!(run_all(src), 47);
}

/// Entries of module procedures are specific procedures of a generic interface, actual
/// procedure arguments, and array-valued; a submodule's procedure has entries too.
#[test]
#[cfg(feature = "linker")]
fn module_procedure_entries_are_specific_procedures() {
    let src = r#"
module m
  implicit none
  interface twice
    module procedure dbl, dblr
  end interface
  interface
    module subroutine run(n, r)
      integer, intent(in) :: n
      integer, intent(out) :: r
    end subroutine run
  end interface
contains
  function vf(n) result(v)
    integer, intent(in) :: n
    integer :: v(3), w(3)
    v = [n, n + 1, n + 2]
    return
  entry vg(n) result(w)
    w = [n * 2, n * 3, n * 4]
  end function vf
  integer function dbl(i)
    integer, intent(in) :: i
    real :: dblr
    real, intent(in) :: r
    dbl = 2 * i
    return
  entry dblr(r)
    dblr = 2.0 * r
  end function dbl
  integer function inc(i)
    integer, intent(in) :: i
    integer :: dec
    inc = i + 1
    return
  entry dec(i)
    dec = i - 1
  end function inc
  subroutine apply(fn, x, y)
    interface
      integer function fn(i)
        integer, intent(in) :: i
      end function fn
    end interface
    integer, intent(in) :: x
    integer, intent(out) :: y
    y = fn(x)
  end subroutine apply
end module m
submodule (m) sm
  implicit none
contains
  module subroutine run(n, r)
    integer, intent(in) :: n
    integer, intent(out) :: r
    integer :: q
    call helper(n, q)
    call helper2(q, r)
  end subroutine run
  subroutine helper(a, b)
    integer, intent(in) :: a
    integer, intent(out) :: b
    integer :: c, d
    b = a * 3
    return
  entry helper2(c, d)
    d = c + 1
  end subroutine helper
end submodule sm
program p
  use m
  implicit none
  integer :: y
  if (any(vf(1) /= [1, 2, 3]) .or. any(vg(1) /= [2, 3, 4])) stop 1
  if (twice(21) /= 42 .or. twice(1.25) /= 2.5) stop 2
  call apply(dbl, 8, y)
  if (y /= 16) stop 3
  call apply(dec, 8, y)
  if (y /= 7 .or. inc(8) /= 9) stop 4
  call run(5, y)
  if (y /= 16) stop 5
  stop 48
end program p
"#;
    assert_eq!(run_all(src), 48);
}

#[test]
#[cfg(feature = "linker")]
fn fixed_form_entries_without_dummies() {
    let src = concat!(
        "      SUBROUTINE ACC(X, N)\n",
        "      INTEGER N, I\n",
        "      DOUBLE PRECISION X(N), S, T\n",
        "      SAVE S\n",
        "      DATA S /0.0D0/\n",
        "      DO 10 I = 1, N\n",
        "         S = S + X(I)\n",
        "   10 CONTINUE\n",
        "      RETURN\n",
        "      ENTRY GETACC(T)\n",
        "      T = S\n",
        "      RETURN\n",
        "      ENTRY RSTACC\n",
        "      S = 0.0D0\n",
        "      END\n",
        "      PROGRAM P\n",
        "      DOUBLE PRECISION V(3), R\n",
        "      DATA V /1.0D0, 2.0D0, 3.5D0/\n",
        "      CALL ACC(V, 3)\n",
        "      CALL ACC(V, 2)\n",
        "      CALL GETACC(R)\n",
        "      IF (R .NE. 9.5D0) STOP 1\n",
        "      CALL RSTACC\n",
        "      CALL GETACC(R)\n",
        "      IF (R .NE. 0.0D0) STOP 2\n",
        "      STOP 49\n",
        "      END\n",
    );
    assert_eq!(run_fixed(src), 49);
}
