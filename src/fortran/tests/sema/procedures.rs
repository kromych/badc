//! Procedures, interfaces, and defined assignment.

use super::*;

#[test]
fn one_argument_defined_assignment_does_not_panic() {
    let bad_assign = r#"
module m_bad_asgn
  type :: t
    integer :: x
  end type t
  interface assignment(=)
    module procedure one_arg
  end interface
contains
  subroutine one_arg(a)
    type(t), intent(out) :: a
    a%x = 1
  end subroutine one_arg
end module m_bad_asgn
program p
  use m_bad_asgn
  type(t) :: a, b
  a = b
end program p
"#;
    let _ = analyze(bad_assign);
}

#[test]
fn calls_of_names_that_are_not_procedures_rejected() {
    let cases: &[(&str, &str)] = &[
        (
            "call_of_variable_named_like_intrinsic_subroutine",
            r#"
program p
  implicit none
  integer :: cpu_time
  real :: t
  cpu_time = 1
  call cpu_time(t)
end program
"#,
        ),
        (
            "call_of_parameter_named_like_intrinsic_subroutine",
            r#"
program p
  implicit none
  integer, parameter :: cpu_time = 1
  real :: t
  call cpu_time(t)
end program
"#,
        ),
        (
            "call_of_derived_type_named_like_intrinsic_subroutine",
            r#"
program p
  implicit none
  type :: cpu_time
    integer :: a
  end type
  real :: t
  call cpu_time(t)
end program
"#,
        ),
        (
            "call_of_statement_function_named_like_intrinsic_subroutine",
            r#"
program p
  real :: cpu_time, x, t
  cpu_time(x) = x + 1.0
  call cpu_time(t)
end program
"#,
        ),
        (
            "call_of_main_program_name",
            r#"
program my_main
  call my_main()
end program
"#,
        ),
        (
            "function_reference_to_main_program_name",
            r#"
program my_main
  print *, my_main(1)
end program
"#,
        ),
        (
            "call_of_use_renamed_intrinsic_function",
            "module m\n  intrinsic :: dsin\nend module\nprogram p\n  use m, only: my_sin => dsin\n  call my_sin(0.0d0)\nend program\n",
        ),
        (
            "function_reference_to_use_renamed_intrinsic_subroutine",
            "module m\n  intrinsic :: cpu_time\nend module\nprogram p\n  use m, only: my_cpu => cpu_time\n  real :: x\n  x = my_cpu()\nend program\n",
        ),
        (
            "call_of_derived_type_and_generic_named_like_intrinsic_subroutine",
            "module m\n  type :: cpu_time\n    integer :: x\n  end type\n  interface cpu_time\n    module procedure make_ct\n  end interface\ncontains\n  type(cpu_time) function make_ct(a, b)\n    integer, intent(in) :: a, b\n    make_ct = cpu_time(a + b)\n  end function\nend module\nprogram p\n  use m\n  real :: t\n  call cpu_time(t)\nend program\n",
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
fn keyword_arguments_and_untyped_externals_through_implicit_interfaces_rejected() {
    let cases: &[(&str, &str)] = &[
        (
            "keyword_argument_to_implicit_interface_subroutine",
            r#"
program p
  call ext_sub(b=2, a=1)
end program
"#,
        ),
        (
            "keyword_argument_to_implicit_interface_function",
            r#"
program p
  real, external :: f
  print *, f(x=1)
end program
"#,
        ),
        (
            "untyped_external_under_implicit_none_referenced_as_function",
            "module m\n  implicit none\n  external :: sin\ncontains\n  real function f(x)\n    real, intent(in) :: x\n    f = sin(x)\n  end function\nend module\n",
        ),
        (
            "use_associated_untyped_external_referenced_as_function",
            "module m\n  implicit none\n  external :: foo\nend module\nprogram p\n  use m\n  print *, foo(1.0)\nend program\n",
        ),
        (
            "use_associated_untyped_external_referenced_in_contained_procedure",
            "module m\n  implicit none\n  external :: f\nend module\nprogram p\n  use m\ncontains\n  subroutine s()\n    print *, f(1.0)\n  end subroutine\nend program\n",
        ),
        (
            "host_untyped_external_referenced_under_local_implicit",
            "program p\n  implicit none\n  external :: f\ncontains\n  subroutine s()\n    implicit real (a-z)\n    print *, f(1.0)\n  end subroutine\nend program\n",
        ),
        (
            "reexported_untyped_external_referenced_in_module_procedure",
            "module m1\n  implicit none\n  external :: f\nend module\nmodule m2\n  use m1\ncontains\n  subroutine s()\n    print *, f(1.0)\n  end subroutine\nend module\n",
        ),
        (
            "module_untyped_external_referenced_under_local_implicit",
            "module m\n  implicit none\n  external :: f\ncontains\n  subroutine s()\n    implicit real (a-z)\n    print *, f(1.0)\n  end subroutine\nend module\n",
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
fn generic_names_shared_with_variables_or_abstract_interfaces_rejected() {
    let cases: &[(&str, &str)] = &[
        (
            "generic_named_like_module_variable",
            r#"
module m
  integer :: g = 1
  interface g
    module procedure s
  end interface
contains
  subroutine s()
  end subroutine
end module
"#,
        ),
        (
            "generic_named_like_module_parameter",
            r#"
module m
  integer, parameter :: g = 1
  interface g
    module procedure s
  end interface
contains
  subroutine s()
  end subroutine
end module
"#,
        ),
        (
            "generic_named_like_program_variable",
            r#"
program p
  integer :: g = 1
  interface g
    module procedure s
  end interface
contains
  subroutine s()
  end subroutine
end program
"#,
        ),
        (
            "generic_named_like_procedure_pointer",
            r#"
program p
  abstract interface
    subroutine s()
    end subroutine
  end interface
  procedure(s), pointer :: g
  interface g
    subroutine s2()
    end subroutine
  end interface
end program
"#,
        ),
        (
            "generic_named_like_dummy",
            r#"
subroutine sub(g)
  integer :: g
  interface g
    subroutine s()
    end subroutine
  end interface
end subroutine
"#,
        ),
        (
            "generic_named_like_block_variable",
            r#"
program p
  block
    integer :: g
    interface g
      subroutine s()
      end subroutine
    end interface
  end block
end program
"#,
        ),
        (
            "generic_named_like_abstract_interface_in_module",
            "module m\n  implicit none\n  abstract interface\n    subroutine f(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\n  interface f\n    module procedure impl\n  end interface\ncontains\n  subroutine impl(x)\n    integer, intent(in) :: x\n  end subroutine\nend module\n",
        ),
        (
            "generic_named_like_abstract_interface_in_program",
            "program p\n  implicit none\n  abstract interface\n    subroutine f(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\n  interface f\n    procedure impl\n  end interface\ncontains\n  subroutine impl(x)\n    integer, intent(in) :: x\n  end subroutine\nend program\n",
        ),
        (
            "generic_named_like_abstract_interface_in_block",
            "program p\n  implicit none\n  block\n    abstract interface\n      subroutine f(x)\n        integer, intent(in) :: x\n      end subroutine\n    end interface\n    interface f\n      procedure impl\n    end interface\n  end block\ncontains\n  subroutine impl(x)\n    integer, intent(in) :: x\n  end subroutine\nend program\n",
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
fn interface_blocks_with_invalid_generic_specs_or_members_rejected() {
    let cases: &[(&str, &str)] = &[
        (
            "assignment_interface_with_function_in_block",
            r#"
program p
  block
    interface assignment(=)
      integer function bad(a, b)
        integer :: a, b
      end function
    end interface
  end block
end program
"#,
        ),
        (
            "operator_interface_with_subroutine_in_block",
            r#"
program p
  block
    interface operator(.myop.)
      subroutine bad(a, b)
        integer, intent(in) :: a, b
      end subroutine
    end interface
  end block
end program
"#,
        ),
        (
            "abstract_interface_with_generic_name_in_module",
            r#"
module m
  abstract interface bad_gen
    subroutine s()
    end subroutine
  end interface
end module
"#,
        ),
        (
            "abstract_interface_with_operator_in_module",
            r#"
module m
  abstract interface operator(.bad.)
    integer function f(a, b)
      integer, intent(in) :: a, b
    end function
  end interface
end module
"#,
        ),
        (
            "module_procedure_statement_in_unnamed_interface",
            r#"
module m
  interface
    module procedure s
  end interface
contains
  subroutine s()
  end subroutine
end module
"#,
        ),
        (
            "module_procedure_statement_in_abstract_interface",
            r#"
module m
  abstract interface
    module procedure s
  end interface
contains
  subroutine s()
  end subroutine
end module
"#,
        ),
        (
            "generic_member_that_is_a_variable",
            r#"
module m
  integer :: x
  interface g
    module procedure x
  end interface
end module
"#,
        ),
        (
            "generic_member_that_does_not_exist",
            r#"
module m
  interface g
    module procedure does_not_exist
  end interface
end module
"#,
        ),
        (
            "generic_member_with_implicit_interface_external",
            r#"
module m
  real, external :: extf
  interface g
    procedure :: extf
  end interface
end module
"#,
        ),
        (
            "generic_member_with_implicit_interface_procedure_declaration",
            r#"
module m
  procedure(real) :: p_imp
  interface g
    procedure :: p_imp
  end interface
end module
"#,
        ),
        (
            "abstract_interface_with_generic_name_in_program",
            r#"
program p
  abstract interface bad_gen
    subroutine s()
    end subroutine
  end interface
end program
"#,
        ),
        (
            "abstract_interface_with_generic_name_in_block",
            r#"
program p
  block
    abstract interface bad_gen
      subroutine s()
      end subroutine
    end interface
  end block
end program
"#,
        ),
        (
            "generic_member_that_does_not_exist_in_block",
            r#"
program p
  block
    interface g
      procedure :: missing_proc
    end interface
  end block
end program
"#,
        ),
        (
            "module_procedure_statement_in_nested_unnamed_interface",
            "module m\n  interface\n    subroutine foo(x)\n      interface\n        module procedure g\n      end interface\n      integer :: x\n    end subroutine\n  end interface\nend module\n",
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
fn abstract_interfaces_referenced_as_procedures_rejected() {
    let cases: &[(&str, &str)] = &[
        (
            "call_of_abstract_interface",
            r#"
program p
  implicit none
  abstract interface
    subroutine proto(x)
      integer, intent(in) :: x
    end subroutine
  end interface
  call proto(1)
end program
"#,
        ),
        (
            "function_reference_to_abstract_interface",
            r#"
program p
  implicit none
  abstract interface
    integer function fproto(x)
      integer, intent(in) :: x
    end function
  end interface
  print *, fproto(1)
end program
"#,
        ),
        (
            "pointer_assignment_target",
            r#"
program p
  implicit none
  abstract interface
    subroutine proto(x)
      integer, intent(in) :: x
    end subroutine
  end interface
  procedure(proto), pointer :: fp
  fp => proto
end program
"#,
        ),
        (
            "pointer_initialization_target",
            r#"
program p
  implicit none
  abstract interface
    subroutine proto(x)
      integer, intent(in) :: x
    end subroutine
  end interface
  procedure(proto), pointer :: fp => proto
end program
"#,
        ),
        (
            "associated_target",
            r#"
program p
  implicit none
  abstract interface
    subroutine proto(x)
      integer, intent(in) :: x
    end subroutine
  end interface
  procedure(proto), pointer :: fp => null()
  print *, associated(fp, proto)
end program
"#,
        ),
        (
            "actual_argument",
            r#"
program p
  implicit none
  abstract interface
    subroutine proto(x)
      integer, intent(in) :: x
    end subroutine
  end interface
  call take(proto)
contains
  subroutine take(cb)
    procedure(proto) :: cb
    call cb(1)
  end subroutine
end program
"#,
        ),
        (
            "generic_member_in_program",
            r#"
program p
  implicit none
  abstract interface
    subroutine proto(x)
      integer, intent(in) :: x
    end subroutine
  end interface
  interface gen
    procedure :: proto
  end interface
end program
"#,
        ),
        (
            "generic_member_in_module",
            r#"
module m
  implicit none
  abstract interface
    subroutine proto(x)
      integer, intent(in) :: x
    end subroutine
  end interface
  interface gen
    procedure :: proto
  end interface
end module
"#,
        ),
        (
            "generic_member_in_block",
            r#"
program p
  implicit none
  block
    abstract interface
      subroutine proto(x)
        integer, intent(in) :: x
      end subroutine
    end interface
    interface gen
      procedure :: proto
    end interface
  end block
end program
"#,
        ),
        (
            "abstract_interface_named_like_dummy",
            r#"
subroutine s(f)
  abstract interface
    subroutine f()
    end subroutine
  end interface
end subroutine
"#,
        ),
        (
            "call_of_use_associated_abstract_interface",
            r#"
module m_abs
  implicit none
  abstract interface
    subroutine proto(x)
      integer, intent(in) :: x
    end subroutine
  end interface
end module
program p
  use m_abs
  implicit none
  call proto(1)
end program
"#,
        ),
        (
            "use_associated_abstract_interface_as_pointer_target",
            r#"
module m_abs2
  implicit none
  abstract interface
    subroutine proto(x)
      integer, intent(in) :: x
    end subroutine
  end interface
end module
program p
  use m_abs2
  implicit none
  procedure(proto), pointer :: fp
  fp => proto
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
fn non_procedures_and_undeclared_externals_as_procedure_targets_rejected() {
    let cases: &[(&str, &str)] = &[
        (
            "parameter_named_like_external_subroutine",
            r#"
subroutine foo()
end subroutine
program p
  implicit none
  abstract interface
    subroutine s()
    end subroutine
  end interface
  integer, parameter :: foo = 42
  procedure(s), pointer :: fp
  fp => foo
end program
"#,
        ),
        (
            "use_associated_variable_named_like_external_subroutine",
            r#"
subroutine foo()
end subroutine
module m_v
  integer :: foo = 1
end module
program p
  use m_v
  implicit none
  abstract interface
    subroutine s()
    end subroutine
  end interface
  procedure(s), pointer :: fp
  fp => foo
end program
"#,
        ),
        (
            "host_variable_named_like_external_subroutine",
            r#"
subroutine foo()
end subroutine
program p
  implicit none
  integer :: foo
  foo = 1
  call inner()
contains
  subroutine inner()
    abstract interface
      subroutine s()
      end subroutine
    end interface
    procedure(s), pointer :: fp
    fp => foo
  end subroutine
end program
"#,
        ),
        (
            "derived_type_named_like_external_subroutine",
            r#"
subroutine foo()
end subroutine
program p
  implicit none
  abstract interface
    subroutine s()
    end subroutine
  end interface
  type :: foo
    integer :: a
  end type
  procedure(s), pointer :: fp
  fp => foo
end program
"#,
        ),
        (
            "statement_function_named_like_external_subroutine",
            r#"
subroutine foo()
end subroutine
program p
  implicit none
  abstract interface
    subroutine s()
    end subroutine
  end interface
  integer :: foo, x
  procedure(s), pointer :: fp
  foo(x) = x + 1
  fp => foo
end program
"#,
        ),
        (
            "generic_without_same_named_specific",
            r#"
subroutine foo()
end subroutine
module m_g
  interface foo
    module procedure s1
  end interface
contains
  subroutine s1()
  end subroutine
end module
program p
  use m_g
  implicit none
  abstract interface
    subroutine s()
    end subroutine
  end interface
  procedure(s), pointer :: fp
  fp => foo
end program
"#,
        ),
        (
            "main_program_named_like_external_subroutine",
            r#"
subroutine foo()
end subroutine
program foo
  implicit none
  abstract interface
    subroutine s()
    end subroutine
  end interface
  procedure(s), pointer :: fp
  fp => foo
end program foo
"#,
        ),
        (
            "undeclared_external_under_implicit_none_as_pointer_target",
            r#"
subroutine secret()
end subroutine
program p
  implicit none
  abstract interface
    subroutine s()
    end subroutine
  end interface
  procedure(s), pointer :: fp
  fp => secret
end program
"#,
        ),
        (
            "undeclared_external_under_implicit_none_as_associated_target",
            r#"
subroutine secret()
end subroutine
program p
  implicit none
  abstract interface
    subroutine s()
    end subroutine
  end interface
  procedure(s), pointer :: fp => null()
  print *, associated(fp, secret)
end program
"#,
        ),
        (
            "undeclared_external_under_implicit_none_as_actual_argument",
            r#"
subroutine secret()
end subroutine
program p
  implicit none
  abstract interface
    subroutine s()
    end subroutine
  end interface
  call take(secret)
contains
  subroutine take(cb)
    procedure(s) :: cb
    call cb()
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
fn procedure_declarations_naming_unusable_interfaces_rejected() {
    let cases: &[(&str, &str)] = &[
        (
            "undefined_interface_in_module",
            r#"
module m
  procedure(no_such_iface), pointer :: fp
end module
"#,
        ),
        (
            "undefined_interface_in_program",
            r#"
program p
  procedure(no_such_iface), pointer :: fp
end program
"#,
        ),
        (
            "undefined_interface_in_block",
            r#"
program p
  block
    procedure(no_such_iface) :: g
  end block
end program
"#,
        ),
        (
            "implicit_interface_external",
            r#"
program p
  real, external :: f
  procedure(f), pointer :: fp
end program
"#,
        ),
        (
            "dummy_hiding_host_abstract_interface",
            "module m\n  abstract interface\n    subroutine f()\n    end subroutine\n  end interface\ncontains\n  subroutine bar(f)\n    procedure(f), pointer :: p\n    p => null()\n  end subroutine\nend module\n",
        ),
        (
            "block_generic_hiding_host_abstract_interface",
            "program p\n  abstract interface\n    subroutine f(x)\n      integer :: x\n    end subroutine\n  end interface\n  block\n    interface f\n      procedure :: g\n    end interface\n    procedure(f), pointer :: fp\n  end block\ncontains\n  subroutine g(x)\n    integer :: x\n  end subroutine\nend program\n",
        ),
        (
            "internal_procedure_generic_hiding_host_abstract_interface",
            "program p\n  abstract interface\n    subroutine f(x)\n      integer :: x\n    end subroutine\n  end interface\n  call h()\ncontains\n  subroutine g(x)\n    integer :: x\n  end subroutine\n  subroutine h()\n    interface f\n      procedure :: g\n    end interface\n    procedure(f), pointer :: fp\n  end subroutine\nend program\n",
        ),
        (
            "submodule_generic_hiding_parent_abstract_interface",
            "module m\n  abstract interface\n    subroutine f(x)\n      integer :: x\n    end subroutine\n  end interface\n  interface\n    module subroutine run()\n    end subroutine\n  end interface\nend module\nsubmodule (m) sm\n  interface f\n    module procedure g\n  end interface\n  procedure(f), pointer :: fp\ncontains\n  subroutine g(x)\n    integer :: x\n  end subroutine\n  module subroutine run()\n  end subroutine\nend submodule\n",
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
fn dummy_procedure_declared_twice_in_interface_body_rejected() {
    let cases: &[(&str, &str)] = &[
        (
            "type_declaration_and_interface_body",
            "program p\n  implicit none\n  interface\n    subroutine s(f)\n      integer :: f\n      interface\n        subroutine f()\n        end subroutine\n      end interface\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "two_interface_bodies",
            "program p\n  implicit none\n  interface\n    subroutine s(f)\n      interface\n        subroutine f()\n        end subroutine\n        subroutine f()\n        end subroutine\n      end interface\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "interface_body_with_module_prefix",
            "program p\n  implicit none\n  interface\n    subroutine s(f)\n      interface\n        module subroutine f()\n        end subroutine\n      end interface\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "type_declaration_and_procedure_declaration",
            "program p\n  implicit none\n  interface\n    subroutine s(f)\n      integer :: f\n      procedure() :: f\n    end subroutine\n  end interface\nend program\n",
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
fn character_length_mismatch_for_allocatable_and_pointer_dummies_rejected() {
    let cases: &[(&str, &str)] = &[
        (
            "fixed_length_actual_for_deferred_length_allocatable_intent_out",
            "module m\ncontains\n  subroutine s(c)\n    character(len=:), allocatable, intent(out) :: c\n    c = 'hello'\n  end subroutine\nend module\nprogram p\n  use m\n  character(len=5), allocatable :: a\n  call s(a)\nend program\n",
        ),
        (
            "deferred_length_actual_for_fixed_length_allocatable_intent_out",
            "module m\ncontains\n  subroutine s(c)\n    character(len=5), allocatable, intent(out) :: c\n    allocate(c)\n    c = 'hello'\n  end subroutine\nend module\nprogram p\n  use m\n  character(len=:), allocatable :: a\n  call s(a)\nend program\n",
        ),
        (
            "fixed_length_actual_for_deferred_length_allocatable_intent_in",
            "module m\ncontains\n  subroutine s(c)\n    character(len=:), allocatable, intent(in) :: c\n  end subroutine\nend module\nprogram p\n  use m\n  character(len=5), allocatable :: a\n  call s(a)\nend program\n",
        ),
        (
            "fixed_length_actual_for_deferred_length_pointer",
            "module m\ncontains\n  subroutine s(c)\n    character(len=:), pointer :: c\n  end subroutine\nend module\nprogram p\n  use m\n  character(len=5), pointer :: a\n  call s(a)\nend program\n",
        ),
        (
            "deferred_length_actual_for_fixed_length_pointer_intent_inout",
            "module m\ncontains\n  subroutine s(c)\n    character(len=5), pointer, intent(inout) :: c\n  end subroutine\nend module\nprogram p\n  use m\n  character(len=:), pointer :: a\n  call s(a)\nend program\n",
        ),
        (
            "fixed_length_array_for_deferred_length_allocatable_array",
            "module m\ncontains\n  subroutine s(c)\n    character(len=:), allocatable, intent(inout) :: c(:)\n  end subroutine\nend module\nprogram p\n  use m\n  character(len=5), allocatable :: a(:)\n  call s(a)\nend program\n",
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
fn bind_c_procedure_declarations_rejected() {
    assert_rejected(&[
        (
            "bind_c_on_internal_subprogram",
            "program p\n  call inner()\ncontains\n  subroutine inner() bind(c)\n  end subroutine\nend program\n",
        ),
        (
            "bind_c_name_on_two_procedure_pointers",
            "module m\n  procedure(), pointer, bind(c, name='dup') :: f, g\nend module\n",
        ),
        (
            "local_ext_bad_bind_c_name",
            r#"
program p
  integer, external, bind(c, name="123!") :: f
end program
"#,
        ),
        (
            "local_ext_multi_bind_c_name",
            r#"
program p
  integer, external, bind(c, name="f") :: f, g
end program
"#,
        ),
        (
            "block_ext_multi_bind_c_name",
            r#"
program p
  block
    integer, external, bind(c, name="f") :: f, g
  end block
end program
"#,
        ),
    ]);
}

#[test]
fn procedure_declaration_attributes_and_result_types_rejected() {
    assert_rejected(&[
        (
            "proc_value_dummy",
            r#"
subroutine s(f)
  procedure(), value :: f
end subroutine
"#,
        ),
        (
            "proc_value_local",
            r#"
program p
  procedure(), value :: f
end program
"#,
        ),
        (
            "mod_proc_ptr_then_ext",
            r#"
module m
  procedure(), pointer :: p
  external :: p
end module
"#,
        ),
        (
            "mod_ext_then_proc_ptr",
            r#"
module m
  external :: p
  procedure(), pointer :: p
end module
"#,
        ),
        (
            "mod_ext_deferred_char",
            r#"
module m
  character(len=:), external :: f
end module
"#,
        ),
        (
            "mod_proc_deferred_char",
            r#"
module m
  procedure(character(len=:)) :: f
end module
"#,
        ),
        (
            "mod_ext_dyn_char",
            r#"
module m
  integer :: n
  character(len=n), external :: f
end module
"#,
        ),
        (
            "local_ext_deferred_char",
            r#"
program p
  character(len=:), external :: f
end program
"#,
        ),
        (
            "local_proc_deferred_char",
            r#"
program p
  procedure(character(len=:)) :: f
end program
"#,
        ),
        (
            "block_ext_deferred_char",
            r#"
program p
  block
    character(len=:), external :: f
  end block
end program
"#,
        ),
        (
            "block_proc_deferred_char",
            r#"
program p
  block
    procedure(character(len=:)) :: f
  end block
end program
"#,
        ),
    ]);
    // These parse and fail in semantic analysis.
    for (label, src) in [
        (
            "iface_ext_deferred_char",
            "program p\n  interface\n    subroutine s1(f)\n      character(len=:), external :: f\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "iface_proc_deferred_char",
            "program p\n  interface\n    subroutine s2(f)\n      procedure(character(len=:)) :: f\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "iface_proc_unknown_type",
            "program p\n  interface\n    subroutine s3(f)\n      procedure(type(no_such_t)) :: f\n    end subroutine\n  end interface\nend program\n",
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
fn contained_subprogram_name_collisions_rejected() {
    assert_rejected(&[
        (
            "mod_dup_contains",
            r#"
module m
contains
  subroutine f()
  end subroutine
  subroutine f()
  end subroutine
end module
"#,
        ),
        (
            "mod_contains_var_collision",
            r#"
module m
  integer :: x
contains
  subroutine x()
  end subroutine
end module
"#,
        ),
        (
            "int_dup_contains",
            r#"
program p
contains
  subroutine f()
  end subroutine
  subroutine f()
  end subroutine
end program
"#,
        ),
        (
            "int_contains_local_collision",
            r#"
program p
  integer :: f
  f = 1
contains
  subroutine f()
  end subroutine
end program
"#,
        ),
        (
            "int_contains_dummy_collision",
            r#"
subroutine s(f)
  integer :: f
  f = 1
contains
  subroutine f()
  end subroutine
end subroutine
"#,
        ),
        (
            "mod_module_sub_var_collision",
            r#"
module m
  integer :: foo
contains
  module subroutine foo()
  end subroutine
end module
"#,
        ),
        (
            "mod_ext_contains_collision",
            r#"
module m
  integer, external :: f
contains
  subroutine f()
  end subroutine
end module
"#,
        ),
        (
            "prog_attr_only_contains_collision",
            r#"
program p
  dimension f(5)
  f = 1
contains
  subroutine f()
  end subroutine
end program
"#,
        ),
        (
            "mod_iface_contains_collision",
            r#"
module m
  interface
    subroutine foo()
    end subroutine
  end interface
contains
  subroutine foo()
  end subroutine
end module
"#,
        ),
        (
            "prog_iface_contains_collision",
            r#"
program p
  interface
    subroutine foo()
    end subroutine
  end interface
contains
  subroutine foo()
  end subroutine
end program
"#,
        ),
    ]);
    // These parse and fail in semantic analysis.
    for (label, src) in [
        (
            "mod_dim_contains",
            "module m\n  dimension :: foo(10)\ncontains\n  subroutine foo()\n  end subroutine\nend module\n",
        ),
        (
            "mod_common_contains",
            "module m\n  common /blk/ foo\ncontains\n  subroutine foo()\n  end subroutine\nend module\n",
        ),
        (
            "proc_ptr_contains",
            "program p\n  procedure(real), pointer :: foo\ncontains\n  subroutine foo()\n  end subroutine\nend program\n",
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
fn interface_body_name_conflicts_rejected() {
    assert_rejected(&[
        (
            "block_iface_before_var",
            r#"
program p
  block
    interface
      subroutine f()
      end subroutine
    end interface
    integer :: f
  end block
end program
"#,
        ),
        (
            "block_iface_before_param",
            r#"
program p
  block
    interface
      subroutine f()
      end subroutine
    end interface
    integer, parameter :: f = 1
  end block
end program
"#,
        ),
        (
            "block_iface_before_proc_ptr",
            r#"
program p
  block
    interface
      subroutine f()
      end subroutine
    end interface
    procedure(f), pointer :: f
  end block
end program
"#,
        ),
        (
            "block_iface_before_ext",
            r#"
program p
  block
    interface
      subroutine f()
      end subroutine
    end interface
    external :: f
  end block
end program
"#,
        ),
        (
            "block_iface_before_intr",
            r#"
program p
  block
    interface
      subroutine f()
      end subroutine
    end interface
    intrinsic :: f
  end block
end program
"#,
        ),
        (
            "block_iface_before_save",
            r#"
program p
  block
    interface
      subroutine f()
      end subroutine
    end interface
    save :: f
  end block
end program
"#,
        ),
        (
            "block_iface_before_dim",
            r#"
program p
  block
    interface
      subroutine f()
      end subroutine
    end interface
    dimension :: f(5)
  end block
end program
"#,
        ),
        (
            "block_iface_before_data",
            r#"
program p
  block
    interface
      subroutine f()
      end subroutine
    end interface
    data f /1/
  end block
end program
"#,
        ),
        (
            "mod_ext_iface_body",
            r#"
module m
  real, external :: f
  interface
    integer function f()
    end function
  end interface
end module
"#,
        ),
        (
            "proc_ext_iface_body",
            r#"
program p
  external :: f
  interface
    subroutine f()
    end subroutine
  end interface
end program
"#,
        ),
        (
            "block_ext_iface_body",
            r#"
program p
  block
    external :: f
    interface
      subroutine f()
      end subroutine
    end interface
  end block
end program
"#,
        ),
        (
            "iface_collides_sub",
            r#"
subroutine s()
  interface
    subroutine s()
    end subroutine
  end interface
end subroutine
"#,
        ),
        (
            "proc_collides_sub",
            r#"
subroutine s()
  procedure() :: s
end subroutine
"#,
        ),
        (
            "iface_collides_result",
            r#"
function f() result(r)
  interface
    subroutine r()
    end subroutine
  end interface
  r = 1.0
end function
"#,
        ),
        (
            "proc_ptr_collides_func_with_result",
            r#"
function f() result(r)
  real :: r
  procedure(real), pointer :: f
  r = 1.0
end function
"#,
        ),
        (
            "non_ptr_proc_collides_result",
            r#"
function f() result(r)
  procedure(real) :: r
  r = 1.0
end function
"#,
        ),
    ]);
    // These parse and fail in semantic analysis.
    for (label, src) in [
        (
            "blk_var_iface",
            "program p\n  block\n    integer :: b\n    interface\n      subroutine b()\n      end subroutine\n    end interface\n  end block\nend program\n",
        ),
        (
            "mod_dup_iface_body",
            "module m\n  interface\n    subroutine f()\n    end subroutine\n    subroutine f()\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "prog_proc_iface_conflict",
            "program p\n  procedure(real) :: f\n  interface\n    real function f()\n    end function\n  end interface\nend program\n",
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
fn interface_body_dummy_and_result_declarations_rejected() {
    for (label, src) in [
        (
            "iface_imp_none_dummy",
            "module m\n  interface\n    subroutine s(x)\n      implicit none\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_imp_none_result",
            "module m\n  interface\n    function f()\n      implicit none\n    end function\n  end interface\nend module\n",
        ),
        (
            "iface_intr_dummy",
            "module m\n  interface\n    subroutine s(g)\n      real, intrinsic :: g\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_intr_result",
            "module m\n  interface\n    function f()\n      real, intrinsic :: f\n    end function\n  end interface\nend module\n",
        ),
        (
            "iface_ext_and_intr",
            "module m\n  interface\n    subroutine s()\n      real, external, intrinsic :: h\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "proc_intr_dummy",
            "module m\ncontains\n  subroutine s(g)\n    real, intrinsic :: g\n  end subroutine\nend module\n",
        ),
        (
            "proc_intr_result",
            "module m\ncontains\n  function f()\n    real, intrinsic :: f\n  end function\nend module\n",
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
fn function_result_redeclarations_rejected() {
    assert_rejected(&[
        (
            "header_ret_kind_shadowed_by_var",
            "module m\n  integer, parameter :: k = 4\ncontains\n  real(kind=k) function f(x) result(r)\n    integer :: k\n    real(kind=kind(r)) :: x\n    k = 1\n    r = x\n  end function\nend module\n",
        ),
        (
            "redecl_result_typedecl",
            "integer function f() result(r)\n  real :: r\n  r = 1.5\nend function\n",
        ),
        (
            "redecl_result_typedecl_after_kind",
            "real(8) function f(x) result(r)\n  real(kind=kind(r)) :: x\n  integer :: r\n  r = 1\nend function\n",
        ),
        (
            "redecl_result_proc_ptr",
            "integer function f() result(r)\n  abstract interface\n    subroutine s()\n    end subroutine\n  end interface\n  procedure(s), pointer :: r\nend function\n",
        ),
        (
            "redecl_result_in_iface_body",
            "program p\n  interface\n    integer function f() result(r)\n      real :: r\n    end function\n  end interface\nend program\n",
        ),
        (
            "redecl_result_proc_ptr_in_iface_body",
            "program p\n  interface\n    integer function f() result(r)\n      abstract interface\n        subroutine s()\n        end subroutine\n      end interface\n      procedure(s), pointer :: r\n    end function\n  end interface\nend program\n",
        ),
    ]);
}

#[test]
fn alternate_returns_and_actual_argument_order_rejected() {
    assert_rejected(&[
        (
            "alt_wrong_pos",
            r#"
program p
  call s(*10, 42)
  stop
10 continue
contains
  subroutine s(x, *)
    integer, intent(in) :: x
    if (x > 0) return 1
  end subroutine
end program
"#,
        ),
        (
            "alt_after_kw",
            r#"
program p
  call s(x=42, *10)
  stop
10 continue
contains
  subroutine s(x, *)
    integer, intent(in) :: x
    if (x > 0) return 1
  end subroutine
end program
"#,
        ),
        (
            "alt_omitted_before_alt",
            r#"
program p
  call s(*10)
  stop
10 continue
contains
  subroutine s(x, *)
    integer, intent(in), optional :: x
    if (present(x)) return 1
  end subroutine
end program
"#,
        ),
        (
            "alt_generic_mismatch",
            r#"
program p
  interface g
    subroutine s1(x, *)
      integer, intent(in) :: x
    end subroutine
  end interface
  call g(*10, 1)
  stop
10 continue
end program
"#,
        ),
        (
            "generic_pos_after_kw",
            r#"
program p
  interface g
    subroutine s1(x, y)
      integer, intent(in) :: x, y
    end subroutine
  end interface
  call g(y=2, 1)
end program
"#,
        ),
    ]);
    // These parse and fail in semantic analysis.
    for (label, src) in [
        (
            "alt_return_extra",
            "module m\ncontains\n  subroutine s(x)\n    integer, intent(in) :: x\n  end subroutine\nend module\nprogram p\n  use m\n  call s(1, *10)\n10 continue\nend program\n",
        ),
        (
            "alt_return_missing",
            "subroutine s(x, *, *)\n  integer, intent(in) :: x\nend subroutine\nprogram p\n  call s(1, *10)\n10 continue\nend program\n",
        ),
        (
            "alt_return_generic_mismatch",
            "module m\n  interface g\n    module procedure s0\n  end interface\ncontains\n  subroutine s0(x)\n    integer, intent(in) :: x\n  end subroutine\nend module\nprogram p\n  use m\n  call g(1, *10)\n10 continue\nend program\n",
        ),
        (
            "alt_return_intrinsic_sub",
            "program p\n  real :: r\n  call random_number(r, *10)\n10 continue\nend program\n",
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
fn procedure_actual_arguments_and_pointer_targets_rejected() {
    assert_rejected(&[
        (
            "paren_proc_ptr_actual",
            "subroutine s(pp)\n  interface\n    subroutine f()\n    end subroutine\n    subroutine takes_dp(p)\n      interface\n        subroutine f()\n        end subroutine\n      end interface\n      procedure(f) :: p\n    end subroutine\n  end interface\n  procedure(f), pointer :: pp\n  call takes_dp((pp))\nend subroutine\n",
        ),
        (
            "paren_dummy_proc_actual",
            "subroutine s(dp)\n  interface\n    subroutine f()\n    end subroutine\n    subroutine takes_dp(p)\n      interface\n        subroutine f()\n        end subroutine\n      end interface\n      procedure(f) :: p\n    end subroutine\n  end interface\n  procedure(f) :: dp\n  call takes_dp((dp))\nend subroutine\n",
        ),
        (
            "paren_base_proc_comp_actual",
            "subroutine s(b)\n  abstract interface\n    subroutine f()\n    end subroutine\n  end interface\n  type :: box\n    procedure(f), pointer, nopass :: fp => null()\n  end type\n  interface\n    subroutine takes_dp(p)\n      interface\n        subroutine f()\n        end subroutine\n      end interface\n      procedure(f) :: p\n    end subroutine\n  end interface\n  type(box) :: b\n  call takes_dp((b)%fp)\nend subroutine\n",
        ),
    ]);
    // These parse and fail in semantic analysis.
    for (label, src) in [
        (
            "intr_ptr_shape",
            "program p\n  intrinsic :: shape\n  procedure(), pointer :: fp\n  fp => shape\nend program\n",
        ),
        (
            "intr_ptr_reshape",
            "program p\n  intrinsic :: reshape\n  procedure(), pointer :: fp\n  fp => reshape\nend program\n",
        ),
        (
            "intr_ptr_associated",
            "program p\n  intrinsic :: associated\n  procedure(), pointer :: fp\n  fp => associated\nend program\n",
        ),
        (
            "intr_arg_max",
            "program p\n  intrinsic :: max\n  call take_fn(max)\ncontains\n  subroutine take_fn(f)\n    external :: f\n  end subroutine\nend program\n",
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
fn generic_interface_specific_procedures_rejected() {
    assert_rejected(&[
        (
            "dummy_proc_in_generic_iface",
            "subroutine s(f)\n  implicit none\n  abstract interface\n    integer function iface(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  procedure(iface) :: f\n  interface g\n    procedure f\n  end interface\n  print *, g(1)\nend subroutine\n",
        ),
        (
            "dummy_proc_in_block_generic_iface",
            "subroutine s(f)\n  implicit none\n  abstract interface\n    integer function iface(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  procedure(iface) :: f\n  block\n    interface g\n      procedure f\n    end interface\n    print *, g(1)\n  end block\nend subroutine\n",
        ),
        (
            "dummy_proc_body_in_generic_iface",
            "subroutine caller(f, x)\n  integer, intent(in) :: x\n  interface g\n    integer function f(a)\n      integer, intent(in) :: a\n    end function\n  end interface\n  print *, g(x)\nend subroutine\n",
        ),
        (
            "dummy_proc_body_in_generic_op_iface",
            "subroutine caller(f, x)\n  integer, intent(in) :: x\n  interface operator(.myop.)\n    integer function f(a)\n      integer, intent(in) :: a\n    end function\n  end interface\n  print *, .myop. x\nend subroutine\n",
        ),
        (
            "dummy_proc_body_in_iface_sig",
            "program p\n  interface\n    subroutine caller(f, x)\n      integer, intent(in) :: x\n      interface g\n        integer function f(a)\n          integer, intent(in) :: a\n        end function\n      end interface\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "iface_body_generic_dummy_proc",
            "module m\n  interface\n    subroutine outer(dp)\n      interface\n        subroutine dp(x)\n          integer, intent(in) :: x\n        end subroutine\n      end interface\n      interface g\n        procedure :: dp\n      end interface\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_generic_proc_ptr",
            "module m\n  interface\n    subroutine outer(pp)\n      abstract interface\n        subroutine dp(x)\n          integer, intent(in) :: x\n        end subroutine\n      end interface\n      procedure(dp), pointer :: pp\n      interface g\n        procedure :: pp\n      end interface\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_generic_missing",
            "module m\n  interface\n    subroutine outer()\n      interface g\n        procedure :: bogus_missing\n      end interface\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_generic_var",
            "module m\n  interface\n    subroutine outer()\n      integer :: not_a_proc\n      interface g\n        procedure :: not_a_proc\n      end interface\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_generic_implicit_ext",
            "module m\n  interface\n    subroutine outer()\n      external :: imp_ext\n      interface g\n        procedure :: imp_ext\n      end interface\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_generic_mod_pp",
            "module m\n  abstract interface\n    subroutine ai()\n    end subroutine\n  end interface\n  procedure(ai), pointer :: mod_pp\n  interface\n    subroutine outer()\n      interface g\n        procedure :: mod_pp\n      end interface\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_generic_abstract_iface",
            "module m\n  interface\n    subroutine outer()\n      abstract interface\n        subroutine ai()\n        end subroutine\n      end interface\n      interface g\n        procedure :: ai\n      end interface\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_generic_conflicts_dummy",
            "program p\n  implicit none\n  interface\n    subroutine h(f)\n      integer :: f\n      interface f\n        subroutine g()\n        end subroutine\n      end interface\n    end subroutine\n  end interface\nend program\n",
        ),
    ]);
    // These parse and fail in semantic analysis.
    for (label, src) in [
        (
            "mod_proc_ptr_in_generic",
            "module m\n  abstract interface\n    subroutine si(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\n  procedure(si), pointer :: pp => null()\n  interface g\n    procedure :: pp\n  end interface\nend module\n",
        ),
        (
            "prog_proc_ptr_in_generic",
            "program p\n  abstract interface\n    subroutine si(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\n  procedure(si), pointer :: pp => null()\n  interface g\n    procedure :: pp\n  end interface\nend program\n",
        ),
        (
            "blk_proc_ptr_in_generic",
            "program p\n  abstract interface\n    subroutine si(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\n  block\n    procedure(si), pointer :: pp => null()\n    interface g\n      procedure :: pp\n    end interface\n  end block\nend program\n",
        ),
        (
            "iface_generic_conflicts_result",
            "program p\n  implicit none\n  interface\n    integer function h1() result(r)\n      interface r\n        subroutine g()\n        end subroutine\n      end interface\n    end function\n  end interface\nend program\n",
        ),
        (
            "iface_generic_conflicts_fn_name",
            "program p\n  implicit none\n  interface\n    integer function h2()\n      interface h2\n        subroutine g()\n        end subroutine\n      end interface\n    end function\n  end interface\nend program\n",
        ),
        (
            "iface_generic_conflicts_use_abstract",
            "module m_abs\n  abstract interface\n    subroutine af()\n    end subroutine\n  end interface\nend module\nprogram p\n  implicit none\n  interface\n    subroutine h3()\n      use m_abs, only: af\n      interface af\n        subroutine g()\n        end subroutine\n      end interface\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "iface_generic_conflicts_proc_ptr",
            "program p\n  implicit none\n  interface\n    subroutine h4()\n      procedure(), pointer :: fp\n      interface fp\n        subroutine g()\n        end subroutine\n      end interface\n    end subroutine\n  end interface\nend program\n",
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
fn defined_operator_and_assignment_procedures_rejected() {
    assert_rejected(&[
        (
            "parenthesized_pointer_operand_of_defined_operator",
            "module m\n  type :: box\n    integer :: v\n  end type\n  interface operator(.peek.)\n    module procedure peek_p\n  end interface\ncontains\n  integer function peek_p(p)\n    type(box), pointer, intent(in) :: p\n    peek_p = p%v\n  end function\nend module\nprogram p\n  use m\n  type(box), target :: b = box(5)\n  type(box), pointer :: bp\n  bp => b\n  print *, .peek. (bp)\nend program\n",
        ),
        (
            "operator_dummy_proc",
            "module m\n  interface operator(.op.)\n    module procedure bad_op\n  end interface\ncontains\n  integer function bad_op(p)\n    interface\n      subroutine f()\n      end subroutine\n    end interface\n    procedure(f) :: p\n    bad_op = 1\n  end function\nend module\n",
        ),
        (
            "operator_optional_dummy",
            "module m\n  type :: t\n    integer :: x\n  end type\n  interface operator(.op.)\n    module procedure bad_op\n  end interface\ncontains\n  integer function bad_op(a)\n    type(t), intent(in), optional :: a\n    bad_op = 1\n  end function\nend module\n",
        ),
        (
            "assignment_dummy_proc",
            "module m\n  interface assignment(=)\n    module procedure bad_asgn\n  end interface\ncontains\n  subroutine bad_asgn(lhs, rhs)\n    interface\n      subroutine f()\n      end subroutine\n    end interface\n    procedure(f) :: lhs\n    integer, intent(in) :: rhs\n  end subroutine\nend module\n",
        ),
        (
            "operator_intent_inout",
            "module m\n  type :: t\n    integer :: x\n  end type\n  interface operator(.bad.)\n    module procedure bad_op\n  end interface\ncontains\n  integer function bad_op(a)\n    type(t), intent(inout) :: a\n    bad_op = a%x\n  end function\nend module\n",
        ),
        (
            "operator_missing_intent",
            "module m\n  type :: t\n    integer :: x\n  end type\n  interface operator(.bad.)\n    module procedure bad_op\n  end interface\ncontains\n  integer function bad_op(a)\n    type(t) :: a\n    bad_op = a%x\n  end function\nend module\n",
        ),
        (
            "operator_assumed_char_result",
            "module m\n  type :: t\n    integer :: x\n  end type\n  interface operator(.bad.)\n    module procedure bad_op\n  end interface\ncontains\n  character(len=*) function bad_op(a)\n    type(t), intent(in) :: a\n    bad_op = 'x'\n  end function\nend module\n",
        ),
        (
            "assignment_lhs_intent_in",
            "module m\n  type :: t\n    integer :: x\n  end type\n  interface assignment(=)\n    module procedure bad_asgn\n  end interface\ncontains\n  subroutine bad_asgn(lhs, rhs)\n    type(t), intent(in) :: lhs\n    integer, intent(in) :: rhs\n  end subroutine\nend module\n",
        ),
        (
            "assignment_rhs_intent_out",
            "module m\n  type :: t\n    integer :: x\n  end type\n  interface assignment(=)\n    module procedure bad_asgn\n  end interface\ncontains\n  subroutine bad_asgn(lhs, rhs)\n    type(t), intent(out) :: lhs\n    integer, intent(out) :: rhs\n    lhs%x = 1\n    rhs = 2\n  end subroutine\nend module\n",
        ),
        (
            "iface_body_bad_assignment",
            "program p\n  implicit none\n  interface\n    subroutine h()\n      interface assignment(=)\n        subroutine bad_assign(x)\n          integer, intent(out) :: x\n        end subroutine\n      end interface\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "iface_body_bad_operator",
            "program p\n  implicit none\n  interface\n    subroutine h()\n      interface operator(.op.)\n        subroutine bad_op(x)\n          integer, intent(in) :: x\n        end subroutine\n      end interface\n    end subroutine\n  end interface\nend program\n",
        ),
    ]);
}

#[test]
fn elemental_procedures_rejected_as_procedure_pointers_and_dummies() {
    assert_rejected(&[
        (
            "module_procedure_pointer_with_elemental_interface",
            r#"
module m
  implicit none
  procedure(inc), pointer :: fp => null()
contains
  elemental integer function inc(x)
    integer, intent(in) :: x
    inc = x + 1
  end function
end module
"#,
        ),
        (
            "local_procedure_pointer_with_elemental_interface",
            r#"
program p
  implicit none
  procedure(inc), pointer :: fp => null()
  fp => inc
contains
  elemental integer function inc(x)
    integer, intent(in) :: x
    inc = x + 1
  end function
end program
"#,
        ),
        (
            "block_procedure_pointer_with_elemental_interface",
            r#"
program p
  implicit none
  block
    procedure(inc), pointer :: fp => null()
  end block
contains
  elemental integer function inc(x)
    integer, intent(in) :: x
    inc = x + 1
  end function
end program
"#,
        ),
        (
            "dummy_procedure_with_elemental_procedure_interface",
            r#"
module m
  implicit none
  abstract interface
    elemental integer function ef(x)
      integer, intent(in) :: x
    end function
  end interface
contains
  subroutine take_elem(f)
    procedure(ef) :: f
  end subroutine
end module
"#,
        ),
        (
            "dummy_procedure_with_elemental_interface_body",
            r#"
subroutine elem_iface_dummy(f)
  interface
    elemental integer function f(x)
      integer, intent(in) :: x
    end function
  end interface
end subroutine
"#,
        ),
        (
            "elemental_procedure_as_actual_argument",
            r#"
module m
  implicit none
  abstract interface
    integer function f1(x)
      integer, intent(in) :: x
    end function
  end interface
contains
  elemental integer function inc(x)
    integer, intent(in) :: x
    inc = x + 1
  end function
  integer function apply(f, v)
    procedure(f1) :: f
    integer, intent(in) :: v
    apply = f(v)
  end function
  integer function bad()
    bad = apply(inc, 3)
  end function
end module
"#,
        ),
        (
            "elemental_procedure_as_pointer_target",
            r#"
module m
  implicit none
  abstract interface
    integer function f1(x)
      integer, intent(in) :: x
    end function
  end interface
contains
  elemental integer function inc(x)
    integer, intent(in) :: x
    inc = x + 1
  end function
  subroutine bad()
    procedure(f1), pointer :: fp => null()
    fp => inc
  end subroutine
end module
"#,
        ),
        (
            "external_elemental_function_as_pointer_target",
            r#"
elemental integer function ext_elem(x)
  integer, intent(in) :: x
  ext_elem = x + 1
end function

program p
  implicit none
  abstract interface
    integer function f1(x)
      integer, intent(in) :: x
    end function
  end interface
  integer, external :: ext_elem
  procedure(f1), pointer :: fp => null()
  fp => ext_elem
end program
"#,
        ),
        (
            "chained_elem_dummy_in_iface",
            "program p\n  implicit none\n  interface\n    subroutine outer(f)\n      interface\n        elemental real function e(x)\n          real, intent(in) :: x\n        end function\n      end interface\n      procedure(e) :: mid\n      procedure(mid) :: f\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "chained_elem_ptr_in_iface",
            "program p\n  implicit none\n  interface\n    subroutine outer(fp)\n      interface\n        elemental real function e(x)\n          real, intent(in) :: x\n        end function\n      end interface\n      procedure(e) :: mid\n      procedure(mid), pointer :: fp\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "elem_iface_in_mod_sub_iface",
            "module m\n  abstract interface\n    elemental integer function efn(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  interface\n    module subroutine bad_mod(f)\n      procedure(efn) :: f\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "elem_contains_in_mod_sub_iface",
            "module m\n  interface\n    module subroutine bad_mod(f)\n      procedure(ec) :: f\n    end subroutine\n  end interface\ncontains\n  elemental integer function ec(x)\n    integer, intent(in) :: x\n    ec = x + 1\n  end function\nend module\n",
        ),
        (
            "elem_iface_in_mod_ext_iface",
            "module m\n  abstract interface\n    elemental integer function efn(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  interface\n    subroutine bad_ext(f)\n      import :: efn\n      procedure(efn) :: f\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "elem_iface_in_prog_ext_iface",
            "program p\n  abstract interface\n    elemental integer function efn(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  interface\n    subroutine bad_ext(f)\n      import :: efn\n      procedure(efn) :: f\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "elem_iface_in_block_ext_iface",
            "program p\n  abstract interface\n    elemental integer function efn(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  block\n    interface\n      subroutine bad_ext(f)\n        import :: efn\n        procedure(efn) :: f\n      end subroutine\n    end interface\n  end block\nend program\n",
        ),
        (
            "mod_iface_body_elem_proc_chain",
            "module m\n  abstract interface\n    elemental integer function ef(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  procedure(ef) :: g\n  interface\n    subroutine ext_sub(dp)\n      procedure(g) :: dp\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "mod_iface_body_elem_proc_forward_order",
            "module m\n  interface\n    subroutine ext_sub(dp)\n      procedure(g) :: dp\n    end subroutine\n  end interface\n  procedure(ef) :: g\n  abstract interface\n    elemental integer function ef(x)\n      integer, intent(in) :: x\n    end function\n  end interface\nend module\n",
        ),
        (
            "proc_iface_body_elem_proc_chain",
            "program p\n  abstract interface\n    elemental integer function ef(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  procedure(ef) :: g\n  interface\n    subroutine ext_sub(fp)\n      procedure(g), pointer :: fp\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "block_iface_body_elem_proc_chain",
            "program p\n  block\n    abstract interface\n      elemental integer function ef(x)\n        integer, intent(in) :: x\n      end function\n    end interface\n    procedure(ef) :: g\n    interface\n      subroutine ext_sub(fp)\n        procedure(g), pointer :: fp\n      end subroutine\n    end interface\n  end block\nend program\n",
        ),
    ]);
}

#[test]
fn procedure_interface_names_rejected() {
    assert_rejected(&[
        (
            "iface_body_proc_unknown_iface",
            "module m\n  interface\n    subroutine ext(cb)\n      procedure(no_such_iface) :: cb\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_proc_implicit_external",
            "module m\n  interface\n    subroutine ext(cb)\n      external :: imp\n      procedure(imp) :: cb\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_proc_shadowed_by_var",
            "module m\n  abstract interface\n    subroutine f()\n    end subroutine\n  end interface\n  interface\n    subroutine ext(cb)\n      integer :: f\n      procedure(f) :: cb\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_proc_shadowed_by_dim",
            "module m\n  abstract interface\n    subroutine f()\n    end subroutine\n  end interface\n  interface\n    subroutine ext(cb)\n      dimension :: f(2)\n      procedure(f) :: cb\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_generic_via_unknown_proc",
            "module m\n  interface\n    subroutine ext()\n      procedure(no_such) :: p\n      interface g\n        procedure :: p\n      end interface\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_cyclic_proc_decls",
            "module m\n  interface\n    subroutine ext(p1, p2)\n      procedure(p2) :: p1\n      procedure(p1) :: p2\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_f90_param_shadows_abs_iface",
            "module m\n  implicit none\n  abstract interface\n    subroutine s()\n    end subroutine\n  end interface\n  interface\n    subroutine ext(cb)\n      integer, parameter :: s = 1\n      procedure(s) :: cb\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_generic_shadows_abs_iface",
            "module m\n  implicit none\n  abstract interface\n    subroutine g()\n    end subroutine\n  end interface\n  interface\n    subroutine ext(cb)\n      interface g\n        subroutine s1()\n        end subroutine\n      end interface\n      procedure(g) :: cb\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "host_generic_shadows_abs_iface_for_nested_iface",
            "module m\n  implicit none\n  abstract interface\n    subroutine g(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\ncontains\n  subroutine host()\n    interface g\n      module procedure s1\n    end interface\n    interface\n      subroutine caller(cb)\n        procedure(g) :: cb\n      end subroutine\n    end interface\n  contains\n    subroutine s1(x)\n      integer, intent(in) :: x\n    end subroutine\n  end subroutine\nend module\n",
        ),
        (
            "block_generic_shadows_abs_iface_for_nested_iface",
            "program p\n  implicit none\n  abstract interface\n    subroutine g(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\n  block\n    interface g\n      subroutine s1(x)\n        integer, intent(in) :: x\n      end subroutine\n    end interface\n    interface\n      subroutine caller(cb)\n        procedure(g) :: cb\n      end subroutine\n    end interface\n  end block\nend program\n",
        ),
        (
            "submodule_generic_shadows_parent_abs_iface",
            "module m\n  implicit none\n  abstract interface\n    subroutine g(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\nend module\nsubmodule (m) sm\n  interface g\n    subroutine s1(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\n  interface\n    subroutine caller(cb)\n      procedure(g) :: cb\n    end subroutine\n  end interface\nend submodule\n",
        ),
    ]);
}

#[test]
fn call_statements_and_function_references_rejected() {
    assert_rejected(&[
        (
            "call_local_var",
            r#"
program p
  integer :: x
  x = 1
  call x()
end program
"#,
        ),
        (
            "call_param",
            r#"
program p
  integer, parameter :: k = 1
  call k()
end program
"#,
        ),
        (
            "call_derived_type",
            r#"
program p
  type :: t
    integer :: a
  end type
  call t()
end program
"#,
        ),
        (
            "call_intrinsic_fn",
            r#"
program p
  intrinsic :: sin
  call sin(1.0)
end program
"#,
        ),
        (
            "call_stmt_func",
            r#"
program p
  integer :: sf, x
  sf(x) = x + 1
  call sf(1)
end program
"#,
        ),
        (
            "implicit_none_typo_fn",
            r#"
program p
  implicit none
  integer :: arr(5), x
  x = ar(1)
end program
"#,
        ),
        (
            "implicit_none_untyped_ext",
            r#"
program p
  implicit none
  external :: f
  real :: x
  x = f(1)
end program
"#,
        ),
        (
            "implicit_none_untyped_dummy_proc",
            r#"
subroutine s(f)
  implicit none
  external :: f
  real :: x
  x = f(1)
end subroutine
"#,
        ),
        (
            "implicit_none_untyped_proc_ptr",
            r#"
program p
  implicit none
  procedure(), pointer :: fp
  real :: x
  x = fp(1)
end program
"#,
        ),
        (
            "intrinsic_sub_as_fn",
            r#"
program p
  intrinsic :: random_number
  real :: x, y
  x = random_number(y)
end program
"#,
        ),
    ]);
}

#[test]
fn alternate_return_to_intrinsic_subroutine_reports_one_error() {
    let errs = analyze(
        r#"
program p
  real :: x
  call random_number(x, *10)
10 continue
end program
"#,
    )
    .expect_err("random_number with *10 must fail");
    assert_eq!(errs.len(), 1, "expected 1 error, got: {errs:?}");
}

#[test]
fn subprogram_and_interface_definitions_rejected() {
    for (label, src) in [
        (
            "interface_dummy_of_undefined_type",
            "program p\n  interface\n    subroutine foo(x)\n      type(no_such_iface_t) :: x\n    end subroutine foo\n  end interface\nend program p\n",
        ),
        (
            "internal_function_result_of_undefined_type",
            "program p\n  print *, f()\ncontains\n  type(no_such_t) function f()\n    f = 1\n  end function f\nend program p\n",
        ),
        (
            "interface_parameter_statement_from_variable",
            "program p\n  interface\n    subroutine s(x)\n      integer :: n\n      parameter (p = n)\n      integer :: x(p)\n    end subroutine s\n  end interface\nend program p\n",
        ),
        (
            "interface_function_result_of_undefined_type",
            "program p\n  interface\n    type(no_such_t) function g()\n    end function g\n  end interface\nend program p\n",
        ),
        (
            "procedure_declaration_of_undefined_result_type",
            "program p\n  procedure(type(no_such_t)) :: g\nend program p\n",
        ),
        (
            "module_procedure_declaration_of_undefined_result_type",
            "module m\n  procedure(type(no_such_t)) :: g\nend module m\n",
        ),
        (
            "elemental_procedure_with_array_dummy",
            "module m\ncontains\n  elemental subroutine bad_e(a)\n    integer, intent(inout) :: a(:)\n  end subroutine\nend module\n",
        ),
        (
            "operator_interface_with_subroutine",
            "module m\n  type :: t\n    integer :: x\n  end type\n  interface operator(+)\n    module procedure s\n  end interface\ncontains\n  subroutine s(a, b)\n    type(t), intent(in) :: a, b\n  end subroutine\nend module\n",
        ),
        (
            "assignment_interface_with_function",
            "module m\n  type :: t\n    integer :: x\n  end type\n  interface assignment(=)\n    module procedure f\n  end interface\ncontains\n  integer function f(a, b)\n    type(t), intent(out) :: a\n    type(t), intent(in) :: b\n    f = 0\n  end function\nend module\n",
        ),
        (
            "alternate_return_dummy_on_function",
            "integer function f(*)\n  f = 1\nend function\n",
        ),
        (
            "alternate_return_in_function",
            "integer function f()\n  f = 1\n  return 1\nend function\n",
        ),
        (
            "alternate_return_of_character",
            "subroutine s(*)\n  return 'x'\nend subroutine\n",
        ),
        (
            "bind_c_name_with_embedded_space",
            "module m\n  use iso_c_binding\n  integer(c_int), bind(c, name=\"a b\") :: v\nend module\n",
        ),
        (
            "bind_c_name_starting_with_digit",
            "subroutine s() bind(c, name=\"1bad\")\nend subroutine\n",
        ),
        (
            "dummy_argument_repeated",
            "subroutine s(x, x)\n  integer :: x\nend subroutine\n",
        ),
        (
            "result_name_equals_dummy",
            "integer function f(x) result(x)\n  integer :: x\n  x = 1\nend function\n",
        ),
        (
            "function_name_equals_dummy",
            "integer function f(f)\n  integer :: f\n  f = 1\nend function\n",
        ),
        (
            "value_with_intent_out",
            "subroutine s(x)\n  integer, value, intent(out) :: x\n  x = 1\nend subroutine\n",
        ),
        (
            "value_with_intent_inout",
            "subroutine s(x)\n  integer, value, intent(inout) :: x\n  x = 1\nend subroutine\n",
        ),
        (
            "parameter_attribute_on_dummy",
            "subroutine s(x)\n  implicit none\n  integer, parameter :: x = 5\n  print *, x\nend subroutine\n",
        ),
        (
            "parameter_attribute_on_result",
            "function f() result(r)\n  implicit none\n  integer, parameter :: r = 5\nend function\n",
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
fn actual_arguments_not_matching_dummies_rejected() {
    for (label, src) in [
        (
            "c_null_ptr_to_assumed_shape_dummy",
            "module m\ncontains\n  subroutine s(a)\n    integer, intent(in) :: a(:)\n  end subroutine\nend module\nprogram p\n  use m\n  use iso_c_binding\n  call s(c_null_ptr)\nend program\n",
        ),
        (
            "required_argument_missing",
            "module m\ncontains\n  subroutine f(x, y)\n    integer, intent(in) :: x, y\n  end subroutine\nend module\nprogram p\n  use m\n  call f(1)\nend program\n",
        ),
        (
            "nonallocatable_to_allocatable_dummy",
            "module m\ncontains\n  subroutine take_a(a)\n    integer, allocatable, intent(inout) :: a\n  end subroutine\nend module\nprogram p\n  use m\n  integer :: v = 5\n  call take_a(v)\nend program\n",
        ),
        (
            "array_to_scalar_value_dummy",
            "module m\ncontains\n  subroutine take_v(x)\n    integer, value :: x\n  end subroutine\nend module\nprogram p\n  use m\n  integer :: a(2) = [1, 2]\n  call take_v(a)\nend program\n",
        ),
        (
            "elemental_scalar_intent_out_with_array_intent_in",
            "module m\ncontains\n  elemental subroutine esub(x, y)\n    integer, intent(in) :: x\n    integer, intent(out) :: y\n    y = x\n  end subroutine\nend module\nprogram p\n  use m\n  integer :: a(3) = [1, 2, 3], s = 0\n  call esub(a, s)\nend program\n",
        ),
        (
            "no_specific_matches_generic_call",
            "module m\n  interface gen\n    module procedure s_int\n  end interface\ncontains\n  subroutine s_int(x)\n    integer, intent(in) :: x\n  end subroutine\nend module\nprogram p\n  use m\n  call gen('abc')\nend program\n",
        ),
        (
            "elemental_function_with_only_null_array_mold",
            "module m\ncontains\n  elemental integer function f(x, opt)\n    integer, intent(in) :: x\n    integer, intent(in), optional :: opt\n    f = x\n  end function\nend module\nprogram p\n  use m\n  integer, pointer :: p1(:) => null()\n  integer :: a(3)\n  a = f(1, null(p1))\nend program\n",
        ),
        (
            "elemental_generic_with_only_null_array_mold",
            "module m\n  interface g\n    module procedure f\n  end interface\ncontains\n  elemental integer function f(x, opt)\n    integer, intent(in) :: x\n    integer, intent(in), optional :: opt\n    f = x\n  end function\nend module\nprogram p\n  use m\n  integer, pointer :: p1(:) => null()\n  integer :: a(3)\n  a = g(1, null(p1))\nend program\n",
        ),
        (
            "null_to_pointer_optional_intent_out",
            "program p\n  call s(null())\ncontains\n  subroutine s(q)\n    integer, pointer, optional, intent(out) :: q\n  end subroutine\nend program\n",
        ),
        (
            "null_to_allocatable_optional",
            "program p\n  call s(null())\ncontains\n  subroutine s(a)\n    integer, allocatable, optional, intent(in) :: a(:)\n  end subroutine\nend program\n",
        ),
        (
            "integer_to_assumed_length_character_dummy",
            "program p\n  integer :: x = 42\n  call s(x)\ncontains\n  subroutine s(c)\n    character(len=*), intent(in) :: c\n  end subroutine\nend program\n",
        ),
        (
            "integer_to_procedure_dummy",
            "program p\n  integer :: x = 42\n  call s(x)\ncontains\n  subroutine s(f)\n    external :: f\n  end subroutine\nend program\n",
        ),
        (
            "procedure_to_integer_dummy",
            "program p\n  call s(callee)\ncontains\n  subroutine callee()\n  end subroutine\n  subroutine s(x)\n    integer, intent(in) :: x\n  end subroutine\nend program\n",
        ),
        (
            "derived_type_mismatch_on_dummy",
            "program p\n  type :: t1\n    integer :: a\n  end type\n  type :: t2\n    integer :: b(10)\n  end type\n  type(t1) :: x\n  call s(x)\ncontains\n  subroutine s(y)\n    type(t2), intent(in) :: y\n  end subroutine\nend program\n",
        ),
        (
            "array_to_nonelemental_scalar_dummy",
            "program p\n  integer :: a(3) = [1, 2, 3]\n  call s(a)\ncontains\n  subroutine s(x)\n    integer, intent(in) :: x\n  end subroutine\nend program\n",
        ),
        (
            "pointer_dummy_character_length_differs",
            "program p\n  character(len=2), target :: s = 'hi'\n  call sub(s)\ncontains\n  subroutine sub(q)\n    character(len=5), pointer, intent(in) :: q\n  end subroutine\nend program\n",
        ),
        (
            "triplet_as_function_argument",
            "module m\ncontains\n  integer function g(x)\n    integer, intent(in) :: x\n    g = x\n  end function\nend module\nprogram p\n  use m\n  print *, g(1:3)\nend program\n",
        ),
        (
            "triplet_as_subroutine_argument",
            "program p\n  call ext_s(1:3)\nend program\n",
        ),
        (
            "alternate_return_in_function_reference",
            "module m\ncontains\n  integer function g(x)\n    integer, intent(in) :: x\n    g = x\n  end function\nend module\nprogram p\n  use m\n  print *, g(*10)\n10 continue\nend program\n",
        ),
        (
            "parenthesized_actual_to_intent_inout",
            "program p\n  integer :: x = 1\n  call set_s((x))\ncontains\n  subroutine set_s(v)\n    integer, intent(inout) :: v\n    v = 99\n  end subroutine\nend program\n",
        ),
        (
            "parenthesized_actual_to_allocatable_dummy",
            "program p\n  integer, allocatable :: a(:)\n  call take_a((a))\ncontains\n  subroutine take_a(v)\n    integer, allocatable, intent(in) :: v(:)\n  end subroutine\nend program\n",
        ),
        (
            "parenthesized_actual_to_pointer_dummy",
            "program p\n  integer, pointer :: q => null()\n  call take_p((q))\ncontains\n  subroutine take_p(v)\n    integer, pointer :: v\n  end subroutine\nend program\n",
        ),
        (
            "parenthesized_actual_to_pointer_intent_in_dummy",
            "program p\n  integer, target :: x = 1\n  call take_pin((x))\ncontains\n  subroutine take_pin(v)\n    integer, pointer, intent(in) :: v\n  end subroutine\nend program\n",
        ),
        (
            "parenthesized_null_to_optional_dummy",
            "program p\n  call take_opt((null()))\ncontains\n  subroutine take_opt(v)\n    integer, optional :: v\n  end subroutine\nend program\n",
        ),
        (
            "vector_subscripted_actual_to_nonelemental_intent_inout",
            "program p\n  integer :: a(4) = [1, 2, 3, 4], idx(2) = [3, 1]\n  call set_a(a(idx))\ncontains\n  subroutine set_a(v)\n    integer, intent(inout) :: v(2)\n    v = [8, 9]\n  end subroutine\nend program\n",
        ),
    ] {
        let errs = analyze(src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
    for (label, stmt) in [
        (
            "elemental_arguments_of_different_ranks",
            "c2 = add2(a2, b1)",
        ),
        (
            "rank_one_actual_to_rank_two_assumed_shape",
            "call takes_2d(b1)",
        ),
        ("elemental_defined_assignment_of_array_to_scalar", "s = b1"),
    ] {
        let src = format!(
            r#"
module m_elemental
  implicit none
  type :: box
    integer :: v
  end type
  interface assignment(=)
    module procedure set_box
  end interface
contains
  elemental integer function add2(x, y)
    integer, intent(in) :: x, y
    add2 = x + y
  end function
  subroutine takes_2d(m)
    integer, intent(in) :: m(:,:)
    if (size(m) < 0) stop 1
  end subroutine
  elemental subroutine set_box(lhs, rhs)
    type(box), intent(out) :: lhs
    integer, intent(in) :: rhs
    lhs%v = rhs
  end subroutine
end module
program p
  use m_elemental
  implicit none
  integer :: a2(2, 2) = 1, b1(4) = 2, c2(2, 2)
  type(box) :: s
  {stmt}
end program
"#
        );
        let errs = analyze(&src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
}

/// A CALL names a subroutine and a function reference names a function.
#[test]
fn subroutine_and_function_references_swapped_rejected() {
    for (label, src) in [
        (
            "call_of_module_function",
            "module m\ncontains\n  function make_arr() result(a)\n    integer :: a(4)\n    a = 1\n  end function\nend module\nprogram p\n  use m\n  call make_arr()\nend program\n",
        ),
        (
            "module_subroutine_referenced_as_function",
            "module m\ncontains\n  subroutine noop(x)\n    integer, intent(in) :: x\n  end subroutine\nend module\nprogram p\n  use m\n  print *, noop(1)\nend program\n",
        ),
        (
            "call_of_generic_with_only_functions",
            "module m\n  interface g\n    module procedure f\n  end interface\ncontains\n  integer function f(x)\n    integer, intent(in) :: x\n    f = x\n  end function\nend module\nprogram p\n  use m\n  call g(1)\nend program\n",
        ),
        (
            "generic_with_only_subroutines_referenced_as_function",
            "module m\n  interface g\n    module procedure s\n  end interface\ncontains\n  subroutine s(x)\n    integer, intent(in) :: x\n  end subroutine\nend module\nprogram p\n  use m\n  print *, g(1)\nend program\n",
        ),
        (
            "call_of_function_procedure_pointer",
            "program p\n  abstract interface\n    integer function fi(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  procedure(fi), pointer :: fp => null()\n  call fp(1)\nend program\n",
        ),
        (
            "subroutine_procedure_pointer_referenced_as_function",
            "program p\n  abstract interface\n    subroutine si(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\n  procedure(si), pointer :: fp => null()\n  print *, fp(1)\nend program\n",
        ),
        (
            "call_of_external_function",
            "integer function ef(x)\n  integer :: x\n  ef = x\nend function\nprogram p\n  call ef(1)\nend program\n",
        ),
        (
            "external_subroutine_referenced_as_function",
            "subroutine es(x)\n  integer :: x\nend subroutine\nprogram p\n  print *, es(1)\nend program\n",
        ),
    ] {
        let errs = analyze(src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
}

/// An INTENT(IN) dummy, and the association of an INTENT(IN) POINTER or
/// ALLOCATABLE dummy, is not definable.
#[test]
fn intent_in_dummies_redefined_rejected() {
    for (label, src) in [
        (
            "intent_in_scalar_as_iostat",
            "subroutine s(ios)\n  integer, intent(in) :: ios\n  write(*, *, iostat=ios) 1\nend subroutine\n",
        ),
        (
            "intent_in_scalar_assigned",
            "subroutine s(x)\n  integer, intent(in) :: x\n  x = 1\nend subroutine\n",
        ),
        (
            "intent_in_array_element_assigned",
            "subroutine s(x)\n  integer, intent(in) :: x(2)\n  x(1) = 42\nend subroutine\n",
        ),
        (
            "intent_in_component_assigned",
            "subroutine s(b)\n  type :: box\n    integer :: v\n  end type\n  type(box), intent(in) :: b\n  b%v = 1\nend subroutine\n",
        ),
        (
            "intent_in_array_element_as_iostat",
            "subroutine s(x)\n  integer, intent(in) :: x(2)\n  write(*, *, iostat=x(1)) 1\nend subroutine\n",
        ),
        (
            "intent_in_character_as_internal_write_unit",
            "subroutine s(buf)\n  character(len=*), intent(in) :: buf\n  write(buf, *) 1\nend subroutine\n",
        ),
        (
            "pointer_intent_in_pointer_assigned",
            "subroutine s(p)\n  integer, pointer, intent(in) :: p\n  integer, target :: t\n  p => t\nend subroutine\n",
        ),
        (
            "pointer_intent_in_allocated",
            "subroutine s(p)\n  integer, pointer, intent(in) :: p\n  allocate(p)\nend subroutine\n",
        ),
        (
            "pointer_intent_in_deallocated",
            "subroutine s(p)\n  integer, pointer, intent(in) :: p\n  deallocate(p)\nend subroutine\n",
        ),
        (
            "pointer_intent_in_nullified",
            "subroutine s(p)\n  integer, pointer, intent(in) :: p\n  nullify(p)\nend subroutine\n",
        ),
        (
            "allocatable_intent_in_allocated",
            "subroutine s(a)\n  integer, allocatable, intent(in) :: a(:)\n  allocate(a(3))\nend subroutine\n",
        ),
        (
            "allocatable_intent_in_moved_from",
            "subroutine s(a)\n  integer, allocatable, intent(in) :: a(:)\n  integer, allocatable :: b(:)\n  call move_alloc(a, b)\nend subroutine\n",
        ),
        (
            "intent_in_pointer_component_pointer_assigned",
            "subroutine s(b)\n  type :: box\n    integer, pointer :: p\n  end type\n  type(box), intent(in) :: b\n  integer, target :: t\n  b%p => t\nend subroutine\n",
        ),
        (
            "intent_in_passed_to_intent_out",
            "module m\ncontains\n  subroutine g(y)\n    integer, intent(out) :: y\n    y = 1\n  end subroutine\n  subroutine f(x)\n    integer, intent(in) :: x\n    call g(x)\n  end subroutine\nend module\n",
        ),
        (
            "pointer_intent_in_passed_to_pointer_without_intent",
            "module m\ncontains\n  subroutine g(q)\n    integer, pointer :: q\n    nullify(q)\n  end subroutine\n  subroutine f(p)\n    integer, pointer, intent(in) :: p\n    call g(p)\n  end subroutine\nend module\n",
        ),
        (
            "allocatable_intent_in_passed_to_allocatable_without_intent",
            "module m\ncontains\n  subroutine g(b)\n    integer, allocatable :: b(:)\n    if (allocated(b)) deallocate(b)\n  end subroutine\n  subroutine f(a)\n    integer, allocatable, intent(in) :: a(:)\n    call g(a)\n  end subroutine\nend module\n",
        ),
    ] {
        let errs = analyze(src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
}
