//! Elementwise array expressions: one loop for the expression, as if it were evaluated before the
//! assignment (F2018 10.2.1.3).

use super::*;

/// What a statement takes from the heap. The dummy arguments can overlap only with TARGET
/// (F2018 15.5.2.13).
#[test]
fn a_temporary_array_is_made_where_a_store_can_change_an_operand() {
    for (statement, has_temporary) in [
        ("a = a + h*b", false),
        ("a = a + 2*b + 3*c", false),
        ("a = sqrt(abs(b)) * merge(a, c, b > 0)", false),
        ("a = twice(a) + real(k)", false),
        ("a(2:n) = b(1:n-1) + a(2:n)", false),
        ("a(1:n:2) = a(1:n:2) * h", false),
        ("g(:, 2) = g(:, 2) + b", false),
        ("g(:, 2) = g(:, 1) + b", false),
        ("x%v = x%v + x%w", false),
        ("t = t + b", false),
        ("t = -u(:)", true),
        ("p = p + b", false),
        ("p = b + t", true),
        ("p = p + q", true),
        ("a(2:n) = a(1:n-1) + b(2:n)", true),
        ("a = a(n:1:-1)", true),
        ("a = b + a(1:n)", true),
        ("g(:, k(1)) = g(:, k(2)) + b", true),
        ("m = add_first(m)", true),
        ("a = b(k)", true),
    ] {
        let src = format!(
            "module arrays
  implicit none
  type parts
    real(8) :: v(4), w(4)
  end type
  real(8) :: m(4)
contains
  elemental real(8) function twice(x)
    real(8), intent(in) :: x
    twice = 2*x
  end function
  elemental real(8) function add_first(x)
    real(8), intent(in) :: x
    add_first = x + m(1)
  end function
  subroutine assign(n, a, b, c, g, h, k, p, q, t, u, x)
    integer, intent(in) :: n, k(n)
    real(8) :: a(n), b(n), c(n), g(n, 4), h
    real(8), pointer :: p(:), q(:)
    real(8), target :: t(:), u(:)
    type(parts) :: x
    {statement}
  end subroutine
end module\n"
        );
        let target = Target::LinuxX64;
        let prog =
            compile_source_with_options(&src, &CompileOptions::default().with_target(target))
                .unwrap_or_else(|e| panic!("{statement}: {e:?}"));
        for native in [
            crate::NativeOptions::new(),
            crate::NativeOptions::new().with_optimize(),
        ] {
            let native = crate::NativeOptions {
                output_kind: crate::OutputKind::Relocatable,
                ..native
            };
            let code = crate::emit_native_with_options(&prog, target, native).unwrap();
            let calls_malloc = code.windows(8).any(|w| w == b"\0malloc\0");
            assert_eq!(calls_malloc, has_temporary, "{statement}");
        }
    }
}

