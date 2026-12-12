//! Parsing of statements and program units.

use super::*;

#[test]
fn parse_rejects_deep_nesting_trailing_tokens_and_unclosed_units() {
    let mut deep = String::from("program p\n  integer :: x\n  x = ");
    for _ in 0..320 {
        deep.push('(');
    }
    deep.push('1');
    for _ in 0..320 {
        deep.push(')');
    }
    deep.push_str("\nend program p\n");
    assert!(parse(&deep, SourceForm::Free).is_err());
    assert!(parse("submodule (foo) bar\n", SourceForm::Free).is_err());
    assert!(
        parse(
            "program p\n  integer :: x\n  x = 1 + 2 extra\nend program p\n",
            SourceForm::Free
        )
        .is_err()
    );
    assert!(
        parse(
            "block data bd\n  integer :: x\n  x = 1\nend block data bd\n",
            SourceForm::Free
        )
        .is_err()
    );
}

#[test]
fn trailing_tokens_after_declaration_and_unit_header_rejected() {
    for bad in [
        "program p\n  integer :: x bogus\nend program p\n",
        "subroutine s(a) bogus\n  integer :: a\nend subroutine s\n",
    ] {
        assert!(parse(bad, SourceForm::Free).is_err(), "must reject:\n{bad}");
    }
}

#[test]
fn misplaced_else_elsewhere_and_empty_do_concurrent_rejected() {
    for bad in [
        "program b\n  if (.true.) then\n  else\n  else if (.false.) then\n  end if\nend program\n",
        "program b\n  if (.true.) then\n  else\n  else\n  end if\nend program\n",
        "program b\n  integer :: a(2)\n  where (a > 0)\n    a = 1\n  elsewhere\n    a = 2\n  elsewhere (a < 0)\n    a = 3\n  end where\nend program\n",
        "program b\n  do concurrent ()\n  end do\nend program\n",
    ] {
        assert!(parse(bad, SourceForm::Free).is_err(), "must reject:\n{bad}");
    }
}

#[test]
fn branches_out_of_do_concurrent_rejected() {
    for bad_exit in [
        "program p\n  integer :: i\n  do concurrent (i = 1:3)\n    if (i == 2) exit\n  end do\nend program p\n",
        "program p\n  integer :: i, j\n  dc: do concurrent (i = 1:3)\n    do j = 1, 2\n      exit dc\n    end do\n  end do dc\nend program p\n",
    ] {
        let pe = parse(bad_exit, SourceForm::Free)
            .expect_err("EXIT leaving DO CONCURRENT must fail parse");
        assert!(pe.iter().any(|d| d.phase == Phase::Parse));
    }
    for bad_dc in [
        "program p\n  integer :: i, j\n  outer: do j = 1, 3\n    do concurrent (i = 1:3)\n      if (i == 2) cycle outer\n    end do\n  end do outer\nend program p\n",
        "subroutine s()\n  integer :: i\n  do concurrent (i = 1:3)\n    if (i == 2) return\n  end do\nend subroutine s\n",
    ] {
        let pe = parse(bad_dc, SourceForm::Free)
            .expect_err("CYCLE outer and RETURN inside DO CONCURRENT must fail parse");
        assert!(pe.iter().any(|d| d.phase == Phase::Parse));
    }
}

#[test]
fn deep_contains_nesting_hits_depth_limit() {
    let mut deep_contains = String::from("program p\n");
    for i in 0..160 {
        deep_contains.push_str(&alloc::format!("contains\n  subroutine s{i}()\n"));
    }
    for i in (0..160).rev() {
        deep_contains.push_str(&alloc::format!("  end subroutine s{i}\n"));
    }
    deep_contains.push_str("end program p\n");
    let pe = parse(&deep_contains, SourceForm::Free).expect_err("deep CONTAINS must hit depth cap");
    assert!(pe.iter().any(|d| d.phase == Phase::Parse));
}

#[test]
fn fixed_form_long_logical_if_chain_does_not_overflow() {
    let mut fixed_if = String::from("      program p\n      logical a\n      ");
    for _ in 0..300 {
        fixed_if.push_str("if(a)");
    }
    fixed_if.push_str("a=.false.\n      end\n");
    let _ = parse(&fixed_if, SourceForm::Fixed { line_length: 0 });
}

#[test]
fn nested_array_constructors_within_depth_limit_parse() {
    let mut deep_ac = String::from("program p\n  real :: x(1)\n  x = ");
    for _ in 0..42 {
        deep_ac.push_str("[ real(");
    }
    deep_ac.push_str("[ 1 ]");
    for _ in 0..42 {
        deep_ac.push_str(") ]");
    }
    deep_ac.push_str("\nend program p\n");
    assert!(parse(&deep_ac, SourceForm::Free).is_ok());
}

#[test]
fn malformed_nested_implied_do_fails_fast() {
    let mut deep_imp = String::from("program p\n  integer :: x(1)\n  x = ");
    for _ in 0..32 {
        deep_imp.push_str("[(");
    }
    deep_imp.push_str("(1, i=1, +)");
    for _ in 0..32 {
        deep_imp.push_str(", i=1, 1)]");
    }
    deep_imp.push_str("\nend program p\n");
    let imp_err =
        parse(&deep_imp, SourceForm::Free).expect_err("malformed nested implied-DO must fail fast");
    assert!(imp_err.iter().any(|d| d.phase == Phase::Parse));
}

#[test]
fn non_integer_type_spec_in_do_concurrent_and_forall_rejected() {
    for bad_conc in [
        "program p\n  do concurrent (real :: i = 1:3)\n  end do\nend program p\n",
        "program p\n  integer :: a(3)\n  forall (real :: i = 1:3) a(i) = 1\nend program p\n",
    ] {
        let pe = parse(bad_conc, SourceForm::Free)
            .expect_err("non-INTEGER type-spec in DO CONCURRENT/FORALL must fail");
        assert!(pe.iter().any(|d| d.phase == Phase::Parse));
    }
}
