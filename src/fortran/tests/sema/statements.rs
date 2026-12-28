//! Semantic checks of executable statements and constructs.

use super::*;

#[test]
fn allocate_type_spec_source_and_mold_rejected() {
    assert_rejected(&[
        (
            "alloc_def_char_scalar_bare",
            r#"
program p
  character(len=:), allocatable :: s
  allocate(s)
end program
"#,
        ),
        (
            "alloc_def_char_array_bare",
            r#"
program p
  character(len=:), allocatable :: a(:)
  allocate(a(5))
end program
"#,
        ),
        (
            "allocate_typespec_with_source",
            "program p\n  implicit none\n  integer, allocatable :: x\n  allocate(integer :: x, source=1)\nend program\n",
        ),
        (
            "allocate_typespec_with_mold",
            "program p\n  implicit none\n  integer, allocatable :: x\n  allocate(integer :: x, mold=1)\nend program\n",
        ),
        (
            "allocate_real_source_int",
            "program p\n  implicit none\n  real, allocatable :: r\n  allocate(r, source=1)\nend program\n",
        ),
        (
            "allocate_char_source_len_mismatch",
            "program p\n  implicit none\n  character(len=3), allocatable :: s\n  allocate(s, source='abcde')\nend program\n",
        ),
        (
            "allocate_char_mold_len_mismatch",
            "program p\n  implicit none\n  character(len=3), allocatable :: s\n  allocate(s, mold='abcde')\nend program\n",
        ),
    ]);
}

#[test]
fn assignment_to_non_variables_rejected() {
    assert_rejected(&[
        (
            "assign_func_with_result",
            r#"
function f(x) result(r)
  integer :: x, r
  f = x + 1
  r = 0
end function
"#,
        ),
        (
            "assign_subroutine_name",
            r#"
subroutine s()
  s = 1
end subroutine
"#,
        ),
        (
            "assign_derived_type",
            r#"
program p
  type :: t
    integer :: a
  end type
  t = 5
end program
"#,
        ),
        (
            "assign_external",
            r#"
program p
  external :: sub
  sub = 5
end program
"#,
        ),
        (
            "assign_intrinsic",
            r#"
program p
  intrinsic :: sin
  sin = 5.0
end program
"#,
        ),
        (
            "assign_contains_proc",
            r#"
program p
  foo = 5
contains
  subroutine foo()
  end subroutine
end program
"#,
        ),
        (
            "assign_stmt_func",
            r#"
program p
  sf(x) = x + 1.0
  sf = 2.0
end program
"#,
        ),
    ]);
}

