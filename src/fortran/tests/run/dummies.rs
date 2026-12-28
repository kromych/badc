//! What the passes may take for granted about the object of a dummy argument.

use super::*;
use crate::badc_codegen::ssa;

#[test]
fn the_object_of_a_dummy_is_marked() {
    let src = r#"
module m
contains
  subroutine s(a, b, c, d, e, f, g, h, i, j, k)
    integer :: a
    real :: b(*)
    character(*) :: c
    integer, optional :: d
    integer, value :: e
    integer, target :: f
    integer, pointer :: g
    integer, allocatable :: h
    integer :: i(:)
    external :: j
    real(8), volatile :: k
    a = e
    b(1) = 1
    c = ' '
    if (present(d)) d = f + g + h + i(1)
    call j(a)
    k = 1
  end subroutine
end module
program p
  print *, 1
end program
"#;
    let prog = compile_source(src).unwrap();
    let funcs = ssa::bodies::prebuilt(&prog);
    let s = funcs.iter().find(|f| f.name == "__m_MOD_s").unwrap();
    assert_eq!(s.restrict_params, 0b1111);
    assert_eq!(s.param_objects[..11], [4, 0, 0, 0, 0, 4, 0, 0, 0, 0, 8]);
}

/// A pointer that the caller associated with the actual argument changes the
/// object of a dummy with the TARGET attribute, and an expression is not the
/// variable that it is made of.
#[test]
#[cfg(feature = "linker")]
fn a_target_changes_through_its_pointers() {
    let src = r#"
module m
  integer, pointer :: p
contains
  integer function f(a)
    integer, target :: a
    integer :: x
    x = a
    p = 5
    f = x * 10 + a
  end function
  subroutine s(x, y)
    integer :: x, y
    x = x + 1
    x = x + y
  end subroutine
  function turned(a) result(r)
    integer :: a(3), r(3)
    r(1) = a(3)
    r(2) = a(1)
    r(3) = a(2)
  end function
end module
program q
  use m
  integer, target :: k
  integer :: n, w(3)
  k = 1
  p => k
  if (f(k) /= 15) stop 1
  n = 3
  call s(n, (n))
  if (n /= 7) stop 2
  w = [1, 2, 3]
  w = turned(w)
  if (any(w /= [3, 1, 2])) stop 3
  stop 42
end program
"#;
    assert_eq!(run_all(src), 42);
}
