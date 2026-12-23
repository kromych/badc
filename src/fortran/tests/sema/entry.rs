//! ENTRY statements: where they may appear (C1571-C1574), the results they may have
//! (15.6.2.6p3), and the names diagnostics show.

use super::*;

#[test]
fn entry_statements_where_the_constraints_forbid_them_are_refused() {
    assert_rejected(&[
        (
            "in a DO construct",
            "subroutine s(n)\n  integer :: n, i\n  do i = 1, n\nentry t(n)\n  end do\nend subroutine s\n",
        ),
        (
            "in an IF construct",
            "subroutine s(n)\n  integer :: n\n  if (n > 0) then\nentry t(n)\n  end if\nend subroutine s\n",
        ),
        (
            "in an internal subprogram",
            "subroutine s(n)\n  integer :: n\n  call q(n)\ncontains\n  subroutine q(k)\n    integer :: k\n    k = 1\n  entry q2(k)\n    k = 2\n  end subroutine q\nend subroutine s\n",
        ),
        (
            "in a main program",
            "program p\n  integer :: n\n  n = 1\nentry t\n  print *, n\nend program p\n",
        ),
        (
            "in a separate module procedure",
            "module m\n  interface\n    module subroutine s(n)\n      integer :: n\n    end subroutine s\n  end interface\nend module m\nsubmodule (m) sm\ncontains\n  module subroutine s(n)\n    integer :: n\n    n = 1\n  entry t(n)\n    n = 2\n  end subroutine s\nend submodule sm\n",
        ),
        (
            "RESULT in a subroutine",
            "subroutine s(n)\n  integer :: n, r\n  n = 1\nentry t(n) result(r)\n  n = 2\nend subroutine s\n",
        ),
        (
            "an alternate return in a function",
            "integer function f(n)\n  integer :: n, g\n  f = 1\n  return\nentry g(n, *)\n  g = 2\nend function f\n",
        ),
        (
            "a name used twice",
            "subroutine s(n)\n  integer :: n\n  n = 1\nentry t(n)\n  n = 2\nentry t(n)\n  n = 3\nend subroutine s\n",
        ),
    ]);
}

/// Results that differ from the subprogram's are scalars of default integer, real,
/// complex, or logical type, or double precision real.
#[test]
fn differing_entry_results_outside_the_listed_types_are_refused() {
    let with = |decl: &str| {
        format!(
            "function f(n)\n  integer :: f, n\n  {decl}\n  f = 1\n  return\nentry g(n)\n  g = 2\nend function f\n"
        )
    };
    let cases = [
        ("INTEGER(8)", with("integer(8) :: g")),
        ("CHARACTER", with("character(len=4) :: g")),
        ("an array", with("integer :: g(2)")),
        ("double complex", with("complex(kind(1d0)) :: g")),
    ];
    let cases: Vec<(&str, &str)> = cases.iter().map(|(l, s)| (*l, s.as_str())).collect();
    assert_rejected(&cases);
}

/// A diagnostic names the subprogram and its entries as written and reports a
/// declaration the procedures share once.
#[test]
fn entry_diagnostics_name_the_procedures_as_written_once() {
    let cases = [
        "subroutine s(x, n)\n  real :: n\n  real :: x(n)\n  x = 1\n  return\nentry t(x, n)\n  x = 2\nend subroutine s\n",
        "elemental subroutine s(x, y)\n  real, intent(inout) :: x(3)\n  real, intent(in) :: y\n  x = y\n  return\nentry t(x)\n  x = 0\nend subroutine s\n",
        "function f(n)\n  implicit none\n  integer :: n, f\n  f = n\n  return\nentry g(n)\n  f = 1\nend function f\n",
    ];
    for src in cases {
        let errs = analyze(src).expect_err(src);
        let msgs: Vec<String> = errs
            .iter()
            .map(|e| format!("{:?} {}", e.span, e.message))
            .collect();
        assert!(msgs.iter().all(|m| !m.contains("__")), "{msgs:?}");
        let mut unique = msgs.clone();
        unique.sort();
        unique.dedup();
        assert_eq!(unique.len(), msgs.len(), "{msgs:?}");
    }
}
