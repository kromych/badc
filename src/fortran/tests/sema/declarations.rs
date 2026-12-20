//! Declarations: type declarations, attributes, PARAMETER, DATA, and statement functions.

use super::*;

#[test]
fn undeclared_variable_and_variable_in_parameter_initializer_rejected() {
    assert_rejected(&[
        (
            "undeclared_variable_under_implicit_none",
            "program p\n  implicit none\n  x = 1\nend program p\n",
        ),
        (
            "parameter_initializer_references_variable",
            "program p\n  implicit none\n  integer :: n = 3\n  integer, parameter :: k = n + 1\nend program p\n",
        ),
    ]);
}

#[test]
fn oversized_character_parameters_and_structure_constructors_rejected() {
    // Constants past the size limits fail analysis without exhausting memory.
    assert_rejected(&[
        (
            "character_parameter_array_over_size_limit",
            "program p\n  character(len=1048576), parameter :: big(1000) = 'x'\nend program p\n",
        ),
        (
            "f77_parameter_character_array_over_size_limit",
            "program p\n  character(len=1048576) :: big(1000)\n  parameter (big = 'x')\nend program p\n",
        ),
        (
            "module_character_parameter_array_over_size_limit",
            "module m\n  character(len=1048576), parameter :: big(1000) = 'x'\nend module m\n",
        ),
        (
            "data_into_character_of_overflowing_length",
            "program p\n  character(len=9223372036854775807_8) :: s\n  data s / 'a' /\nend program p\n",
        ),
        (
            "concatenation_parameter_over_size_limit",
            concat!(
                "program p\n",
                "  character(len=524288), parameter :: s = repeat('a', 524288)\n",
                "  character(len=1), parameter :: a(65536) = 'b'\n",
                "  character(len=524289), parameter :: c(65536) = a // s\n",
                "end program p\n",
            ),
        ),
        (
            "structure_parameter_over_size_limit",
            concat!(
                "program p\n",
                "  type :: big\n",
                "    character(len=1048576) :: s(100)\n",
                "  end type big\n",
                "  type(big), parameter :: b = big('x')\n",
                "end program p\n",
            ),
        ),
        (
            "module_f77_parameter_character_array_over_size_limit",
            concat!(
                "module m\n",
                "  character(len=1048576) :: big(1000)\n",
                "  parameter (big = 'x')\n",
                "end module m\n",
            ),
        ),
        (
            "block_character_parameter_array_over_size_limit",
            concat!(
                "program p\n",
                "  block\n",
                "    character(len=1048576), parameter :: big(1000) = 'x'\n",
                "  end block\n",
                "end program p\n",
            ),
        ),
        (
            "block_f77_parameter_character_array_over_size_limit",
            concat!(
                "program p\n",
                "  block\n",
                "    character(len=1048576) :: big(1000)\n",
                "    parameter (big = 'x')\n",
                "  end block\n",
                "end program p\n",
            ),
        ),
        (
            "structure_constructor_of_oversized_type",
            concat!(
                "program p\n",
                "  type :: big\n",
                "    integer :: a(100000000)\n",
                "  end type big\n",
                "  type(big) :: b\n",
                "  b = big(1)\n",
                "end program p\n",
            ),
        ),
    ]);
}

#[test]
fn oversized_dimensions_and_constant_expressions_rejected() {
    // Each case parses; analysis rejects it.
    let cases: &[(&str, &str)] = &[
        (
            "array_size_overflows",
            "program p\ninteger :: big(10000000, 10000000, 10000000)\nstop 0\nend\n",
        ),
        (
            "merge_parameter_over_size_limit",
            concat!(
                "program p\n",
                "  logical, parameter :: m(200) = .true.\n",
                "  character(len=200000), parameter :: a(200) = merge(repeat('x', 200000), repeat('y', 200000), m)\n",
                "end program p\n",
            ),
        ),
        (
            "implied_do_structure_parameter_over_size_limit",
            concat!(
                "program p\n",
                "  type :: big_t\n",
                "    character(len=200000) :: s\n",
                "  end type big_t\n",
                "  integer :: i\n",
                "  parameter (pbig = [(big_t('a'), i = 1, 200)])\n",
                "end program p\n",
            ),
        ),
    ];
    for (label, src) in cases {
        assert!(
            parse(src, SourceForm::Free).is_ok(),
            "{label}: parse failed"
        );
    }
    assert_rejected(cases);
}

#[test]
fn recursive_statement_function_rejected() {
    let rec_sf = r#"
      PROGRAM RECSF
      F(X) = F(X) + 1.0
      Y = F(1.0)
      END
"#;
    let fixed = CompileOptions::default().with_form(SourceForm::Fixed { line_length: 72 });
    assert!(
        analyze_source_with_options(rec_sf, &fixed).is_err(),
        "statement_function_referencing_itself: accepted"
    );
}

#[test]
fn overflowing_derived_type_layout_does_not_panic() {
    let huge_dt = r#"
program huge_layout
  type :: giant
    integer(8) :: a(2000000000, 2000000000)
  end type giant
  type(giant) :: g
end program huge_layout
"#;
    let _ = analyze(huge_dt);
}

#[test]
fn statement_function_name_and_dummy_conflicts_rejected() {
    let cases: &[(&str, &str)] = &[
        (
            "statement_function_name_assigned_as_variable",
            r#"
program p
  implicit none
  integer :: sf, x
  sf(x) = x + 1
  sf = 5
end program
"#,
        ),
        (
            "statement_function_name_referenced_as_variable",
            r#"
program p
  implicit none
  integer :: sf, x, y
  sf(x) = x + 1
  y = sf + 1
end program
"#,
        ),
        (
            "statement_function_named_like_its_subroutine",
            r#"
subroutine s(x)
  integer :: x
  s(x) = x + 1
end subroutine
"#,
        ),
        (
            "statement_function_named_like_saved_variable",
            r#"
program p
  integer, save :: sf
  integer :: x
  sf(x) = x + 1
end program
"#,
        ),
        (
            "statement_function_defined_twice",
            r#"
program p
  integer :: sf, x, y
  sf(x) = x + 1
  sf(y) = y + 2
end program
"#,
        ),
        (
            "statement_function_with_repeated_dummy",
            r#"
program p
  integer :: sf, x
  sf(x, x) = x + 1
end program
"#,
        ),
        (
            "untyped_statement_function_under_implicit_none",
            r#"
program p
  implicit none
  integer :: x
  sf(x) = x + 1
  print *, sf(2)
end program
"#,
        ),
        (
            "untyped_statement_function_dummy_under_implicit_none",
            r#"
program p
  implicit none
  integer :: sf
  sf(x) = x + 1
  print *, sf(2)
end program
"#,
        ),
        (
            "statement_function_over_host_variable_assigned_as_variable",
            r#"
program p
  implicit none
  integer :: f
  f = 10
  call sub()
contains
  subroutine sub()
    integer :: f, x
    f(x) = x + 1
    f = 99
  end subroutine
end program
"#,
        ),
        (
            "statement_function_over_host_array_defined_twice",
            r#"
program p
  implicit none
  integer :: f(10)
  f = 0
  call sub()
contains
  subroutine sub()
    integer :: f, x
    f(x) = x + 1
    f(x) = x + 2
    print *, f(1)
  end subroutine
end program
"#,
        ),
    ];
    for (label, src) in cases {
        let res = analyze(src);
        assert!(
            matches!(&res, Err(errs) if errs.iter().any(|e| e.phase == Phase::Sema)),
            "{label}: {res:?}"
        );
    }
}

#[test]
fn local_entities_named_like_their_program_unit_rejected() {
    let cases: &[(&str, &str)] = &[
        (
            "subroutine_dummy_named_like_subroutine",
            r#"
subroutine s(s)
  integer :: s
end subroutine
"#,
        ),
        (
            "subroutine_variable_named_like_subroutine",
            r#"
subroutine s()
  integer :: s
  s = 1
end subroutine
"#,
        ),
        (
            "variable_named_like_function_with_result_clause",
            r#"
function f() result(r)
  integer :: f, r
  r = 1
end function
"#,
        ),
        (
            "variable_named_like_main_program",
            r#"
program p
  integer :: p
  p = 1
end program
"#,
        ),
        (
            "derived_type_named_like_main_program",
            r#"
program p
  type :: p
    integer :: a
  end type
end program
"#,
        ),
        (
            "external_named_like_main_program",
            r#"
program p
  external :: p
end program
"#,
        ),
        (
            "save_of_main_program_name",
            r#"
program p
  save :: p
end program
"#,
        ),
        (
            "equivalence_of_subroutine_name",
            r#"
subroutine s()
  integer :: a
  equivalence (s, a)
end subroutine
"#,
        ),
        (
            "interface_body_named_like_main_program_then_called",
            r#"
program p
  interface
    subroutine p()
    end subroutine
  end interface
  call p()
end program p
"#,
        ),
        (
            "derived_type_named_like_main_program_then_called",
            r#"
program p
  type :: p
    integer :: x
  end type
  call p()
end program p
"#,
        ),
        (
            "procedure_declaration_named_like_main_program_then_called",
            r#"
program p
  procedure() :: p
  call p()
end program p
"#,
        ),
        (
            "derived_type_named_like_dummy",
            r#"
subroutine s(x)
  type :: x
    integer :: a
  end type
end subroutine
"#,
        ),
        (
            "derived_type_named_like_result_variable",
            r#"
function f(x) result(r)
  integer, intent(in) :: x
  type :: r
    integer :: a
  end type
end function
"#,
        ),
        (
            "derived_type_named_like_function_result",
            r#"
function f(x)
  integer, intent(in) :: x
  type :: f
    integer :: a
  end type
end function
"#,
        ),
    ];
    for (label, src) in cases {
        let res = analyze(src);
        assert!(
            matches!(&res, Err(errs) if errs.iter().any(|e| e.phase == Phase::Sema)),
            "{label}: {res:?}"
        );
    }
}

