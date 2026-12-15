//! Semantic checks of input/output statements.

use super::*;

#[test]
fn io_control_specifiers_rejected() {
    assert_rejected(&[
        (
            "unit_logical",
            "program p\n  write(unit=.true., *) 1\nend program\n",
        ),
        (
            "unit_real",
            "program p\n  write(unit=1.5, *) 1\nend program\n",
        ),
        (
            "unit_integer_array",
            "program p\n  integer :: a(2) = [1, 2]\n  write(unit=a, *) 1\nend program\n",
        ),
        (
            "rec_character",
            "program p\n  write(10, rec='abc') 1\nend program\n",
        ),
        (
            "rec_default_unit",
            "program p\n  write(*, '(I3)', rec=1) 1\nend program\n",
        ),
        (
            "rec_internal_unit",
            "program p\n  character(len=8) :: c\n  write(c, '(I3)', rec=1) 1\nend program\n",
        ),
        (
            "rec_list_directed",
            "program p\n  write(10, *, rec=1) 1\nend program\n",
        ),
        (
            "rec_namelist",
            "program p\n  integer :: x\n  namelist /g/ x\n  write(10, nml=g, rec=1)\nend program\n",
        ),
        (
            "rec_end",
            "program p\n  integer :: x\n  read(10, '(I3)', rec=1, end=9) x\n9 continue\nend program\n",
        ),
        (
            "rec_advance",
            "program p\n  write(10, '(I3)', rec=1, advance='no') 1\nend program\n",
        ),
        (
            "print_format_real",
            "program p\n  print 1.5, 42\nend program\n",
        ),
        (
            "format_logical",
            "program p\n  write(*, .true.) 42\nend program\n",
        ),
        (
            "internal_write_vector_subscript",
            "program p\n  character(len=8) :: c(3)\n  integer :: idx(2) = [3, 1]\n  write(c(idx), *) 42\nend program\n",
        ),
        (
            "internal_read_vector_subscript",
            "program p\n  character(len=8) :: c(3) = '1'\n  integer :: idx(2) = [3, 1], x\n  read(c(idx), *) x\nend program\n",
        ),
    ]);
}

#[test]
fn procedures_and_c_pointers_rejected_in_io_lists() {
    assert_rejected(&[
        (
            "io_read_proc_ptr",
            "program p\n  implicit none\n  procedure(), pointer :: fp => null()\n  read *, fp\nend program\n",
        ),
        (
            "io_print_proc_ptr",
            "program p\n  implicit none\n  procedure(), pointer :: fp => null()\n  print *, fp\nend program\n",
        ),
        (
            "io_print_cptr",
            "program p\n  use iso_c_binding\n  implicit none\n  type(c_ptr) :: cp = c_null_ptr\n  print *, cp\nend program\n",
        ),
        (
            "io_read_cptr",
            "program p\n  use iso_c_binding\n  implicit none\n  type(c_ptr) :: cp = c_null_ptr\n  read *, cp\nend program\n",
        ),
        (
            "io_print_derived_cptr",
            "program p\n  use iso_c_binding\n  type :: box\n    type(c_ptr) :: cp = c_null_ptr\n  end type\n  type(box) :: b\n  print *, b\nend program\n",
        ),
        (
            "io_read_derived_cptr",
            "program p\n  use iso_c_binding\n  type :: box\n    type(c_ptr) :: cp = c_null_ptr\n  end type\n  type(box) :: b\n  read *, b\nend program\n",
        ),
        (
            "io_print_nested_derived_cptr",
            "program p\n  use iso_c_binding\n  type :: inner\n    type(c_ptr) :: cp = c_null_ptr\n  end type\n  type :: outer\n    type(inner) :: in\n  end type\n  type(outer) :: o\n  print *, o\nend program\n",
        ),
    ]);
}