#[test]
fn an_assignment_reads_the_old_values_of_its_variable() {
    let src = r#"
module m
  implicit none
  type parts
    integer :: v(5), w(5)
    integer, pointer :: p(:)
  end type
  type inner
    integer :: k, l
  end type
  type outer
    type(inner) :: a, b
  end type
  integer :: ma(5) = [1, 2, 3, 4, 5]
  integer, target :: mt(6) = [1, 2, 3, 4, 5, 6]
contains
  elemental integer function plus_first(x)
    integer, intent(in) :: x
    plus_first = x + ma(1)
  end function
  subroutine through_targets(a, b)
    integer, target :: a(:), b(:)
    a = b + 1
  end subroutine
  subroutine shifted_column(g, i)
    integer :: g(3, 4), i
    g(:, i) = g(:, i) + g(:, i-1)
    g(i, 2:4) = g(i, 1:3) + g(i, 2:4)
  end subroutine
  subroutine first_view(d)
    integer :: d(6), a(4), b(4)
    common /blk/ a, b
    a = d(1:4)
    b = d(3:6)
  end subroutine
  subroutine second_view(total)
    integer :: total(4), a(4), b(4), c(6), e(2)
    common /blk/ a, b
    equivalence (a(2), c(1))
    c = [1, 2, 3, 4, 5, 6]
    a = c(2:5) + 10*b
    total = a
  end subroutine
end module
program p
  use m
  implicit none
  integer :: a(5), e(5), f(5), g(3, 4), i, d(6), total(4)
  integer, target :: t(5)
  integer, pointer :: q(:), r(:)
  type(parts) :: x
  type(outer) :: o(3)
  character(2) :: s(4)
  equivalence (e(2), f(1))

  a = [1, 2, 3, 4, 5]
  a(2:5) = a(1:4) + 10
  if (any(a /= [1, 11, 12, 13, 14])) stop 1
  a = a(5:1:-1) + a
  if (any(a /= [15, 24, 24, 24, 15])) stop 2
  a = a + a(1)
  if (any(a /= [30, 39, 39, 39, 30])) stop 3

  e = [1, 2, 3, 4, 5]
  f(1:4) = e(1:4) * 2
  if (any(e /= [1, 2, 4, 6, 8])) stop 4

  t = [1, 2, 3, 4, 5]
  q => t(2:5)
  q = t(1:4) + 1
  if (any(t /= [1, 2, 3, 4, 5])) stop 5
  r => t(5:2:-1)
  q = r * 2
  if (any(t /= [1, 10, 8, 6, 4])) stop 6
  call through_targets(mt(2:6), mt(1:5))
  if (any(mt /= [1, 2, 3, 4, 5, 6])) stop 7

  ma = plus_first(ma)
  if (any(ma /= [2, 3, 4, 5, 6])) stop 8
  x%v = [1, 2, 3, 4, 5]
  x%w = x%v + 1
  x%v(2:5) = x%v(1:4) + x%w(2:5)
  if (any(x%v /= [1, 4, 6, 8, 10])) stop 9

  o%a%k = [5, 6, 7]
  o%b%k = o(3:1:-1)%a%k
  o%a%l = o%a%k + o(3)%a%k
  o%a%k = o(1)%a%k + o%a%k
  if (any([o%a%k, o%b%k, o%a%l] /= [10, 11, 12, 7, 6, 5, 12, 13, 14])) stop 16

  a = [1, 2, 3, 4, 5]
  associate (z => a)
    z(2:5) = a(1:4)
  end associate
  if (any(a /= [1, 1, 2, 3, 4])) stop 10
  where (a > 1) a = a(5:1:-1)
  if (any(a /= [1, 1, 2, 1, 1])) stop 11
  s = ['ab', 'cd', 'ef', 'gh']
  s(2:4) = s(1:3)(2:2) // s(2:4)(1:1)
  if (any(s /= ['ab', 'bc', 'de', 'fg'])) stop 12

  g = reshape([(i, i = 1, 12)], [3, 4])
  call shifted_column(g, 3)
  if (any(g(:, 3) /= [11, 13, 21]) .or. any(g(3, :) /= [3, 9, 21, 27])) stop 13
  d = [1, 2, 3, 4, 5, 6]
  call first_view(d)
  call second_view(total)
  if (any(total /= [42, 53, 64, 65])) stop 14
  a = seen_by_host(a)
  if (any(a /= [2, 2, 3, 2, 2])) stop 15
  where ([.true., .false., .true., .true., .true.]) a = seen_by_host(a)
  if (any(a /= [4, 2, 5, 4, 4])) stop 17
contains
  elemental integer function seen_by_host(x)
    integer, intent(in) :: x
    seen_by_host = x + a(1)
  end function
end program
"#;
    assert_eq!(run_all(src), 0);
}