#[test]
fn interface_body_entities_named_like_their_subprogram_rejected() {
    let cases: &[(&str, &str)] = &[
        (
            "dummy_named_like_subroutine",
            r#"
module m
  interface
    subroutine s(s)
      integer :: s
    end subroutine
  end interface
end module
"#,
        ),
        (
            "type_declaration_of_subroutine_name",
            r#"
program p
  interface
    subroutine s(x)
      integer :: x
      integer :: s
    end subroutine
  end interface
end program
"#,
        ),
        (
            "derived_type_named_like_dummy",
            r#"
program p
  interface
    subroutine s(x)
      type :: x
        integer :: a
      end type
    end subroutine
  end interface
end program
"#,
        ),
        (
            "derived_type_named_like_subroutine",
            r#"
program p
  interface
    subroutine s(x)
      integer :: x
      type :: s
        integer :: a
      end type
    end subroutine
  end interface
end program
"#,
        ),
        (
            "parameter_named_like_subroutine",
            r#"
program p
  interface
    subroutine s(x)
      integer :: x
      parameter (s = 1)
    end subroutine
  end interface
end program
"#,
        ),
        (
            "external_of_subroutine_name",
            r#"
program p
  interface
    subroutine s(x)
      integer :: x
      external :: s
    end subroutine
  end interface
end program
"#,
        ),
        (
            "intrinsic_of_subroutine_name",
            r#"
program p
  interface
    subroutine s(x)
      integer :: x
      intrinsic :: s
    end subroutine
  end interface
end program
"#,
        ),
        (
            "procedure_declaration_of_subroutine_name",
            r#"
program p
  interface
    subroutine s(x)
      integer :: x
      procedure() :: s
    end subroutine
  end interface
end program
"#,
        ),
        (
            "type_declaration_of_function_name_with_result_clause",
            r#"
program p
  interface
    function f(x) result(r)
      integer, intent(in) :: x
      integer :: r
      integer :: f
    end function
  end interface
end program
"#,
        ),
        (
            "result_declared_as_nonpointer_procedure",
            r#"
program p
  interface
    function f(x) result(r)
      integer, intent(in) :: x
      procedure() :: r
    end function
  end interface
end program
"#,
        ),
        (
            "nested_interface_body_named_like_pointer_result",
            r#"
program p
  implicit none
  interface
    function f(x) result(r)
      integer, intent(in) :: x
      integer, pointer :: r
      interface
        subroutine r()
        end subroutine
      end interface
    end function
  end interface
end program
"#,
        ),
        (
            "nested_interface_body_named_like_pointer_function",
            r#"
program p
  implicit none
  interface
    function f(x)
      integer, intent(in) :: x
      integer, pointer :: f
      interface
        subroutine f()
        end subroutine
      end interface
    end function
  end interface
end program
"#,
        ),
    ];
    for (label, src) in cases {
        let res = analyze(src);
        assert!(
            matches!(&res, Err(errs) if errs.iter().any(|e| e.phase == Phase::Sema)),
            "{label}: {res:?}"
        );
    }
}

#[test]
fn conflicting_attributes_and_redeclarations_in_interface_bodies_rejected() {
    let cases: &[(&str, &str)] = &[
        (
            "external_with_target_attribute",
            r#"
module m
  interface
    subroutine s()
      real, external, target :: f
    end subroutine
  end interface
end module
"#,
        ),
        (
            "save_of_intrinsic_procedure",
            r#"
module m
  interface
    subroutine s()
      intrinsic :: sin
      save :: sin
    end subroutine
  end interface
end module
"#,
        ),
        (
            "target_on_nonpointer_procedure",
            r#"
module m
  interface
    subroutine s()
      procedure(real), target :: f
    end subroutine
  end interface
end module
"#,
        ),
        (
            "procedure_declaration_named_like_its_abstract_interface",
            "module m\n  interface\n    subroutine foo(x)\n      abstract interface\n        subroutine bar(a)\n          integer :: a\n        end subroutine\n      end interface\n      procedure(bar) :: bar\n      integer :: x\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "allocatable_statement_on_procedure",
            "module m\n  interface\n    subroutine foo(x)\n      procedure() :: p\n      allocatable :: p\n      integer :: x\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "dimension_statement_on_procedure",
            "module m\n  interface\n    subroutine foo(x)\n      procedure() :: p\n      dimension :: p(3)\n      integer :: x\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "procedure_declaration_named_like_derived_type",
            "module m\n  interface\n    subroutine foo(x)\n      type :: bar\n        integer :: v\n      end type\n      procedure() :: bar\n      integer :: x\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "abstract_interface_named_like_parameter",
            "module m\n  interface\n    subroutine foo(x)\n      parameter(bar=1)\n      abstract interface\n        subroutine bar(a)\n          integer :: a\n        end subroutine\n      end interface\n      integer :: x\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "external_then_typed_parameter_of_same_name",
            "module m\n  interface\n    subroutine bad(x)\n      integer :: x\n      external :: k1\n      integer, parameter :: k1 = 1\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "intrinsic_then_parameter_statement_of_same_name",
            "module m\n  interface\n    subroutine bad(x)\n      integer :: x\n      intrinsic :: k2\n      parameter (k2 = 2)\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "external_of_derived_type_name",
            "module m\n  interface\n    subroutine bad(x)\n      integer :: x\n      type :: t1\n        integer :: v\n      end type\n      external :: t1\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "type_declaration_of_derived_type_name",
            "module m\n  interface\n    subroutine bad(x)\n      integer :: x\n      type :: t2\n        integer :: v\n      end type\n      integer :: t2\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "parameter_statement_of_derived_type_name",
            "module m\n  interface\n    subroutine bad(x)\n      integer :: x\n      type :: t3\n        integer :: v\n      end type\n      parameter (t3 = 3)\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "dimension_statement_on_derived_type_name",
            "module m\n  interface\n    subroutine s(a)\n      type :: t\n        integer :: v\n      end type\n      dimension :: t(5)\n      integer :: a\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "dimension_statement_on_subroutine_name",
            "module m\n  interface\n    subroutine s(a)\n      dimension :: s(5)\n      integer :: a\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "variable_typed_twice",
            "module m\n  interface\n    subroutine s(x)\n      integer :: x\n      real :: x\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "parameter_statement_repeated",
            "module m\n  interface\n    subroutine s(x)\n      integer :: x\n      parameter (k = 1)\n      parameter (k = 2)\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "typed_parameter_declared_twice",
            "module m\n  interface\n    subroutine s(x)\n      integer :: x\n      integer, parameter :: k = 1\n      real, parameter :: k = 2.0\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "variable_named_like_imported_derived_type",
            "program p\n  type :: t\n    integer :: x\n  end type\n  interface\n    subroutine ext(a)\n      import :: t\n      integer :: t\n      type(t) :: a\n    end subroutine\n  end interface\nend program\n",
        ),
    ];
    for (label, src) in cases {
        let res = analyze(src);
        assert!(
            matches!(&res, Err(errs) if errs.iter().any(|e| e.phase == Phase::Sema)),
            "{label}: {res:?}"
        );
    }
}

#[test]
fn data_and_procedure_pointer_conflicts_in_block_rejected() {
    let cases: &[(&str, &str)] = &[
        (
            "data_statement_on_derived_type_name",
            r#"
program p
  block
    type :: t
      integer :: x
    end type
    integer :: a
    a = 1
    data t /1/
  end block
end program
"#,
        ),
        (
            "data_statement_on_generic_name",
            r#"
program p
  block
    interface g
      subroutine s(x)
        integer :: x
      end subroutine
    end interface
    data g /1/
  end block
end program
"#,
        ),
        (
            "procedure_pointer_of_external_name",
            r#"
program p
  implicit none
  block
    external :: f
    procedure(), pointer :: f
  end block
end program
"#,
        ),
        (
            "procedure_pointer_of_intrinsic_name",
            r#"
program p
  implicit none
  block
    intrinsic :: sin
    procedure(), pointer :: sin
  end block
end program
"#,
        ),
        (
            "procedure_pointer_of_parameter_name",
            r#"
program p
  block
    parameter (f = 1)
    procedure(), pointer :: f
  end block
end program
"#,
        ),
    ];
    for (label, src) in cases {
        let res = analyze(src);
        assert!(
            matches!(&res, Err(errs) if errs.iter().any(|e| e.phase == Phase::Sema)),
            "{label}: {res:?}"
        );
    }
}

#[test]
fn parameter_statement_without_usable_implicit_type_rejected() {
    let cases: &[(&str, &str)] = &[
        (
            "implicit_none_in_program",
            r#"
program p
  implicit none
  parameter (n = 42)
  print *, n
end program
"#,
        ),
        (
            "implicit_none_in_module",
            r#"
module m
  implicit none
  parameter (n = 42)
end module
"#,
        ),
        (
            "implicit_none_in_host_of_block",
            r#"
program p
  implicit none
  block
    parameter (n = 42)
    print *, n
  end block
end program
"#,
        ),
        (
            "implicit_none_in_interface_body",
            r#"
program p
  interface
    subroutine s(x)
      implicit none
      parameter (n = 42)
      integer :: x(n)
    end subroutine
  end interface
end program
"#,
        ),
        (
            "character_value_for_implicitly_integer_name",
            r#"
program p
  parameter (n = 'abc')
  print *, n
end program
"#,
        ),
        (
            "logical_value_for_implicitly_real_name",
            r#"
program p
  parameter (x = .true.)
  print *, x
end program
"#,
        ),
        (
            "array_value_for_scalar_name",
            r#"
program p
  parameter (a = [1, 2, 3])
  print *, a
end program
"#,
        ),
    ];
    for (label, src) in cases {
        let res = analyze(src);
        assert!(
            matches!(&res, Err(errs) if errs.iter().any(|e| e.phase == Phase::Sema)),
            "{label}: {res:?}"
        );
    }
}

#[test]
fn bind_c_variable_declarations_rejected() {
    assert_rejected(&[
        (
            "bind_c_label_not_c_identifier",
            "program p\n  integer, bind(c, name='bad label!') :: x\nend program\n",
        ),
        (
            "bind_c_variable_in_block",
            "program p\n  block\n    integer, bind(c) :: x\n  end block\nend program\n",
        ),
        (
            "bind_c_name_on_two_variables",
            "module m\n  use iso_c_binding\n  integer(c_int), bind(c, name='dup') :: a, b\nend module\n",
        ),
        (
            "bind_c_on_named_constant",
            r#"
module m
  integer, parameter, bind(c, name="k") :: k = 1
end module
"#,
        ),
    ]);
}