#[test]
fn components_of_constants_and_function_results_rejected_as_variables() {
    assert_rejected(&[
        (
            "assignment_to_parameter_pointer_component",
            r#"
program p_const_ptr_assign
  implicit none
  type :: box
    integer, pointer :: p => null()
  end type
  type(box), parameter :: c = box()
  c%p = 42
end program
"#,
        ),
        (
            "assignment_to_constructor_pointer_component",
            r#"
program p_ctor_ptr_assign
  implicit none
  type :: box
    integer, pointer :: p => null()
  end type
  integer, target :: t = 1
  box(t)%p = 42
end program
"#,
        ),
        (
            "pointer_assignment_through_parameter_component",
            r#"
program p_const_ptr_reassoc
  implicit none
  type :: box
    integer, pointer :: p => null()
  end type
  type :: outer
    type(box), pointer :: b => null()
  end type
  type(outer), parameter :: o = outer()
  integer, target :: t = 1
  o%b%p => t
end program
"#,
        ),
        (
            "allocate_through_parameter_component",
            r#"
program p_const_ptr_alloc
  implicit none
  type :: box
    integer, pointer :: p => null()
  end type
  type :: outer
    type(box), pointer :: b => null()
  end type
  type(outer), parameter :: o = outer()
  allocate(o%b%p)
end program
"#,
        ),
        (
            "parameter_pointer_component_as_target",
            r#"
program p_const_ptr_target
  implicit none
  type :: box
    integer, pointer :: p => null()
  end type
  type(box), parameter :: c = box()
  integer, pointer :: q => null()
  q => c%p
end program
"#,
        ),
        (
            "c_loc_of_parameter_pointer_component",
            r#"
program p_const_ptr_cloc
  use iso_c_binding
  implicit none
  type :: box
    integer, pointer :: p => null()
  end type
  type(box), parameter :: c = box()
  type(c_ptr) :: cp
  cp = c_loc(c%p)
end program
"#,
        ),
        (
            "assignment_to_function_result_pointer_component",
            r#"
program p_call_ptr_assign
  implicit none
  type :: box
    integer, pointer :: p => null()
  end type
  integer, target :: t = 1
  make_box()%p = 42
contains
  function make_box() result(b)
    type(box) :: b
    b%p => t
  end function
end program
"#,
        ),
        (
            "pointer_assignment_to_intent_in_component",
            r#"
program p_intent_in_ptr_reassoc
  implicit none
  type :: box
    integer, pointer :: p => null()
  end type
  integer, target :: t = 1
  type(box) :: b
  b%p => t
  call bad_in(b)
contains
  subroutine bad_in(x)
    type(box), intent(in) :: x
    x%p => t
  end subroutine
end program
"#,
        ),
        (
            "associated_ctor_ptr_field",
            "program p\n  type :: box\n    integer, pointer :: ip => null()\n  end type\n  print *, associated(box(null())%ip)\nend program\n",
        ),
        (
            "associated_param_ptr_field",
            "program p\n  type :: box\n    integer, pointer :: ip => null()\n  end type\n  type(box), parameter :: pb = box(null())\n  print *, associated(pb%ip)\nend program\n",
        ),
        (
            "associated_nonptr_call_field",
            "program p\n  type :: box\n    integer, pointer :: ip => null()\n  end type\n  print *, associated(mk()%ip)\ncontains\n  type(box) function mk()\n    mk%ip => null()\n  end function\nend program\n",
        ),
        (
            "allocated_nonptr_call_field",
            "program p\n  type :: wrap\n    integer, allocatable :: ia\n  end type\n  print *, allocated(mk()%ia)\ncontains\n  type(wrap) function mk()\n  end function\nend program\n",
        ),
        (
            "allocate_nonptr_call_field",
            "program p\n  type :: wrap\n    integer, allocatable :: ia\n  end type\n  allocate(mk()%ia)\ncontains\n  type(wrap) function mk()\n  end function\nend program\n",
        ),
        (
            "ptr_dummy_nonptr_call_field",
            "program p\n  type :: box\n    integer, pointer :: ip => null()\n  end type\n  call take_p(mk()%ip)\ncontains\n  type(box) function mk()\n    mk%ip => null()\n  end function\n  subroutine take_p(q)\n    integer, pointer :: q\n  end subroutine\nend program\n",
        ),
        (
            "alloc_dummy_nonptr_call_field",
            "program p\n  type :: wrap\n    integer, allocatable :: ia\n  end type\n  call take_a(mk()%ia)\ncontains\n  type(wrap) function mk()\n  end function\n  subroutine take_a(q)\n    integer, allocatable, intent(in) :: q\n  end subroutine\nend program\n",
        ),
    ]);
}