/// The connection modes (F2018 12.5.6, 12.6.2): each in the statements and the transfers that
/// take it, with one of its values.
#[test]
fn connection_mode_specifiers_rejected() {
    assert_rejected(&[
        (
            "blank_on_output",
            "program p\n  write(*, '(I3)', blank='zero') 1\nend program\n",
        ),
        (
            "pad_on_output",
            "program p\n  write(*, '(I3)', pad='no') 1\nend program\n",
        ),
        (
            "sign_on_input",
            "program p\n  integer :: i\n  read(*, '(I3)', sign='plus') i\nend program\n",
        ),
        (
            "delim_on_input",
            "program p\n  integer :: i\n  read(*, *, delim='quote') i\nend program\n",
        ),
        (
            "delim_under_a_format",
            "program p\n  write(*, '(A)', delim='quote') 'a'\nend program\n",
        ),
        (
            "decimal_unformatted",
            "program p\n  write(10, decimal='comma') 1\nend program\n",
        ),
        (
            "mode_on_unformatted_open",
            "program p\n  open(10, file='f', form='unformatted', decimal='comma')\nend program\n",
        ),
        (
            "bad_constant_value",
            "program p\n  open(10, file='f', blank='bogus')\nend program\n",
        ),
        (
            "leading_blank",
            "program p\n  write(*, *, sign=' plus') 1\nend program\n",
        ),
        (
            "non_character_value",
            "program p\n  write(*, *, sign=1) 1\nend program\n",
        ),
    ]);
}

#[test]
fn io_units_items_and_specifiers_rejected() {
    for (label, src) in [
        (
            "read_into_constant_array_element",
            "program p\n  integer, parameter :: a(2) = [1, 2]\n  read *, a(1)\nend program p\n",
        ),
        (
            "read_into_literal",
            "program p\n  read *, 42\nend program p\n",
        ),
        (
            "iostat_constant_array_element",
            "program p\n  integer, parameter :: a(2) = [1, 2]\n  open(10, file='/tmp/x', iostat=a(1))\nend program p\n",
        ),
        (
            "internal_write_to_constant",
            "program p\n  character(len=8), parameter :: s = '12345678'\n  write(s, *) 42\nend program p\n",
        ),
        (
            "internal_write_to_literal",
            "program p\n  write('12345678', *) 42\nend program p\n",
        ),
        (
            "iostat_of_character",
            "program p\n  character(len=1) :: c\n  write(*, *, iostat=c) 1\nend program\n",
        ),
        (
            "inquire_exist_of_integer",
            "program p\n  integer :: x\n  inquire(file='a', exist=x)\nend program\n",
        ),
        (
            "open_unit_and_file_null_mold",
            "program p\n  integer, pointer :: q\n  open(unit=null(q), file=null(q))\nend program\n",
        ),
        (
            "open_unit_of_character",
            "program p\n  open(unit='abc', file='x.dat')\nend program\n",
        ),
        (
            "open_file_of_integer",
            "program p\n  open(unit=10, file=123)\nend program\n",
        ),
    ] {
        let errs = analyze(src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
}

/// The compile-time format check accepts the formats the run-time engine accepts.
#[test]
fn the_format_check_and_the_format_engine_share_one_grammar() {
    for (spec, valid) in FORMAT_CORPUS {
        let err = crate::fortran::sema::format::format_error(spec);
        assert_eq!(err.is_none(), *valid, "{spec}: {err:?}");
    }
}

/// A number in a format is at most 2147483647, gfortran's limit, and a DT edit descriptor
/// is reported as unsupported rather than as an invalid format.
#[test]
fn format_limits_and_dt_are_stated_in_the_diagnostic() {
    for (spec, want) in [
        (
            "(2147483648I3)",
            "invalid format: a number in the format exceeds 2147483647",
        ),
        (
            "(I3,DT'x'(1))",
            "DT edit descriptor: defined derived-type input/output is not supported",
        ),
    ] {
        let src = format!("program p\n  write(*, \"{spec}\") 1\nend program\n");
        let errs = analyze(&src).expect_err(spec);
        assert!(errs.iter().any(|e| e.message == want), "{spec}: {errs:?}");
    }
}

/// A FORMAT statement or constant format that is not a format specification is an error
/// (F2018 13.2.1).
#[test]
fn an_invalid_constant_format_is_diagnosed() {
    assert_rejected(&[
        (
            "format_statement",
            "program p\n  write(*, 10) 1\n10 format(I)\nend program\n",
        ),
        (
            "unlabeled_format_statement",
            "program p\n  format(F8)\nend program\n",
        ),
        (
            "constant_format",
            "program p\n  write(*, '(F8)') 1.0\nend program\n",
        ),
        (
            "print_format",
            "program p\n  print '(I3,', 1\nend program\n",
        ),
    ]);
}