#[test]
fn dummy_argument_attributes_rejected_on_non_dummies() {
    assert_rejected(&[
        (
            "intent_on_block_local",
            "program p\n  block\n    integer, intent(in) :: a\n  end block\nend program\n",
        ),
        (
            "optional_on_block_local",
            "program p\n  block\n    integer, optional :: b\n  end block\nend program\n",
        ),
        (
            "value_on_block_local",
            "program p\n  block\n    integer, value :: c\n  end block\nend program\n",
        ),
        (
            "intent_on_module_variable",
            "module m\n  integer, intent(in) :: x\nend module\n",
        ),
        (
            "optional_on_module_variable",
            "module m\n  integer :: y\n  optional :: y\nend module\n",
        ),
        (
            "value_on_module_variable",
            "module m\n  integer, value :: z\nend module\n",
        ),
        (
            "intent_on_program_variable",
            "program p\n  integer, intent(in) :: x\nend program\n",
        ),
        (
            "optional_on_function_result",
            "function f() result(r)\n  integer, optional :: r\n  r = 1\nend function\n",
        ),
    ]);
}

#[test]
fn external_attribute_conflicts_rejected() {
    assert_rejected(&[
        (
            "external_with_dimension",
            "module m\n  integer, external, dimension(3) :: f\nend module\n",
        ),
        (
            "external_with_allocatable",
            "module m\n  integer, external, allocatable :: f\nend module\n",
        ),
        (
            "external_with_pointer_in_module",
            "module m\n  integer, external, pointer :: f\nend module\n",
        ),
        (
            "dimension_then_external",
            "module m\n  integer, dimension(4) :: f\n  external :: f\nend module\n",
        ),
        (
            "external_then_pointer_on_dummy",
            "subroutine s(f)\n  external :: f\n  pointer :: f\nend subroutine\n",
        ),
        (
            "external_then_pointer_on_result",
            "function g() result(r)\n  external :: r\n  pointer :: r\nend function\n",
        ),
        (
            "iface_body_ext_ptr",
            r#"
module m
  interface
    subroutine s()
      real, external, pointer :: h
    end subroutine
  end interface
end module
"#,
        ),
        (
            "iface_body_ext_dim",
            r#"
module m
  interface
    subroutine s()
      real, external, dimension(3) :: g
    end subroutine
  end interface
end module
"#,
        ),
    ]);
}