#[test]
fn parenthesized_designators_rejected_as_variables() {
    assert_rejected(&[
        (
            "paren_member_assign",
            "program p\n  implicit none\n  type :: t\n    integer :: x\n  end type\n  type(t) :: v\n  (v)%x = 42\nend program\n",
        ),
        (
            "paren_array_elem_assign",
            "program p\n  implicit none\n  integer :: a(3)\n  (a)(1) = 7\nend program\n",
        ),
        (
            "paren_substring_assign",
            "program p\n  implicit none\n  character(len=5) :: s\n  (s)(1:2) = 'ab'\nend program\n",
        ),
        (
            "paren_member_read",
            "program p\n  implicit none\n  type :: t\n    integer :: x\n  end type\n  type(t) :: v\n  read *, (v)%x\nend program\n",
        ),
        (
            "paren_member_allocate",
            "program p\n  implicit none\n  type :: t\n    integer, allocatable :: a(:)\n  end type\n  type(t) :: v\n  allocate((v)%a(3))\nend program\n",
        ),
        (
            "paren_member_deallocate",
            "program p\n  implicit none\n  type :: t\n    integer, allocatable :: a(:)\n  end type\n  type(t) :: v\n  deallocate((v)%a)\nend program\n",
        ),
        (
            "paren_member_nullify",
            "program p\n  implicit none\n  type :: t\n    integer, pointer :: q => null()\n  end type\n  type(t) :: v\n  nullify((v)%q)\nend program\n",
        ),
        (
            "paren_member_move_alloc",
            "program p\n  implicit none\n  type :: t\n    integer, allocatable :: a(:)\n  end type\n  type(t) :: v\n  integer, allocatable :: b(:)\n  call move_alloc((v)%a, b)\nend program\n",
        ),
        (
            "paren_member_ptr_lhs",
            "program p\n  implicit none\n  type :: t\n    integer, pointer :: q => null()\n  end type\n  type(t) :: v\n  integer, target :: k = 1\n  (v)%q => k\nend program\n",
        ),
        (
            "paren_member_ptr_rhs",
            "program p\n  implicit none\n  type :: t\n    integer :: x\n  end type\n  type(t), target :: v\n  integer, pointer :: ptr => null()\n  ptr => (v)%x\nend program\n",
        ),
        (
            "paren_member_cloc",
            "program p\n  use iso_c_binding\n  implicit none\n  type :: t\n    integer :: x\n  end type\n  type(t), target :: v\n  type(c_ptr) :: cp\n  cp = c_loc((v)%x)\nend program\n",
        ),
        (
            "paren_internal_write",
            "program p\n  implicit none\n  character(len=5) :: s\n  write((s)(1:2), '(i2)') 1\nend program\n",
        ),
        (
            "paren_member_intent_out_arg",
            "program p\n  implicit none\n  type :: t\n    integer :: x\n  end type\n  type(t) :: v\n  call set_x((v)%x)\ncontains\n  subroutine set_x(a)\n    integer, intent(out) :: a\n    a = 1\n  end subroutine\nend program\n",
        ),
        (
            "paren_member_allocated",
            "program p\n  implicit none\n  type :: t\n    integer, allocatable :: a(:)\n  end type\n  type(t) :: v\n  print *, allocated((v)%a)\nend program\n",
        ),
        (
            "paren_member_associated",
            "program p\n  implicit none\n  type :: t\n    integer, pointer :: q => null()\n  end type\n  type(t) :: v\n  print *, associated((v)%q)\nend program\n",
        ),
    ]);
}

#[test]
fn select_case_selectors_and_overlapping_cases_rejected() {
    assert_rejected(&[
        (
            "select_case_nonconst_selector",
            "program p\n  implicit none\n  integer :: x = 2, n = 2\n  select case (x)\n  case (n)\n    print *, 1\n  end select\nend program\n",
        ),
        (
            "select_case_int_range_overlap",
            "program p\n  implicit none\n  integer :: x = 2\n  select case (x)\n  case (1:3)\n    print *, 1\n  case (2:4)\n    print *, 2\n  end select\nend program\n",
        ),
        (
            "select_case_int_open_overlap",
            "program p\n  implicit none\n  integer :: x = 5\n  select case (x)\n  case (1:)\n    print *, 1\n  case (5)\n    print *, 2\n  end select\nend program\n",
        ),
        (
            "select_case_logical_dup",
            "program p\n  implicit none\n  logical :: l = .true.\n  select case (l)\n  case (.true.)\n    print *, 1\n  case (.true.)\n    print *, 2\n  end select\nend program\n",
        ),
        (
            "select_case_char_pad_overlap",
            "program p\n  implicit none\n  character(len=3) :: s = 'a'\n  select case (s)\n  case ('a')\n    print *, 1\n  case ('a  ')\n    print *, 2\n  end select\nend program\n",
        ),
        (
            "select_case_char_range_overlap",
            "program p\n  implicit none\n  character(len=1) :: s = 'b'\n  select case (s)\n  case ('a':'c')\n    print *, 1\n  case ('b':'d')\n    print *, 2\n  end select\nend program\n",
        ),
    ]);
}

