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

/// Each I/O statement takes the specifiers of its syntax rule (F2018 12.5.6, 12.5.7,
/// 12.6.2, 12.8, 12.9, 12.10) once, with only the unit, and the format of a data transfer,
/// written without a keyword. A specifier badc does not implement is rejected by name.
#[test]
fn io_specifiers_are_checked_against_each_statement() {
    let either_unit = "an OPEN statement takes either a unit or NEWUNIT=";
    let no_advance = "ADVANCE= requires an explicit format and an external unit";
    let input_yes = "ADVANCE= on input is supported only as the constant 'YES'";
    let inquire_one = "an INQUIRE statement takes either a unit or FILE=";
    for (stmt, want) in [
        (
            "write(*, *, iostat=i, iostat=j) 1",
            "IOSTAT= appears more than once",
        ),
        (
            "close(10, file='f')",
            "FILE= is not a specifier of the CLOSE statement",
        ),
        (
            "rewind(10, status='keep')",
            "STATUS= is not a specifier of the REWIND",
        ),
        (
            "open(10, file='f', encoding='UTF-8')",
            "ENCODING= is not supported",
        ),
        (
            "open(10, file='f', asynchronous='no')",
            "ASYNCHRONOUS= is not supported",
        ),
        ("write(10, *, pos=1) 1", "POS= is not supported"),
        ("inquire(10, name=c)", "NAME= is not supported"),
        ("read(10, '(A)', advance='no') c", input_yes),
        ("read(10, '(A)', advance=c) c", input_yes),
        (
            "read(10, '(A)', advance='no', eor=9) c",
            "EOR= is not supported",
        ),
        (
            "read(10, '(A)', advance='no', size=i) c",
            "SIZE= is not supported",
        ),
        (
            "write(*, *, end=9) 1",
            "END= cannot appear in a WRITE statement",
        ),
        (
            "write(*, '(A)', eor=9) 'x'",
            "EOR= cannot appear in a WRITE statement",
        ),
        ("write(*, *, advance='no') 1", no_advance),
        ("write(c, '(A)', advance='no') 'x'", no_advance),
        (
            "write(*, '(A)', advance=c) 'x'",
            "ADVANCE= with a value known only at run time",
        ),
        (
            "write(*, '(A)', advance='maybe') 'x'",
            "'maybe' is not a value of ADVANCE=",
        ),
        ("open(file='f')", either_unit),
        ("open(10, newunit=i, file='f')", either_unit),
        (
            "close(status='delete')",
            "a CLOSE statement requires a unit",
        ),
        ("read(fmt='(A)') c", "a READ statement requires a unit"),
        ("inquire(exist=l)", inquire_one),
        ("inquire(10, file='f', exist=l)", inquire_one),
        (
            "close(iostat=i, 10)",
            "only the unit, first in the list, can appear",
        ),
        (
            "open(10, file='f', iomsg=i)",
            "IOMSG must be a scalar CHARACTER variable",
        ),
        (
            "open(10, file='f', err=i)",
            "ERR= must be a statement label",
        ),
        ("open(10, file=*)", "FILE= cannot be '*'"),
        (
            "write(*, nml=g) i",
            "a namelist transfer takes neither a format nor an item list",
        ),
    ] {
        let src = alloc::format!(
            "program p\n  integer :: i, j\n  logical :: l\n  character(8) :: c\n  \
             namelist /g/ i\n  {stmt}\n9 continue\nend program\n"
        );
        let errs = analyze(&src).expect_err(stmt);
        assert!(
            errs.iter().any(|e| e.message.contains(want)),
            "{stmt}: {errs:?}"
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

/// List-directed and namelist input read a value with a decimal point and round it to
/// nearest: DECIMAL= and ROUND= naming another mode, or known only at run time, are
/// rejected there by name, and formatted input takes them.
#[test]
fn list_input_takes_only_the_point_and_nearest_modes() {
    let not_on_list = "on list-directed or namelist input is not supported";
    for (stmt, want) in [
        (
            "read(c, *, decimal='comma') i",
            Some(alloc::format!("DECIMAL='COMMA' {not_on_list}")),
        ),
        (
            "read(c, nml=g, round='up')",
            Some(alloc::format!("ROUND='UP' {not_on_list}")),
        ),
        (
            "read(c, *, round=c) i",
            Some(
                "ROUND= on list-directed or namelist input is supported only as a constant".into(),
            ),
        ),
        (
            "read(c, *, decimal='point', round='processor_defined') i",
            None,
        ),
        ("read(c, '(I3)', decimal='comma', round='up') i", None),
    ] {
        let src = alloc::format!(
            "program p\n  integer :: i\n  character(8) :: c\n  namelist /g/ i\n  {stmt}\nend program\n"
        );
        match want {
            Some(want) => {
                let errs = analyze(&src).expect_err(stmt);
                assert!(
                    errs.iter().any(|e| e.message.contains(&want)),
                    "{stmt}: {errs:?}"
                );
            }
            None => {
                analyze(&src).unwrap_or_else(|e| panic!("{stmt}: {e:?}"));
            }
        }
    }
}

/// An internal file is a character variable (F2018 R1203): a constant, a named constant, or
/// an expression is not one, for input as for output.
#[test]
fn an_internal_file_is_a_character_variable() {
    for file in ["'12'", "k", "(c)", "c // 'x'", "'12'(1:2)"] {
        for stmt in ["read({f}, '(I2)') n", "write({f}, '(I2)') n"] {
            let stmt = stmt.replace("{f}", file);
            let src = alloc::format!(
                "program p\n  character(2), parameter :: k = '12'\n  character(2) :: c\n  \
                 integer :: n\n  {stmt}\nend program\n"
            );
            let errs = analyze(&src).expect_err(&stmt);
            assert!(
                errs.iter().any(|e| e
                    .message
                    .contains("internal file must be a CHARACTER variable")),
                "{stmt}: {errs:?}"
            );
        }
    }
    let src = "program p\n  character(2) :: c\n  integer :: n\n  c = '12'\n  \
               read(c, '(I2)') n\n  write(c(1:2), '(I2)') n\nend program\n";
    analyze(src).unwrap_or_else(|e| panic!("{e:?}"));
}

/// A label a statement refers to names a statement of the same scoping unit: a branch
/// target for a branch, END=, ERR=, and an alternate return (F2018 C1169, C1170, C1214,
/// C1536), a FORMAT statement for a format (C1230), and either in ASSIGN.
#[test]
fn a_referenced_label_names_a_statement_of_its_kind() {
    for (stmt, want) in [
        ("goto 77", "label 77 is not defined"),
        ("if (n) 7, 77, 7", "label 77 is not defined"),
        ("goto (7, 77) n", "label 77 is not defined"),
        ("assign 77 to n", "label 77 is not defined"),
        ("read(*, *, end=77) n", "label 77 is not defined"),
        ("open(10, file='f', err=77)", "label 77 is not defined"),
        ("call s(*77)", "label 77 is not defined"),
        (
            "goto 8",
            "label 8 is a FORMAT statement, not a branch target",
        ),
        ("write(*, 77) n", "FORMAT label 77 is not defined"),
        ("print 7", "label 7 is not a FORMAT statement"),
    ] {
        let src = alloc::format!(
            "program p\n  integer :: n\n  n = 1\n  {stmt}\n7 continue\n8 format(I3)\nend program\n"
        );
        let errs = analyze(&src).expect_err(stmt);
        assert!(errs.iter().any(|e| e.message == want), "{stmt}: {errs:?}");
    }
    let src = "program p\n  integer :: n, k\n  n = 1\n  if (n > 0) goto 9\n  \
               do 5 k = 1, 2\n    if (k == 2) goto 5\n5 end do\n  block\n    goto 6\n6   n = 2\n  end block\n  \
               goto (9, 9) n\n  assign 8 to k\n  write(*, 8, err=9) n\n\
               8 format(I3)\n9 end program\n";
    analyze(src).unwrap_or_else(|e| panic!("{e:?}"));
}

/// FILE= appears in an OPEN with STATUS='NEW' or 'REPLACE', and with NEWUNIT= unless
/// STATUS='SCRATCH', and not with STATUS='SCRATCH' (F2018 12.5.6.10 p2, 12.5.6.12 p1).
#[test]
fn open_takes_file_as_its_status_requires() {
    let newunit = "NEWUNIT= requires FILE= or STATUS='SCRATCH'";
    for (stmt, want) in [
        (
            "open(10, file='f', status='scratch')",
            Some("FILE= cannot appear with STATUS='SCRATCH'"),
        ),
        (
            "open(10, status='new')",
            Some("STATUS='NEW' requires FILE="),
        ),
        (
            "open(10, status='Replace')",
            Some("STATUS='REPLACE' requires FILE="),
        ),
        ("open(newunit=n)", Some(newunit)),
        ("open(newunit=n, status='old')", Some(newunit)),
        ("open(newunit=n, status='scratch')", None),
        ("open(newunit=n, status=c)", None),
        ("open(10)", None),
        ("open(10, status='old')", None),
    ] {
        let src = alloc::format!(
            "program p\n  integer :: n\n  character(8) :: c\n  c = 'scratch'\n  {stmt}\nend program\n"
        );
        match want {
            Some(want) => {
                let errs = analyze(&src).expect_err(stmt);
                assert!(errs.iter().any(|e| e.message == want), "{stmt}: {errs:?}");
            }
            None => {
                analyze(&src).unwrap_or_else(|e| panic!("{stmt}: {e:?}"));
            }
        }
    }
}

/// A data edit descriptor's width is not zero on input (F2018 13.7.2.1 p1): a READ with
/// such a constant format, or naming such a FORMAT statement, is rejected; output takes it.
#[test]
fn an_input_format_takes_no_zero_width() {
    let want = "invalid format: a data edit descriptor has a zero width on input";
    for stmt in [
        "read(*, '(I0)') n",
        "read(*, 10) n",
        "read(*, '(2X,F0.2)') x",
        "read(*, '(G0)') x",
    ] {
        let src = format!(
            "program p\n  integer :: n\n  real :: x\n  {stmt}\n  write(*, '(I0)') n\n  \
             write(*, 10) n\n10 format(I3,I0)\nend program\n"
        );
        let errs = analyze(&src).expect_err(stmt);
        assert!(errs.iter().any(|e| e.message == want), "{stmt}: {errs:?}");
    }
    let src = "program p\n  integer :: n\n  read(*, '(I3)') n\n  write(*, 10) n\n\
               10 format(I0)\nend program\n";
    analyze(src).unwrap_or_else(|e| panic!("{e:?}"));
}