#[test]
fn conflicting_declarations_of_one_name_rejected() {
    assert_rejected(&[
        (
            "block_proc_ptr_then_ext",
            r#"
program p
  abstract interface
    subroutine s()
    end subroutine
  end interface
  block
    procedure(s), pointer :: fp
    external :: fp
  end block
end program
"#,
        ),
        (
            "block_ext_then_proc_ptr",
            r#"
program p
  abstract interface
    subroutine s()
    end subroutine
  end interface
  block
    external :: fp
    procedure(s), pointer :: fp
  end block
end program
"#,
        ),
        (
            "block_param_then_ext",
            r#"
program p
  block
    integer, parameter :: x = 1
    external :: x
  end block
end program
"#,
        ),
        (
            "block_param_then_intr",
            r#"
program p
  block
    integer, parameter :: x = 1
    intrinsic :: x
  end block
end program
"#,
        ),
        (
            "mod_ptr_target_inline",
            r#"
module m
  integer, pointer, target :: p
end module
"#,
        ),
        (
            "mod_ptr_target_standalone",
            r#"
module m
  pointer :: p
  target :: p
end module
"#,
        ),
        (
            "mod_proc_ptr_target",
            r#"
module m
  abstract interface
    subroutine s()
    end subroutine
  end interface
  procedure(s), pointer, target :: fp
end module
"#,
        ),
        (
            "proc_ptr_target",
            r#"
program p
  integer, pointer :: x
  target :: x
end program
"#,
        ),
        (
            "block_ptr_target",
            r#"
program p
  block
    integer, pointer, target :: x
  end block
end program
"#,
        ),
        (
            "iface_ptr_target",
            r#"
module m
  interface
    subroutine s(x)
      integer, pointer, target :: x
    end subroutine
  end interface
end module
"#,
        ),
        (
            "save_on_dummy",
            r#"
subroutine s(x)
  integer, save :: x
  x = 1
end subroutine
"#,
        ),
        (
            "save_on_result",
            r#"
function f() result(r)
  integer :: r
  save :: r
  r = 1
end function
"#,
        ),
        (
            "iface_save_on_dummy",
            r#"
module m
  interface
    subroutine s(x)
      integer, save :: x
    end subroutine
  end interface
end module
"#,
        ),
    ]);
    // These parse and fail in semantic analysis.
    for (label, src) in [
        (
            "prog_ext_intr",
            "program p\n  external :: f\n  intrinsic :: f\nend program\n",
        ),
        (
            "prog_inline_ext_intr",
            "program p\n  integer, external, intrinsic :: f\nend program\n",
        ),
        (
            "mod_ext_intr",
            "module m\n  external :: f\n  intrinsic :: f\nend module\n",
        ),
        (
            "blk_ext_intr",
            "program p\n  block\n    external :: f\n    intrinsic :: f\n  end block\nend program\n",
        ),
        (
            "prog_intr_proc_ptr",
            "program p\n  intrinsic :: sin\n  procedure(real), pointer :: sin\nend program\n",
        ),
        (
            "prog_proc_ptr_intr",
            "program p\n  procedure(real), pointer :: sin\n  intrinsic :: sin\nend program\n",
        ),
        (
            "prog_intr_dim",
            "program p\n  intrinsic :: sin\n  dimension :: sin(5)\nend program\n",
        ),
        (
            "prog_ext_init",
            "program p\n  integer, external :: f = 1\nend program\n",
        ),
        (
            "prog_intr_param",
            "program p\n  integer, parameter, intrinsic :: sin = 1\nend program\n",
        ),
        (
            "prog_var_nonptr_proc",
            "program p\n  integer :: f = 1\n  procedure(real) :: f\nend program\n",
        ),
        (
            "prog_dup_nonptr_proc",
            "program p\n  procedure(real) :: f\n  procedure(real) :: f\nend program\n",
        ),
        (
            "prog_var_iface",
            "program p\n  integer :: f = 1\n  interface\n    subroutine f()\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "mod_intr_dim",
            "module m\n  intrinsic :: sin\n  dimension :: sin(5)\nend module\n",
        ),
        (
            "mod_intr_param",
            "module m\n  intrinsic :: sin\n  parameter (sin = 1)\nend module\n",
        ),
        (
            "mod_var_nonptr_proc",
            "module m\n  integer :: f = 1\n  procedure(real) :: f\nend module\n",
        ),
        (
            "mod_dup_ext_typedecl",
            "module m\n  integer, external :: f\n  real, external :: f\nend module\n",
        ),
        (
            "mod_type_ext",
            "module m\n  type :: f\n    integer :: x\n  end type\n  real, external :: f\nend module\n",
        ),
        (
            "mod_var_iface",
            "module m\n  integer :: f = 1\n  interface\n    subroutine f()\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "blk_dup_ext_typedecl",
            "program p\n  block\n    integer, external :: f\n    real, external :: f\n  end block\nend program\n",
        ),
        (
            "blk_var_nonptr_proc",
            "program p\n  block\n    integer :: f = 1\n    procedure(real) :: f\n  end block\nend program\n",
        ),
        (
            "blk_intr_dim",
            "program p\n  block\n    intrinsic :: sin\n    dimension :: sin(5)\n  end block\nend program\n",
        ),
        (
            "blk_type_ext",
            "program p\n  block\n    type :: t\n      integer :: x\n    end type\n    external :: t\n  end block\nend program\n",
        ),
        (
            "mod_type_dim",
            "module m\n  type :: t\n    integer :: x\n  end type\n  dimension :: t(3)\nend module\n",
        ),
        (
            "prog_type_dim",
            "program p\n  type :: t\n    integer :: x\n  end type\n  dimension :: t(3)\nend program\n",
        ),
        (
            "blk_type_dim",
            "program p\n  block\n    type :: t\n      integer :: x\n    end type\n    dimension :: t(3)\n  end block\nend program\n",
        ),
        (
            "mod_alloc_f77_param",
            "module m\n  allocatable :: p(:)\n  parameter (p = 1)\nend module\n",
        ),
        (
            "prog_param_save",
            "program p\n  integer, parameter, save :: k = 1\nend program\n",
        ),
        (
            "blk_param_target",
            "program p\n  block\n    integer, parameter, target :: k = 1\n  end block\nend program\n",
        ),
        (
            "mod_ext_save",
            "module m\n  external :: f\n  save :: f\nend module\n",
        ),
        (
            "mod_ext_common",
            "module m\n  external :: f\n  common /c/ f\nend module\n",
        ),
        (
            "prog_ext_data",
            "program p\n  external :: f\n  data f /1.0/\nend program\n",
        ),
        (
            "blk_proc_save",
            "program p\n  block\n    procedure(real) :: ext_r\n    save :: ext_r\n  end block\nend program\n",
        ),
        (
            "prog_intr_target",
            "program p\n  intrinsic :: sin\n  target :: sin\nend program\n",
        ),
        (
            "mod_ext_and_proc",
            "module m\n  external :: g\n  procedure(real) :: g\nend module\n",
        ),
        (
            "prog_ext_and_proc",
            "program p\n  external :: g\n  procedure(real) :: g\nend program\n",
        ),
        (
            "blk_ext_and_proc",
            "program p\n  block\n    external :: g\n    procedure(real) :: g\n  end block\nend program\n",
        ),
    ] {
        let errs = analyze(src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
}

#[test]
fn statement_function_definitions_and_references_rejected() {
    assert_rejected(&[
        (
            "statement_function_extra_argument",
            "program p\n  integer :: f, x\n  f(x) = x + 1\n  print *, f(1, 2)\nend program\n",
        ),
        (
            "sf_dummy_shares_ext_proc_call",
            "subroutine s(p)\n  external :: p\n  integer :: f\n  f(p) = p(1)\n  print *, f(p)\nend subroutine\n",
        ),
        (
            "sf_dummy_shares_proc_ptr_call",
            "program p\n  procedure(), pointer :: q\n  integer :: f\n  f(q) = q(1)\n  print *, f(q)\nend program\n",
        ),
        (
            "sf_dummy_to_intent_inout",
            "program p\n  implicit none\n  integer :: y\n  y = 10\n  call sub(y)\ncontains\n  subroutine sub(a)\n    integer, intent(in) :: a\n    integer :: x, f\n    f(x) = g(x)\n    print *, f(a)\n  end subroutine\n  integer function g(k)\n    integer, intent(inout) :: k\n    k = 999\n    g = k\n  end function\nend program\n",
        ),
        (
            "sf_array_rhs",
            "program p\n  implicit none\n  integer :: f, x, a(2)\n  f(x) = a + x\nend program\n",
        ),
        (
            "sf_incompat_rhs",
            "program p\n  implicit none\n  integer :: f\n  character(len=3) :: c\n  f(c) = c\nend program\n",
        ),
        (
            "sf_null_rhs",
            "program p\n  implicit none\n  integer :: f, x\n  integer, pointer :: q => null()\n  f(x) = null(q)\nend program\n",
        ),
        (
            "sf_null_actual_arg",
            "program p\n  implicit none\n  integer :: f, x\n  integer, pointer :: q => null()\n  f(x) = x + 1\n  print *, f(null(q))\nend program\n",
        ),
        (
            "call_host_stmt_func",
            "program p\n  implicit none\n  integer :: f, x\n  f(x) = x + 1\n  call sub()\ncontains\n  subroutine sub()\n    call f(1)\n  end subroutine\nend program\n",
        ),
        (
            "assign_host_stmt_func",
            "program p\n  implicit none\n  integer :: f, x\n  f(x) = x + 1\n  call sub()\ncontains\n  subroutine sub()\n    f = 2\n  end subroutine\nend program\n",
        ),
    ]);
}

#[test]
fn entity_initializations_rejected() {
    assert_rejected(&[
        (
            "slash_init_variable",
            "program p\n  integer :: n = 3\n  integer :: a / n /\nend program\n",
        ),
        (
            "slash_init_character_for_integer",
            "program p\n  integer :: b / 'hello' /\nend program\n",
        ),
        (
            "slash_init_three_values_for_scalar",
            "program p\n  integer :: c / 1, 2, 3 /\nend program\n",
        ),
        (
            "slash_init_two_values_for_three_elements",
            "program p\n  integer :: a(3) / 1, 2 /\nend program\n",
        ),
        (
            "slash_init_character_in_module",
            "module m\n  integer :: a / 'bad' /\nend module\n",
        ),
        (
            "slash_init_two_values_for_scalar_in_block",
            "program p\n  block\n    integer :: c / 1, 2 /\n  end block\nend program\n",
        ),
        (
            "slash_init_oversized_character_array",
            r#"
module m
  character(len=1000000) :: a(50000) /50000*'x'/
end module
"#,
        ),
        (
            "proc_ptr_init_null_mold",
            "program p\n  implicit none\n  integer, pointer :: q\n  integer, pointer :: r => null(q)\nend program\n",
        ),
        (
            "block_ptr_init_null_mold",
            "program p\n  implicit none\n  block\n    integer, pointer :: q\n    integer, pointer :: r => null(q)\n  end block\nend program\n",
        ),
    ]);
}

#[test]
fn data_statement_objects_and_values_rejected() {
    assert_rejected(&[
        (
            "data_subscripted_scalar",
            "program p\n  integer :: a\n  data a(1, 2) / 5 /\nend program\n",
        ),
        (
            "body_data_type",
            r#"
program p
  type :: t
    integer :: a
  end type
  continue
  data t /1/
end program
"#,
        ),
        (
            "body_data_contains",
            r#"
program p
  continue
  data foo /1/
contains
  subroutine foo()
  end subroutine
end program
"#,
        ),
        (
            "body_data_iface",
            r#"
program p
  interface
    subroutine foo()
    end subroutine
  end interface
  continue
  data foo /1/
end program
"#,
        ),
        (
            "data_strided_substr",
            "program p\n  character(len=5) :: s\n  data s(2:4:2) / 'xy' /\nend program\n",
        ),
        (
            "data_nonconst_substr",
            "program p\n  character(len=5) :: s\n  integer :: n\n  data s(2:n) / 'xy' /\nend program\n",
        ),
        (
            "data_paren_target",
            "program p\n  integer :: x\n  data (x) / 42 /\nend program\n",
        ),
        (
            "data_chained_substr",
            "program p\n  character(len=5) :: s\n  data s(2:4)(1:2) / 'ab' /\nend program\n",
        ),
        (
            "data_oob_subscript",
            "program p\n  integer :: a(2, 2)\n  data a(3, 1) / 42 /\nend program\n",
        ),
        (
            "data_oob_high_subscript",
            "program p\n  integer :: a(2, 2)\n  data a(10, 1) / 99 /\nend program\n",
        ),
        (
            "data_oob_substr_low",
            "program p\n  character(len=5) :: s\n  data s(0:2) / 'xy' /\nend program\n",
        ),
        (
            "data_oob_substr_high",
            "program p\n  character(len=5) :: s\n  data s(2:9) / 'xy' /\nend program\n",
        ),
        (
            "mod_data_paren_target",
            "module m\n  integer :: x\n  data (x) / 42 /\nend module\n",
        ),
        (
            "data_nonconst_value_hides_oob",
            "program p\n  integer :: a(3), n\n  data a(99) / n /\nend program\n",
        ),
        (
            "data_exhausted_vals_hides_oob",
            "program p\n  integer :: a(3)\n  data a(1), a(99) / 1 /\nend program\n",
        ),
        (
            "data_negative_repeat",
            "program p\n  integer :: a(3)\n  data a / -2*1 /\nend program\n",
        ),
        (
            "data_nonconst_repeat",
            "program p\n  integer :: a(3), n\n  data a / n*1 /\nend program\n",
        ),
        (
            "data_implied_do_zero_step",
            "program p\n  integer :: a(3), i\n  data (a(i), i = 1, 3, 0) / 1, 2, 3 /\nend program\n",
        ),
        (
            "data_implied_do_nonconst_bound",
            "program p\n  integer :: a(3), i, n\n  data (a(i), i = 1, n) / 1, 2, 3 /\nend program\n",
        ),
        (
            "data_empty_parens_scalar",
            "program p\n  integer :: s\n  data s() / 1 /\nend program\n",
        ),
        (
            "data_empty_parens_elem",
            "program p\n  integer :: a(4)\n  data a(1)() / 2 /\nend program\n",
        ),
        (
            "data_ptr_array_subscript",
            "program p\n  integer, pointer :: ap(:)\n  data ap(1) / null() /\nend program\n",
        ),
        (
            "data_ptr_component_select",
            "program p\n  type :: t\n    integer :: x\n  end type\n  type(t), pointer :: tp\n  data tp%x / null() /\nend program\n",
        ),
        (
            "data_ptr_c_null_ptr",
            "program p\n  use iso_c_binding\n  integer, pointer :: p\n  data p / c_null_ptr /\nend program\n",
        ),
        (
            "data_ptr_paren_null",
            "program p\n  integer, pointer :: p\n  data p / (null()) /\nend program\n",
        ),
        (
            "data_cptr_null_call",
            "program p\n  use iso_c_binding\n  type(c_ptr) :: cp\n  data cp / null() /\nend program\n",
        ),
        (
            "mod_data_cptr_null_call",
            "module m\n  use iso_c_binding\n  type(c_ptr) :: cp\n  data cp / null() /\nend module\n",
        ),
        (
            "data_int_c_null_ptr",
            "program p\n  use iso_c_binding\n  integer :: x\n  data x / c_null_ptr /\nend program\n",
        ),
        (
            "data_cptr_int",
            "program p\n  use iso_c_binding\n  type(c_ptr) :: cp\n  data cp / 42 /\nend program\n",
        ),
        (
            "data_char_int",
            "program p\n  character(len=4) :: s\n  data s / 42 /\nend program\n",
        ),
        (
            "data_derived_int",
            "program p\n  type :: box\n    integer :: v\n  end type\n  type(box) :: b\n  data b / 42 /\nend program\n",
        ),
        (
            "data_array_ctor_val",
            "program p\n  integer :: a(2)\n  data a / [10, 20] /\nend program\n",
        ),
        (
            "mod_data_int_c_null_ptr",
            "module m\n  use iso_c_binding\n  integer :: x\n  data x / c_null_ptr /\nend module\n",
        ),
        (
            "mod_data_char_int",
            "module m\n  character(len=4) :: s\n  data s / 42 /\nend module\n",
        ),
    ]);
}

#[test]
fn equivalence_objects_rejected() {
    assert_rejected(&[
        (
            "equivalence_subscripted_scalar",
            "program p\n  integer :: a, b\n  equivalence (a(99), b)\nend program\n",
        ),
        (
            "equiv_strided_substr",
            "program p\n  character(len=5) :: s, t\n  equivalence (s(2:4:2), t)\nend program\n",
        ),
        (
            "equiv_paren_target",
            "program p\n  integer :: x, y\n  equivalence ((x), y)\nend program\n",
        ),
        (
            "equiv_member_target",
            "program p\n  type :: box\n    integer :: f\n  end type\n  type(box) :: b\n  integer :: y\n  equivalence (b%f, y)\nend program\n",
        ),
        (
            "equiv_chained_substr",
            "program p\n  character(len=5) :: s, t\n  equivalence (s(2:4)(1:2), t)\nend program\n",
        ),
        (
            "equiv_arr_elem_nonconst_substr",
            "program p\n  character(len=5) :: a(2), t\n  integer :: n\n  equivalence (a(1)(2:n), t)\nend program\n",
        ),
        (
            "equiv_zero_len_substr",
            "program p\n  character(len=5) :: s, t\n  equivalence (s(3:2), t)\nend program\n",
        ),
        (
            "equiv_oob_subscript",
            "program p\n  integer :: a(2, 2), x\n  equivalence (a(3, 1), x)\nend program\n",
        ),
        (
            "mod_equiv_paren_target",
            "module m\n  integer :: x, y\n  equivalence ((x), y)\nend module\n",
        ),
        (
            "equiv_empty_parens_scalar",
            "program p\n  integer :: s, y\n  equivalence (s(), y)\nend program\n",
        ),
    ]);
}

#[test]
fn derived_type_definition_statements_rejected() {
    assert_rejected(&[
        (
            "bind_c_and_sequence",
            r#"
program p
  type, bind(c) :: t
    sequence
    integer :: a
  end type
end program
"#,
        ),
        (
            "comp_param_attr",
            r#"
program p
  type :: t
    integer, parameter :: k = 5
  end type
end program
"#,
        ),
        (
            "comp_intent_attr",
            r#"
program p
  type :: t
    integer, intent(in) :: i
  end type
end program
"#,
        ),
        (
            "comp_external_attr",
            r#"
program p
  type :: t
    integer, external :: f
  end type
end program
"#,
        ),
        (
            "comp_contiguous_non_ptr",
            r#"
program p
  type :: t
    integer, contiguous :: a(3)
  end type
end program
"#,
        ),
        (
            "comp_common_stmt",
            r#"
program p
  type :: t
    integer :: a
    common /blk/ c
  end type
end program
"#,
        ),
    ]);
}

#[test]
fn self_referential_specifications_rejected() {
    assert_rejected(&[
        (
            "block_self_ref_param",
            "program p\n  implicit none\n  integer, parameter :: k = 10\n  block\n    integer, parameter :: k = k + 1\n  end block\nend program\n",
        ),
        (
            "block_self_ref_f77_param",
            "program p\n  implicit none\n  integer, parameter :: k = 10\n  block\n    parameter (k = k + 1)\n  end block\nend program\n",
        ),
        (
            "iface_body_self_ref_param",
            "module m\n  implicit none\n  integer, parameter :: k = 10\n  interface\n    subroutine ext(a)\n      integer, parameter :: k = k + 1\n      integer :: a(k)\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_self_ref_f77_param_ptr",
            "module m\n  implicit none\n  integer(8), pointer :: kp\n  interface\n    subroutine ext(b)\n      parameter (kp = kind(null(kp)))\n      integer :: b(kp)\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "submodule_self_ref_param",
            "module m\n  implicit none\n  integer, parameter :: k = 10\nend module\nsubmodule (m) sm\n  integer, parameter :: k = k + 1\nend submodule\n",
        ),
        (
            "submodule_self_ref_f77_param",
            "module m\n  implicit none\n  integer, parameter :: k = 10\nend module\nsubmodule (m) sm\n  parameter (k = k + 1)\nend submodule\n",
        ),
        (
            "param_self_sin",
            "program p\n  implicit none\n  real(8), parameter :: sin = sin(0.0d0)\nend program\n",
        ),
        (
            "mod_param_self_sin",
            "module m\n  implicit none\n  real(8), parameter :: sin = sin(0.0d0)\nend module\n",
        ),
        (
            "block_param_self_sin",
            "program p\n  implicit none\n  block\n    real(8), parameter :: sin = sin(0.0d0)\n  end block\nend program\n",
        ),
        (
            "f77_param_self_sin",
            "program p\n  implicit none\n  real(8) :: sin\n  parameter (sin = sin(0.0d0))\nend program\n",
        ),
        (
            "char_len_self_null_ptr",
            "program p\n  character*(kind(null(x))), pointer :: x\nend program\n",
        ),
        (
            "mod_char_len_self_null_ptr",
            "module m\n  character*(kind(null(x))), pointer :: x\nend module\n",
        ),
        (
            "iface_char_len_self_null_ptr",
            "module m\n  interface\n    subroutine s(x)\n      character*(kind(null(x))), pointer :: x\n    end subroutine\n  end interface\nend module\n",
        ),
    ]);
    // These parse and fail in semantic analysis.
    for (label, src) in [
        (
            "fn_header_self_len",
            "program p\n  implicit none\n  print *, len(f())\ncontains\n  character(len=len(f)) function f()\n    f = 'abcd'\n  end function\nend program\n",
        ),
        (
            "fn_header_self_kind",
            "program p\n  implicit none\n  print *, f()\ncontains\n  integer(kind=kind(f)) function f()\n    f = 1\n  end function\nend program\n",
        ),
        (
            "standalone_dim_self",
            "subroutine s()\n  dimension :: a(size(a))\n  a = 1\nend subroutine\n",
        ),
        (
            "block_standalone_dim_self",
            "program p\n  block\n    dimension :: a(size(a))\n    a = 1\n  end block\nend program\n",
        ),
        (
            "module_standalone_dim_self",
            "module m\n  dimension :: a(size(a))\nend module\n",
        ),
        (
            "common_dim_self",
            "subroutine s()\n  common /cb/ a(size(a))\nend subroutine\n",
        ),
        (
            "typespec_kind_self_use",
            "module m\n  integer(8) :: k = 1\nend module\nprogram p\n  use m\n  implicit none\n  integer(kind=kind(k)) :: k\nend program\n",
        ),
        (
            "typespec_kind_self_imp",
            "program p\n  real(kind=kind(x)) :: x\nend program\n",
        ),
        (
            "mod_var_self_intrinsic_init",
            "module m\n  implicit none\n  real(8) :: sin = sin(0.0d0)\nend module\n",
        ),
    ] {
        let errs = analyze(src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
}

#[test]
fn statement_function_with_long_character_dummy_compiles() {
    assert!(
        compile_source(
            "\
program p
  implicit none
  character(len=200000000) :: x
  integer :: f
  f(x) = len(x) + len(x) + len(x) + len(x) + len(x)
  print *, f('a')
end program
"
        )
        .is_ok(),
        "a statement function with a CHARACTER(len=200000000) dummy must compile"
    );
}

#[test]
fn declarations_with_conflicting_names_rejected() {
    for (label, src) in [
        (
            "type_name_reuses_program_variable",
            "program p\n  integer :: t\n  type :: t\n    integer :: x\n  end type\nend program p\n",
        ),
        (
            "type_name_reuses_module_variable",
            "module m\n  integer :: t\n  type :: t\n    integer :: x\n  end type\nend module m\n",
        ),
        (
            "external_attribute_on_type_name",
            "program p\n  type :: t\n    integer :: x\n  end type\n  external :: t\nend program p\n",
        ),
        (
            "type_name_reuses_block_variable",
            "program p\n  block\n    integer :: t\n    type :: t\n      integer :: x\n    end type\n  end block\nend program p\n",
        ),
        (
            "type_defined_twice",
            "program p\n  type :: t\n    integer :: x\n  end type t\n  type :: t\n    real :: y\n  end type t\nend program p\n",
        ),
        (
            "module_variable_declared_twice",
            "module m\n  integer :: x\n  real :: x\nend module m\n",
        ),
        (
            "module_constant_redeclared_as_variable",
            "module m\n  integer, parameter :: x = 1\n  real :: x\nend module m\n",
        ),
        (
            "type_defined_twice_in_interface_body",
            "program p\n  interface\n    subroutine foo(x)\n      type :: t\n        integer :: a\n      end type t\n      type :: t\n        real :: b\n      end type t\n      type(t) :: x\n    end subroutine foo\n  end interface\nend program p\n",
        ),
        (
            "module_parameter_statement_repeated",
            "module m\n  parameter (p = 1)\n  parameter (p = 2)\nend module m\n",
        ),
        (
            "module_variable_typed_twice",
            "module m\n  integer :: p\n  real :: p\n  parameter (p = 1)\nend module m\n",
        ),
        (
            "module_parameter_statement_on_initialized_variable",
            "module m\n  integer :: p = 1\n  parameter (p = 2)\nend module m\n",
        ),
        (
            "module_variable_reuses_type_name",
            "module m\n  type :: t\n    integer :: x\n  end type t\n  integer :: t\nend module m\n",
        ),
        (
            "block_type_hides_host_character_array_in_len",
            "program p\n  character(len=5) :: box(3)\n  block\n    type :: box\n      integer :: v\n    end type box\n    integer, parameter :: n = len(box(1))\n    print *, n\n  end block\nend program p\n",
        ),
        (
            "program_constant_redeclared_as_variable",
            "program p\n  integer, parameter :: x = 10\n  integer :: x = 5\n  print *, x\nend program p\n",
        ),
        (
            "program_parameter_statement_on_initialized_variable",
            "program p\n  integer :: x = 5\n  parameter (x = 10)\n  print *, x\nend program p\n",
        ),
        (
            "program_parameter_statement_repeated",
            "program p\n  parameter (x = 1)\n  parameter (x = 2)\n  print *, x\nend program p\n",
        ),
        (
            "program_variable_reuses_type_name",
            "program p\n  type :: t\n    integer :: a\n  end type t\n  integer :: t\n  t = 1\nend program p\n",
        ),
        (
            "block_constant_redeclared_as_variable",
            "program p\n  block\n    integer, parameter :: x = 10\n    integer :: x = 5\n    print *, x\n  end block\nend program p\n",
        ),
        (
            "block_parameter_statement_on_initialized_variable",
            "program p\n  block\n    integer :: x = 5\n    parameter (x = 10)\n    print *, x\n  end block\nend program p\n",
        ),
        (
            "block_variable_reuses_type_name",
            "program p\n  block\n    type :: t\n      integer :: a\n    end type t\n    integer :: t\n    t = 1\n  end block\nend program p\n",
        ),
    ] {
        let errs = analyze(src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
}

#[test]
fn derived_type_definitions_rejected() {
    for (label, src) in [
        (
            "component_of_undefined_type",
            "program p\n  type :: t\n    type(no_such_type) :: x\n  end type t\n  type(t) :: v\n  print *, v%x\nend program p\n",
        ),
        (
            "component_of_its_own_type",
            "program p\n  type :: a\n    type(a) :: self_val\n    integer :: n\n  end type a\n  type(a) :: v\n  print *, v%n\nend program p\n",
        ),
        (
            "mutually_recursive_components",
            "program p\n  type :: a\n    type(b) :: xb\n  end type a\n  type :: b\n    type(a) :: xa\n  end type b\n  type(a) :: v\nend program p\n",
        ),
        (
            "component_declared_twice",
            "program p\n  type :: t\n    integer :: x\n    real :: x\n  end type t\n  type(t) :: v\nend program p\n",
        ),
        (
            "allocatable_component_with_default_initialization",
            "program p\n  type :: t\n    integer, allocatable :: x(:) = 1\n  end type t\n  type(t) :: v\nend program p\n",
        ),
        (
            "type_size_exceeds_limit",
            "module m\n  type :: big\n    integer :: a(100000000)\n  end type big\nend module m\n",
        ),
        (
            "pointer_component_default_not_null",
            "module m\n  integer, target :: t = 1\n  type :: box\n    integer, pointer :: p => t\n  end type\nend module\n",
        ),
    ] {
        let errs = analyze(src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
    for (label, comp) in [
        (
            "deferred_length_character_component",
            "character(len=:) :: s",
        ),
        ("component_bounds_not_constant", "integer :: a(n)"),
        (
            "component_default_of_wrong_type",
            "integer :: x = 'not_int'",
        ),
        ("component_with_slash_initializer", "integer :: x /1/"),
    ] {
        let src = format!(
            "program p\n  implicit none\n  integer :: n = 5\n  type :: bad\n    {comp}\n  end type\n  type(bad) :: b\nend program\n"
        );
        let errs = analyze(&src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
}

#[test]
fn duplicate_component_in_subprogram_reported_once() {
    let errs = analyze(
        "subroutine s()\n  type :: t\n    integer :: a\n    real :: a\n  end type t\nend subroutine s\n",
    )
    .unwrap_err();
    assert_eq!(errs.len(), 1, "{errs:?}");
}

#[test]
fn named_constant_values_rejected() {
    for (label, src) in [
        (
            "implicit_character_constant_length_exceeds_limit",
            "program p\n  implicit character(len=300000000) (c)\n  parameter (c = 'a')\n  print *, len(c)\nend program p\n",
        ),
        (
            "character_constant_length_exceeds_limit",
            "program p\n  character(len=2000000), parameter :: s = 'a'\n  print *, len(s)\nend program p\n",
        ),
        (
            "character_constant_array_length_exceeds_limit",
            "program p\n  character(len=2000000), parameter :: a(2) = ['x', 'y']\n  print *, len(a)\nend program p\n",
        ),
        (
            "implicit_character_constant_array_length_exceeds_limit",
            "program p\n  implicit character(len=2000000) (c)\n  parameter (c = ['x', 'y'])\n  print *, len(c)\nend program p\n",
        ),
        (
            "empty_character_constructor_length_exceeds_limit",
            "program p\n  character(len=2000000), parameter :: a(0) = (/ character(len=2000000) :: /)\n  print *, len(a)\nend program p\n",
        ),
        (
            "constant_structure_with_allocatable_component",
            "program p\n  type :: box\n    integer, allocatable :: x(:)\n  end type box\n  type(box), parameter :: c = box([1, 2, 3])\n  print *, allocated(c%x)\nend program p\n",
        ),
        (
            "integer_constant_from_character",
            "program p\n  integer, parameter :: x = 'abcd'\n  print *, x\nend program p\n",
        ),
        (
            "integer_constant_from_null",
            "program p\n  integer, parameter :: x = null()\n  print *, x\nend program p\n",
        ),
        (
            "reshape_pad_type_differs_from_source",
            "program p\n  integer, parameter :: a(2) = reshape([1], [2], pad=['abcd'])\n  print *, a\nend program p\n",
        ),
        (
            "character_constructor_with_integer_items",
            "program p\n  character(len=4), parameter :: c(2) = (/ character(len=4) :: 1, 2 /)\n  print *, c\nend program p\n",
        ),
        (
            "merge_character_lengths_differ",
            "program p\n  character(len=4), parameter :: m(2) = merge(['ab', 'cd'], ['wxyz', '1234'], [.true., .false.])\n  print *, m\nend program p\n",
        ),
        (
            "reshape_negative_extent",
            "program p\n  integer, parameter :: a(0) = reshape([1, 2], [-1])\n  print *, size(a)\nend program p\n",
        ),
        (
            "constant_array_size_differs_from_value",
            "program p\n  integer, parameter :: a(3) = [1, 2]\n  print *, size(a)\nend program p\n",
        ),
        (
            "constant_array_shape_differs_from_value",
            "program p\n  integer, parameter :: b(2, 3) = reshape([1, 2, 3, 4, 5, 6], [3, 2])\n  print *, size(b)\nend program p\n",
        ),
        (
            "constant_array_rank_differs_from_value",
            "program p\n  integer, parameter :: c(2, 2) = [1, 2, 3, 4]\n  print *, size(c)\nend program p\n",
        ),
        (
            "constant_array_bound_not_constant",
            "subroutine s(n)\n  integer, intent(in) :: n\n  integer, parameter :: a(n) = [1, 2]\n  print *, size(a)\nend subroutine s\n",
        ),
        (
            "constant_structure_component_shape_differs",
            "program p\n  type :: t\n    integer :: a(3)\n  end type t\n  type(t), parameter :: x = t([1, 2])\n  print *, x%a(1)\nend program p\n",
        ),
        (
            "constant_structure_constructor_keyword_repeated",
            "program p\n  type :: t\n    integer :: a, b\n  end type\n  type(t), parameter :: v = t(a=1, a=2)\nend program\n",
        ),
        (
            "constant_structure_constructor_positional_after_keyword",
            "program p\n  type :: t\n    integer :: a, b\n  end type\n  type(t), parameter :: v = t(a=1, 2)\nend program\n",
        ),
        (
            "constant_from_empty_deferred_length_constructor",
            "module m\n  implicit none\n  character(len=:), allocatable :: s\n  parameter (p = [(s, i = 1, 0)])\nend module\n",
        ),
        (
            "constant_from_empty_procedure_pointer_constructor",
            "module m\n  implicit none\n  procedure(), pointer :: fp\n  parameter (p = [(fp, i = 1, 0)])\nend module\n",
        ),
        (
            "constant_with_nonconstant_character_length",
            "subroutine s(n)\n  integer, intent(in) :: n\n  character(len=n), parameter :: p = 'abc'\nend subroutine\n",
        ),
    ] {
        let errs = analyze(src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
}

#[test]
fn entity_initializers_rejected() {
    for (label, src) in [
        (
            "allocatable_with_initializer",
            "program p\n  integer, allocatable :: a(:) = [1, 2]\n  print *, allocated(a)\nend program p\n",
        ),
        (
            "pointer_with_value_initializer",
            "program p\n  integer, pointer :: q = 5\n  print *, associated(q)\nend program p\n",
        ),
        (
            "module_allocatable_with_initializer",
            "module m\n  integer, allocatable :: a(:) = [1, 2]\nend module m\n",
        ),
        (
            "block_pointer_with_value_initializer",
            "program p\n  block\n    integer, pointer :: q = 5\n    print *, associated(q)\n  end block\nend program p\n",
        ),
        (
            "pointer_initializer_on_nonpointer",
            "program p\n  integer :: x => null()\n  print *, x\nend program p\n",
        ),
        (
            "module_pointer_initialized_to_target",
            "module m\n  integer, target :: t = 42\n  integer, pointer :: p => t\nend module\n",
        ),
        (
            "module_procedure_pointer_initialized_to_procedure",
            "module m\n  abstract interface\n    integer function fn(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  procedure(fn), pointer :: fp => inc\ncontains\n  integer function inc(x)\n    integer, intent(in) :: x\n    inc = x + 1\n  end function\nend module\n",
        ),
        (
            "integer_initialized_from_character",
            "program p\n  integer :: x = 'hello'\nend program\n",
        ),
        (
            "array_initializer_shape_differs",
            "program p\n  integer :: a(2) = [1, 2, 3, 4]\nend program\n",
        ),
        (
            "procedure_pointer_with_data_style_initializer",
            "program p\n  procedure(s), pointer :: fp /42/\ncontains\n  subroutine s()\n  end subroutine\nend program\n",
        ),
        (
            "dummy_argument_with_initializer",
            "subroutine s(x)\n  integer :: x = 1\nend subroutine\n",
        ),
        (
            "automatic_array_with_initializer",
            "subroutine s(n)\n  integer, intent(in) :: n\n  integer :: a(n) = 1\nend subroutine\n",
        ),
        (
            "automatic_block_array_with_data_style_initializer",
            "subroutine s(n)\n  integer, intent(in) :: n\n  block\n    integer :: a(n) /42/\n  end block\nend subroutine\n",
        ),
        (
            "pointer_initialized_to_null_of_other_rank",
            "program p\n  integer, pointer :: p2(:, :), p1(:) => null(p2)\nend program\n",
        ),
        (
            "pointer_initialized_to_parenthesized_null",
            "program p\n  integer, pointer :: q => (null())\nend program\n",
        ),
        (
            "nonpointer_procedure_with_initializer",
            "module m\n  abstract interface\n    subroutine f()\n    end subroutine\n  end interface\n  procedure(f) :: p => null()\nend module\n",
        ),
        (
            "function_result_with_initializer",
            "integer function f() result(r)\n  integer :: r = 0\nend function\n",
        ),
        (
            "function_result_procedure_pointer_with_initializer",
            "function f() result(r)\n  procedure(), pointer :: r => null()\nend function\n",
        ),
        (
            "variable_initialized_to_null_with_mold",
            "program p\n  integer, pointer :: q\n  integer :: x = null(q)\nend program\n",
        ),
        (
            "block_variable_initialized_to_null_with_mold",
            "program p\n  integer, pointer :: q\n  block\n    integer :: x = null(q)\n  end block\nend program\n",
        ),
    ] {
        let errs = analyze(src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
}

#[test]
fn attribute_and_array_spec_combinations_rejected() {
    for (label, src) in [
        (
            "implicit_undefined_derived_type",
            "program p\n  implicit type(no_such_t) (a-z)\n  integer :: x\n  x = 1\nend program p\n",
        ),
        (
            "length_selector_on_integer_entity",
            "program p\n  integer :: x*8\n  print *, x\nend program\n",
        ),
        (
            "deferred_length_result_neither_allocatable_nor_pointer",
            "program p\ncontains\n  function bad()\n    character(len=:) :: bad\n  end function\nend program\n",
        ),
        (
            "deferred_length_local_neither_allocatable_nor_pointer",
            "program p\n  character(len=:) :: s\nend program\n",
        ),
        (
            "implicit_deferred_length_character",
            "program p\n  implicit character(len=:) (c)\n  c = 'a'\nend program\n",
        ),
        (
            "implicit_assumed_length_character",
            "program p\n  implicit character(len=*) (c)\n  c = 'a'\nend program\n",
        ),
        (
            "assumed_shape_local",
            "program p\n  integer :: a(:)\nend program\n",
        ),
        (
            "assumed_size_local",
            "program p\n  integer :: a(*)\nend program\n",
        ),
        (
            "assumed_length_character_local",
            "program p\n  character(len=*) :: s\nend program\n",
        ),
        (
            "module_array_bounds_not_constant",
            "module m\n  integer :: n = 3\n  integer :: a(n)\nend module\n",
        ),
        (
            "module_character_length_not_constant",
            "module m\n  integer :: n = 3\n  character(len=n) :: s\nend module\n",
        ),
        (
            "allocatable_and_pointer",
            "program p\n  integer, allocatable, pointer :: x\nend program\n",
        ),
        (
            "value_and_pointer",
            "subroutine s(p)\n  integer, value, pointer :: p\nend subroutine\n",
        ),
        (
            "value_and_assumed_size",
            "subroutine s(a)\n  integer, value :: a(*)\nend subroutine\n",
        ),
        (
            "value_on_procedure_dummy",
            "subroutine s(f)\n  external :: f\n  value :: f\nend subroutine\n",
        ),
        (
            "allocatable_with_explicit_bounds",
            "program p\n  integer, allocatable :: a(10)\nend program\n",
        ),
        (
            "explicit_and_deferred_bounds_mixed",
            "subroutine s(a)\n  integer :: a(5, :)\nend subroutine\n",
        ),
        (
            "assumed_size_star_not_last",
            "subroutine s(a)\n  integer :: a(*, 5)\nend subroutine\n",
        ),
        (
            "assumed_size_star_twice",
            "subroutine s(a)\n  integer :: a(*, *)\nend subroutine\n",
        ),
        (
            "rank_sixteen_exceeds_maximum_fifteen",
            "program p\n  integer :: a(1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1)\nend program\n",
        ),
        (
            "module_procedure_pointer_array",
            "module m\n  procedure(), pointer :: gp(5)\nend module\n",
        ),
        (
            "module_allocatable_procedure",
            "module m\n  procedure(), allocatable :: ga\nend module\n",
        ),
        (
            "procedure_pointer_dummy_array",
            "module m\ncontains\n  subroutine s(p)\n    procedure(), pointer :: p(:)\n  end subroutine\nend module\n",
        ),
        (
            "external_dummy_with_dimension",
            "module m\ncontains\n  subroutine s(p)\n    external :: p\n    dimension :: p(5)\n  end subroutine\nend module\n",
        ),
        (
            "character_length_of_character_type",
            "subroutine s(c)\n  character(len=*), intent(in) :: c\n  character(len=c) :: bad\nend subroutine\n",
        ),
        (
            "character_length_from_array",
            "subroutine s(a)\n  integer, intent(in) :: a(2)\n  character(len=a) :: bad\nend subroutine\n",
        ),
        (
            "module_procedure_with_allocatable_statement",
            "module m\n  procedure() :: fp\n  allocatable :: fp\nend module\n",
        ),
        (
            "module_procedure_with_dimension_statement",
            "module m\n  procedure() :: fp\n  dimension :: fp(5)\nend module\n",
        ),
        (
            "module_external_with_allocatable_statement",
            "module m\n  external :: fp\n  allocatable :: fp\nend module\n",
        ),
        (
            "local_procedure_with_allocatable_statement",
            "subroutine s()\n  procedure() :: fp\n  allocatable :: fp\nend subroutine\n",
        ),
        (
            "local_external_with_dimension_statement",
            "subroutine s()\n  external :: fp\n  dimension :: fp(5)\nend subroutine\n",
        ),
        (
            "nonpointer_procedure_function_result",
            "function bad() result(r)\n  procedure() :: r\nend function\n",
        ),
        (
            "allocatable_array_with_lower_bound",
            "program p\n  integer, allocatable :: a(0:)\nend program\n",
        ),
        (
            "pointer_array_with_lower_bound",
            "program p\n  integer, pointer :: q(2:)\nend program\n",
        ),
        (
            "entity_character_length_exceeds_limit",
            "program p\n  character :: s*300000000\n  print *, len(s)\nend program\n",
        ),
    ] {
        let errs = analyze(src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
}

#[test]
fn storage_association_and_data_statements_rejected() {
    for (label, src) in [
        (
            "data_on_constant",
            "program p\n  integer, parameter :: k = 5\n  data k / 99 /\nend program\n",
        ),
        (
            "equivalence_on_constant",
            "program p\n  integer, parameter :: k = 5\n  integer :: x\n  equivalence (k, x)\nend program\n",
        ),
        (
            "common_on_constant",
            "program p\n  integer, parameter :: k = 5\n  common /blk/ k\nend program\n",
        ),
        (
            "common_on_allocatable",
            "program p\n  integer, allocatable :: a(:)\n  common /blk/ a\nend program\n",
        ),
        (
            "module_common_on_pointer",
            "module m\n  integer, pointer :: p\n  common /c/ p\nend module\n",
        ),
        (
            "common_lists_variable_twice",
            "program p\n  integer :: a\n  common /c/ a, a\nend program\n",
        ),
        (
            "equivalence_on_pointer",
            "program p\n  integer, pointer :: q\n  integer :: x\n  equivalence (q, x)\nend program\n",
        ),
        (
            "equivalence_offsets_conflict",
            "program p\n  integer :: a(3), b\n  equivalence (a(1), b), (a(2), b)\nend program\n",
        ),
        (
            "equivalence_joins_two_common_blocks",
            "program p\n  integer :: a, b\n  common /c1/ a\n  common /c2/ b\n  equivalence (a, b)\nend program\n",
        ),
        (
            "equivalence_extends_common_before_start",
            "program p\n  integer :: a, b(2)\n  common /c/ a\n  equivalence (a, b(2))\nend program\n",
        ),
        (
            "data_on_allocatable",
            "program p\n  integer, allocatable :: a(:)\n  data a / 1 /\nend program\n",
        ),
        (
            "data_pointer_not_null",
            "program p\n  integer, pointer :: q\n  data q / 42 /\nend program\n",
        ),
        (
            "module_data_pointer_not_null",
            "module m\n  integer, pointer :: q\n  data q / 42 /\nend module\n",
        ),
        (
            "data_on_function_result",
            "integer function f() result(r)\n  integer :: r\n  data r / 1 /\nend function\n",
        ),
        (
            "equivalence_on_function_result",
            "integer function f() result(r)\n  integer :: r, x\n  equivalence (r, x)\n  r = 1\nend function\n",
        ),
    ] {
        let errs = analyze(src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
}

/// The specification part of a BLOCK construct excludes COMMON, EQUIVALENCE,
/// IMPLICIT, and INTENT (F2008 C807).
#[test]
fn block_construct_specification_statements_rejected() {
    for (label, src) in [
        (
            "block_procedure_pointer_array",
            "program p\n  block\n    procedure(), allocatable :: bad(5)\n  end block\nend program\n",
        ),
        (
            "block_common",
            "program p\n  block\n    common /c/ a(4)\n  end block\nend program\n",
        ),
        (
            "block_equivalence",
            "program p\n  block\n    integer :: x, y\n    equivalence (x, y)\n  end block\nend program\n",
        ),
        (
            "block_intent",
            "program p\n  block\n    integer :: z\n    intent(in) :: z\n  end block\nend program\n",
        ),
        (
            "block_implicit",
            "program p\n  block\n    implicit none\n  end block\nend program\n",
        ),
    ] {
        let errs = analyze(src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
}

#[test]
fn statement_function_expansion_and_reference_arguments_rejected() {
    for (label, src) in [
        (
            "statement_function_expansion_exceeds_budget",
            "program p\n  integer :: i, x\n  f0(i) = i + i + i + i\n  f1(i) = f0(i) + f0(i) + f0(i) + f0(i)\n  f2(i) = f1(i) + f1(i) + f1(i) + f1(i)\n  f3(i) = f2(i) + f2(i) + f2(i) + f2(i)\n  f4(i) = f3(i) + f3(i) + f3(i) + f3(i)\n  f5(i) = f4(i) + f4(i) + f4(i) + f4(i)\n  f6(i) = f5(i) + f5(i) + f5(i) + f5(i)\n  f7(i) = f6(i) + f6(i) + f6(i) + f6(i)\n  x = f7(1)\nend program\n",
        ),
        (
            "statement_function_with_triplet_argument",
            "program p\n  integer :: f, x\n  f(x) = x + 1\n  print *, f(1:3)\nend program\n",
        ),
        (
            "statement_function_with_keyword_argument",
            "program p\n  integer :: f, x\n  f(x) = x + 1\n  print *, f(x=2)\nend program\n",
        ),
    ] {
        let errs = analyze(src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
    // f30 expands to 2**30 references to f00.
    let mut chain = String::from("program p\n  implicit none\n  integer :: x, y\n");
    for i in 0..=30 {
        chain.push_str(&format!("  integer :: f{i:02}\n"));
    }
    chain.push_str("  f00(x) = x + 1\n");
    for i in 1..=30 {
        chain.push_str(&format!(
            "  f{i:02}(x) = f{:02}(x) + f{:02}(x)\n",
            i - 1,
            i - 1
        ));
    }
    chain.push_str("  y = f30(1)\n  print *, y\nend program\n");
    let errs = analyze(&chain).expect_err("statement_function_chain_expands_exponentially");
    assert!(errs.iter().any(|e| e.phase == Phase::Sema), "{errs:?}");
}

/// Type extension (F2018 7.5.7) is not implemented: ABSTRACT and EXTENDS() are rejected by
/// name rather than ignored.
#[test]
fn type_extension_is_rejected_by_name() {
    for attr in ["abstract", "extends(t)"] {
        let src = alloc::format!(
            "module m\n  type :: t\n    integer :: a\n  end type\n  type, {attr} :: u\n    \
             integer :: b\n  end type\nend module\n"
        );
        let errs = analyze(&src).expect_err(attr);
        assert!(
            errs.iter()
                .any(|e| e.message == "type extension (ABSTRACT, EXTENDS) is not supported"),
            "{attr}: {errs:?}"
        );
    }
}

/// Each source of `cases` is rejected with the diagnostic `msg`.
fn rejected_by_name(msg: &str, cases: &[&str]) {
    for src in cases {
        let errs = analyze(src).expect_err(src);
        assert!(errs.iter().any(|e| e.message == msg), "{src}: {errs:?}");
    }
}

/// Parameterized derived types (F2018 7.5.3) are not implemented.
#[test]
fn parameterized_derived_types_are_rejected_by_name() {
    rejected_by_name(
        "parameterized derived types are not supported",
        &[
            "module m\n  type :: t(k)\n    integer, kind :: k\n  end type\nend module\n",
            "module m\n  type, public :: t(k, n)\n    integer, kind :: k\n    integer, len :: n\n  \
             end type\nend module\n",
        ],
    );
}

/// Type-bound procedures (F2018 7.5.5) are not implemented.
#[test]
fn type_bound_procedures_are_rejected_by_name() {
    rejected_by_name(
        "type-bound procedures are not supported",
        &[
            "module m\n  type :: t\n    integer :: a\n  contains\n    procedure :: f\n  end type\n\
           contains\n  integer function f(x)\n    type(t) :: x\n    f = x%a\n  end function\n\
           end module\n",
        ],
    );
}

/// CLASS declarations (F2018 7.3.2.3) are not implemented. CLASS is not a reserved word: an
/// array named CLASS takes an assignment.
#[test]
fn class_declarations_are_rejected_by_name() {
    let src =
        "program p\n  integer :: class(3)\n  class(1) = 2\n  print *, class(1)\nend program\n";
    analyze(src).expect("an array named CLASS");
    rejected_by_name(
        "polymorphic entities (CLASS) are not supported",
        &[
            "subroutine s(x)\n  class(*) :: x\nend subroutine\n",
            "module m\n  type :: t\n    integer :: a\n  end type\n  class(t), pointer :: p => \
             null()\nend module\n",
        ],
    );
}

/// Enumerations (F2018 7.6) are not implemented.
#[test]
fn enumerations_are_rejected_by_name() {
    rejected_by_name(
        "enumerations (ENUM) are not supported",
        &["module m\n  enum, bind(c)\n    enumerator :: red = 1, blue\n  end enum\nend module\n"],
    );
}

/// The SELECT RANK construct (F2018 11.1.10) is not implemented; assumed-rank dummies are.
#[test]
fn select_rank_is_rejected_by_name() {
    rejected_by_name(
        "SELECT RANK is not supported",
        &[
            "subroutine s(x)\n  real :: x(..)\n  select rank (x)\n  rank (1)\n    x(1) = 0\n  \
             end select\nend subroutine\n",
            "subroutine s(x)\n  real :: x(..)\n  r: select rank (x)\n  end select r\nend subroutine\n",
        ],
    );
}

/// The SELECT TYPE construct (F2018 11.1.11) is not implemented.
#[test]
fn select_type_is_rejected_by_name() {
    rejected_by_name(
        "SELECT TYPE is not supported",
        &[
            "subroutine s(x)\n  integer :: x\n  select type (x)\n  end select\nend subroutine\n",
            "subroutine s(x)\n  integer :: x\n  t: select type (x)\n  end select t\nend subroutine\n",
        ],
    );
}

/// Coarrays (F2018 5.4.7, 8.5.6) and the image control statements (11.6, 11.1.6) are not
/// implemented.
#[test]
fn coarrays_are_rejected_by_name() {
    rejected_by_name(
        "coarrays are not supported",
        &[
            "program p\n  integer :: x[*]\nend program\n",
            "program p\n  integer :: x(3)[2, *]\nend program\n",
            "program p\n  integer, codimension[*] :: x\nend program\n",
            "program p\n  sync all\nend program\n",
            "program p\n  sync images (*)\nend program\n",
            "program p\n  critical\n  end critical\nend program\n",
        ],
    );
}

/// An intrinsic module procedure the front end does not implement (F2018 17.10, 17.11,
/// 18.2.3) is rejected by name where it is referenced; IEEE_ARITHMETIC makes the entities of
/// IEEE_EXCEPTIONS public (17.1).
#[test]
fn unimplemented_intrinsic_module_procedures_are_rejected_by_name() {
    rejected_by_name(
        "the ISO_C_BINDING procedure C_FUNLOC is not supported",
        &[
            "module m\n  use iso_c_binding, only: c_funptr, c_funloc\n  implicit none\ncontains\n  \
           subroutine cb() bind(c)\n  end subroutine\n  function get() result(p)\n    \
           type(c_funptr) :: p\n    p = c_funloc(cb)\n  end function\nend module\n",
        ],
    );
    rejected_by_name(
        "the ISO_C_BINDING procedure C_F_PROCPOINTER is not supported",
        &[
            "program p\n  use iso_c_binding\n  implicit none\n  abstract interface\n    \
           subroutine fn() bind(c)\n    end subroutine\n  end interface\n  \
           procedure(fn), pointer :: f\n  type(c_funptr) :: q\n  q = c_null_funptr\n  \
           call c_f_procpointer(q, f)\nend program\n",
        ],
    );
    rejected_by_name(
        "the IEEE_EXCEPTIONS procedure IEEE_GET_FLAG is not supported",
        &[
            "program p\n  use ieee_exceptions\n  logical :: f\n  \
             call ieee_get_flag(ieee_overflow, f)\nend program\n",
            "program p\n  use ieee_arithmetic, only: get => ieee_get_flag, ieee_overflow\n  \
             implicit none\n  logical :: f\n  call get(ieee_overflow, f)\nend program\n",
        ],
    );
    rejected_by_name(
        "the IEEE_ARITHMETIC procedure IEEE_IS_NORMAL is not supported",
        &[
            "program p\n  use ieee_arithmetic\n  implicit none\n  print *, ieee_is_normal(1.0)\n\
           end program\n",
        ],
    );
    analyze(
        "program p\n  use ieee_arithmetic, only: ieee_overflow\n  implicit none\n  \
         integer :: k\n  k = ieee_overflow\nend program\n",
    )
    .expect("IEEE_OVERFLOW through IEEE_ARITHMETIC");
}

/// Defined derived-type input/output (F2018 12.6.4.8) is not implemented; a generic named
/// WRITE is not a defined input/output interface.
#[test]
fn defined_input_output_interfaces_are_rejected_by_name() {
    let module = |spec: &str| {
        alloc::format!(
            "module m\n  type :: t\n    integer :: i\n  end type\n  interface {spec}\n    \
             module procedure w\n  end interface\ncontains\n  subroutine w(x)\n    \
             type(t) :: x\n  end subroutine\nend module\n"
        )
    };
    analyze(&module("write")).expect("a generic named WRITE");
    let cases = ["write(formatted)", "read (unformatted)"].map(module);
    rejected_by_name(
        "defined derived-type input/output is not supported",
        &cases.each_ref().map(String::as_str),
    );
}

#[test]
fn unsupported_kind_values_are_diagnosed() {
    let cases = [
        ("integer(3) :: a", "unsupported INTEGER kind (3)"),
        ("integer(16) :: a", "unsupported INTEGER kind (16)"),
        ("real(16) :: a", "unsupported REAL kind (16)"),
        ("real*10 :: a", "unsupported REAL kind (10)"),
        ("complex*32 :: z", "unsupported COMPLEX kind (16)"),
        ("complex*7 :: z", "unsupported COMPLEX*7"),
        ("logical(3) :: l", "unsupported LOGICAL kind (3)"),
        ("character(kind=2) :: c", "unsupported CHARACTER kind (2)"),
        (
            "integer(selected_int_kind(30)) :: n",
            "unsupported INTEGER kind (-1)",
        ),
        (
            "real(selected_real_kind(30)) :: x",
            "unsupported REAL kind (-1)",
        ),
        (
            "use iso_fortran_env\n  real(real128) :: q",
            "unsupported REAL kind (-1)",
        ),
        ("print *, 70000_3", "unsupported INTEGER kind (3)"),
        ("print *, 1.0_10", "unsupported REAL kind (10)"),
        ("print *, .true._3", "unsupported LOGICAL kind (3)"),
        ("print *, int(5, 16)", "unsupported INTEGER kind (16)"),
        (
            "print *, nint(2d0**40, 16)",
            "unsupported INTEGER kind (16)",
        ),
        ("print *, real(1.5d0, 3)", "unsupported REAL kind (3)"),
        (
            "print *, kind(real(1.0, kind=selected_real_kind(100)))",
            "unsupported REAL kind (-1)",
        ),
        (
            "print *, cmplx(1.0, 2.0, 16)",
            "unsupported COMPLEX kind (16)",
        ),
        (
            "print *, logical(.true., 3)",
            "unsupported LOGICAL kind (3)",
        ),
        ("print *, ichar('b', 3)", "unsupported INTEGER kind (3)"),
        ("print *, char(66, 2)", "unsupported CHARACTER kind (2)"),
        (
            "integer, parameter :: k = int(5, 16)",
            "unsupported INTEGER kind (16)",
        ),
        (
            "real(8), parameter :: x = 1.0_10",
            "unsupported REAL kind (10)",
        ),
        (
            "integer, parameter :: k = kind(.true._3)",
            "unsupported LOGICAL kind (3)",
        ),
    ];
    for (decl, msg) in cases {
        let src = format!("program p\n  {decl}\nend program\n");
        let errs = analyze(&src).expect_err(decl);
        assert!(errs.iter().any(|e| e.message == msg), "{decl}: {errs:?}");
    }
}