#[test]
fn loop_and_implied_do_indices_and_steps_rejected() {
    assert_rejected(&[
        (
            "forall_index_hides_function_then_referenced",
            r#"
program p
  implicit none
  integer :: a(3)
  forall (integer :: f = 1:3) a(f) = f(2)
contains
  pure integer function f(x)
    integer, intent(in) :: x
    f = x * 10
  end function
end program
"#,
        ),
        (
            "forall_modify_index",
            "program p\n  implicit none\n  forall (integer :: i = 1:5)\n    i = 2\n  end forall\nend program\n",
        ),
        (
            "forall_non_int_index",
            "program p\n  implicit none\n  real :: x\n  integer :: a(5)\n  forall (x = 1:5) a(1) = 1\nend program\n",
        ),
        (
            "do_concurrent_modify_index",
            "program p\n  implicit none\n  do concurrent (integer :: i = 1:5)\n    i = 2\n  end do\nend program\n",
        ),
        (
            "do_concurrent_zero_step",
            "program p\n  implicit none\n  do concurrent (integer :: i = 1:5:0)\n  end do\nend program\n",
        ),
        (
            "do_concurrent_untyped_zero_step",
            "program p\n  implicit none\n  integer :: i\n  do concurrent (i = 1:5:0)\n  end do\nend program\n",
        ),
        (
            "do_loop_zero_step",
            "program p\n  implicit none\n  integer :: i\n  do i = 1, 5, 0\n  end do\nend program\n",
        ),
        (
            "ac_implied_do_non_int_index",
            "program p\n  implicit none\n  real :: x\n  integer :: a(5)\n  a = [(1, x = 1, 5)]\nend program\n",
        ),
    ]);
    // These parse and fail in semantic analysis.
    for (label, src) in [
        (
            "do_compound_zero_step",
            "program p\n  implicit none\n  integer :: i\n  do i = 1, 5, 1 - 1\n  end do\nend program\n",
        ),
        (
            "do_assign_active_var",
            "program p\n  implicit none\n  integer :: i\n  do i = 1, 5\n    i = 2\n  end do\nend program\n",
        ),
        (
            "do_nested_same_var",
            "program p\n  implicit none\n  integer :: i\n  do i = 1, 5\n    do i = 1, 3\n    end do\n  end do\nend program\n",
        ),
        (
            "do_assign_label_active_var",
            "program p\n  implicit none\n  integer :: i\n  do i = 1, 5\n    assign 10 to i\n  end do\n10 continue\nend program\n",
        ),
        (
            "do_intent_out_active_var",
            "program p\n  implicit none\n  integer :: i\n  do i = 1, 5\n    call bump(i)\n  end do\ncontains\n  subroutine bump(k)\n    integer, intent(out) :: k\n    k = 0\n  end subroutine\nend program\n",
        ),
        (
            "do_io_implied_same_var",
            "program p\n  implicit none\n  integer :: i, a(3)\n  a = 1\n  do i = 1, 3\n    print *, (a(i), i = 1, 3)\n  end do\nend program\n",
        ),
        (
            "dc_compound_zero_step",
            "program p\n  implicit none\n  do concurrent (integer :: j = 1:5:1-1)\n  end do\nend program\n",
        ),
        (
            "dc_untyped_assign_active_var",
            "program p\n  implicit none\n  integer :: i\n  do concurrent (i = 1:5)\n    i = 2\n  end do\nend program\n",
        ),
        (
            "forall_compound_zero_step",
            "program p\n  implicit none\n  integer :: i, a(5)\n  forall (i = 1:5:1-1) a(i) = i\nend program\n",
        ),
        (
            "ac_implied_do_zero_step",
            "program p\n  implicit none\n  integer :: i, a(5)\n  a = [(i, i = 1, 5, 0)]\nend program\n",
        ),
        (
            "ac_implied_do_compound_zero_step",
            "program p\n  implicit none\n  integer :: i, a(5)\n  a = [(i, i = 1, 5, 1 - 1)]\nend program\n",
        ),
        (
            "io_implied_do_zero_step",
            "program p\n  implicit none\n  integer :: i\n  print *, (i, i = 1, 5, 0)\nend program\n",
        ),
        (
            "io_implied_do_compound_zero_step",
            "program p\n  implicit none\n  integer :: i\n  print *, (i, i = 1, 5, 1 - 1)\nend program\n",
        ),
        (
            "io_read_implied_var",
            "program p\n  implicit none\n  integer :: i\n  character(len=16) :: buf = '1 2 3'\n  read(buf, *) (i, i = 1, 3)\nend program\n",
        ),
        (
            "section_compound_zero_stride",
            "program p\n  implicit none\n  integer :: a(5)\n  print *, a(1:5:1-1)\nend program\n",
        ),
        (
            "const_ac_real_idx",
            "program p\n  implicit none\n  real :: x\n  integer, parameter :: a(3) = [(1, x = 1, 3)]\nend program\n",
        ),
        (
            "const_ac_array_idx",
            "program p\n  implicit none\n  integer :: arr(2)\n  integer, parameter :: b(3) = [(1, arr = 1, 3)]\nend program\n",
        ),
        (
            "const_ac_size_real_idx",
            "program p\n  implicit none\n  real :: x\n  integer, parameter :: k = size([(1, x = 1, 3)])\nend program\n",
        ),
        (
            "imp_real_forall_idx",
            "program p\n  integer :: a(5)\n  forall (x = 1:5) a(1) = 1\nend program\n",
        ),
        (
            "imp_real_ac_idx",
            "program p\n  integer :: a(5)\n  a = [(1, x = 1, 5)]\nend program\n",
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
fn ill_typed_do_step_reports_no_zero_step_error() {
    let errs = analyze(
        "program p\n  implicit none\n  integer :: i\n  do i = 1, 5, 'x'\n  end do\nend program\n",
    )
    .expect_err("ill-typed DO step must fail");
    assert!(
        !errs.iter().any(|e| e.message.contains("cannot be zero")),
        "ill-typed DO step must not report a zero step: {errs:?}"
    );
}

#[test]
fn named_constants_redefined_rejected() {
    for (label, src) in [
        (
            "constant_assigned",
            "program p\n  integer, parameter :: k = 5\n  k = 10\nend program p\n",
        ),
        (
            "constant_as_do_variable",
            "program p\n  integer, parameter :: k = 5\n  do k = 1, 3\n    print *, k\n  end do\nend program p\n",
        ),
        (
            "constant_array_element_assigned",
            "program p\n  integer, parameter :: a(2) = [1, 2]\n  a(1) = 9\nend program p\n",
        ),
        (
            "block_constant_hiding_module_variable_assigned",
            "module m\n  integer :: g = 1\nend module m\nprogram p\n  use m\n  block\n    integer, parameter :: g = 5\n    g = 10\n  end block\nend program p\n",
        ),
        (
            "constant_pointer_component_pointer_assigned",
            "program p\n  type :: box\n    integer, pointer :: q\n  end type\n  type(box), parameter :: b = box(null())\n  integer, target :: x = 7\n  b%q => x\nend program\n",
        ),
        (
            "constant_pointer_component_allocated",
            "program p\n  type :: box\n    integer, pointer :: q\n  end type\n  type(box), parameter :: b = box(null())\n  allocate(b%q)\nend program\n",
        ),
        (
            "constant_array_element_assigned_at_start_of_body",
            r#"
program p
  implicit none
  integer, parameter :: a(3) = [10, 20, 30]
  integer :: i = 1
  a(i) = 99
  print *, a(1)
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
}

#[test]
fn assignment_targets_and_shapes_rejected() {
    for (label, src) in [
        (
            "integer_assigned_character",
            "program p\n  integer :: n\n  n = 'hello'\nend program p\n",
        ),
        (
            "rank_two_assigned_rank_one",
            "program p\n  integer :: a(2, 2), b(4)\n  b = [1, 2, 3, 4]\n  a = b\nend program p\n",
        ),
        (
            "scalar_assigned_array",
            "program p\n  integer :: x, b(4)\n  b = [1, 2, 3, 4]\n  x = b\nend program p\n",
        ),
        (
            "procedure_pointer_value_assigned",
            "program p\n  abstract interface\n    subroutine s()\n    end subroutine\n  end interface\n  procedure(s), pointer :: fp1 => null(), fp2 => null()\n  fp1 = fp2\nend program\n",
        ),
    ] {
        let errs = analyze(src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
    for (label, stmt) in [
        ("internal_write_to_concatenation", "write('a' // 'b', *) x"),
        ("read_into_expression", "read(*, *) x + 1"),
        ("parenthesized_variable_assigned", "(x) = 2"),
        ("function_reference_assigned", "mk(1) = 2"),
    ] {
        let src = format!(
            "program p\n  implicit none\n  integer :: x = 1\n  {stmt}\ncontains\n  integer function mk(k)\n    integer, intent(in) :: k\n    mk = k\n  end function\nend program\n"
        );
        let errs = analyze(&src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
}

#[test]
fn pointer_assignments_rejected() {
    for (label, src) in [
        (
            "c_null_ptr_as_target",
            "program p\n  use iso_c_binding\n  integer, pointer :: ip(:)\n  ip => c_null_ptr\nend program\n",
        ),
        (
            "null_mold_rank_differs",
            "program p\n  integer, pointer :: p1(:), p2(:, :)\n  p1 => null(p2)\nend program\n",
        ),
        (
            "literal_as_target",
            "program p\n  integer, pointer :: ptr => null()\n  ptr => 42\nend program\n",
        ),
        (
            "parenthesized_variable_as_target",
            "program p\n  integer, target :: x = 1\n  integer, pointer :: ptr => null()\n  ptr => (x)\nend program\n",
        ),
        (
            "vector_subscripted_section_as_target",
            "program p\n  integer, target :: a(4) = [1, 2, 3, 4]\n  integer :: idx(2) = [3, 1]\n  integer, pointer :: ptr(:) => null()\n  ptr => a(idx)\nend program\n",
        ),
        (
            "character_lengths_differ",
            "program p\n  character(len=2), target :: s = 'hi'\n  character(len=5), pointer :: q\n  q => s\nend program\n",
        ),
    ] {
        let errs = analyze(src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
    for (label, stmt) in [
        ("nonpointer_pointer_object", "x => a(1)"),
        ("target_rank_differs", "q2 => a"),
        ("target_type_differs", "rp => a(1)"),
    ] {
        let src = format!(
            "program p\n  implicit none\n  integer :: x\n  integer, target :: a(4)\n  integer, pointer :: q2(:,:)\n  real, pointer :: rp\n  {stmt}\nend program\n"
        );
        let errs = analyze(&src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
}

#[test]
fn allocate_deallocate_and_nullify_rejected() {
    for (label, src) in [
        (
            "allocate_procedure_pointer",
            "program p\n  abstract interface\n    subroutine s()\n    end subroutine\n  end interface\n  procedure(s), pointer :: fp => null()\n  allocate(fp)\nend program\n",
        ),
        (
            "allocate_without_upper_bound",
            "program p\n  integer, allocatable :: a(:)\n  allocate(a(:))\nend program\n",
        ),
        (
            "allocate_mold_type_differs",
            "program p\n  character(len=:), allocatable :: cs(:)\n  integer :: ia(3) = [1, 2, 3]\n  allocate(cs, mold=ia)\nend program\n",
        ),
        (
            "allocate_type_spec_differs",
            "program p\n  integer, allocatable :: x\n  allocate(real :: x)\nend program\n",
        ),
        (
            "allocate_type_spec_undefined",
            "program p\n  integer, allocatable :: x\n  allocate(type(no_such_type) :: x)\nend program\n",
        ),
        (
            "allocate_assumed_length_type_spec",
            "program p\n  character(len=:), allocatable :: s\n  allocate(character(len=*) :: s)\nend program\n",
        ),
        (
            "allocate_deferred_length_type_spec",
            "program p\n  character(len=:), allocatable :: s\n  allocate(character(len=:) :: s)\nend program\n",
        ),
        (
            "allocate_type_spec_length_differs",
            "program p\n  character(len=3), allocatable :: s\n  allocate(character(len=5) :: s)\nend program\n",
        ),
    ] {
        let errs = analyze(src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
    for (label, stmt) in [
        ("allocate_nonallocatable", "allocate(x)"),
        ("deallocate_nonallocatable", "deallocate(x)"),
        ("nullify_nonpointer", "nullify(x)"),
        ("allocate_bounds_rank_differs", "allocate(a2(4))"),
        ("allocate_array_without_bounds", "allocate(a2)"),
        ("allocate_source_rank_differs", "allocate(a2, source=b1)"),
        (
            "allocate_source_type_differs",
            "allocate(a1(2), source='hi')",
        ),
    ] {
        let src = format!(
            "program p\n  implicit none\n  integer :: x, b1(4) = 1\n  integer, allocatable :: a1(:), a2(:,:)\n  {stmt}\nend program\n"
        );
        let errs = analyze(&src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
}

#[test]
fn where_and_forall_constructs_rejected() {
    for (label, src) in [
        (
            "where_assignment_rank_differs_from_mask",
            "program p\n  logical :: m(2, 2) = .true.\n  integer :: a(4) = 0\n  where (m)\n    a = 1\n  end where\nend program\n",
        ),
        (
            "nested_where_masks_of_different_ranks",
            "program p\n  logical :: m1(4) = .true., m2(2, 2) = .true.\n  integer :: a(2, 2) = 0\n  where (m1)\n    where (m2)\n      a = 1\n    end where\n  end where\nend program\n",
        ),
        (
            "scalar_assigned_in_where",
            "program p\n  logical :: m(3) = .true.\n  integer :: s = 0\n  where (m)\n    s = 1\n  end where\nend program\n",
        ),
        (
            "print_in_where",
            "program p\n  logical :: m(3) = .true.\n  where (m)\n    print *, 1\n  end where\nend program\n",
        ),
        (
            "call_in_where",
            "module m\ncontains\n  elemental subroutine touch(x)\n    integer, intent(inout) :: x\n    x = x + 1\n  end subroutine\nend module\nprogram p\n  use m\n  integer :: a(2) = [1, 2]\n  where (a > 0)\n    call touch(a)\n  end where\nend program\n",
        ),
        (
            "call_in_forall",
            "program p\n  integer :: a(3) = [1, 2, 3], i\n  forall (i = 1:3)\n    call sub2(a(i), i)\n  end forall\ncontains\n  subroutine sub2(x, y)\n    integer, intent(inout) :: x\n    integer, intent(in) :: y\n    x = x + y\n  end subroutine\nend program\n",
        ),
        (
            "print_in_forall",
            "program p\n  integer :: a(3) = [1, 2, 3], i\n  forall (i = 1:3)\n    print *, a(i)\n  end forall\nend program\n",
        ),
        (
            "forall_index_repeated",
            "program p\n  integer :: a(3), i\n  forall (i = 1:2, i = 1:3)\n    a(i) = i\n  end forall\nend program\n",
        ),
        (
            "forall_zero_stride",
            "program p\n  integer :: a(3), i\n  forall (i = 1:3:0)\n    a(i) = i\n  end forall\nend program\n",
        ),
        (
            "elsewhere_mask_rank_differs",
            r#"
program p
  implicit none
  logical :: m2(2, 2) = .true., m1(4) = .true.
  integer :: a(2, 2) = 0
  where (m2)
    a = 1
  elsewhere (m1)
    a = 2
  end where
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
}

#[test]
fn control_statements_and_constructs_rejected() {
    for (label, src) in [
        (
            "cycle_naming_block",
            "program p\n  blk: block\n    cycle blk\n  end block blk\nend program p\n",
        ),
        (
            "if_condition_of_array",
            "program p\n  integer :: a(2) = [1, 2], b(2) = [1, 2]\n  if (a == b) print *, 1\nend program\n",
        ),
        (
            "select_case_of_real",
            "program p\n  select case (1.5)\n  case default\n  end select\nend program\n",
        ),
        (
            "assign_label_to_character",
            "program p\n  character(len=1) :: c\n  assign 10 to c\n10 continue\nend program\n",
        ),
        (
            "assigned_goto_on_character",
            "program p\n  character(len=1) :: c\n  go to c, (10)\n10 continue\nend program\n",
        ),
        (
            "case_value_type_differs_from_selector",
            "program p\n  integer :: i = 0\n  select case (i)\n  case ('a')\n    print *, 1\n  end select\nend program\n",
        ),
        (
            "case_range_on_logical",
            "program p\n  logical :: l = .true.\n  select case (l)\n  case (.false.:.true.)\n    print *, 1\n  end select\nend program\n",
        ),
        (
            "case_default_repeated",
            "program p\n  integer :: i = 0\n  select case (i)\n  case default\n  case default\n  end select\nend program\n",
        ),
        (
            "do_variable_is_constant",
            "program p\n  integer, parameter :: i = 5\n  do i = 1, 3\n  end do\nend program\n",
        ),
        (
            "do_variable_is_intent_in",
            "subroutine s(i)\n  integer, intent(in) :: i\n  do i = 1, 3\n  end do\nend subroutine\n",
        ),
        (
            "arithmetic_if_on_character",
            "program p\n  if ('abc') 10, 10, 10\n10 continue\nend program\n",
        ),
        (
            "computed_goto_index_of_real",
            "program p\n  goto (10, 10), 1.5\n10 continue\nend program\n",
        ),
        (
            "stop_code_of_logical",
            "program p\n  stop .true.\nend program\n",
        ),
        (
            "do_variable_is_array",
            "program p\n  implicit none\n  integer :: a(3)\n  do a = 1, 5\n  end do\nend program\n",
        ),
        (
            "do_bound_is_array",
            "program p\n  implicit none\n  integer :: i\n  do i = [1, 2], 5\n  end do\nend program\n",
        ),
    ] {
        let errs = analyze(src).expect_err(label);
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{label}: {errs:?}"
        );
    }
}

/// A defined assignment passes the variable on its right side where it cannot
/// share storage with the left side, and a copy of it elsewhere.
#[test]
fn defined_assignments_copy_what_the_left_side_may_overlap() {
    use crate::fortran::hir::{HirCallArg, HirStmtKind};
    let src = r#"
module m
  type t
    sequence
    integer :: a, b
  end type
  type(t), target :: g, h
  interface assignment(=)
    module procedure put
  end interface
contains
  subroutine put(l, r)
    type(t), intent(inout) :: l
    type(t), intent(in) :: r
    l%a = r%b
  end subroutine
  subroutine apart(p, q, d)
    type(t), intent(inout) :: p, q
    type(t), target, intent(inout) :: d
    type(t) :: x, y, u, v, c1, c2
    equivalence (u, v)
    common /one/ c1
    common /two/ c2
    x = y
    x = p
    p = q
    p = g
    g = h
    d = p
    x = d
    u = x
    p = v
    c1 = c2
    g = c1
  contains
    subroutine inner(e)
      type(t), intent(inout) :: e
      x = y
      e = x
      g = x
      p = u
    end subroutine
  end subroutine
  subroutine shared(d, e)
    type(t), target, intent(inout) :: d, e
    type(t), pointer :: w
    type(t) :: x(2), u, v, c1, c2
    equivalence (u, v), (c1, c2)
    common /one/ c1
    x(1) = x(2)
    d = e
    d = g
    c1 = d
    u = v
    c1 = c2
    w = x(1)
    g = w
  contains
    subroutine inner(f)
      type(t), target, intent(inout) :: f
      type(t) :: c3
      common /one/ c3
      x(1) = x(2)
      f = x(1)
      u = v
      g = d
      c3 = c1
    end subroutine
  end subroutine
end module
"#;
    let (program, _) = analyze_source_with_options(src, &CompileOptions::default()).unwrap();
    let copies = |name: &str| -> Vec<bool> {
        let calls = program.procs.iter().filter(|p| p.name == name);
        let bodies = calls.flat_map(|p| &p.body);
        bodies
            .filter_map(|s| match &s.kind {
                HirStmtKind::Call { args, .. } => match &args[1] {
                    HirCallArg::Expr { force_copy, .. } => Some(*force_copy),
                    _ => panic!("an expression"),
                },
                _ => None,
            })
            .collect()
    };
    assert_eq!(copies("apart"), [false; 11]);
    assert_eq!(copies("shared"), [true; 8]);
    let inner = copies("inner");
    assert_eq!(inner[..4], [false; 4]);
    assert_eq!(inner[4..], [true; 5]);
}