#[test]
fn an_allocatable_gets_the_shape_of_an_expression() {
    let src = r#"
program p
  implicit none
  type pair
    integer, allocatable :: v(:)
  end type
  integer, allocatable :: a(:), b(:), g(:, :)
  integer, allocatable, target :: t(:)
  integer, pointer :: q(:)
  character(:), allocatable :: s(:)
  type(pair) :: x
  integer :: c(3) = [1, 2, 3], i

  ! Not allocated, of another shape, and of the same shape with bounds that stay.
  a = c + 1
  if (any(a /= [2, 3, 4]) .or. lbound(a, 1) /= 1) stop 1
  a = [c, c] * 2
  if (size(a) /= 6 .or. a(6) /= 6) stop 2
  a = a(2:4) + c
  if (any(a /= [5, 8, 5])) stop 3
  allocate (b(-1:1))
  b = c
  if (lbound(b, 1) /= -1 .or. any(b /= [1, 2, 3])) stop 4
  b = b + a * c
  if (lbound(b, 1) /= -1 .or. any(b /= [6, 18, 18])) stop 5
  b = b(1:-1:-1) - b
  if (lbound(b, 1) /= -1 .or. any(b /= [12, 0, -12])) stop 6
  b = b(0:1) + 1
  if (lbound(b, 1) /= 1 .or. any(b /= [1, -11])) stop 7
  deallocate (a)
  allocate (a(0:3))
  a = 1
  b = a
  if (lbound(b, 1) /= 0 .or. ubound(b, 1) /= 3) stop 8
  b = a + 1
  if (lbound(b, 1) /= 0) stop 9
  b = a(0:-1) + 1
  if (.not. allocated(b) .or. size(b) /= 0) stop 10

  ! The storage stays if the shape does.
  t = c
  q => t
  t = t(3:1:-1) + 1
  if (any(q /= [4, 3, 2])) stop 11
  t = c * 2
  if (any(q /= [2, 4, 6])) stop 12
  x%v = c
  x%v = x%v(2:3) + x%v(1)
  if (any(x%v /= [3, 4])) stop 13
  g = reshape([(i, i = 1, 6)], [2, 3])
  g = transpose(g) + 1
  if (any(shape(g) /= [3, 2]) .or. any(g(:, 2) /= [3, 5, 7])) stop 14

  s = ['ab', 'cd']
  s = s // 'x'
  if (len(s) /= 3 .or. s(2) /= 'cdx') stop 15
  s = s(2:1:-1)(2:3) // s
  if (len(s) /= 5 .or. s(1) /= 'dxabx' .or. s(2) /= 'bxcdx') stop 16
  s = adjustl(s(2:2) // ' ')
  if (size(s) /= 1 .or. len(s) /= 6 .or. s(1) /= 'bxcdx ') stop 17
end program
"#;
    assert_eq!(run_all(src), 0);
}

#[test]
fn operations_of_all_types_are_done_element_by_element() {
    let src = r#"
module m
  implicit none
  integer :: calls = 0
contains
  elemental real(8) function half(x)
    real(8), intent(in) :: x
    half = x / 2
  end function
  impure elemental integer function counted(x)
    integer, intent(in) :: x
    calls = calls + 1
    counted = x + calls
  end function
  elemental function doubled(s) result(r)
    character(*), intent(in) :: s
    character(2*len(s)) :: r
    r = s // s
  end function
end module
program p
  use m
  implicit none
  integer, parameter :: c(4) = [1, 2, 3, 4], d(4) = [10, 20, 30, 40]
  integer :: i(4) = [1, -2, 3, -4], k(4), g(2, 2)
  real(8) :: r(4), h(4)
  complex(8) :: z(4)
  logical :: l(4)
  character(3) :: s(4) = ['abc', 'de ', 'f  ', 'ghi']
  character(8) :: w(4)

  r = abs(i) + half(real(i, 8)) * 2
  if (any(r /= [2.0d0, 0.0d0, 6.0d0, 0.0d0])) stop 1
  h = merge(r, -real(i, 8), i > 0) ** 2
  if (any(h /= [4.0d0, 4.0d0, 36.0d0, 16.0d0])) stop 2
  z = cmplx(r, i, 8) * (0.0d0, 1.0d0)
  z = conjg(z) + z
  if (any(z /= [-2.0d0, 4.0d0, -6.0d0, 8.0d0])) stop 3
  l = i > 0 .and. .not. (r == 2 .or. h < 0)
  if (any(l .neqv. [.false., .false., .true., .false.])) stop 4
  k = counted(i) + counted(i)
  if (calls /= 8 .or. sum(k) /= 32) stop 5
  k = max(i, 0) + min(i, sum(i)) + cshift(i, 1) + len_trim(s // 'x')
  if (any(k /= [1, 5, 1, 1])) stop 6
  w = doubled(s) // '|'
  if (any(w /= ['abcabc| ', 'de de | ', 'f  f  | ', 'ghighi| '])) stop 7
  w(2:2) = ['<'] // doubled(s(1:1)) // adjustr(s(1:1))
  if (w(2) /= '<abcabca') stop 8
  g = reshape(i, [2, 2]) * transpose(reshape(i, [2, 2]))
  if (any(g /= reshape([1, -6, -6, 16], [2, 2]))) stop 9
  k = c * d + d - c
  if (any(k /= [19, 58, 117, 196])) stop 12
  k = 1
  where (l) k = counted(i) + i
  if (calls /= 9 .or. k(3) /= 15 .or. k(1) /= 1) stop 10
  where (i > 0)
    w = doubled(s)
  elsewhere (i < -2)
    w = s // '-'
  elsewhere
    w = '?'
  end where
  if (any(w /= ['abcabc', '?     ', 'f  f  ', 'ghi-  '])) stop 11
end program
"#;
    assert_eq!(run_all(src), 0);
}
