//! Expressions, intrinsic calls, and constant expressions.

use super::*;

#[test]
fn invalid_reshape_matmul_and_transpose_shapes_rejected() {
    assert_rejected(&[
        (
            "reshape_with_empty_shape",
            "program p\n  integer, parameter :: a(1) = reshape([1], [integer :: ])\nend program p\n",
        ),
        (
            "reshape_with_sixteen_dimensions",
            "program p\n  integer, parameter :: a(1) = reshape([1], [1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1])\nend program p\n",
        ),
    ]);
    // Each case parses; analysis rejects it.
    let cases: &[(&str, &str)] = &[
        (
            "matmul_of_two_vectors",
            "program p\ninteger :: a(3), b(3), c(3)\nc = matmul(a, b)\nend\n",
        ),
        (
            "transpose_of_vector",
            "program p\ninteger :: a(3), b(3, 3)\nb = transpose(a)\nend\n",
        ),
        (
            "reshape_to_sixteen_dimensions",
            "program p\ninteger :: a(2), sh(16)\nsh = 1\na(1) = size(reshape(a, sh))\nend\n",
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
fn procedures_named_like_intrinsics_not_folded_in_constant_expressions() {
    let cases: &[(&str, &str)] = &[
        (
            "external_declared_before_use_in_program",
            "program p\n  integer, external :: abs\n  integer, parameter :: n = abs(-5)\nend program\n",
        ),
        (
            "external_declared_after_use_in_program",
            "program p\n  integer, parameter :: n = abs(-5)\n  integer, external :: abs\nend program\n",
        ),
        (
            "external_in_module",
            "module m\n  external :: abs\n  integer, parameter :: n = abs(-5)\nend module\n",
        ),
        (
            "module_procedure",
            "module m\n  integer, parameter :: n = abs(-5)\ncontains\n  integer function abs(x)\n    integer, intent(in) :: x\n    abs = x\n  end function\nend module\n",
        ),
        (
            "external_in_block",
            "program p\n  block\n    integer, parameter :: n = abs(-5)\n    integer, external :: abs\n  end block\nend program\n",
        ),
        (
            "external_in_interface_body",
            "module m\n  interface\n    subroutine s(a)\n      integer, external :: abs\n      integer, parameter :: n = abs(-5)\n      integer :: a(n)\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "external_over_use_renamed_intrinsic",
            "module m1\n  intrinsic :: abs\nend module\nprogram p\n  use m1, only: my_abs => abs\n  external :: my_abs\n  integer, parameter :: n = my_abs(-5)\nend program\n",
        ),
        (
            "module_procedure_in_array_bound",
            "module m\n  dimension a(abs(-3))\ncontains\n  integer function abs(x)\n    integer, intent(in) :: x\n    abs = x\n  end function\nend module\n",
        ),
        (
            "module_procedure_in_data_subscript",
            "module m\n  integer :: a(5)\n  data a(abs(-2)) / 99 /\ncontains\n  integer function abs(x)\n    integer, intent(in) :: x\n    abs = x\n  end function\nend module\n",
        ),
        (
            "procedure_pointer_declared_after_use",
            "program p\n  integer, parameter :: k = abs(-3)\n  abstract interface\n    integer function fi(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  procedure(fi), pointer :: abs\nend program\n",
        ),
        (
            "procedure_pointer_declared_before_use",
            "program p\n  abstract interface\n    integer function fi(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  procedure(fi), pointer :: abs\n  integer, parameter :: k = abs(-3)\nend program\n",
        ),
        (
            "procedure_pointer_in_block_declared_after_use",
            "program p\n  abstract interface\n    integer function fi(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  block\n    integer, parameter :: k = abs(-3)\n    procedure(fi), pointer :: abs\n  end block\nend program\n",
        ),
        (
            "procedure_pointer_in_interface_body",
            "module m\n  abstract interface\n    integer function fi(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  interface\n    subroutine s(a)\n      import fi\n      procedure(fi), pointer :: abs\n      integer, parameter :: n = abs(-3)\n      integer :: a(n)\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "function_own_name",
            "module m\ncontains\n  integer function abs(x)\n    integer, intent(in) :: x\n    integer, parameter :: k = abs(-3)\n    abs = x + k\n  end function\nend module\n",
        ),
        (
            "host_procedure_pointer_in_block",
            "program p\n  procedure(), pointer :: abs\n  block\n    integer, parameter :: k = abs(-3)\n    print *, k\n  end block\nend program\n",
        ),
        (
            "procedure_pointer_in_data_subscript",
            "program p\n  integer :: a(5)\n  procedure(), pointer :: abs\n  data a(abs(-2)) / 99 /\nend program\n",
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
fn data_entities_named_like_intrinsics_not_referenced_as_intrinsics() {
    let cases: &[(&str, &str)] = &[
        (
            "scalar_dummy_in_constant_expression",
            "subroutine f(abs)\n  integer, intent(in) :: abs\n  integer, parameter :: k = abs(-3)\nend subroutine\n",
        ),
        (
            "use_associated_scalar_in_constant_expression",
            "module m\n  integer :: abs = 5\nend module\nprogram p\n  use m\n  integer, parameter :: k = abs(-3)\nend program\n",
        ),
        (
            "host_statement_function_in_block_constant_expression",
            "program p\n  integer :: abs, x\n  abs(x) = x + 10\n  block\n    integer, parameter :: k = abs(-3)\n  end block\nend program\n",
        ),
        (
            "result_variable_in_own_kind_selector",
            "module m\ncontains\n  function f(x) result(kind)\n    integer, intent(in) :: x\n    integer(kind=kind(1_8)) :: kind\n    kind = x\n  end function\nend module\n",
        ),
        (
            "result_variable_in_constant_expression",
            "function f(x) result(abs)\n  integer, intent(in) :: x\n  integer, parameter :: k = abs(-3)\n  integer :: abs\n  abs = x + k\nend function\n",
        ),
        (
            "main_program_name_in_constant_expression",
            "program abs\n  integer, parameter :: k = abs(-3)\n  print *, k\nend program\n",
        ),
        (
            "initialized_block_variable_in_constant_expression",
            "program p\n  implicit none\n  block\n    integer :: abs = 5\n    integer, parameter :: k = abs(-3)\n    print *, abs, k\n  end block\nend program\n",
        ),
        (
            "saved_block_scalar_referenced_as_function",
            "program p\n  implicit none\n  save\n  block\n    integer, save :: abs\n    print *, abs(-3)\n  end block\nend program\n",
        ),
        (
            "initialized_variable_in_constant_expression",
            "program p\n  implicit none\n  integer :: abs = 5\n  integer, parameter :: k = abs(-3)\n  print *, abs, k\nend program\n",
        ),
        (
            "do_concurrent_index_referenced_as_function",
            "program p\n  implicit none\n  integer :: a(3)\n  do concurrent (integer :: abs = 1:3)\n    a(abs) = abs(-5)\n  end do\nend program\n",
        ),
        (
            "forall_index_referenced_as_function",
            "program p\n  implicit none\n  integer :: a(3), abs\n  forall (abs = 1:3) a(abs) = abs(-5)\nend program\n",
        ),
        (
            "implied_do_index_referenced_as_function",
            "program p\n  implicit none\n  integer :: a(3), abs\n  a = [(abs(-5), abs = 1, 3)]\nend program\n",
        ),
        (
            "saved_module_variable_in_constant_expression",
            "module m\n  save :: abs\n  integer, parameter :: k = abs(-3)\nend module\n",
        ),
        (
            "use_associated_scalar_in_common_array_bound",
            "module m1\n  integer :: abs = 5\nend module\nmodule m2\n  use m1\n  integer :: a\n  common /c/ a(abs(-3))\nend module\n",
        ),
        (
            "local_variable_over_use_renamed_intrinsic_in_kind_selector",
            "module m1\n  intrinsic :: kind\nend module\nmodule m2\ncontains\n  subroutine s(a)\n    use m1, only: k => kind\n    integer :: k\n    integer(kind=k(1_8)) :: a\n    a = 1\n  end subroutine\nend module\n",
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
fn null_without_intrinsic_meaning_or_mold_rejected() {
    let cases: &[(&str, &str)] = &[
        (
            "external_null_as_module_pointer_initializer",
            "module m\n  external :: null\n  integer, pointer :: p => null()\nend module\n",
        ),
        (
            "external_null_as_component_initializer",
            "module m\n  external :: null\n  type :: t\n    integer, pointer :: p => null()\n  end type\nend module\n",
        ),
        (
            "external_null_as_block_pointer_initializer",
            "program p\n  external :: null\n  block\n    integer, pointer :: q => null()\n  end block\nend program\n",
        ),
        (
            "kind_of_use_renamed_null_without_mold",
            "module m\n  intrinsic :: null\nend module\nprogram p\n  use m, only: my_null => null\n  integer, parameter :: k = kind(my_null())\nend program\n",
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
fn kind_selectors_that_are_not_constant_rejected() {
    let cases: &[(&str, &str)] = &[
        (
            "integer_kind_from_variable",
            "program p\n  implicit none\n  integer :: n = 8\n  integer(kind=n) :: x\nend program\n",
        ),
        (
            "real_kind_from_undeclared_name",
            "program p\n  implicit none\n  real(kind=undeclared_param) :: y\nend program\n",
        ),
        (
            "integer_kind_from_real_literal",
            "program p\n  implicit none\n  integer(kind=3.5) :: z\nend program\n",
        ),
        (
            "character_kind_from_variable",
            "program p\n  implicit none\n  integer :: n = 1\n  character(len=4, kind=n) :: c\nend program\n",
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
fn addition_of_rank_one_and_rank_two_operands_rejected() {
    let cases: &[(&str, &str)] = &[(
        "rank_one_plus_rank_two_without_defined_operator",
        "program p\n  integer :: v(2), m(2, 2)\n  print *, v + m\nend program\n",
    )];
    for (label, src) in cases {
        let res = analyze(src);
        assert!(
            matches!(&res, Err(errs) if errs.iter().any(|e| e.phase == Phase::Sema)),
            "{label}: {res:?}"
        );
    }
}

#[test]
fn assumed_size_whole_array_references_rejected() {
    assert_rejected(&[
        (
            "shape_of_assumed_size",
            "subroutine s(a)\n  integer :: a(*)\n  print *, shape(a)\nend subroutine\n",
        ),
        (
            "size_of_assumed_size",
            "subroutine s(a)\n  integer :: a(*)\n  print *, size(a)\nend subroutine\n",
        ),
        (
            "size_of_last_dimension",
            "subroutine s(a)\n  integer :: a(3, *)\n  print *, size(a, 2)\nend subroutine\n",
        ),
        (
            "ubound_of_assumed_size",
            "subroutine s(a)\n  integer :: a(*)\n  print *, ubound(a)\nend subroutine\n",
        ),
        (
            "ubound_of_last_dimension",
            "subroutine s(a)\n  integer :: a(3, *)\n  print *, ubound(a, 2)\nend subroutine\n",
        ),
        (
            "sum_of_assumed_size",
            "subroutine s(a)\n  integer :: a(*)\n  print *, sum(a)\nend subroutine\n",
        ),
        (
            "assignment_to_assumed_size",
            "subroutine s(a)\n  integer :: a(*)\n  a = 1\nend subroutine\n",
        ),
        (
            "print_assumed_size",
            "subroutine s(a)\n  integer :: a(*)\n  print *, a\nend subroutine\n",
        ),
        (
            "section_without_upper_bound_in_last_dimension",
            "subroutine s(a)\n  integer :: a(*)\n  print *, a(1:)\nend subroutine\n",
        ),
        (
            "assumed_size_to_assumed_shape_dummy",
            "module m\ncontains\n  subroutine take_as(x)\n    integer :: x(:)\n  end subroutine\n  subroutine s(a)\n    integer :: a(*)\n    call take_as(a)\n  end subroutine\nend module\n",
        ),
        (
            "member_assumed_size_shape",
            r#"
subroutine s(pts)
  type :: pt
    integer :: x
  end type
  type(pt) :: pts(*)
  print *, shape(pts%x)
end subroutine
"#,
        ),
        (
            "member_assumed_size_assign",
            r#"
subroutine s(pts)
  type :: pt
    integer :: x
  end type
  type(pt) :: pts(*)
  pts%x = 0
end subroutine
"#,
        ),
        (
            "ptr_target_assumed_size",
            r#"
subroutine s(a)
  integer, target :: a(3, *)
  integer, pointer :: p(:, :)
  p => a
end subroutine
"#,
        ),
        (
            "associated_assumed_size",
            r#"
subroutine s(a)
  integer, target :: a(3, *)
  integer, pointer :: p(:, :)
  logical :: ok
  ok = associated(p, a)
end subroutine
"#,
        ),
        (
            "allocate_source_assumed_size",
            r#"
subroutine s(a)
  integer :: a(3, *)
  integer, allocatable :: b(:, :)
  allocate(b, source=a)
end subroutine
"#,
        ),
        (
            "allocate_mold_assumed_size",
            r#"
subroutine s(a)
  integer :: a(3, *)
  integer, allocatable :: b(:, :)
  allocate(b, mold=a)
end subroutine
"#,
        ),
        (
            "intrinsic_sub_assumed_size",
            r#"
subroutine s(r)
  real :: r(*)
  call random_number(r)
end subroutine
"#,
        ),
        (
            "structure_constructor_assumed_size",
            r#"
subroutine s(a)
  type :: t
    integer :: v(3)
  end type
  integer :: a(3, *)
  type(t) :: x
  x = t(a(1, :))
end subroutine
"#,
        ),
        (
            "constant_assumed_size_section",
            r#"
subroutine s(a)
  integer :: a(3, *)
  integer, parameter :: n = size(a(1:2, :), 1)
end subroutine
"#,
        ),
        (
            "constant_assumed_size_1d_slice",
            r#"
subroutine s(a)
  integer :: a(*)
  integer, parameter :: n = size(a(:))
end subroutine
"#,
        ),
        (
            "assumed_size_vector_subscript",
            r#"
subroutine s(a, b)
  integer :: a(*), b(5)
  print *, b(a)
end subroutine
"#,
        ),
        (
            "assumed_size_local_init",
            r#"
subroutine s(a)
  integer :: a(*)
  integer :: x(3) = a
  print *, x
end subroutine
"#,
        ),
        (
            "assumed_size_block_init",
            r#"
subroutine s(a)
  integer :: a(*)
  block
    integer :: x(3) = a
    print *, x
  end block
end subroutine
"#,
        ),
        (
            "constant_assumed_size_binary",
            r#"
subroutine s(a, b)
  integer :: a(*), b(5)
  integer, parameter :: n = size(a + b)
end subroutine
"#,
        ),
        (
            "constant_assumed_size_unary",
            r#"
subroutine s(a)
  integer :: a(*)
  integer, parameter :: k = kind(-a)
end subroutine
"#,
        ),
        (
            "constant_assumed_size_array_ctor",
            r#"
subroutine s(a)
  integer :: a(*)
  integer, parameter :: k = kind([a])
end subroutine
"#,
        ),
        (
            "constant_assumed_size_vec_sub",
            r#"
subroutine s(a, b)
  integer :: a(*), b(5)
  integer, parameter :: k = kind(b(a))
end subroutine
"#,
        ),
    ]);
    // These parse and fail in semantic analysis.
    for (label, src) in [
        (
            "assumed_size_paren_call",
            "subroutine s(a)\n  integer :: a(*)\n  call foo((a))\nend subroutine\n",
        ),
        (
            "assumed_size_paren_size_const",
            "subroutine s(a)\n  integer :: a(2, *)\n  integer, parameter :: n = size((a), 1)\nend subroutine\n",
        ),
        (
            "assumed_size_member_call",
            "subroutine s(pts)\n  type :: pt\n    integer :: x\n  end type\n  type(pt) :: pts(*)\n  call foo(pts%x)\nend subroutine\n",
        ),
        (
            "assumed_size_member_lbound",
            "subroutine s(pts)\n  type :: pt\n    integer :: x\n  end type\n  type(pt) :: pts(*)\n  integer :: n\n  n = lbound(pts%x, 1)\nend subroutine\n",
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
fn inquiry_intrinsics_rejected_on_non_data_entities() {
    assert_rejected(&[
        (
            "block_proc_typed_shadows_outer_var_size",
            r#"
program p
  integer(8) :: foo(10)
  block
    procedure(real) :: foo
    integer, parameter :: n = size(foo)
  end block
end program
"#,
        ),
        (
            "block_proc_typed_shadows_outer_var_kind",
            r#"
program p
  integer(8) :: foo(10)
  block
    procedure(real) :: foo
    integer, parameter :: k = kind(foo(1))
  end block
end program
"#,
        ),
        (
            "kind_of_derived_type",
            "program p\n  type :: t\n    integer :: x\n  end type\n  integer, parameter :: k = kind(t)\nend program\n",
        ),
        (
            "kind_of_contains_sub",
            "program p\n  integer, parameter :: k = kind(sub)\ncontains\n  subroutine sub()\n  end subroutine\nend program\n",
        ),
        (
            "kind_of_ext_fn",
            "program p\n  implicit none\n  integer, external :: ext_fn\n  integer, parameter :: k = kind(ext_fn)\nend program\n",
        ),
        (
            "kind_of_mod_contains_sub",
            "module m\n  integer, parameter :: k = kind(sub)\ncontains\n  subroutine sub()\n  end subroutine\nend module\n",
        ),
        (
            "kind_of_later_contained_function",
            r#"
module m
contains
  subroutine s(x)
    integer(kind=kind(helper)) :: x
  end subroutine
  integer function helper()
    helper = 1
  end function
end module
"#,
        ),
        (
            "kind_of_use_associated_generic",
            r#"
module m
  interface mygen
    module procedure f1
  end interface
contains
  integer function f1(x)
    integer, intent(in) :: x
    f1 = x
  end function
end module

program p
  use m
  integer, parameter :: k = kind(mygen)
  print *, k
end program
"#,
        ),
        (
            "kind_of_later_module_generic",
            r#"
module m
  integer, parameter :: k = kind(mygen)
  interface mygen
    module procedure f1
  end interface
contains
  integer function f1(x)
    integer, intent(in) :: x
    f1 = x
  end function
end module
"#,
        ),
        (
            "kind_of_typed_statement_function",
            r#"
program p
  integer :: sf, x
  sf(x) = x + 1
  block
    integer, parameter :: k = kind(sf)
    print *, k
  end block
end program
"#,
        ),
        (
            "kind_of_implicit_statement_function",
            r#"
program p
  sf(x) = x + 1.0
  block
    integer, parameter :: k = kind(sf)
    print *, k
  end block
end program
"#,
        ),
        (
            "kind_of_host_statement_function",
            r#"
program p
  integer :: sf, x
  sf(x) = x + 1
  call sub()
contains
  subroutine sub()
    integer, parameter :: k = kind(sf)
    print *, k
  end subroutine
end program
"#,
        ),
    ]);
}

#[test]
fn intrinsic_names_hidden_by_local_entities_rejected() {
    assert_rejected(&[
        (
            "scalar_param_intrinsic_collision",
            r#"
program p
  real, parameter :: abs = 42.0
  real, parameter :: x = abs(-1.0)
end program
"#,
        ),
        (
            "iface_common_after_typedecl_kind",
            "program p\n  implicit none\n  interface\n    subroutine ext(x)\n      integer :: kind\n      common /blk/ kind\n      integer(kind=kind(1)) :: x\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "typedecl_target_kind_param",
            "program p\n  implicit none\n  integer, target :: kind\n  integer, parameter :: k = kind(1)\nend program\n",
        ),
        (
            "block_data_nested_block_kind",
            "program p\n  block\n    data kind / 99 /\n    block\n      integer, parameter :: k = kind(1)\n      print *, k\n    end block\n  end block\nend program\n",
        ),
        (
            "block_data_save_f77_sin",
            "program p\n  save\n  block\n    data sin / 2.5 /\n    print *, sin(1.0)\n  end block\nend program\n",
        ),
        (
            "save_only_module_variable_hides_cos",
            r#"
module m
  save :: cos
  dimension :: a(int(cos(0.0)) + 2)
end module
"#,
        ),
        (
            "iface_dummy_shadows_abs",
            "program p\n  interface\n    subroutine s(abs, x)\n      integer, parameter :: k = abs(-5)\n      integer, intent(in) :: abs\n      integer, intent(out) :: x(k)\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "stmt_fn_blocks_intr_in_block",
            "program p\n  abs(x) = x + 1.0\n  block\n    integer, parameter :: k = int(abs(-5.0))\n  end block\nend program\n",
        ),
        (
            "stmt_fn_blocks_intr_in_contains",
            "program p\n  abs(x) = x + 1.0\n  call sub()\ncontains\n  subroutine sub()\n    integer, parameter :: k2 = int(abs(-5.0))\n  end subroutine\nend program\n",
        ),
    ]);
}

#[test]
fn intrinsic_procedure_arguments_rejected() {
    assert_rejected(&[
        (
            "digits_of_complex",
            "program p\n  integer, parameter :: d = digits((1.0, 2.0))\nend program\n",
        ),
        (
            "minexponent_of_complex",
            "program p\n  integer, parameter :: d = minexponent((1.0, 2.0))\nend program\n",
        ),
        (
            "maxexponent_of_complex",
            "program p\n  integer, parameter :: d = maxexponent((1.0, 2.0))\nend program\n",
        ),
        (
            "huge_two_arguments",
            "program p\n  integer, parameter :: h = huge(1, 2)\nend program\n",
        ),
        (
            "huge_unknown_keyword",
            "program p\n  integer, parameter :: h = huge(bogus=1)\nend program\n",
        ),
        (
            "selected_int_kind_two_arguments",
            "program p\n  print *, selected_int_kind(9, 1)\nend program\n",
        ),
        (
            "selected_real_kind_unknown_keyword",
            "program p\n  print *, selected_real_kind(bogus=9)\nend program\n",
        ),
        (
            "ieee_support_nan_two_arguments",
            "program p\n  print *, ieee_support_nan(1, 2)\nend program\n",
        ),
        (
            "ieee_support_nan_character_argument",
            "program p\n  print *, ieee_support_nan('bad')\nend program\n",
        ),
        (
            "sqrt_integer",
            "program p\n  print *, sqrt(4)\nend program\n",
        ),
        ("sin_integer", "program p\n  print *, sin(1)\nend program\n"),
        (
            "mod_character",
            "program p\n  print *, mod('a', 'b')\nend program\n",
        ),
        (
            "adjustl_integer",
            "program p\n  print *, adjustl(42)\nend program\n",
        ),
        (
            "conjg_real",
            "program p\n  print *, conjg(1.0)\nend program\n",
        ),
        (
            "cmplx_complex_with_y",
            "program p\n  print *, cmplx((1.0, 2.0), 3.0)\nend program\n",
        ),
        (
            "cmplx_complex_with_y_in_parameter",
            "program p\n  complex, parameter :: z = cmplx((1.0, 2.0), 3.0)\nend program\n",
        ),
        (
            "sin_no_argument",
            "program p\n  print *, sin()\nend program\n",
        ),
        (
            "mod_one_argument",
            "program p\n  print *, mod(5)\nend program\n",
        ),
        (
            "len_no_argument",
            "program p\n  print *, len()\nend program\n",
        ),
        (
            "iand_no_argument",
            "program p\n  print *, iand()\nend program\n",
        ),
        (
            "atan2_one_argument",
            "program p\n  print *, atan2(1.0)\nend program\n",
        ),
        (
            "len_unknown_keyword",
            "program p\ninteger, parameter :: a = len('abc', bogus=1)\nend program",
        ),
        (
            "size_unknown_keyword",
            "program p\ninteger, parameter :: a = size([1, 2], bogus=9)\nend program",
        ),
        (
            "iand_extra_arg",
            "program p\ninteger, parameter :: a = iand(1, 2, 3)\nend program",
        ),
        (
            "merge_extra_arg",
            "program p\ninteger, parameter :: a = merge(1, 2, .true., 99)\nend program",
        ),
        (
            "char_bad_kind",
            "program p\ncharacter, parameter :: c = char(65, kind=99)\nend program",
        ),
        (
            "selected_real_kind_empty",
            "program p\ninteger, parameter :: k = selected_real_kind()\nend program",
        ),
        (
            "nint_int_arg",
            "program p\ninteger, parameter :: n = nint(5)\nend program",
        ),
        (
            "floor_int_arg",
            "program p\ninteger, parameter :: n = floor(5)\nend program",
        ),
        (
            "ceiling_int_arg",
            "program p\ninteger, parameter :: n = ceiling(5)\nend program",
        ),
        (
            "int_logical_arg",
            "program p\ninteger, parameter :: n = int(.true.)\nend program",
        ),
        (
            "ifix_two_args",
            "program p\ninteger, parameter :: n = ifix(1.5, 8)\nend program",
        ),
        (
            "ifix_int_arg",
            "program p\ninteger, parameter :: n = ifix(1)\nend program",
        ),
        (
            "float_two_args",
            "program p\nreal, parameter :: r = float(1, 8)\nend program",
        ),
        (
            "float_real_arg",
            "program p\nreal, parameter :: r = float(1.5)\nend program",
        ),
        (
            "idnint_two_args",
            "program p\ninteger, parameter :: n = idnint(1.5_8, 8)\nend program",
        ),
        (
            "max_mixed_int_real_rt",
            "program p\n  print *, max(1, 2.5)\nend program\n",
        ),
        (
            "max_mixed_int_real_param",
            "program p\n  real, parameter :: x = max(1, 2.5)\nend program\n",
        ),
        (
            "max0_real_args_rt",
            "program p\n  print *, max0(1.5, 2.5)\nend program\n",
        ),
        (
            "amax1_int_args_rt",
            "program p\n  print *, amax1(1, 2)\nend program\n",
        ),
        (
            "dmax1_int_args_param",
            "program p\n  real(8), parameter :: x = dmax1(1, 2)\nend program\n",
        ),
        (
            "c_f_pointer_oversized_shape",
            "program p\n  use iso_c_binding\n  type(c_ptr) :: cp = c_null_ptr\n  integer, pointer :: fp(:)\n  call c_f_pointer(cp, fp, [2, 3])\nend program\n",
        ),
        (
            "allocated_scalar_kw_on_array",
            "program p\n  integer, allocatable :: a(:)\n  print *, allocated(scalar=a)\nend program\n",
        ),
        (
            "allocated_array_kw_on_scalar",
            "program p\n  integer, allocatable :: s\n  print *, allocated(array=s)\nend program\n",
        ),
        (
            "eoshift_derived_missing_boundary",
            "program p\n  implicit none\n  type :: t\n    integer :: x = 1\n  end type\n  type(t) :: a(2), b(2)\n  b = eoshift(a, 1)\nend program\n",
        ),
        (
            "eoshift_char_boundary_len_mismatch",
            "program p\n  implicit none\n  character(len=2) :: ca(2) = ['ab', 'cd']\n  ca = eoshift(ca, 1, boundary='xyz')\nend program\n",
        ),
        (
            "ichar_len3_exec",
            "program p\n  implicit none\n  print *, ichar('abc')\nend program\n",
        ),
        (
            "ichar_len0_exec",
            "program p\n  implicit none\n  print *, ichar('')\nend program\n",
        ),
        (
            "iachar_len2_const",
            "program p\n  implicit none\n  integer, parameter :: k = iachar('ab')\nend program\n",
        ),
        (
            "ifix_int_exec",
            "program p\n  implicit none\n  print *, ifix(1)\nend program\n",
        ),
        (
            "idint_int_exec",
            "program p\n  implicit none\n  print *, idint(1)\nend program\n",
        ),
        (
            "float_real_exec",
            "program p\n  implicit none\n  print *, float(1.5)\nend program\n",
        ),
        (
            "sngl_int_exec",
            "program p\n  implicit none\n  print *, sngl(1)\nend program\n",
        ),
        (
            "dfloat_real_exec",
            "program p\n  implicit none\n  print *, dfloat(1.5)\nend program\n",
        ),
    ]);
    // These parse and fail in semantic analysis.
    for (label, src) in [
        (
            "mvbits_kind_mismatch",
            "program p\n  implicit none\n  integer(4) :: src = 15_4\n  integer(8) :: dst = 0_8\n  call mvbits(src, 0, 4, dst, 0)\nend program\n",
        ),
        (
            "dim_wrong_keywords",
            "subroutine s(u, v)\n  real, intent(in) :: u, v\n  integer, parameter :: bad = kind(dim(a=u, b=v))\nend subroutine\n",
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
fn constant_expression_evaluation_errors_rejected() {
    assert_rejected(&[
        (
            "zero_to_negative_power",
            "program p\n  integer, parameter :: x = 0 ** (-1)\nend program\n",
        ),
        (
            "array_parameter_subscript_keyword",
            "program p\n  integer, parameter :: a(2) = [10, 20], x = a(bogus=1)\nend program\n",
        ),
        (
            "reshape_scalar_pad",
            "program p\n  integer, parameter :: r(2, 2) = reshape([1, 2], [2, 2], pad=9)\nend program\n",
        ),
        (
            "reshape_character_pad_for_integer",
            "program p\n  integer, parameter :: r(2) = reshape([1, 2], [2], pad=['bad'])\nend program\n",
        ),
        (
            "reshape_rank2_shape",
            "program p\n  integer, parameter :: s(1, 1) = reshape([2], [1, 1])\n  integer, parameter :: r(2) = reshape([1, 2], s)\nend program\n",
        ),
    ]);
}

#[test]
fn association_status_inquiry_arguments_rejected() {
    for (label, src) in [
        (
            "present_paren",
            "subroutine s(opt)\n  integer, optional :: opt\n  logical :: ok\n  ok = present((opt))\nend subroutine\n",
        ),
        (
            "allocated_paren",
            "subroutine s(a)\n  integer, allocatable :: a\n  logical :: ok\n  ok = allocated(array=(a))\nend subroutine\n",
        ),
        (
            "associated_paren",
            "subroutine s(p)\n  integer, pointer :: p\n  logical :: ok\n  ok = associated((p))\nend subroutine\n",
        ),
        (
            "null_paren",
            "subroutine s(p)\n  integer, pointer :: p\n  p => null(mold=(p))\nend subroutine\n",
        ),
        (
            "assoc_paren_ptr",
            "program p\n  integer, pointer :: a, b\n  logical :: ok\n  ok = associated(a, (b))\nend program\n",
        ),
        (
            "assoc_char_len_mismatch",
            "program p\n  character(len=4), pointer :: cp\n  character(len=5), target :: cs\n  logical :: ok\n  ok = associated(cp, cs)\nend program\n",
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
fn literal_constants_and_kind_parameters_rejected() {
    assert_rejected(&[
        (
            "int_lit_undefined_kind",
            "program p\n  implicit none\n  integer :: a\n  a = 1_bogus\nend program\n",
        ),
        (
            "int_lit_var_kind",
            "program p\n  implicit none\n  integer :: k = 4, a\n  a = 1_k\nend program\n",
        ),
        (
            "int_lit_real_param_kind",
            "program p\n  implicit none\n  real, parameter :: r = 4.0\n  integer :: a\n  a = 1_r\nend program\n",
        ),
        (
            "real_lit_undefined_kind",
            "program p\n  implicit none\n  real :: x\n  x = 1.0_bogus\nend program\n",
        ),
        (
            "logical_lit_undefined_kind",
            "program p\n  implicit none\n  logical :: l\n  l = .true._bogus\nend program\n",
        ),
        (
            "string_lit_undefined_kind",
            "program p\n  implicit none\n  character(len=3) :: s\n  s = bogus_'abc'\nend program\n",
        ),
        (
            "string_lit_invalid_kind",
            "program p\n  implicit none\n  character(len=3) :: s\n  s = 2_'abc'\nend program\n",
        ),
        (
            "boz_lit_overflow",
            "program p\n  implicit none\n  integer :: b\n  b = z'12345678901234567890'\nend program\n",
        ),
        (
            "char_kind2_exec",
            "program p\n  implicit none\n  print *, char(65, kind=2)\nend program\n",
        ),
        (
            "achar_kind2_exec",
            "program p\n  implicit none\n  print *, achar(65, kind=2)\nend program\n",
        ),
    ]);
    // These parse and fail in semantic analysis.
    for (label, src) in [
        (
            "complexlit_array",
            "program p\n  complex :: z\n  integer :: a(2) = [1, 2]\n  z = (a, 1.0)\nend program\n",
        ),
        (
            "complexlit_char_logical",
            "program p\n  complex :: z\n  z = ('hi', .true.)\nend program\n",
        ),
        (
            "complexlit_nested_complex",
            "program p\n  complex :: z\n  z = ((1.0, 2.0), 3.0)\nend program\n",
        ),
        (
            "char_typespec_kind_2",
            "program p\n  implicit none\n  character(len=3, kind=2) :: s\nend program\n",
        ),
        (
            "char_typespec_kind_0",
            "program p\n  implicit none\n  character(len=3, kind=0) :: s\nend program\n",
        ),
        (
            "char_fn_kind_0",
            "program p\n  implicit none\n  print *, char(65, kind=0)\nend program\n",
        ),
        (
            "achar_fn_kind_neg",
            "program p\n  implicit none\n  print *, achar(65, kind=-5)\nend program\n",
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
fn structure_constructor_component_values_rejected() {
    assert_rejected(&[
        (
            "structure_constructor_missing_plain",
            r#"
program p
  type :: pt
    integer :: x, y
  end type
  type(pt) :: a
  a = pt(1)
end program
"#,
        ),
        (
            "structure_constructor_missing_ptr",
            r#"
program p
  type :: pt
    integer :: x
    integer, pointer :: p
  end type
  type(pt) :: a
  a = pt(1)
end program
"#,
        ),
        (
            "size_ctor_array_extent_mismatch",
            "program p\n  implicit none\n  type :: t\n    integer :: a(3)\n  end type\n  integer, parameter :: n = size([t([1, 2])])\nend program\n",
        ),
    ]);
}

#[test]
fn subscripts_on_scalar_components_and_substrings_rejected() {
    assert_rejected(&[
        (
            "const_arr_ptr_member",
            "program p\n  implicit none\n  type :: t\n    integer, pointer :: ptr => null()\n  end type\n  type(t), parameter :: arr(2) = [t(null()), t(null())]\n  integer, parameter :: k = size(arr%ptr)\nend program\n",
        ),
        (
            "const_arr_scalar_int_subscript",
            "program p\n  implicit none\n  type :: t\n    integer :: x\n  end type\n  type(t), parameter :: arr(2) = [t(1), t(2)]\n  integer, parameter :: k = arr%x(1)\nend program\n",
        ),
        (
            "subscripted_integer_component_of_array",
            r#"
program p
  implicit none
  type :: t
    integer :: x
  end type
  type(t) :: arr(3)
  print *, arr%x(1)
end program
"#,
        ),
        (
            "sectioned_integer_component_of_array",
            r#"
program p
  implicit none
  type :: t
    integer :: x
  end type
  type(t) :: arr(3)
  print *, arr%x(1:2)
end program
"#,
        ),
        (
            "subscripted_character_component_of_array",
            r#"
program p
  implicit none
  type :: t
    character(len=4) :: s
  end type
  type(t) :: arr(3)
  print *, arr%s(1)
end program
"#,
        ),
        (
            "arr_comp_substr_indexed_assign",
            "program p\n  implicit none\n  type :: box\n    character(len=5) :: s\n  end type\n  type(box) :: arr(3)\n  arr%s(2:4)(1) = 'xyz'\nend program\n",
        ),
        (
            "arr_comp_substr_strided_slice",
            "program p\n  implicit none\n  type :: box\n    character(len=5) :: s\n  end type\n  type(box) :: arr(3)\n  print *, arr%s(2:4)(1:2:1)\nend program\n",
        ),
        (
            "scalar_substr_resliced",
            "program p\n  implicit none\n  character(len=5) :: s = 'abcde'\n  print *, s(2:4)(1:2)\nend program\n",
        ),
        (
            "char_arr_sec_substr_indexed",
            "program p\n  implicit none\n  character(len=5) :: sa(3) = 'abcde'\n  print *, sa(:)(2:4)(1)\nend program\n",
        ),
        (
            "const_substr_indexed",
            "program p\n  implicit none\n  type :: box\n    character(len=5) :: s\n  end type\n  type(box), parameter :: parr(2) = [box('abcde'), box('12345')]\n  character(len=3), parameter :: x = parr%s(2:4)(1)\n  print *, x\nend program\n",
        ),
        (
            "const_scalar_substr_resliced",
            "program p\n  implicit none\n  character(len=5), parameter :: ps = 'abcde'\n  character(len=1), parameter :: c = ps(2:4)(1:1)\n  print *, c\nend program\n",
        ),
    ]);
}

#[test]
fn procedures_rejected_as_data_objects() {
    assert_rejected(&[
        (
            "proc_in_array_ctor",
            "program p\n  implicit none\n  procedure(), pointer :: fp => null()\n  print *, size([fp])\nend program\n",
        ),
        (
            "proc_in_implied_do_array_ctor",
            "program p\n  implicit none\n  procedure(), pointer :: fp => null()\n  integer :: i\n  print *, size([(fp, i = 1, 3)])\nend program\n",
        ),
        (
            "proc_in_shape",
            "program p\n  implicit none\n  procedure(), pointer :: fp => null()\n  print *, shape(fp)\nend program\n",
        ),
        (
            "proc_in_spread",
            "program p\n  implicit none\n  procedure(), pointer :: fp => null()\n  print *, size(spread(fp, 1, 3))\nend program\n",
        ),
        (
            "proc_in_transfer",
            "program p\n  implicit none\n  procedure(), pointer :: fp => null()\n  print *, size(transfer(0_8, fp, 2))\nend program\n",
        ),
        (
            "proc_in_merge",
            "program p\n  implicit none\n  procedure(), pointer :: fp => null()\n  print *, associated(merge(fp, fp, .true.))\nend program\n",
        ),
        (
            "const_size_proc_comp_ac",
            "program p\n  abstract interface\n    subroutine fn()\n    end subroutine\n  end interface\n  type :: box\n    procedure(fn), pointer, nopass :: fp => null()\n  end type\n  type(box) :: b\n  integer, parameter :: n = size([b%fp])\nend program\n",
        ),
    ]);
}

#[test]
fn array_constructor_values_rejected() {
    assert_rejected(&[
        (
            "const_size_mixed_ac",
            "program p\n  integer, parameter :: n = size([1, 'bad'])\nend program\n",
        ),
        (
            "const_size_explicit_mismatch_ac",
            "program p\n  integer, parameter :: n = size([real :: 'bad'])\nend program\n",
        ),
        (
            "const_size_assumed_char_ac",
            "program p\n  integer, parameter :: n = size([character(len=*) :: 'a'])\nend program\n",
        ),
        (
            "ac_implied_do_runtime_len",
            "program p\n  character(len=5) :: s\n  integer :: n\n  integer, parameter :: m = len([(s(1:i), i = 1, n)])\nend program\n",
        ),
        (
            "ac_implied_do_zero_stride_later_trip",
            "program p\n  integer :: x(5)\n  integer, parameter :: m = size([(x(1:5:i-2), i = 1, 3)])\nend program\n",
        ),
        (
            "empty_ac_size_param",
            "program p\n  integer, parameter :: n = size([])\nend program\n",
        ),
        (
            "empty_ac_array_param",
            "program p\n  integer, parameter :: a(0) = []\nend program\n",
        ),
        (
            "empty_ac_runtime",
            "program p\n  print *, size([])\nend program\n",
        ),
        (
            "ac_pertrip_mixed_types",
            "program p\n  integer :: x(3)\n  integer, parameter :: n = size([(x(1:i), i = 1, 2), 'ab'])\nend program\n",
        ),
        (
            "ac_pertrip_mixed_char_and_int",
            "program p\n  character(len=5) :: s\n  integer, parameter :: n = size([(s(1:i), i = 1, 2), 1])\nend program\n",
        ),
        (
            "ac_symbolic_unknown_fn",
            "program p\n  integer, parameter :: n = size([(unknown_fn(i), i = 1, 3)])\nend program\n",
        ),
        (
            "const_ac_zero_trip_mixed_types",
            "program p\n  integer, parameter :: a(0) = [(1, 'a', i = 1, 0)]\nend program\n",
        ),
        (
            "const_ac_zero_trip_typespec_mismatch",
            "program p\n  integer, parameter :: a(0) = [integer :: ('ab', i = 1, 0)]\nend program\n",
        ),
        (
            "const_ac_zero_trip_sibling_mismatch",
            "program p\n  integer, parameter :: a(1) = [1, ('ab', i = 1, 0)]\nend program\n",
        ),
        (
            "const_ac_zero_trip_unknown_var",
            "program p\n  implicit none\n  integer, parameter :: a(0) = [(no_such_var, i = 1, 0)]\nend program\n",
        ),
        (
            "const_ac_zero_trip_derived_mismatch",
            "program p\n  type :: t1\n    integer :: a\n  end type\n  type :: t2\n    integer :: a\n  end type\n  type(t1), parameter :: c(0) = [(t1(1), t2(2), i = 1, 0)]\nend program\n",
        ),
        (
            "zero_trip_runtime_var",
            "program p\n  implicit none\n  integer :: x\n  integer, parameter :: a(0) = [(x, i = 1, 0)]\nend program\n",
        ),
        (
            "zero_trip_undeclared_implicit",
            "program p\n  integer, parameter :: a(0) = [(undeclared_u, i = 1, 0)]\nend program\n",
        ),
        (
            "zero_trip_nonconst_inner_bound",
            "program p\n  implicit none\n  integer :: n\n  integer, parameter :: a(0) = [((1, j = 1, n), i = 1, 0)]\nend program\n",
        ),
        (
            "zero_trip_runtime_array_elem",
            "program p\n  implicit none\n  integer :: x(5)\n  integer, parameter :: a(0) = [(x(i), i = 1, 0)]\nend program\n",
        ),
        (
            "zero_trip_bare_null_mold",
            "program p\n  implicit none\n  integer, pointer :: p\n  integer, parameter :: a(0) = [(null(p), i = 1, 0)]\nend program\n",
        ),
        (
            "zero_trip_nonnull_alloc_comp",
            "program p\n  implicit none\n  type :: t\n    integer, allocatable :: a(:)\n  end type\n  type(t), parameter :: arr(0) = [(t([i]), i = 1, 0)]\nend program\n",
        ),
        (
            "zero_trip_ctor_array_extent_mismatch",
            "program p\n  implicit none\n  type :: t\n    integer :: a(3)\n  end type\n  type(t), parameter :: arr(0) = [(t([1, 2]), i = 1, 0)]\nend program\n",
        ),
        (
            "ac_typespec_non_int_charlen",
            "program p\n  implicit none\n  integer, parameter :: bad = size([character(len='abc') :: 'a', 'b'])\nend program\n",
        ),
        (
            "zero_trip_ac_typespec_runtime_charlen",
            "program p\n  implicit none\n  integer :: n\n  character(len=3), parameter :: bad(0) = [character(len=3) :: ([character(len=n) :: ], i = 1, 0)]\nend program\n",
        ),
    ]);
}

#[test]
fn array_subscripts_and_conformance_in_inquiries_rejected() {
    assert_rejected(&[
        (
            "const_size_logical_subscript",
            "program p\n  integer :: arr(5)\n  integer, parameter :: n = size(arr([.true., .false.]))\nend program\n",
        ),
        (
            "const_kind_zero_stride",
            "program p\n  integer :: arr(5)\n  integer, parameter :: k = kind(arr(1:5:0))\nend program\n",
        ),
        (
            "const_kind_bad_substr_bound",
            "program p\n  character(len=5) :: s\n  integer, parameter :: k = kind(s('a':3))\nend program\n",
        ),
        (
            "nonconform_binary_array_size",
            "program p\n  integer :: a(3), b(5)\n  integer, parameter :: n = size(a + b)\n  print *, n\nend program\n",
        ),
    ]);
}

#[test]
fn null_intrinsic_references_rejected() {
    assert_rejected(&[
        (
            "const_kind_null_lit",
            "program p\n  integer, parameter :: k = kind(null(123))\nend program\n",
        ),
        (
            "const_kind_null_nonptr_var",
            "program p\n  integer :: x\n  integer, parameter :: k = kind(null(x))\nend program\n",
        ),
        (
            "const_kind_null_paren_ptr",
            "program p\n  integer, pointer :: ptr\n  integer, parameter :: k = kind(null((ptr)))\nend program\n",
        ),
        (
            "const_kind_null_ctor_comp",
            "program p\n  type :: box\n    integer, pointer :: ip\n  end type\n  integer, parameter :: k = kind(null(box(null())%ip))\nend program\n",
        ),
        (
            "const_size_null_ac",
            "program p\n  integer, parameter :: n = size(null([1, 2]))\nend program\n",
        ),
        (
            "const_ctor_ptr_c_null_ptr",
            "program p\n  use iso_c_binding\n  type :: box\n    integer, pointer :: ip\n  end type\n  type(box), parameter :: b = box(c_null_ptr)\nend program\n",
        ),
        (
            "const_ctor_ptr_paren_null",
            "program p\n  type :: box\n    integer, pointer :: ip\n  end type\n  type(box), parameter :: b = box((null()))\nend program\n",
        ),
        (
            "const_ctor_cptr_null_call",
            "program p\n  use iso_c_binding\n  type :: box\n    type(c_ptr) :: cp\n  end type\n  type(box), parameter :: b = box(null())\nend program\n",
        ),
        (
            "param_cptr_null_call",
            "program p\n  use iso_c_binding\n  type(c_ptr), parameter :: cp = null()\nend program\n",
        ),
        (
            "iface_body_shadow_ptr_local",
            "module m\n  integer, pointer :: p\n  interface\n    subroutine ext()\n      integer :: p\n      integer, parameter :: k = kind(null(p))\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "const_ctor_null_mold_type_mismatch",
            "program p\n  type :: box\n    integer, pointer :: ip\n  end type\n  real, pointer :: rp\n  type(box), parameter :: b = box(null(rp))\nend program\n",
        ),
        (
            "const_ctor_null_mold_rank_mismatch",
            "program p\n  type :: box\n    integer, pointer :: ip\n  end type\n  integer, pointer :: ap(:)\n  type(box), parameter :: b = box(null(ap))\nend program\n",
        ),
        (
            "mod_null_mold_before_ptr_stmt",
            "module mod_m\n  integer :: m\n  integer, parameter :: k = kind(null(m))\n  pointer :: m\nend module\n",
        ),
        (
            "mod_use_nonptr_hybrid_mold",
            "module m_base\n  real(8) :: m\nend module\nmodule mod_m\n  use m_base, only: m\n  integer, parameter :: k = kind(null(m))\n  integer :: m\n  pointer :: m\nend module\n",
        ),
        (
            "mod_use_ptr_shadowed_before_ptr",
            "module m_base\n  real(8), pointer :: m\nend module\nmodule mod_m\n  use m_base, only: m\n  integer :: m\n  integer, parameter :: k = kind(null(m))\n  pointer :: m\nend module\n",
        ),
        (
            "proc_null_mold_before_ptr_stmt",
            "program p\n  integer :: m\n  integer, parameter :: k = kind(null(m))\n  pointer :: m\nend program\n",
        ),
        (
            "proc_host_nonptr_hybrid_mold",
            "module mod_m\n  real(8) :: m\ncontains\n  subroutine s()\n    integer, parameter :: k = kind(null(m))\n    integer :: m\n    pointer :: m\n  end subroutine\nend module\n",
        ),
        (
            "block_host_nonptr_hybrid_mold",
            "program p\n  real(8) :: m\n  block\n    integer, parameter :: k = kind(null(m))\n    integer :: m\n    pointer :: m\n  end block\nend program\n",
        ),
        (
            "iface_body_hybrid_mold",
            "module mod_m\n  real(8) :: m\n  interface\n    subroutine ext(x)\n      integer, parameter :: k = kind(null(m))\n      integer :: m\n      pointer :: m\n      integer :: x(k)\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "const_member_ptr_to_cptr",
            "program p\n  use iso_c_binding, only: c_ptr\n  implicit none\n  type :: box\n    integer, pointer :: ip => null()\n  end type\n  type(box), parameter :: b = box()\n  type(c_ptr), parameter :: bad = b%ip\nend program\n",
        ),
        (
            "const_member_alloc_to_cptr",
            "program p\n  use iso_c_binding, only: c_ptr\n  implicit none\n  type :: box\n    integer, allocatable :: ia\n  end type\n  type(box), parameter :: b = box()\n  type(c_ptr), parameter :: bad = b%ia\nend program\n",
        ),
        (
            "zero_trip_const_member_ptr",
            "program p\n  implicit none\n  type :: box\n    integer, pointer :: ip => null()\n  end type\n  type(box), parameter :: b = box()\n  integer, parameter :: bad(0) = [(b%ip, i = 1, 0)]\nend program\n",
        ),
    ]);
}

#[test]
fn operator_operands_rejected() {
    for (label, src) in [
        (
            "complex_ordered_comparison_of_empty_arrays",
            "program p\n  complex, parameter :: z(0) = (/ complex :: /)\n  logical, parameter :: bad(0) = (z < z)\n  print *, size(bad)\nend program p\n",
        ),
        (
            "constant_operands_of_different_shapes",
            "program p\n  integer, parameter :: bad(2) = [1, 2] + [1, 2, 3]\n  print *, bad\nend program p\n",
        ),
        (
            "undefined_binary_operator",
            "program p\n  implicit none\n  integer :: a = 1, b = 2\n  print *, a .nosuchop. b\nend program p\n",
        ),
        (
            "undefined_unary_operator",
            "program p\n  implicit none\n  integer :: a = 1\n  print *, .nosuchop. a\nend program p\n",
        ),
        (
            "complex_ordered_comparison",
            "program p\n  complex :: z1 = (1.0, 2.0), z2 = (3.0, 4.0)\n  print *, z1 < z2\nend program p\n",
        ),
        (
            "character_addition",
            "program p\n  print *, 'a' + 'b'\nend program p\n",
        ),
        (
            "character_negation",
            "program p\n  print *, -'abc'\nend program p\n",
        ),
        (
            "operands_of_different_ranks",
            "program p\n  integer :: a(2, 2), b(4)\n  a = 1; b = 2\n  print *, a + b\nend program p\n",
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
fn subscripts_substrings_and_component_references_rejected() {
    for (label, src) in [
        (
            "component_of_nonderived_variable",
            "program p\n  integer :: x = 5\n  print *, x%bogus\nend program p\n",
        ),
        (
            "substring_of_integer_function_result",
            "program p\n  print *, f()(1:1)\ncontains\n  integer function f()\n    f = 42\n  end function f\nend program p\n",
        ),
        (
            "subscripted_scalar_constant",
            "program p\n  integer, parameter :: x = 5\n  print *, x(1)\nend program p\n",
        ),
        (
            "subscripted_scalar_component",
            "program p\n  type :: t\n    integer :: x\n  end type t\n  type(t) :: o\n  o%x = 1\n  print *, o%x(1)\nend program p\n",
        ),
        (
            "more_subscripts_than_rank",
            "program p\n  integer :: a(4) = [1, 2, 3, 4]\n  print *, a(1, 2, 3)\nend program p\n",
        ),
        (
            "fewer_subscripts_than_rank",
            "program p\n  integer :: m(2, 2)\n  m = 1\n  print *, m(1)\nend program p\n",
        ),
        (
            "rank_two_vector_subscript",
            "program p\n  integer :: a(4) = [1, 2, 3, 4], idx(2, 2)\n  idx = 1\n  print *, a(idx)\nend program p\n",
        ),
        (
            "substring_with_stride",
            "program p\n  character(len=6) :: s = 'abcdef'\n  print *, s(1:5:2)\nend program p\n",
        ),
        (
            "subscripted_scalar_variable",
            "program p\n  integer :: x\n  x = 5\n  print *, x(1)\nend program\n",
        ),
        (
            "subscripted_scalar_hiding_intrinsic",
            "program p\n  real :: sin\n  sin = 2.0\n  print *, sin(1.0)\nend program\n",
        ),
        (
            "subscripted_scalar_dummy",
            "subroutine s(x)\n  integer, intent(in) :: x\n  print *, x(1)\nend subroutine\n",
        ),
        (
            "subscripted_scalar_module_variable",
            "module m\n  integer :: g = 1\nend module\nprogram p\n  use m\n  print *, g(1)\nend program\n",
        ),
        (
            "subscripted_scalar_character",
            "program p\n  character(len=5) :: s\n  s = 'abc'\n  print *, s(1)\nend program\n",
        ),
        (
            "substring_with_stride_of_component_array",
            r#"
program p
  implicit none
  type :: pt
    character(len=10) :: tag
  end type
  type(pt) :: pts(3)
  print *, pts(:)%tag(2:4:2)
end program
"#,
        ),
    ] {
        let errs = analyze(src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
    for (label, expr) in [
        ("real_vector_subscript", "a([1.5, 2.5])"),
        ("zero_subscript_stride", "a(1:5:0)"),
        ("keyword_subscript", "a(foo=3)"),
        ("character_subscript", "a('x')"),
        ("array_substring_bound", "s([1, 2]:3)"),
    ] {
        let src = format!(
            "program p\n  implicit none\n  integer :: a(5) = [1,2,3,4,5]\n  character(len=5) :: s = 'hello'\n  print *, {expr}\nend program\n"
        );
        let errs = analyze(&src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
    // At most one part-ref has nonzero rank; a part-name right of it is not a POINTER.
    for (label, stmt) in [
        ("pointer_component_of_structure_array", "b%p = 42"),
        ("array_component_of_structure_array", "print *, b%v"),
    ] {
        let src = format!(
            "program p\n  implicit none\n  type :: box\n    integer, pointer :: p => null()\n    integer :: v(3)\n  end type\n  type(box) :: b(2)\n  {stmt}\nend program\n"
        );
        let errs = analyze(&src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
}

#[test]
fn structure_constructors_rejected() {
    for (label, src) in [
        (
            "c_null_ptr_to_integer_pointer_component",
            "program p\n  use iso_c_binding\n  type :: b\n    integer, pointer :: q\n  end type\n  type(b) :: v\n  v = b(q = c_null_ptr)\nend program\n",
        ),
        (
            "null_mold_type_differs_from_component",
            "program p\n  type :: b\n    integer, pointer :: q\n  end type\n  real, pointer :: rp\n  type(b) :: v\n  v = b(q = null(rp))\nend program\n",
        ),
        (
            "pointer_component_from_expression",
            "program p\n  type :: box\n    integer, pointer :: q\n  end type\n  type(box) :: b\n  b = box(q = 42)\nend program\n",
        ),
        (
            "pointer_component_character_length_differs",
            "program p\n  type :: t\n    character(len=5), pointer :: q\n  end type\n  character(len=2), target :: s = 'hi'\n  type(t) :: v\n  v = t(s)\nend program\n",
        ),
    ] {
        let errs = analyze(src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
    for (label, expr) in [
        ("unknown_component_keyword", "t(nope=1)"),
        ("component_keyword_repeated", "t(x=1, x=2)"),
        ("more_values_than_components", "t(1, a, 99)"),
        ("character_value_for_integer_component", "t('abc', a)"),
        (
            "rank_one_value_for_rank_two_component",
            "t(1, [1, 2, 3, 4])",
        ),
    ] {
        let src = format!(
            "program p\n  implicit none\n  type :: t\n    integer :: x\n    integer :: a(2, 2)\n  end type\n  integer :: a(2, 2) = 1\n  type(t) :: v\n  v = {expr}\nend program\n"
        );
        let errs = analyze(&src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
}

#[test]
fn array_constructors_rejected() {
    for (label, src) in [
        (
            "constructor_of_undefined_type",
            "program p\n  print *, [type(no_such_t) :: 1, 2]\nend program p\n",
        ),
        (
            "integer_and_character_items",
            "program p\n  print *, [1, 'hello']\nend program\n",
        ),
        (
            "nested_empty_implied_do_exceeds_step_budget",
            "program p\n  integer, parameter :: a(0) = [([([(1, k=1,0)], j=1,65536)], i=1,65536)]\nend program\n",
        ),
        (
            "assumed_length_type_spec",
            "program p\n  character(len=2) :: a(1)\n  a = [character(len=*) :: 'ab']\nend program\n",
        ),
        (
            "deferred_length_type_spec",
            "program p\n  character(len=2) :: a(1)\n  a = [character(len=:) :: 'ab']\nend program\n",
        ),
        (
            "undeclared_length_under_implicit_none",
            "program p\n  implicit none\n  character(len=:), allocatable :: a(:)\n  a = [character(len=undeclared) :: 'ab']\nend program\n",
        ),
        (
            "character_type_spec_length_exceeds_limit",
            "program p\n  print *, [character(len=2000000000) :: 'a']\nend program\n",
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
fn deeply_nested_empty_array_constructor_accepted() {
    let mut nested = String::from("[(1, i = 1, 0)]");
    for _ in 0..22 {
        nested = format!("[{nested}]");
    }
    let src = format!(
        "program p\n  integer, parameter :: a(0) = {nested}\n  if (size(a) /= 0) stop 1\nend program\n"
    );
    let res = analyze(&src);
    assert!(res.is_ok(), "{res:?}");
}

#[test]
fn array_intrinsic_arguments_rejected() {
    for (label, src) in [
        (
            "merge_operands_of_different_shapes",
            "program p\n  integer, parameter :: bad(2) = merge([1, 2], [3, 4, 5], [.true., .false.])\n  print *, bad\nend program p\n",
        ),
        (
            "cmplx_operands_of_different_shapes",
            "program p\n  complex, parameter :: bad(3) = cmplx((/ real :: /), [1.0, 2.0, 3.0])\n  print *, size(bad)\nend program p\n",
        ),
        (
            "sum_mask_rank_differs",
            "program p\n  integer :: a(2, 2) = 1\n  logical :: m(4) = .true.\n  print *, sum(a, mask=m)\nend program\n",
        ),
        (
            "cshift_shift_rank_differs",
            "program p\n  integer :: a(2, 2, 2) = 1, s(2) = 1\n  print *, cshift(a, s)\nend program\n",
        ),
        (
            "reshape_shape_of_rank_two",
            "program p\n  integer :: a(4) = 1, s(2, 2) = 1\n  print *, reshape(a, s)\nend program\n",
        ),
        (
            "spread_result_rank_exceeds_fifteen",
            "program p\n  integer :: a(1,1,1,1,1,1,1,1,1,1,1,1,1,1,1)\n  print *, spread(a, 1, 1)\nend program\n",
        ),
        (
            "dot_product_of_rank_two",
            "program p\n  integer :: a(2, 2) = 1, b(2, 2) = 1\n  print *, dot_product(a, b)\nend program\n",
        ),
        (
            "allocated_of_nonallocatable",
            "program p\n  integer :: x = 1\n  print *, allocated(x)\nend program\n",
        ),
        (
            "associated_of_nonpointer",
            "program p\n  integer :: a(1) = 1, b(1) = 1\n  print *, associated(a, b)\nend program\n",
        ),
        (
            "present_of_nonoptional",
            "program p\n  integer :: x = 1\n  print *, present(x)\nend program\n",
        ),
        (
            "merge_character_lengths_differ",
            "program p\n  character(len=5) :: s\n  s = merge('ab', 'cde', .true.)\nend program\n",
        ),
        (
            "merge_derived_types_differ",
            "program p\n  type :: t1\n    integer :: a\n  end type\n  type :: t2\n    integer :: b(8)\n  end type\n  type(t1) :: x\n  type(t2) :: y\n  x = merge(x, y, .true.)\nend program\n",
        ),
        (
            "merge_mask_not_logical",
            "program p\n  integer :: x\n  x = merge(1, 2, 3)\nend program\n",
        ),
        (
            "pack_without_mask",
            "program p\n  integer :: a(2) = [1, 2]\n  print *, pack(a)\nend program\n",
        ),
        (
            "pack_vector_type_differs",
            "program p\n  type :: t1\n    integer :: a\n  end type\n  type :: t2\n    integer :: b(4)\n  end type\n  type(t1) :: a(2)\n  type(t2) :: v(2)\n  logical :: m(2) = .true.\n  print *, size(pack(a, m, v))\nend program\n",
        ),
        (
            "unpack_field_type_differs",
            "program p\n  integer :: v(1) = [1]\n  logical :: m(2) = [.true., .false.]\n  real :: f(2) = [1.0, 2.0]\n  print *, unpack(v, m, f)\nend program\n",
        ),
        (
            "size_dim_out_of_range",
            "program p\n  integer :: a(3)\n  print *, size(a, 99)\nend program\n",
        ),
        (
            "lbound_dim_zero",
            "program p\n  integer :: a(3)\n  print *, lbound(a, 0)\nend program\n",
        ),
        (
            "sum_dim_out_of_range",
            "program p\n  integer :: a(3) = [1, 2, 3]\n  print *, sum(a, 2)\nend program\n",
        ),
        (
            "unknown_keyword",
            "program p\n  print *, abs(foo=1)\nend program\n",
        ),
        (
            "command_argument_count_with_argument",
            "program p\n  print *, command_argument_count(1)\nend program\n",
        ),
        (
            "c_loc_of_expression",
            "program p\n  use iso_c_binding\n  type(c_ptr) :: cp\n  cp = c_loc(1 + 2)\nend program\n",
        ),
        (
            "c_loc_of_parenthesized_variable",
            "program p\n  use iso_c_binding\n  integer, target :: x = 1\n  type(c_ptr) :: cp\n  cp = c_loc((x))\nend program\n",
        ),
        (
            "c_associated_of_integer",
            "program p\n  use iso_c_binding\n  print *, c_associated(42)\nend program\n",
        ),
        (
            "trim_of_array",
            "program p\n  character(len=4) :: a(2) = ['a   ', 'b   ']\n  print *, trim(a)\nend program\n",
        ),
        (
            "repeat_ncopies_of_character",
            "program p\n  print *, repeat('a', 'b')\nend program\n",
        ),
        (
            "transfer_without_mold",
            "program p\n  print *, transfer(1)\nend program\n",
        ),
        (
            "transfer_size_of_character",
            "program p\n  print *, transfer(1, 2, 'bad')\nend program\n",
        ),
        (
            "shape_without_source",
            "program p\n  print *, shape()\nend program\n",
        ),
        (
            "transpose_without_matrix",
            "program p\n  print *, transpose()\nend program\n",
        ),
        (
            "spread_without_source",
            "program p\n  print *, spread(dim=1, ncopies=2)\nend program\n",
        ),
        (
            "spread_dim_out_of_range",
            "program p\n  integer :: a(2) = [1, 2]\n  print *, spread(a, dim=3, ncopies=2)\nend program\n",
        ),
        (
            "maxloc_back_of_integer",
            "program p\n  integer :: a(2) = [1, 2]\n  print *, maxloc(a, back=1)\nend program\n",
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
            "unpack_field_rank_differs_from_mask",
            "out2 = unpack(v, m2, f1)",
        ),
        ("unpack_scalar_mask", "out2 = unpack(v, .true., 0)"),
        ("pack_of_scalar", "v = pack(1, .true.)"),
        ("pack_mask_rank_differs", "v = pack(out2, m1)"),
    ] {
        let src = format!(
            "program p\n  implicit none\n  integer :: v(4) = [1,2,3,4], f1(4) = 0, out2(2,2) = 0\n  logical :: m2(2,2) = .true., m1(4) = .true.\n  {stmt}\nend program\n"
        );
        let errs = analyze(&src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
}

#[test]
fn numeric_and_inquiry_intrinsic_arguments_rejected() {
    for (label, src) in [
        (
            "bit_size_of_real_in_constant",
            "program p\n  integer, parameter :: n = bit_size(1.0_8)\n  print *, n\nend program p\n",
        ),
        (
            "bit_size_of_real_variable",
            "program p\n  real(8) :: x = 1.0_8\n  print *, bit_size(x)\nend program p\n",
        ),
        (
            "max_arguments_of_different_ranks",
            "program p\n  integer :: a(2, 2), b(4)\n  a = 1; b = 2\n  print *, max(a, b)\nend program p\n",
        ),
        (
            "max_with_one_argument",
            "program p\n  print *, max(1)\nend program\n",
        ),
        (
            "max_keyword_a1_repeated",
            "program p\n  print *, max(a1=1, a1=2)\nend program\n",
        ),
        (
            "max_positional_and_keyword_a1",
            "program p\n  print *, max(1, a1=2)\nend program\n",
        ),
        (
            "max_positional_after_keyword",
            "program p\n  print *, max(a2=2, 1)\nend program\n",
        ),
        (
            "max_keyword_with_leading_zero",
            "program p\n  print *, max(a01=1, a2=2)\nend program\n",
        ),
        (
            "max_without_a2",
            "program p\n  print *, max(a1=1, a3=3)\nend program\n",
        ),
        (
            "max_of_integer_and_character",
            "program p\n  print *, max(1, 'abc')\nend program\n",
        ),
        (
            "max_of_complex",
            "program p\n  print *, max((1.0, 2.0), (3.0, 4.0))\nend program\n",
        ),
        (
            "max_of_logical",
            "program p\n  print *, max(.true., .false.)\nend program\n",
        ),
        (
            "kind_argument_array",
            "program p\n  print *, int(1.5, kind=[4, 8])\nend program\n",
        ),
        (
            "kind_argument_not_constant",
            "program p\n  integer :: k = 4\n  print *, int(1.5, kind=k)\nend program\n",
        ),
        (
            "max_with_one_argument_in_constant",
            "program p\n  integer, parameter :: x = max(5)\nend program\n",
        ),
        (
            "max0_of_character",
            "program p\n  print *, max0('a', 'b')\nend program\n",
        ),
        (
            "dmax1_of_character",
            "program p\n  print *, dmax1('x', 'y')\nend program\n",
        ),
        (
            "kind_of_null_without_mold_in_constant",
            "program p\n  integer, parameter :: k = kind(null())\nend program\n",
        ),
        (
            "radix_of_character_in_constant",
            "program p\n  integer, parameter :: r = radix('abc')\nend program\n",
        ),
        (
            "kind_of_derived_type",
            "program p\n  type :: t\n    integer :: a\n  end type\n  type(t) :: x\n  print *, kind(x)\nend program\n",
        ),
        (
            "huge_of_character",
            "program p\n  print *, huge('abc')\nend program\n",
        ),
        (
            "epsilon_of_integer",
            "program p\n  print *, epsilon(1)\nend program\n",
        ),
        (
            "tiny_of_integer",
            "program p\n  print *, tiny(1)\nend program\n",
        ),
    ] {
        let errs = analyze(src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
}

/// NULL() is a pointer or an absent actual, not a value.
#[test]
fn null_references_outside_pointer_contexts_rejected() {
    for (label, src) in [
        (
            "null_with_nonpointer_mold",
            "program p\n  integer, pointer :: q\n  q => null(42)\nend program\n",
        ),
        (
            "null_assigned_to_variable",
            "program p\n  integer :: x\n  x = null()\nend program\n",
        ),
        (
            "null_array_mold_in_elemental_max",
            "program p\n  integer, pointer :: q(:)\n  integer :: a(2) = [1, 2], b(2)\n  b = max(a, null(q))\nend program\n",
        ),
        (
            "null_array_mold_in_merge",
            "program p\n  integer, pointer :: q(:)\n  integer :: a(2) = [1, 2], b(2)\n  b = merge(a, null(q), [.true., .false.])\nend program\n",
        ),
        (
            "null_array_mold_in_sum",
            "program p\n  integer, pointer :: q(:)\n  print *, sum(null(q))\nend program\n",
        ),
        (
            "null_array_mold_as_binary_operand",
            "program p\n  integer, pointer :: q(:)\n  integer :: a(2) = [1, 2], b(2)\n  b = null(q) + a\nend program\n",
        ),
        (
            "null_mold_as_unary_operand",
            "program p\n  integer, pointer :: q\n  integer :: x\n  x = -null(q)\nend program\n",
        ),
        (
            "null_mold_in_array_constructor",
            "program p\n  integer, pointer :: q\n  integer :: a(1)\n  a = [null(q)]\nend program\n",
        ),
        (
            "null_mold_in_print",
            "program p\n  integer, pointer :: q\n  print *, null(q)\nend program\n",
        ),
        (
            "null_mold_as_if_condition",
            "program p\n  logical, pointer :: q\n  if (null(q)) stop 1\nend program\n",
        ),
        (
            "null_mold_as_do_while_condition",
            "program p\n  logical, pointer :: q\n  do while (null(q))\n  end do\nend program\n",
        ),
        (
            "null_mold_as_case_selector",
            "program p\n  integer, pointer :: q\n  select case (null(q))\n  case (1)\n  end select\nend program\n",
        ),
        (
            "null_array_mold_as_where_mask",
            "program p\n  logical, pointer :: q(:)\n  integer :: a(2)\n  where (null(q)) a = 1\nend program\n",
        ),
        (
            "null_mold_as_forall_mask",
            "program p\n  logical, pointer :: q\n  integer :: i, a(2)\n  forall (i = 1:2, null(q)) a(i) = 1\nend program\n",
        ),
        (
            "null_mold_as_subscript",
            "program p\n  integer, pointer :: q\n  integer :: a(2)\n  a(null(q)) = 1\nend program\n",
        ),
        (
            "null_mold_to_implicit_interface",
            "program p\n  integer, pointer :: q\n  call ext_sub(null(q))\nend program\n",
        ),
        (
            "component_of_null_mold",
            "program p\n  type :: t\n    integer :: v\n  end type\n  type(t), pointer :: q\n  print *, null(q)%v\nend program\n",
        ),
        (
            "substring_of_null_mold",
            "program p\n  character(len=4), pointer :: q\n  print *, null(q)(1:2)\nend program\n",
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
fn intrinsic_subroutine_arguments_rejected() {
    for (label, src) in [
        (
            "move_alloc_of_nonallocatable",
            "program p\n  integer :: a, b\n  call move_alloc(a, b)\nend program\n",
        ),
        (
            "move_alloc_ranks_differ",
            "program p\n  integer, allocatable :: a(:), b(:, :)\n  call move_alloc(a, b)\nend program\n",
        ),
        (
            "move_alloc_types_differ",
            "program p\n  integer, allocatable :: a(:)\n  real, allocatable :: b(:)\n  call move_alloc(a, b)\nend program\n",
        ),
        (
            "c_f_pointer_to_nonpointer",
            "program p\n  use iso_c_binding\n  integer :: x\n  call c_f_pointer(c_null_ptr, x)\nend program\n",
        ),
        (
            "c_f_pointer_to_array_without_shape",
            "program p\n  use iso_c_binding\n  integer, pointer :: fp(:)\n  call c_f_pointer(c_null_ptr, fp)\nend program\n",
        ),
        (
            "c_f_pointer_from_integer",
            "program p\n  use iso_c_binding\n  integer, pointer :: fp\n  call c_f_pointer(42, fp)\nend program\n",
        ),
        (
            "mvbits_ranks_differ",
            "program p\n  integer :: a(4), b(2, 2)\n  call mvbits(a, 0, 4, b, 0)\nend program\n",
        ),
        (
            "mvbits_to_constant",
            "program p\n  call mvbits(1, 0, 1, 2, 0)\nend program\n",
        ),
        (
            "date_and_time_to_constant",
            "program p\n  call date_and_time(date='12345678')\nend program\n",
        ),
        (
            "get_command_argument_to_constant",
            "program p\n  call get_command_argument(0, '12345678')\nend program\n",
        ),
        (
            "move_alloc_character_lengths_differ",
            "program p\n  character(len=2), allocatable :: a\n  character(len=5), allocatable :: b\n  allocate(a)\n  call move_alloc(a, b)\nend program\n",
        ),
    ] {
        let errs = analyze(src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
}

/// A complex part designator (F2018 9.4.4) is rejected by name, as a value and as a
/// variable.
#[test]
fn a_complex_part_designator_is_rejected_by_name() {
    for (stmt, part) in [("x = z%re", "RE"), ("z%IM = 1.0", "IM")] {
        let src = alloc::format!(
            "program p\n  complex :: z\n  real :: x\n  z = (1.0, 2.0)\n  {stmt}\nend program\n"
        );
        let errs = analyze(&src).expect_err(stmt);
        let want = alloc::format!("the complex part designator %{part} is not supported");
        assert!(errs.iter().any(|e| e.message == want), "{stmt}: {errs:?}");
    }
}

#[test]
fn boz_literal_constant_outside_its_contexts_is_diagnosed() {
    let only = "a BOZ literal constant is allowed only in DATA or as an argument of INT, REAL, \
                DBLE, CMPLX, IAND, IOR, or IEOR";
    let cases = [
        ("i = z'FF'", only),
        ("i = z'FF' + 1", only),
        ("print *, o'17'", only),
        ("i = ishft(z'FF', 1)", only),
        ("i = max(b'101', 1)", only),
        ("x = float(z'FF')", only),
        ("j = sum([z'1', z'2'])", only),
        ("call s(z'FF')", only),
        (
            "i = iand(z'FF', z'0F')",
            "the arguments of `iand` cannot both be BOZ literal constants",
        ),
        (
            "data x /z'40000000'/",
            "a BOZ literal constant in DATA cannot initialize non-INTEGER `x`",
        ),
    ];
    for (stmt, msg) in cases {
        let src = alloc::format!(
            "program p\n  integer :: i, j\n  real :: x\n  {stmt}\nend program\nsubroutine s(k)\n  integer k\nend\n"
        );
        let errs = analyze(&src).expect_err(stmt);
        assert!(errs.iter().any(|e| e.message == msg), "{stmt}: {errs:?}");
    }
    for decl in [
        "integer, parameter :: k = z'FF'",
        "integer :: k = o'7'",
        "integer :: k / z'FF' /",
    ] {
        let src = alloc::format!("program p\n  {decl}\nend program\n");
        let errs = analyze(&src).expect_err(decl);
        assert!(errs.iter().any(|e| e.message == only), "{decl}: {errs:?}");
    }
}
