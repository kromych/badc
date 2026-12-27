//! Semantic analysis of modules, submodules, USE association, and host association.

use super::*;

#[test]
fn separate_module_procedures_without_matching_interface_rejected() {
    let cases: &[(&str, &str)] = &[
        (
            "submodule_of_undefined_module",
            r#"
submodule (no_such_parent) child
end submodule
"#,
        ),
        (
            "submodule_module_procedure_without_interface",
            r#"
module parent_m
end module
submodule (parent_m) child_m
contains
  module procedure ghost
  end procedure
end submodule
"#,
        ),
        (
            "module_procedure_body_in_module_without_interface",
            r#"
module m_not_submod
contains
  module procedure ghost
  end procedure
end module
"#,
        ),
        (
            "module_procedure_redefining_parent_module_procedure",
            "module m\n  implicit none\ncontains\n  subroutine already_here()\n  end subroutine\nend module\nsubmodule (m) s\ncontains\n  module procedure already_here\n  end procedure\nend submodule\n",
        ),
        (
            "module_procedure_defined_in_two_submodules",
            "module m\n  implicit none\n  interface\n    module subroutine foo(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\nend module\nsubmodule (m) s1\ncontains\n  module procedure foo\n  end procedure\nend submodule\nsubmodule (m) s2\ncontains\n  module procedure foo\n  end procedure\nend submodule\n",
        ),
        (
            "module_procedure_matching_use_associated_procedure",
            "module other\n  implicit none\ncontains\n  subroutine bar()\n  end subroutine\nend module\nmodule m\n  use other\n  implicit none\nend module\nsubmodule (m) s\ncontains\n  module procedure bar\n  end procedure\nend submodule\n",
        ),
        (
            "module_procedure_matching_external_interface_body",
            "module m\n  implicit none\n  interface\n    subroutine ext()\n    end subroutine\n  end interface\nend module\nsubmodule (m) s\ncontains\n  module procedure ext\n  end procedure\nend submodule\n",
        ),
        (
            "module_subroutine_with_different_characteristics",
            "module m\n  implicit none\n  interface\n    module subroutine foo(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\nend module\nsubmodule (m) s\ncontains\n  module subroutine foo(a, b)\n    real, intent(in) :: a, b\n  end subroutine\nend submodule\n",
        ),
        (
            "module_subroutine_with_different_dummy_names",
            "module m\n  implicit none\n  interface\n    module subroutine foo(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\nend module\nsubmodule (m) s\ncontains\n  module subroutine foo(y)\n    integer, intent(in) :: y\n  end subroutine\nend submodule\n",
        ),
        (
            "module_subroutine_without_interface",
            "module m\n  implicit none\nend module\nsubmodule (m) s\ncontains\n  module subroutine ghost()\n  end subroutine\nend submodule\n",
        ),
        (
            "module_subroutine_matching_abstract_interface",
            "module m\n  implicit none\n  abstract interface\n    subroutine proto()\n    end subroutine\n  end interface\nend module\nsubmodule (m) s\ncontains\n  module subroutine proto()\n  end subroutine\nend submodule\n",
        ),
        (
            "deferred_length_for_explicit_length_dummy",
            "module m\n  interface\n    module subroutine s(n, c)\n      integer, intent(in) :: n\n      character(len=n), intent(inout) :: c\n    end subroutine\n  end interface\nend module\nsubmodule (m) sm\ncontains\n  module subroutine s(n, c)\n    integer, intent(in) :: n\n    character(len=:), allocatable, intent(inout) :: c\n  end subroutine\nend submodule\n",
        ),
        (
            "assumed_length_for_explicit_length_dummy",
            "module m\n  interface\n    module subroutine s(n, c)\n      integer, intent(in) :: n\n      character(len=n), intent(inout) :: c\n    end subroutine\n  end interface\nend module\nsubmodule (m) sm\ncontains\n  module subroutine s(n, c)\n    integer, intent(in) :: n\n    character(len=*), intent(inout) :: c\n  end subroutine\nend submodule\n",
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
fn module_prefix_outside_separate_module_procedures_rejected() {
    let cases: &[(&str, &str)] = &[
        (
            "module_subroutine_in_abstract_interface",
            "module m\n  implicit none\n  abstract interface\n    module subroutine bad_abs()\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "module_subroutine_interface_in_program",
            "program p\n  implicit none\n  interface\n    module subroutine bad_prog()\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "module_subroutine_interface_in_block",
            "program p\n  implicit none\n  block\n    interface\n      module subroutine bad_blk()\n      end subroutine\n    end interface\n  end block\nend program\n",
        ),
        (
            "module_subroutine_as_external_subprogram",
            "module subroutine foo(x)\n  integer :: x\nend subroutine\n",
        ),
        (
            "module_subroutine_contained_in_program",
            "program p\ncontains\n  module subroutine foo(x)\n    integer :: x\n  end subroutine\nend program\n",
        ),
        (
            "module_procedure_contained_in_program",
            "program p\ncontains\n  module procedure foo\n  end procedure\nend program\n",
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
fn use_of_abstract_interface_and_generic_with_same_name_rejected() {
    let cases: &[(&str, &str)] = &[
        (
            "abstract_then_generic_in_program",
            "module m1\n  abstract interface\n    subroutine f(x)\n      integer :: x\n    end subroutine\n  end interface\nend module\nmodule m2\n  interface f\n    module procedure g\n  end interface\ncontains\n  subroutine g(x)\n    integer :: x\n  end subroutine\nend module\nprogram p\n  use m1\n  use m2\nend program\n",
        ),
        (
            "generic_then_abstract_in_program",
            "module m1\n  interface f\n    module procedure g\n  end interface\ncontains\n  subroutine g(x)\n    integer :: x\n  end subroutine\nend module\nmodule m2\n  abstract interface\n    subroutine f(x)\n      integer :: x\n    end subroutine\n  end interface\nend module\nprogram p\n  use m1\n  use m2\nend program\n",
        ),
        (
            "abstract_then_generic_in_module",
            "module m1\n  abstract interface\n    subroutine f(x)\n      integer :: x\n    end subroutine\n  end interface\nend module\nmodule m2\n  interface f\n    module procedure g\n  end interface\ncontains\n  subroutine g(x)\n    integer :: x\n  end subroutine\nend module\nmodule m3\n  use m1\n  use m2\nend module\n",
        ),
        (
            "generic_then_abstract_in_module",
            "module m1\n  interface f\n    module procedure g\n  end interface\ncontains\n  subroutine g(x)\n    integer :: x\n  end subroutine\nend module\nmodule m2\n  abstract interface\n    subroutine f(x)\n      integer :: x\n    end subroutine\n  end interface\nend module\nmodule m3\n  use m1\n  use m2\nend module\n",
        ),
        (
            "abstract_then_generic_with_same_named_specific_in_program",
            "module m_abs\n  abstract interface\n    subroutine f(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\nend module\nmodule m_gen\n  interface f\n    module procedure f, f_real\n  end interface\ncontains\n  subroutine f(x)\n    integer, intent(in) :: x\n  end subroutine\n  subroutine f_real(x)\n    real, intent(in) :: x\n  end subroutine\nend module\nprogram p\n  use m_abs\n  use m_gen\n  call f(1)\nend program\n",
        ),
        (
            "generic_with_same_named_specific_then_abstract_in_program",
            "module m_abs\n  abstract interface\n    subroutine f(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\nend module\nmodule m_gen\n  interface f\n    module procedure f, f_real\n  end interface\ncontains\n  subroutine f(x)\n    integer, intent(in) :: x\n  end subroutine\n  subroutine f_real(x)\n    real, intent(in) :: x\n  end subroutine\nend module\nprogram p\n  use m_gen\n  use m_abs\n  call f(1)\nend program\n",
        ),
        (
            "abstract_then_generic_with_same_named_specific_in_module",
            "module m_abs\n  abstract interface\n    subroutine f(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\nend module\nmodule m_gen\n  interface f\n    module procedure f, f_real\n  end interface\ncontains\n  subroutine f(x)\n    integer, intent(in) :: x\n  end subroutine\n  subroutine f_real(x)\n    real, intent(in) :: x\n  end subroutine\nend module\nmodule m_bad\n  use m_abs\n  use m_gen\nend module\n",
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
fn result_variables_hiding_host_entities_rejected() {
    let cases: &[(&str, &str)] = &[
        (
            "result_variable_used_as_host_derived_type",
            "module m\n  implicit none\n  type :: r\n    integer :: a\n  end type\ncontains\n  integer function foo() result(r)\n    type(r) :: bad_t\n    r = bad_t%a\n  end function\nend module\n",
        ),
        (
            "result_variable_called_as_host_generic",
            "module m\n  implicit none\n  interface r\n    module procedure sub_r\n  end interface\ncontains\n  subroutine sub_r(x)\n    integer, intent(in) :: x\n  end subroutine\n  integer function foo() result(r)\n    call r(1)\n    r = 0\n  end function\nend module\n",
        ),
        (
            "interface_body_result_named_like_imported_type",
            "module m\n  implicit none\n  type :: r\n    integer :: a\n  end type\n  interface\n    integer function ext_f(x) result(r)\n      import :: r\n      type(r), intent(in) :: x\n    end function\n  end interface\nend module\n",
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
fn redeclaration_of_use_associated_names_rejected() {
    let cases: &[(&str, &str)] = &[
        (
            "derived_type_hiding_use_associated_intrinsic_passed_as_actual",
            "module base\n  intrinsic :: sin\nend module\nmodule m\n  use base\n  type :: sin\n    integer :: x\n  end type\nend module\nsubroutine take_proc(f)\n  external :: f\nend subroutine\nprogram p\n  use m\n  call take_proc(sin)\nend program\n",
        ),
        (
            "save_of_use_renamed_intrinsic",
            "module m1\n  intrinsic :: kind\nend module\nmodule m2\n  use m1, only: k => kind\n  save :: k\n  integer, parameter :: n = k(1_8)\nend module\n",
        ),
        (
            "save_of_use_associated_derived_type",
            "module m1\n  type :: t\n    integer :: x\n  end type\nend module\nmodule m2\n  use m1\n  save :: t\n  type(t) :: y\nend module\n",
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

/// USE statements in interface bodies nested in BLOCK constructs of any depth are
/// dependencies of the program unit.
#[test]
fn use_statements_in_interface_bodies_of_block_constructs_collected() {
    let uses_src = r#"
program p
  if (.true.) then
    block
      interface
        subroutine ext1(x)
          use m_blk_if
          real(k) :: x
        end subroutine
      end interface
    end block
  end if
  do i = 1, 1
    block
      block
        interface
          subroutine ext2(y)
            use m_blk_do
            integer(k) :: y
          end subroutine
        end interface
      end block
    end block
  end do
end program
subroutine s()
  select case (1)
  case (1)
    block
      interface
        subroutine ext3(z)
          use m_blk_sub
          real(k) :: z
        end subroutine
      end interface
    end block
  end select
end subroutine
"#;
    let uses_sf = parse(uses_src, SourceForm::Free).expect("parse uses_src");
    let found_uses = crate::fortran::sema::collect_unit_uses(&uses_sf);
    assert_eq!(
        found_uses,
        vec![
            String::from("m_blk_if"),
            String::from("m_blk_do"),
            String::from("m_blk_sub"),
        ]
    );
}

#[test]
fn generic_and_contained_names_hide_host_and_parent_entities() {
    assert_rejected(&[
        (
            "submodule_contains_shadows_parent_const_in_iface",
            "module m\n  implicit none\n  integer, parameter :: c = 5\nend module\nsubmodule (m) sm\n  interface\n    module subroutine foo()\n      integer, parameter :: k = c\n    end subroutine\n  end interface\ncontains\n  subroutine c()\n  end subroutine\nend submodule\n",
        ),
        (
            "proc_generic_shadows_host_const",
            "module m\n  implicit none\n  integer, parameter :: g1 = 42\ncontains\n  subroutine s()\n    interface g1\n      subroutine s1()\n      end subroutine\n    end interface\n    integer, parameter :: k1 = g1\n  end subroutine\nend module\n",
        ),
        (
            "proc_generic_shadows_host_var_kind",
            "module m\n  implicit none\n  integer(8), pointer :: g2\ncontains\n  subroutine s()\n    interface g2\n      subroutine s2()\n      end subroutine\n    end interface\n    integer, parameter :: k2 = kind(g2)\n  end subroutine\nend module\n",
        ),
        (
            "proc_generic_shadows_host_ptr_null",
            "module m\n  implicit none\n  integer(8), pointer :: g2\ncontains\n  subroutine s()\n    interface g2\n      subroutine s2()\n      end subroutine\n    end interface\n    integer, parameter :: k3 = kind(null(g2))\n  end subroutine\nend module\n",
        ),
        (
            "block_generic_shadows_host_ptr_null",
            "program p\n  implicit none\n  integer(8), pointer :: g2\n  block\n    interface g2\n      subroutine s2()\n      end subroutine\n    end interface\n    integer, parameter :: k3 = kind(null(g2))\n  end block\nend program\n",
        ),
        (
            "iface_body_generic_shadows_mod_const",
            "module m\n  implicit none\n  integer, parameter :: g1 = 5\n  interface\n    subroutine ext()\n      interface g1\n        subroutine s1()\n        end subroutine\n      end interface\n      integer, parameter :: k = g1\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "submodule_generic_shadows_parent_const",
            "module m\n  implicit none\n  integer, parameter :: g1 = 42\nend module\nsubmodule (m) sm\n  interface g1\n    subroutine s1()\n    end subroutine\n  end interface\n  integer, parameter :: k1 = g1\nend submodule\n",
        ),
    ]);
}

#[test]
fn submodule_specifications_under_implicit_none_rejected() {
    for (label, src) in [
        (
            "submodule_data_on_undeclared_name_under_implicit_none",
            "module m_data_host\n  implicit none\n  integer :: x = 10\nend module m_data_host\nsubmodule (m_data_host) m_data_sub\n  data x / 42 /\nend submodule m_data_sub\n",
        ),
        (
            "submodule_equivalence_on_undeclared_name_under_implicit_none",
            "module m_equiv_host\n  implicit none\n  integer :: x = 10\nend module m_equiv_host\nsubmodule (m_equiv_host) m_equiv_sub\n  integer :: z\n  equivalence (x, z)\nend submodule m_equiv_sub\n",
        ),
        (
            "submodule_common_on_undeclared_name_under_implicit_none",
            "module m_common_host\n  implicit none\n  integer :: x = 10\nend module m_common_host\nsubmodule (m_common_host) m_common_sub\n  common /blk/ x\nend submodule m_common_sub\n",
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
fn private_and_unknown_module_entities_rejected() {
    for (label, src) in [
        (
            "private_operator_used_outside_module",
            "module m\n  type :: box\n    integer :: x\n  end type box\n  private :: operator(+)\n  interface operator(+)\n    module procedure add_box\n  end interface\ncontains\n  type(box) function add_box(a, b)\n    type(box), intent(in) :: a, b\n    add_box%x = a%x + b%x\n  end function add_box\nend module m\nprogram p\n  use m\n  type(box) :: a, b, c\n  a = box(1); b = box(2)\n  c = a + b\nend program p\n",
        ),
        (
            "private_assignment_used_outside_module",
            "module m\n  type :: box\n    integer :: x\n  end type box\n  private :: assignment(=)\n  interface assignment(=)\n    module procedure set_box\n  end interface\ncontains\n  subroutine set_box(a, n)\n    type(box), intent(out) :: a\n    integer, intent(in) :: n\n    a%x = n\n  end subroutine set_box\nend module m\nprogram p\n  use m\n  type(box) :: c\n  c = 5\nend program p\n",
        ),
        (
            "unknown_module_used_in_interface_body",
            "program p\n  interface\n    subroutine s()\n      use no_such_mod\n    end subroutine s\n  end interface\nend program p\n",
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
fn assignment_to_use_associated_character_constant_reported_once() {
    let errs = analyze(
        "module m_char_constant\n  character(len=5), parameter :: s = 'hello'\nend module m_char_constant\nprogram p\n  use m_char_constant\n  s = 'world'\nend program p\n",
    )
    .unwrap_err();
    assert_eq!(errs.len(), 1, "{errs:?}");
}

/// Each ISO_C_BINDING kind constant (F2018 18.2.2) is the C type's size, or the REAL kind of
/// its format, in the data model the C frontend compiles the same target with.
#[test]
fn iso_c_binding_kinds_follow_the_c_data_model() {
    use crate::badc_codegen::target::Target;
    use crate::fortran::kinds::{TypeCategory, c_binding, real_format};
    use crate::fortran::types::ConstVal;
    const C_TYPES: &[(&str, &str)] = &[
        ("c_signed_char", "signed char"),
        ("c_short", "short"),
        ("c_int", "int"),
        ("c_long", "long"),
        ("c_long_long", "long long"),
        ("c_size_t", "size_t"),
        ("c_int8_t", "int8_t"),
        ("c_int16_t", "int16_t"),
        ("c_int32_t", "int32_t"),
        ("c_int64_t", "int64_t"),
        ("c_int_least8_t", "int_least8_t"),
        ("c_int_least16_t", "int_least16_t"),
        ("c_int_least32_t", "int_least32_t"),
        ("c_int_least64_t", "int_least64_t"),
        ("c_int_fast8_t", "int_fast8_t"),
        ("c_int_fast16_t", "int_fast16_t"),
        ("c_int_fast32_t", "int_fast32_t"),
        ("c_int_fast64_t", "int_fast64_t"),
        ("c_intmax_t", "intmax_t"),
        ("c_intptr_t", "intptr_t"),
        ("c_ptrdiff_t", "ptrdiff_t"),
        ("c_float", "FLT"),
        ("c_double", "DBL"),
        ("c_long_double", "LDBL"),
        ("c_float_complex", "FLT"),
        ("c_double_complex", "DBL"),
        ("c_long_double_complex", "LDBL"),
        ("c_bool", "_Bool"),
        ("c_char", "char"),
    ];
    for target in Target::ALL {
        let names: Vec<&str> = c_binding(target).iter().map(|&(n, _)| n).collect();
        assert_eq!(names, C_TYPES.iter().map(|&(n, _)| n).collect::<Vec<_>>());
        let params: Vec<String> = C_TYPES
            .iter()
            .map(|(n, _)| format!("k_{n} = {n}"))
            .collect();
        let src = format!(
            "module m\n  use iso_c_binding\n  integer, parameter :: {}\nend module\n",
            params.join(", ")
        );
        let unit = SourceUnit {
            file_name: String::from("m.f90"),
            external_only: false,
            file: parse(&src, SourceForm::Free).expect("parse"),
        };
        let opts = SemaOptions {
            target,
            ..SemaOptions::default()
        };
        let (_, mods) = analyze_units(&[unit], opts).expect("sema");
        let mut c = String::new();
        if cfg!(feature = "headers") {
            c.push_str("#include <stdint.h>\n#include <stddef.h>\n#include <float.h>\n");
        }
        for &(name, ty) in C_TYPES {
            let Some(&ConstVal::Int(k, _)) = mods[0].constants.get(&format!("k_{name}")) else {
                panic!("{target:?}: {name} is not an integer constant");
            };
            // Only the typedefs require headers. Without float.h, use the
            // compiler's underlying predefines for the floating-point model.
            if !cfg!(feature = "headers") && ty.ends_with("_t") {
                continue;
            }
            let model = |kind: u8| {
                let f = real_format(kind).unwrap();
                let affix = if cfg!(feature = "headers") { "" } else { "__" };
                format!(
                    "{affix}{ty}_MANT_DIG{affix} == {} && {affix}{ty}_MAX_EXP{affix} == {}",
                    f.precision(),
                    f.max_exponent() + 1
                )
            };
            let cond = match ty {
                "FLT" | "DBL" | "LDBL" if k > 0 => model(k as u8),
                "FLT" | "DBL" | "LDBL" => {
                    let kinds = TypeCategory::Real.supported().iter();
                    kinds
                        .map(|&j| format!("!({})", model(j)))
                        .collect::<Vec<_>>()
                        .join(" && ")
                }
                _ => format!("sizeof({ty}) == {k}"),
            };
            c.push_str(&format!("_Static_assert({cond}, \"{name} = {k}\");\n"));
        }
        let opts = crate::CompileOptions::default().with_no_entry_point(true);
        if let Err(e) = crate::Compiler::with_options(c.clone(), target, opts).compile() {
            panic!("{target:?}: {e}\n{c}");
        }
    }
    for target in [Target::LinuxX64, Target::LinuxAarch64] {
        let ld = c_binding(target)
            .into_iter()
            .find(|&(n, _)| n == "c_long_double");
        assert_eq!(ld, Some(("c_long_double", -3)), "{target:?}");
    }
}
