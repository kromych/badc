//! Adversarial regression tests (Rounds 41-50) for the Fortran 90/77 frontend.

use super::*;
use alloc::string::String;

#[test]
fn adversarial_round41_sema_and_modfile() {
    let bad_cases: &[(&str, &str)] = &[
        // Bug 1: statement function dummy sharing name with dummy proc or PROCEDURE, POINTER must not panic or create DummyProc.
        (
            "sf_dummy_shares_ext_proc_call",
            "subroutine s(p)\n  external :: p\n  integer :: f\n  f(p) = p(1)\n  print *, f(p)\nend subroutine\n",
        ),
        (
            "sf_dummy_shares_proc_ptr_call",
            "program p\n  procedure(), pointer :: q\n  integer :: f\n  f(q) = q(1)\n  print *, f(q)\nend program\n",
        ),
        // Bug 3: statement function dummy cannot be passed to INTENT(INOUT) dummy.
        (
            "sf_dummy_to_intent_inout",
            "program p\n  implicit none\n  integer :: y\n  y = 10\n  call sub(y)\ncontains\n  subroutine sub(a)\n    integer, intent(in) :: a\n    integer :: x, f\n    f(x) = g(x)\n    print *, f(a)\n  end subroutine\n  integer function g(k)\n    integer, intent(inout) :: k\n    k = 999\n    g = k\n  end function\nend program\n",
        ),
        // Bug 4: statement function rejects non-scalar RHS, incompatible RHS, NULL() RHS, and NULL() actual arg.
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
        // Bug 5: POINTER component on array of derived types and subscripting scalar non-char member of array must fail.
        (
            "const_arr_ptr_member",
            "program p\n  implicit none\n  type :: t\n    integer, pointer :: ptr => null()\n  end type\n  type(t), parameter :: arr(2) = [t(null()), t(null())]\n  integer, parameter :: k = size(arr%ptr)\nend program\n",
        ),
        (
            "const_arr_scalar_int_subscript",
            "program p\n  implicit none\n  type :: t\n    integer :: x\n  end type\n  type(t), parameter :: arr(2) = [t(1), t(2)]\n  integer, parameter :: k = arr%x(1)\nend program\n",
        ),
        // Bug 7: host-associated statement function cannot be CALL'd or assigned as a variable inside CONTAINS.
        (
            "call_host_stmt_func",
            "program p\n  implicit none\n  integer :: f, x\n  f(x) = x + 1\n  call sub()\ncontains\n  subroutine sub()\n    call f(1)\n  end subroutine\nend program\n",
        ),
        (
            "assign_host_stmt_func",
            "program p\n  implicit none\n  integer :: f, x\n  f(x) = x + 1\n  call sub()\ncontains\n  subroutine sub()\n    f = 2\n  end subroutine\nend program\n",
        ),
        // Bug 8: COMMON after TypeDecl in INTERFACE and TARGET on TypeDecl block intrinsic folding.
        (
            "iface_common_after_typedecl_kind",
            "program p\n  implicit none\n  interface\n    subroutine ext(x)\n      integer :: kind\n      common /blk/ kind\n      integer(kind=kind(1)) :: x\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "typedecl_target_kind_param",
            "program p\n  implicit none\n  integer, target :: kind\n  integer, parameter :: k = kind(1)\nend program\n",
        ),
        // Bug 9: BLOCK DATA without TypeDecl preserves non_intr_entities and is_block_scoped.
        (
            "block_data_nested_block_kind",
            "program p\n  block\n    data kind / 99 /\n    block\n      integer, parameter :: k = kind(1)\n      print *, k\n    end block\n  end block\nend program\n",
        ),
        (
            "block_data_save_f77_sin",
            "program p\n  save\n  block\n    data sin / 2.5 /\n    print *, sin(1.0)\n  end block\nend program\n",
        ),
        // Bug 10: infer_expr_type rejects derived types, subroutines, and external/contains procs in KIND(...).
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
    ];
    for &(label, src) in bad_cases {
        let parsed =
            parse(src, SourceForm::Free).unwrap_or_else(|e| panic!("{label}: parse: {e:?}"));
        let res = analyze_units(
            &[SourceUnit {
                file_name: format!("{label}.f90"),
                external_only: false,
                file: parsed,
            }],
            SemaOptions::default(),
        );
        assert!(res.is_err(), "{label}: expected sema error, but succeeded");
    }

    let exec_src = r#"
integer function r41_bump(k)
  integer :: k
  k = k + 100
  r41_bump = k
end function

real function r41_dummy_fn(x)
  real, intent(in) :: x
  r41_dummy_fn = x * 10.0
end function

module r41_m_seq1
  implicit none
  type :: seq_t
    sequence
    integer :: v
  end type
end module

module r41_m_seq2
  implicit none
  type :: seq_t
    sequence
    integer :: v
  end type
end module

module r41_m_save_kind
  save :: x_sv
  integer, parameter :: k_sv = kind(x_sv)
end module

subroutine r41_sf_shadow_ext(p, out_v)
  external :: p
  real :: f, out_v
  f(p) = p + 1.5
  out_v = f(2.5)
end subroutine

subroutine r41_assumed_char_sf(s, out_len, out_s)
  implicit none
  character(len=*), intent(in) :: s
  integer, intent(out) :: out_len
  character(len=4), intent(out) :: out_s
  character(len=4) :: kf
  kf(s) = adjustl(s(2:))
  out_len = len(kf(s))
  out_s = kf(s)
end subroutine

program r41_all
  use r41_m_seq1, only: seq_a => seq_t
  use r41_m_seq2, only: seq_b => seq_t
  use r41_m_save_kind
  implicit none
  integer, external :: r41_bump
  real, external :: r41_dummy_fn

  type :: sbox_t
    character(len=5) :: s
  end type
  type(sbox_t) :: arr(3)
  type(sbox_t), parameter :: parr(3) = [sbox_t('abcde'), sbox_t('12345'), sbox_t('vwxyz')]
  character(len=2), parameter :: psub(3) = parr%s(2:3)
  integer, parameter :: n1 = len(arr%s(2:3))
  integer, parameter :: m1 = size(arr%s(2:3))
  integer, parameter :: n2 = len(arr(:)%s(2:3))
  integer, parameter :: m2 = size(arr(:)%s(2:3))

  integer :: f_ido, f_mut, f0, f_seq, hf, hf_ido
  integer :: x, i, y, hk, r_mut, r1, r2, r3, c_len
  real :: sh_v
  character(len=2) :: s2
  character(len=6) :: f_c6
  character(len=3) :: g_c3
  character(len=5) :: h_c5
  character(len=4) :: c_out
  type(seq_a) :: sa
  type(seq_b) :: sb

  f_ido(x) = sum([(x + i, i = 1, 3)])
  f_mut(x) = r41_bump(x)
  f0() = x + 1
  f_seq(sa) = sa%v + 10
  f_c6(s2) = s2(2:)
  g_c3(s2) = s2
  h_c5(x) = 'hi'
  hf(x) = x + hk
  hf_ido(x) = sum([(x + i, i = 1, 3)])

  ! Bug 1: statement function dummy sharing name with dummy EXTERNAL proc works as implicit scalar.
  call r41_sf_shadow_ext(r41_dummy_fn, sh_v)
  if (abs(sh_v - 4.0) > 1.0e-5) stop 1

  ! Bug 2: nested implied-DO inside statement function gets fresh LocalId per expansion.
  if (f_ido(f_ido(1)) /= 33) stop 2

  ! Bug 3: statement function forces copy on dummy arg passed to mutating external function.
  y = 10
  r_mut = f_mut(y)
  if (r_mut /= 110 .or. y /= 10) stop 3

  ! Bug 4: CHARACTER statement function dummy & result length resizing, assumed dummy, SEQUENCE derived arg.
  if (len(f_c6('abcdef')) /= 6 .or. f_c6('abcdef') /= 'b     ') stop 4
  if (len(g_c3('abcdef')) /= 3 .or. g_c3('abcdef') /= 'ab ') stop 5
  if (len(h_c5(1)) /= 5 .or. h_c5(1) /= 'hi   ') stop 6
  call r41_assumed_char_sf('  ab', c_len, c_out)
  if (c_len /= 4 .or. c_out /= 'ab  ') stop 7
  call r41_assumed_char_sf('abcdef', c_len, c_out)
  if (c_len /= 4 .or. c_out /= 'bcde') stop 8
  sb = seq_b(32)
  if (f_seq(sb) /= 42) stop 9

  ! Bug 5: arr%s(2:3) and arr(:)%s(2:3) len/size and constant PARAMETER substring.
  if (n1 /= 2 .or. m1 /= 3 .or. n2 /= 2 .or. m2 /= 3) stop 10
  if (psub(1) /= 'bc' .or. psub(2) /= '23' .or. psub(3) /= 'wx') stop 11

  ! Bug 6: zero-argument statement function.
  x = 41
  if (f0() /= 42) stop 12
  x = 99
  if (f0() /= 100) stop 13

  ! Bug 7: host-associated statement functions in CONTAINS (including ImpliedDo and BLOCK shadow/restore).
  hk = 10
  call check_host_sf(r1, r2, r3)
  if (r1 /= 42 .or. r2 /= 33 .or. r3 /= 11) stop 14

  ! Bug 10 companion: SAVE attr-only module var still works in KIND(...).
  if (k_sv /= 4) stop 15

  stop 410
contains
  subroutine check_host_sf(o1, o2, o3)
    integer, intent(out) :: o1, o2, o3
    o1 = hf(32)
    o2 = hf_ido(hf_ido(1))
    block
      integer :: hf
      hf = 7
      if (hf /= 7) stop 91
    end block
    o3 = hf(1)
  end subroutine
end program r41_all
"#;
    assert_eq!(run_all(exec_src), 410);
}

#[test]
fn adversarial_round42_sema_and_modfile() {
    let expect_err = |src: &str, label: &str| {
        let r = compile_source_with_options(src, &CompileOptions::default());
        assert!(
            r.is_err(),
            "Round 42 expected compile error for {label}, but succeeded"
        );
    };

    // Bug 2: Pointer components of PARAMETER constants, StructCtors, and non-pointer Calls are not modifiable/lvalues.
    expect_err(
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
        "assignment to PARAMETER pointer component",
    );
    expect_err(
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
        "assignment to StructCtor pointer component",
    );
    expect_err(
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
        "pointer assignment through PARAMETER pointer component",
    );
    expect_err(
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
        "ALLOCATE through PARAMETER pointer component",
    );
    expect_err(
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
        "pointer assignment RHS from PARAMETER pointer component",
    );
    expect_err(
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
        "C_LOC of PARAMETER pointer component",
    );
    expect_err(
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
        "assignment through non-pointer function call pointer component",
    );
    expect_err(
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
        "pointer reassignment on INTENT(IN) derived dummy",
    );

    // Bug 3: ELEMENTAL procedures forbidden as procedure pointers, dummy procedures, actual args, and pointer targets.
    expect_err(
        r#"
module m_r42_elem_mod_ptr
  implicit none
  procedure(inc), pointer :: fp => null()
contains
  elemental integer function inc(x)
    integer, intent(in) :: x
    inc = x + 1
  end function
end module
"#,
        "module procedure pointer with ELEMENTAL interface",
    );
    expect_err(
        r#"
program p_r42_elem_local_ptr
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
        "local procedure pointer with ELEMENTAL interface and target",
    );
    expect_err(
        r#"
program p_r42_elem_block_ptr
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
        "BLOCK procedure pointer with ELEMENTAL interface",
    );
    expect_err(
        r#"
module m_r42_elem_dummy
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
        "dummy procedure with ELEMENTAL PROCEDURE(iface)",
    );
    expect_err(
        r#"
subroutine r42_elem_iface_dummy(f)
  interface
    elemental integer function f(x)
      integer, intent(in) :: x
    end function
  end interface
end subroutine
"#,
        "dummy procedure with ELEMENTAL explicit INTERFACE",
    );
    expect_err(
        r#"
module m_r42_elem_arg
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
        "ELEMENTAL procedure passed as actual argument",
    );
    expect_err(
        r#"
module m_r42_elem_ptr_target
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
        "ELEMENTAL procedure as procedure pointer target",
    );
    expect_err(
        r#"
elemental integer function r42_ext_elem(x)
  integer, intent(in) :: x
  r42_ext_elem = x + 1
end function

program p_r42_ext_elem_target
  implicit none
  abstract interface
    integer function f1(x)
      integer, intent(in) :: x
    end function
  end interface
  integer, external :: r42_ext_elem
  procedure(f1), pointer :: fp => null()
  fp => r42_ext_elem
end program
"#,
        "defined external ELEMENTAL procedure as pointer target",
    );

    // Bug 4a/4b/4c: infer_expr_type(Var) and iface_proc_scope gaps.
    expect_err(
        r#"
module m_r42_4a
contains
  subroutine s(x)
    integer(kind=kind(helper)) :: x
  end subroutine
  integer function helper()
    helper = 1
  end function
end module
"#,
        "4a: forward CONTAINS subprogram in KIND(helper) in sig pass",
    );
    expect_err(
        r#"
module m_r42_4b_gen
  interface mygen
    module procedure f1
  end interface
contains
  integer function f1(x)
    integer, intent(in) :: x
    f1 = x
  end function
end module

program p_r42_4b_gen
  use m_r42_4b_gen
  integer, parameter :: k = kind(mygen)
  print *, k
end program
"#,
        "4b: USE-imported generic interface name in KIND(mygen)",
    );
    expect_err(
        r#"
module m_r42_4b_mod_gen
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
        "4b: forward local module generic interface name in KIND(mygen)",
    );
    expect_err(
        r#"
program p_r42_4b_sf_typed
  integer :: sf, x
  sf(x) = x + 1
  block
    integer, parameter :: k = kind(sf)
    print *, k
  end block
end program
"#,
        "4b: explicitly typed statement function in KIND(sf)",
    );
    expect_err(
        r#"
program p_r42_4b_sf_implicit
  sf(x) = x + 1.0
  block
    integer, parameter :: k = kind(sf)
    print *, k
  end block
end program
"#,
        "4b: implicitly typed statement function in KIND(sf)",
    );
    expect_err(
        r#"
program p_r42_4b_host_sf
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
        "4b: host statement function in KIND(sf) inside CONTAINS",
    );
    expect_err(
        r#"
module m_r42_4c
  save :: cos
  dimension :: a(int(cos(0.0)) + 2)
end module
"#,
        "4c: SAVE attr-only module var shadows intrinsic in DIMENSION of earlier-sorted var",
    );

    // Bug 5: Runtime subscripting of scalar components of derived arrays must be rejected.
    expect_err(
        r#"
program p_r42_5a
  implicit none
  type :: t
    integer :: x
  end type
  type(t) :: arr(3)
  print *, arr%x(1)
end program
"#,
        "5: scalar integer component of derived array subscripted arr%x(1)",
    );
    expect_err(
        r#"
program p_r42_5b
  implicit none
  type :: t
    integer :: x
  end type
  type(t) :: arr(3)
  print *, arr%x(1:2)
end program
"#,
        "5: scalar integer component of derived array sliced arr%x(1:2)",
    );
    expect_err(
        r#"
program p_r42_5c
  implicit none
  type :: t
    character(len=4) :: s
  end type
  type(t) :: arr(3)
  print *, arr%s(1)
end program
"#,
        "5: scalar character component of derived array indexed arr%s(1)",
    );

    // Bug 7: Construct loop var must shadow outer visible_procs / external_names / generics.
    expect_err(
        r#"
program p_r42_7_forall_shadow_proc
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
        "7: FORALL loop var shadows local function f",
    );

    // Bug 6: .mod roundtrip preserving PDIM/PCLEN with ArrayCtor, ComplexLit, and BozLit into SUBMODULE.
    let parent_src = r#"
module r42_m_spec
  implicit none
  interface
    module subroutine r42_fill(n, a, s, b, c)
      integer, intent(in) :: n
      integer, intent(out) :: a(sum([(i, i = 1, n)]))
      character(len=int(real((2.0, 3.0))) + int(z'4')), intent(out) :: s
      integer, intent(out) :: b(int(z'3'))
      integer, intent(out) :: c(int(real((4.0, 1.0))))
    end subroutine
  end interface
end module
"#;
    let parsed_parent = parse(parent_src, SourceForm::Free).expect("parse r42 parent");
    let (_, parent_mods) = analyze_units(
        &[SourceUnit {
            file_name: String::from("r42_m_spec.f90"),
            external_only: false,
            file: parsed_parent,
        }],
        SemaOptions::default(),
    )
    .expect("sema r42 parent module");
    let iface_spec = parent_mods
        .iter()
        .find(|m| m.name == "r42_m_spec")
        .expect("r42_m_spec iface");
    let mod_text = crate::fortran::modfile::serialize_mod(iface_spec);
    assert!(
        mod_text.contains("PDIM a ") && mod_text.contains("PCLEN s "),
        "PDIM/PCLEN must be serialized for ArrayCtor/ComplexLit/BozLit:\n{mod_text}"
    );
    assert!(
        mod_text.contains("PDIM b ") && mod_text.contains("PDIM c "),
        "PDIM b/c must be serialized for BozLit/ComplexLit:\n{mod_text}"
    );
    let rt_spec =
        crate::fortran::modfile::deserialize_mod(&mod_text).expect("deserialize r42_m_spec");
    let submod_and_main = r#"
submodule (r42_m_spec) r42_sm_spec
contains
  module procedure r42_fill
    integer :: i
    do i = 1, size(a)
      a(i) = i * 10
    end do
    s = 'abcdef'
    b = [1, 2, 3]
    c = [4, 5, 6, 7]
  end procedure
end submodule

program r42_submod_test
  use r42_m_spec
  implicit none
  integer :: a(6), b(3), c(4)
  character(len=6) :: s
  call r42_fill(3, a, s, b, c)
  if (sum(a) /= 210) stop 1
  if (len(s) /= 6 .or. s /= 'abcdef') stop 2
  if (sum(b) /= 6 .or. sum(c) /= 22) stop 3
  stop 421
end program
"#;
    let combined_opts = CompileOptions {
        external_modules: alloc::vec![rt_spec],
        ..CompileOptions::default()
    };
    assert_eq!(run_all_opts(submod_and_main, &combined_opts), 421);

    // Combined VM + JIT runtime verification for Fixes 1, 2, 3, 4, 5, 7, and 8.
    let exec_src = r#"
module r42_m_self_gen
  implicit none
  integer :: mv = 77
  interface foo
    module procedure foo, foo_r
  end interface
contains
  integer(8) function foo(x)
    integer, intent(in) :: x
    integer(kind=kind(foo)) :: tmp
    if (kind(tmp) /= 8) stop 92
    tmp = x + 1
    foo = tmp
  end function
  real function foo_r(x)
    real, intent(in) :: x
    foo_r = x + 2.0
  end function
  subroutine check_host_ido_len(n, res_len, j_after)
    integer, intent(in) :: n
    integer, intent(out) :: res_len, j_after
    integer :: j
    character(len=sum([(j, j = 1, n)])) :: buf
    j = 99
    buf = 'x'
    call inner_read()
    j_after = j
  contains
    subroutine inner_read()
      res_len = len(buf)
    end subroutine
  end subroutine
end module

program r42_all
  use r42_m_self_gen
  implicit none

  ! Bug 1: constant StructCtor nested CHARACTER padding & array components.
  type :: inner
    integer :: x = 7
    integer :: k(3) = 5
    character(len=5) :: s = 'ab'
    character(len=4) :: u
  end type
  type :: outer
    type(inner) :: in
    type(inner) :: a(2)
  end type
  type(outer), parameter :: p = outer()
  integer, parameter :: n_arr = size([p%a%x])
  integer, parameter :: a2x = p%a(2)%x
  integer, parameter :: k_sz = size(p%in%k)
  integer, parameter :: k_sum = p%in%k(1) + p%in%k(2) + p%in%k(3)
  integer, parameter :: slen_p = len(p%in%s)
  integer, parameter :: ulen_p = len(p%in%u)
  logical, parameter :: s_ok = (p%in%s // '!' == 'ab   !')

  ! Bug 2 positive: INTENT(IN) derived dummy allows target write x%p = 99 and q => x%p.
  type :: pbox
    integer, pointer :: p => null()
  end type
  integer, target :: tgt = 5
  type(pbox) :: pb

  ! Bug 5 positive: valid character component substring on derived array.
  type :: sbox
    character(len=5) :: s
  end type
  type(sbox) :: sarr(2)
  character(len=2) :: sub_res(2)

  ! Bug 7 positive: construct loop var shadows derived type, proc, generic, and mod var, then restores.
  type :: i
    integer :: v
  end type
  type(i) :: ti
  integer :: ac(3), dc(3), fa(3), k_host, out_len, j_after

  ! Bug 1 checks.
  if (n_arr /= 2 .or. a2x /= 7 .or. k_sz /= 3 .or. k_sum /= 15) stop 1
  if (slen_p /= 5 .or. ulen_p /= 4 .or. .not. s_ok) stop 2

  ! Bug 2 positive check.
  pb%p => tgt
  call mutate_ptr_target(pb)
  if (tgt /= 99) stop 3

  ! Bug 4b positive check: kind(foo) inside function foo that also has interface foo.
  if (foo(41) /= 42) stop 4

  ! Bug 5 positive check: arr%s(2:3).
  sarr(1)%s = 'abcde'
  sarr(2)%s = '12345'
  sub_res = sarr%s(2:3)
  if (sub_res(1) /= 'bc' .or. sub_res(2) /= '23') stop 5

  ! Bug 7 positive checks: implied-DO, DO CONCURRENT, FORALL shadowing type/proc/mod_var + restore.
  ac = [(int(i, kind=kind(i)), i = 1, 3)]
  if (any(ac /= [1, 2, 3])) stop 6
  ti = i(55)
  if (ti%v /= 55) stop 7

  dc = 0
  do concurrent (integer :: mv = 1:3)
    dc(mv) = mv * 2
  end do
  if (any(dc /= [2, 4, 6]) .or. mv /= 77) stop 8

  fa = 0
  forall (integer :: f_outer = 1:3) fa(f_outer) = f_outer * 3
  if (any(fa /= [3, 6, 9]) .or. f_outer(5) /= 50) stop 9

  ! Bug 8: host-captured dynamic char length containing ImpliedDo does not alias host local.
  k_host = 4
  call check_host_ido_len(k_host, out_len, j_after)
  if (out_len /= 10 .or. j_after /= 99) stop 10

  stop 420
contains
  subroutine mutate_ptr_target(x)
    type(pbox), intent(in) :: x
    integer, pointer :: r
    x%p = 99
    r => x%p
    if (r /= 99) stop 91
  end subroutine

  pure integer function f_outer(x)
    integer, intent(in) :: x
    f_outer = x * 10
  end function
end program r42_all
"#;
    assert_eq!(run_all(exec_src), 420);
}

#[test]
fn adversarial_round43_sema_and_modfile() {
    let expect_err = |src: &str, label: &str| {
        let r = compile_source_with_options(src, &CompileOptions::default());
        assert!(
            r.is_err(),
            "Round 43 expected compile error for {label}, but succeeded"
        );
    };

    // Bug 3: Nested ExprKind::Paren in designator bases must be rejected in all variable/slot/target contexts.
    let paren_bad_cases: &[(&str, &str)] = &[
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
        // Bug 4: Dummy procedures forbidden in generic INTERFACE (top-level & BLOCK).
        (
            "dummy_proc_in_generic_iface",
            "subroutine s(f)\n  implicit none\n  abstract interface\n    integer function iface(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  procedure(iface) :: f\n  interface g\n    procedure f\n  end interface\n  print *, g(1)\nend subroutine\n",
        ),
        (
            "dummy_proc_in_block_generic_iface",
            "subroutine s(f)\n  implicit none\n  abstract interface\n    integer function iface(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  procedure(iface) :: f\n  block\n    interface g\n      procedure f\n    end interface\n    print *, g(1)\n  end block\nend subroutine\n",
        ),
        // Bug 6: Dummy argument shadows intrinsic in INTERFACE body specification expression.
        (
            "iface_dummy_shadows_abs",
            "program p\n  interface\n    subroutine s(abs, x)\n      integer, parameter :: k = abs(-5)\n      integer, intent(in) :: abs\n      integer, intent(out) :: x(k)\n    end subroutine\n  end interface\nend program\n",
        ),
        // Bug 7: Subscripting or re-slicing a CHARACTER substring must be rejected (runtime & const).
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
        // Bug 8: Chained PROCEDURE(mid) elemental check inside INTERFACE body.
        (
            "chained_elem_dummy_in_iface",
            "program p\n  implicit none\n  interface\n    subroutine outer(f)\n      interface\n        elemental real function e(x)\n          real, intent(in) :: x\n        end function\n      end interface\n      procedure(e) :: mid\n      procedure(mid) :: f\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "chained_elem_ptr_in_iface",
            "program p\n  implicit none\n  interface\n    subroutine outer(fp)\n      interface\n        elemental real function e(x)\n          real, intent(in) :: x\n        end function\n      end interface\n      procedure(e) :: mid\n      procedure(mid), pointer :: fp\n    end subroutine\n  end interface\nend program\n",
        ),
        // Bug 9: Procedure and TYPE(C_PTR) forbidden in I/O lists.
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
    ];
    for &(label, src) in paren_bad_cases {
        expect_err(src, label);
    }

    // Bug 2: .mod roundtrip emits `b%a` without spurious parens so allocated/associated/substring work in SUBMODULE.
    let mod_member_src = r#"
module r43_m_mem
  implicit none
  type :: box
    integer, allocatable :: a(:)
    integer, pointer :: p => null()
    character(len=5) :: s
  end type
  interface
    module subroutine r43_sub(b, y, z, out_s)
      type(box), intent(in) :: b
      integer, intent(out) :: y(merge(2, 1, allocated(b%a)))
      integer, intent(out) :: z(merge(3, 1, associated(b%p)))
      character(len=len(b%s(2:4))), intent(out) :: out_s
    end subroutine
  end interface
end module
"#;
    let parsed_mem = parse(mod_member_src, SourceForm::Free).expect("parse r43_m_mem");
    let (_, mem_mods) = analyze_units(
        &[SourceUnit {
            file_name: String::from("r43_m_mem.f90"),
            external_only: false,
            file: parsed_mem,
        }],
        SemaOptions::default(),
    )
    .expect("sema r43_m_mem");
    let iface_mem = mem_mods
        .iter()
        .find(|m| m.name == "r43_m_mem")
        .expect("r43_m_mem iface");
    let mod_mem_txt = crate::fortran::modfile::serialize_mod(iface_mem);
    assert!(
        mod_mem_txt.contains("allocated(b%a)")
            && mod_mem_txt.contains("associated(b%p)")
            && mod_mem_txt.contains("len(b%s(2:4))"),
        "Member expressions must not be wrapped in spurious parens in .mod:\n{mod_mem_txt}"
    );
    let rt_mem =
        crate::fortran::modfile::deserialize_mod(&mod_mem_txt).expect("deserialize r43_m_mem");
    let submod_mem_src = r#"
submodule (r43_m_mem) r43_sm_mem
contains
  module procedure r43_sub
    y = size(y) * 10
    z = size(z) * 100
    out_s = b%s(2:4)
  end procedure
end submodule

program r43_submod_mem_test
  use r43_m_mem
  implicit none
  type(box) :: b
  integer, target :: t = 5
  integer :: y(2), z(3)
  character(len=3) :: s3
  allocate(b%a(4))
  b%p => t
  b%s = 'abcde'
  call r43_sub(b, y, z, s3)
  if (sum(y) /= 40 .or. sum(z) /= 900 .or. s3 /= 'bcd') stop 1
  stop 431
end program
"#;
    let mem_opts = CompileOptions {
        external_modules: alloc::vec![rt_mem],
        ..CompileOptions::default()
    };
    assert_eq!(run_all_opts(submod_mem_src, &mem_opts), 431);

    // Runtime VM + JIT verification for Bugs 1, 3 (positive), 5, and 10.
    let exec_src = r#"
module r43_m_hdr
contains
  real(8) function f_dim_imp() result(r)
    dimension :: r(3)
    integer, parameter :: k = kind(r), n = size(r)
    if (k /= 8 .or. n /= 3) stop 11
    r = [1.0_8, 2.0_8, 3.0_8]
  end function

  real(8) function f_dim_none() result(r)
    implicit none
    dimension :: r(3)
    integer, parameter :: k = kind(r), n = size(r)
    if (k /= 8 .or. n /= 3) stop 12
    r = [4.0_8, 5.0_8, 6.0_8]
  end function

  real(8) function f_tgt_none() result(r)
    implicit none
    target :: r
    integer, parameter :: k = kind(r)
    if (k /= 8) stop 13
    r = 7.0_8
  end function

  real(wp) function g_param_imp(x) result(r)
    integer, parameter :: wp = 8
    real(kind(r)), intent(in) :: x
    if (kind(x) /= 8) stop 14
    r = x + 1.0_8
  end function

  real(wp) function g_param_none(x) result(r)
    implicit none
    integer, parameter :: wp = 8
    real(kind(r)), intent(in) :: x
    if (kind(x) /= 8) stop 15
    r = x + 2.0_8
  end function

  real(wp) function g_dim_before_param() result(r)
    implicit none
    dimension :: r(3)
    integer, parameter :: wp = 8
    integer, parameter :: k = kind(r), n = size(r)
    if (k /= 8 .or. n /= 3) stop 16
    r = 3.0_8
  end function

  character(len=n) function h_char_param() result(r)
    implicit none
    integer, parameter :: n = 10
    integer, parameter :: l = len(r)
    if (l /= 10) stop 17
    r = '0123456789'
  end function

  real(kind(x)) function f_dep_dummy(x) result(r)
    implicit none
    real(8), intent(in) :: x
    real(kind(r)) :: tmp
    if (kind(tmp) /= 8) stop 18
    tmp = x * 2.0_8
    r = tmp
  end function
end module

subroutine r43_f77_bump(x)
  integer :: x
  x = x + 100
end subroutine

program r43_all
  use r43_m_hdr
  integer :: i, n, out_k1, out_k2, out_k3, arr(3)
  integer :: a_vec(4), b_vec(4), slice_res(3)
  type :: tv
    integer :: x
  end type
  type(tv) :: v
  real(8) :: rv(3), s1, s2, s3, s4
  character(len=10) :: cs
  external :: r43_f77_bump

  ! Host statement function `i(n)` shadowed by internal dummy, result, and SAVE var (Bug 5)
  ! and by another statement function dummy `sf2(i)` (Bug 10).
  i(n) = n + 1
  sf2(i) = i * 3

  ! Bug 1 checks.
  rv = f_dim_imp()
  if (abs(sum(rv) - 6.0_8) > 1.0d-9) stop 1
  rv = f_dim_none()
  if (abs(sum(rv) - 15.0_8) > 1.0d-9) stop 2
  s1 = f_tgt_none()
  s2 = g_param_imp(10.0_8)
  s3 = g_param_none(10.0_8)
  rv = g_dim_before_param()
  cs = h_char_param()
  s4 = f_dep_dummy(21.0_8)
  if (abs(s1 - 7.0_8) > 1.0d-9 .or. abs(s2 - 11.0_8) > 1.0d-9) stop 3
  if (abs(s3 - 12.0_8) > 1.0d-9 .or. abs(sum(rv) - 9.0_8) > 1.0d-9) stop 4
  if (cs /= '0123456789' .or. abs(s4 - 42.0_8) > 1.0d-9) stop 5

  ! Bug 3 positive checks: paren on subscript (not base), rvalue slice, copy-in on `(v)%x` to F77 sub.
  arr = [1, 2, 3]
  arr((1)) = 77
  if (arr(1) /= 77) stop 6
  a_vec = [1, 2, 3, 4]
  b_vec = [10, 20, 30, 40]
  slice_res = (a_vec + b_vec)(2:4)
  if (any(slice_res /= [22, 33, 44])) stop 7
  v%x = 5
  call r43_f77_bump((v)%x)
  if (v%x /= 5) stop 8

  ! Bug 5 & 10 checks.
  call sub_dummy_shadow(42, out_k1)
  out_k2 = fn_res_shadow()
  call sub_save_shadow(out_k3)
  if (out_k1 /= 4 .or. out_k2 /= 4 .or. out_k3 /= 4) stop 9
  if (i(41) /= 42 .or. sf2(14) /= 42) stop 10

  stop 430
contains
  subroutine sub_dummy_shadow(i, k_out)
    integer, parameter :: k = kind(i)
    integer, intent(out) :: k_out
    if (i /= 42) stop 91
    k_out = k
  end subroutine

  function fn_res_shadow() result(i)
    integer, parameter :: k = kind(i)
    i = k
  end function

  subroutine sub_save_shadow(k_out)
    save :: i
    integer, parameter :: k = kind(i)
    integer, intent(out) :: k_out
    i = k
    k_out = i
  end subroutine
end program r43_all
"#;
    assert_eq!(run_all(exec_src), 430);
}

#[test]
fn adversarial_round44_sema_and_modfile() {
    let expect_err = |src: &str, label: &str| {
        let r = compile_source_with_options(src, &CompileOptions::default());
        assert!(
            r.is_err(),
            "Round 44 expected compile error for {label}, but succeeded"
        );
    };

    let bad_cases: &[(&str, &str)] = &[
        // Bug 1 negative: shadowed kind parameter becomes non-constant variable, clearing stale header ret type.
        (
            "header_ret_kind_shadowed_by_var",
            "module m\n  integer, parameter :: k = 4\ncontains\n  real(kind=k) function f(x) result(r)\n    integer :: k\n    real(kind=kind(r)) :: x\n    k = 1\n    r = x\n  end function\nend module\n",
        ),
        // Bug 2: Redeclaring function result type in body TypeDecl or PROCEDURE(..., POINTER).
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
        // Bug 3: Dummy procedure as interface body inside generic INTERFACE / OPERATOR / ASSIGNMENT.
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
        // Bug 5: DATA and EQUIVALENCE invalid substrings, parens, members, and OOB subscripts.
        (
            "data_strided_substr",
            "program p\n  character(len=5) :: s\n  data s(2:4:2) / 'xy' /\nend program\n",
        ),
        (
            "data_nonconst_substr",
            "program p\n  character(len=5) :: s\n  integer :: n\n  data s(2:n) / 'xy' /\nend program\n",
        ),
        (
            "equiv_strided_substr",
            "program p\n  character(len=5) :: s, t\n  equivalence (s(2:4:2), t)\nend program\n",
        ),
        (
            "data_paren_target",
            "program p\n  integer :: x\n  data (x) / 42 /\nend program\n",
        ),
        (
            "mod_data_paren_target",
            "module m\n  integer :: x\n  data (x) / 42 /\nend module\n",
        ),
        (
            "equiv_paren_target",
            "program p\n  integer :: x, y\n  equivalence ((x), y)\nend program\n",
        ),
        (
            "mod_equiv_paren_target",
            "module m\n  integer :: x, y\n  equivalence ((x), y)\nend module\n",
        ),
        (
            "equiv_member_target",
            "program p\n  type :: box\n    integer :: f\n  end type\n  type(box) :: b\n  integer :: y\n  equivalence (b%f, y)\nend program\n",
        ),
        (
            "data_chained_substr",
            "program p\n  character(len=5) :: s\n  data s(2:4)(1:2) / 'ab' /\nend program\n",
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
            "data_oob_subscript",
            "program p\n  integer :: a(2, 2)\n  data a(3, 1) / 42 /\nend program\n",
        ),
        (
            "data_oob_high_subscript",
            "program p\n  integer :: a(2, 2)\n  data a(10, 1) / 99 /\nend program\n",
        ),
        (
            "equiv_oob_subscript",
            "program p\n  integer :: a(2, 2), x\n  equivalence (a(3, 1), x)\nend program\n",
        ),
        (
            "data_oob_substr_low",
            "program p\n  character(len=5) :: s\n  data s(0:2) / 'xy' /\nend program\n",
        ),
        (
            "data_oob_substr_high",
            "program p\n  character(len=5) :: s\n  data s(2:9) / 'xy' /\nend program\n",
        ),
        // Bug 6: ELEMENTAL procedure checks inside INTERFACE bodies seeing module CONTAINS, earlier abstract iface, and host procs.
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
        // Bug 7: Derived types containing TYPE(C_PTR) (direct and nested) forbidden in I/O lists.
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
        // Bug 8: BaseType::Procedure forbidden in ArrayCtor, SHAPE, SPREAD, TRANSFER, MERGE.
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
        // Bug 9: Non-conformable constant array extents in binary op rejected by infer_expr_type.
        (
            "nonconform_binary_array_size",
            "program p\n  integer :: a(3), b(5)\n  integer, parameter :: n = size(a + b)\n  print *, n\nend program\n",
        ),
    ];
    for &(label, src) in bad_cases {
        expect_err(src, label);
    }

    // Bug 4: .mod roundtrip for PDIM/PCLEN starting with `format(...)` and rejecting leading labels.
    let fmt_mod_src = r#"
module r44_m_fmt
  implicit none
  interface
    module function r44_f(format) result(r)
      integer, intent(in) :: format(2)
      character(len=format(1)) :: r
    end function
    module subroutine r44_s(format, a)
      integer, intent(in) :: format(2)
      integer, intent(out) :: a(format(1))
    end subroutine
  end interface
end module
"#;
    let parsed_fmt = parse(fmt_mod_src, SourceForm::Free).expect("parse r44_m_fmt");
    let (_, fmt_mods) = analyze_units(
        &[SourceUnit {
            file_name: String::from("r44_m_fmt.f90"),
            external_only: false,
            file: parsed_fmt,
        }],
        SemaOptions::default(),
    )
    .expect("sema r44_m_fmt");
    let iface_fmt = fmt_mods
        .iter()
        .find(|m| m.name == "r44_m_fmt")
        .expect("r44_m_fmt iface");
    let mod_fmt_txt = crate::fortran::modfile::serialize_mod(iface_fmt);
    assert!(
        mod_fmt_txt.contains("PCLEN r format(1)") && mod_fmt_txt.contains("PDIM a format(1)"),
        "expected format(1) in PCLEN/PDIM:\n{mod_fmt_txt}"
    );
    let rt_fmt =
        crate::fortran::modfile::deserialize_mod(&mod_fmt_txt).expect("deserialize r44_m_fmt");
    let bad_label_pclen = mod_fmt_txt.replace("PCLEN r format(1)", "PCLEN r 10 format(1)");
    assert!(
        crate::fortran::modfile::deserialize_mod(&bad_label_pclen).is_none(),
        "malformed leading-label PCLEN must be rejected"
    );
    let bad_label_pdim = mod_fmt_txt.replace("PDIM a format(1)", "PDIM a 10 format(1)");
    assert!(
        crate::fortran::modfile::deserialize_mod(&bad_label_pdim).is_none(),
        "malformed leading-label PDIM must be rejected"
    );

    let submod_fmt_src = r#"
submodule (r44_m_fmt) r44_sm_fmt
contains
  module procedure r44_f
    r = 'abcd'
  end procedure
  module procedure r44_s
    integer :: i
    do i = 1, size(a)
      a(i) = i * 5
    end do
  end procedure
end submodule

program r44_fmt_test
  use r44_m_fmt
  implicit none
  integer :: fmt(2), a(4)
  character(len=4) :: s
  fmt = [4, 9]
  s = r44_f(fmt)
  call r44_s(fmt, a)
  if (s /= 'abcd' .or. sum(a) /= 50) stop 1
  stop 441
end program
"#;
    let fmt_opts = CompileOptions {
        external_modules: alloc::vec![rt_fmt],
        ..CompileOptions::default()
    };
    assert_eq!(run_all_opts(submod_fmt_src, &fmt_opts), 441);

    // Runtime VM + JIT verification for Bugs 1 (+ #10), 5 (positive), 6 (positive shadow), and 8 (positive).
    let exec_src = r#"
module r44_m_hdr
  integer, parameter :: k = 4
  abstract interface
    elemental integer function efn(x)
      integer, intent(in) :: x
    end function
  end interface
contains
  real(kind=k) function f_shadow_param(x) result(r)
    integer, parameter :: k = 8
    real(kind=kind(r)), intent(in) :: x
    if (kind(x) /= 8 .or. kind(r) /= 8) stop 11
    r = x + 1.0_8
  end function

  real(kind=kind(a)) function f_typed_var(x) result(r)
    real(8) :: a
    real(kind=kind(r)), intent(in) :: x
    a = 2.0_8
    if (kind(x) /= 8 .or. kind(r) /= 8) stop 12
    r = x + a
  end function

  integer function f_dyn_dim_refresh(x) result(r)
    dimension :: r(n)
    integer, parameter :: n = 3
    integer, intent(out) :: x(size(r))
    if (size(r) /= 3 .or. size(x) /= 3) stop 13
    r = [10, 20, 30]
    x = r
  end function

  subroutine check_opt_proc_ptr(fp)
    abstract interface
      integer function f1(v)
        integer, intent(in) :: v
      end function
    end interface
    procedure(f1), pointer, optional :: fp
    if (.not. present(fp)) stop 14
    if (associated(fp)) stop 15
  end subroutine
end module

program r44_all
  use r44_m_hdr
  implicit none
  abstract interface
    integer function f1(v)
      integer, intent(in) :: v
    end function
  end interface
  interface
    subroutine ext_shadow_elem(f)
      interface
        integer function efn(x)
          integer, intent(in) :: x
        end function
      end interface
      procedure(efn) :: f
    end subroutine
  end interface
  character(len=5) :: s, t
  integer :: a(2, 2), x3(3), r3(3)
  procedure(f1), pointer :: fp => null()
  data s / '12345' /, s(2:4) / 'bcd' /
  data a / 1, 2, 3, 4 /, a(2, 2) / 42 /
  equivalence (s(2:4), t)

  if (abs(f_shadow_param(5.0_8) - 6.0_8) > 1.0d-9) stop 1
  if (abs(f_typed_var(5.0_8) - 7.0_8) > 1.0d-9) stop 2
  r3 = f_dyn_dim_refresh(x3)
  if (sum(r3) /= 60 .or. sum(x3) /= 60) stop 3
  if (s /= '1bcd5' .or. t(1:3) /= 'bcd' .or. a(2, 2) /= 42) stop 4
  fp => null(fp)
  call check_opt_proc_ptr(fp)
  stop 440
end program r44_all
"#;
    assert_eq!(run_all(exec_src), 440);
}

#[test]
fn adversarial_round45_sema_and_modfile() {
    let expect_err = |src: &str, label: &str| {
        let r = compile_source_with_options(src, &CompileOptions::default());
        assert!(
            r.is_err(),
            "Round 45 expected compile error for {label}, but succeeded"
        );
    };

    let invalid_cases: &[(&str, &str)] = &[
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
            "equiv_empty_parens_scalar",
            "program p\n  integer :: s, y\n  equivalence (s(), y)\nend program\n",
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
            "module m_r45_dc\n  use iso_c_binding\n  type(c_ptr) :: cp\n  data cp / null() /\nend module\n",
        ),
        (
            "iface_body_generic_dummy_proc",
            "module m_r45_gd\n  interface\n    subroutine outer(dp)\n      interface\n        subroutine dp(x)\n          integer, intent(in) :: x\n        end subroutine\n      end interface\n      interface g\n        procedure :: dp\n      end interface\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_generic_proc_ptr",
            "module m_r45_gp\n  interface\n    subroutine outer(pp)\n      abstract interface\n        subroutine dp(x)\n          integer, intent(in) :: x\n        end subroutine\n      end interface\n      procedure(dp), pointer :: pp\n      interface g\n        procedure :: pp\n      end interface\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "operator_dummy_proc",
            "module m_r45_op1\n  interface operator(.op.)\n    module procedure bad_op\n  end interface\ncontains\n  integer function bad_op(p)\n    interface\n      subroutine f()\n      end subroutine\n    end interface\n    procedure(f) :: p\n    bad_op = 1\n  end function\nend module\n",
        ),
        (
            "operator_optional_dummy",
            "module m_r45_op2\n  type :: t\n    integer :: x\n  end type\n  interface operator(.op.)\n    module procedure bad_op\n  end interface\ncontains\n  integer function bad_op(a)\n    type(t), intent(in), optional :: a\n    bad_op = 1\n  end function\nend module\n",
        ),
        (
            "assignment_dummy_proc",
            "module m_r45_asg\n  interface assignment(=)\n    module procedure bad_asgn\n  end interface\ncontains\n  subroutine bad_asgn(lhs, rhs)\n    interface\n      subroutine f()\n      end subroutine\n    end interface\n    procedure(f) :: lhs\n    integer, intent(in) :: rhs\n  end subroutine\nend module\n",
        ),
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
        (
            "const_size_proc_comp_ac",
            "program p\n  abstract interface\n    subroutine fn()\n    end subroutine\n  end interface\n  type :: box\n    procedure(fn), pointer, nopass :: fp => null()\n  end type\n  type(box) :: b\n  integer, parameter :: n = size([b%fp])\nend program\n",
        ),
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
            "const_kind_null_lit",
            "program p\n  integer, parameter :: k = kind(null(123))\nend program\n",
        ),
        (
            "const_size_null_ac",
            "program p\n  integer, parameter :: n = size(null([1, 2]))\nend program\n",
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
    ];
    for &(name, src) in invalid_cases {
        expect_err(src, name);
    }

    // Bug 10: corrupt .mod PDIM / PCLEN with inline `!` comment swallowing synthetic `)`.
    let mod_src = r#"
module r45_m_spec
  implicit none
  interface
    module function r45_f(n) result(r)
      integer, intent(in) :: n
      character(len=n) :: r
    end function
    module subroutine r45_s(n, a)
      integer, intent(in) :: n
      integer, intent(out) :: a(1:n)
    end subroutine
  end interface
end module
"#;
    let parsed_spec = parse(mod_src, SourceForm::Free).expect("parse r45_m_spec");
    let (_, spec_mods) = analyze_units(
        &[SourceUnit {
            file_name: String::from("r45_m_spec.f90"),
            external_only: false,
            file: parsed_spec,
        }],
        SemaOptions::default(),
    )
    .expect("sema r45_m_spec");
    let iface_spec = spec_mods
        .iter()
        .find(|m| m.name == "r45_m_spec")
        .expect("r45_m_spec iface");
    let mod_spec_txt = crate::fortran::modfile::serialize_mod(iface_spec);
    assert!(
        crate::fortran::modfile::deserialize_mod(&mod_spec_txt).is_some(),
        "valid r45_m_spec .mod should deserialize"
    );
    let bad_pdim = mod_spec_txt.replace("PDIM a 1:n", "PDIM a 1:n) ! garbage");
    assert_ne!(bad_pdim, mod_spec_txt);
    assert!(
        crate::fortran::modfile::deserialize_mod(&bad_pdim).is_none(),
        "corrupt PDIM with inline comment should be rejected"
    );
    let bad_pclen = mod_spec_txt.replace("PCLEN r n", "PCLEN r n) ! garbage");
    assert_ne!(bad_pclen, mod_spec_txt);
    assert!(
        crate::fortran::modfile::deserialize_mod(&bad_pclen).is_none(),
        "corrupt PCLEN with inline comment should be rejected"
    );

    let exec_src = r#"
module r45_m
  use iso_c_binding
  implicit none
  type :: ptr_box
    integer, pointer :: ip => null()
    type(c_ptr) :: cp = c_null_ptr
  end type
  integer, pointer :: m_p
  type(c_ptr) :: m_cp
  data m_p / null() /
  data m_cp / c_null_ptr /
  integer, parameter :: m_kptr = kind(null(m_p))
contains
  elemental integer function ef(x)
    integer, intent(in) :: x
    ef = x + 1
  end function

  subroutine host_shadow()
    interface
      subroutine sub_shadow_proc(p)
        interface
          integer function h(x)
            integer, intent(in) :: x
          end function
        end interface
        procedure(h) :: ef
        procedure(ef), pointer :: p
      end subroutine
      subroutine sub_shadow_dummy(ef, p)
        interface
          integer function ef(x)
            integer, intent(in) :: x
          end function
        end interface
        procedure(ef), pointer :: p
      end subroutine
    end interface
  end subroutine
end module

program r45_all
  use iso_c_binding
  use r45_m
  implicit none
  type(ptr_box), target :: b
  type(ptr_box) :: ba(2)
  type(ptr_box), parameter :: pb1 = ptr_box(null(), c_null_ptr)
  type(c_ptr), parameter :: p_cp = c_null_ptr
  integer, pointer :: lp
  type(c_ptr) :: lcp
  integer :: x(4)
  integer, target :: tgt(3)
  integer, pointer :: fp1(:)
  character(len=0) :: cz(4)
  character(len=1) :: c1
  integer, parameter :: k1 = kind(null(lp))
  integer, parameter :: k2 = kind(null(b%ip))
  integer, parameter :: k3 = kind(null(ba(1)%ip))
  integer, parameter :: n_id = size([(x(i), i = 1, 3)])
  integer, parameter :: p_mx0 = max0(3, 9)
  real(4), parameter :: p_amx0 = amax0(3, 9)
  integer, parameter :: p_mx1 = max1(1.9, 4.2)
  real(4), parameter :: p_amx1 = amax1(1.5, 4.5)
  real(8), parameter :: p_dmx1 = dmax1(2.0_8, 7.0_8)
  integer, parameter :: p_bs = bit_size(1_4)
  integer, parameter :: p_rad = radix(1.0_4)
  integer, parameter :: p_dig = digits(1_4)
  integer :: i, r_bs, r_rad, r_dig
  equivalence (cz(2), c1)
  data lp / null() /
  data lcp / c_null_ptr /
  data x / 0*99, 10, 20, 30, 40 /

  if (m_kptr /= 4 .or. k1 /= 4 .or. k2 /= 4 .or. k3 /= 4) stop 1
  if (n_id /= 3) stop 2
  b = pb1
  if (associated(m_p) .or. associated(lp) .or. associated(b%ip)) stop 3
  if (c_associated(m_cp) .or. c_associated(lcp) .or. c_associated(p_cp) .or. c_associated(pb1%cp)) stop 4
  if (x(1) /= 10 .or. x(4) /= 40) stop 5
  if (p_mx0 /= 9 .or. abs(p_amx0 - 9.0) > 1.0e-6 .or. p_mx1 /= 4) stop 6
  if (abs(p_amx1 - 4.5) > 1.0e-6 .or. abs(p_dmx1 - 7.0_8) > 1.0d-12) stop 7
  if (max(3, 8) /= 8 .or. abs(min(2.5, 1.25) - 1.25) > 1.0e-6) stop 8
  r_bs = bit_size(x(1))
  r_rad = radix(p_amx1)
  r_dig = digits(x(1))
  if (r_bs /= p_bs .or. r_rad /= p_rad .or. r_dig /= p_dig) stop 9
  tgt = [11, 22, 33]
  call c_f_pointer(c_loc(tgt), fp1, [3])
  if (fp1(1) /= 11 .or. fp1(3) /= 33) stop 10
  c1 = 'Z'
  if (c1 /= 'Z') stop 11
  if (ef(41) /= 42) stop 12
  stop 450
end program r45_all
"#;
    assert_eq!(run_all(exec_src), 450);
}

#[test]
fn adversarial_round46_sema_and_modfile() {
    let expect_err = |src: &str, label: &str| {
        let r = compile_source_with_options(src, &CompileOptions::default());
        assert!(
            r.is_err(),
            "Round 46 expected compile error for {label}, but succeeded"
        );
    };

    let invalid_cases: &[(&str, &str)] = &[
        // Bug 1: runtime-bounded implied-DO LEN and varying zero stride on later trip.
        (
            "ac_implied_do_runtime_len",
            "program p\n  character(len=5) :: s\n  integer :: n\n  integer, parameter :: m = len([(s(1:i), i = 1, n)])\nend program\n",
        ),
        (
            "ac_implied_do_zero_stride_later_trip",
            "program p\n  integer :: x(5)\n  integer, parameter :: m = size([(x(1:5:i-2), i = 1, 3)])\nend program\n",
        ),
        // Bug 2: non-pointer DATA type and scalar checks.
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
            "module m_r46_d1\n  use iso_c_binding\n  integer :: x\n  data x / c_null_ptr /\nend module\n",
        ),
        (
            "mod_data_char_int",
            "module m_r46_d2\n  character(len=4) :: s\n  data s / 42 /\nend module\n",
        ),
        // Bug 3a: shadowed non-pointer local in INTERFACE body rejects NULL(MOLD).
        (
            "iface_body_shadow_ptr_local",
            "module m_r46_sp\n  integer, pointer :: p\n  interface\n    subroutine ext()\n      integer :: p\n      integer, parameter :: k = kind(null(p))\n    end subroutine\n  end interface\nend module\n",
        ),
        // Bug 4a: generic INTERFACE in INTERFACE body rejects missing/var/implicit-ext/abstract/mod-pp.
        (
            "iface_body_generic_missing",
            "module m_r46_g1\n  interface\n    subroutine outer()\n      interface g\n        procedure :: bogus_missing\n      end interface\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_generic_var",
            "module m_r46_g2\n  interface\n    subroutine outer()\n      integer :: not_a_proc\n      interface g\n        procedure :: not_a_proc\n      end interface\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_generic_implicit_ext",
            "module m_r46_g3\n  interface\n    subroutine outer()\n      external :: imp_ext\n      interface g\n        procedure :: imp_ext\n      end interface\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_generic_mod_pp",
            "module m_r46_g4\n  abstract interface\n    subroutine ai()\n    end subroutine\n  end interface\n  procedure(ai), pointer :: mod_pp\n  interface\n    subroutine outer()\n      interface g\n        procedure :: mod_pp\n      end interface\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_generic_abstract_iface",
            "module m_r46_g5\n  interface\n    subroutine outer()\n      abstract interface\n        subroutine ai()\n        end subroutine\n      end interface\n      interface g\n        procedure :: ai\n      end interface\n    end subroutine\n  end interface\nend module\n",
        ),
        // Bug 4b: Pass A / Pass B ordering for elemental PROCEDURE(ef) :: g seen inside INTERFACE body.
        (
            "mod_iface_body_elem_proc_chain",
            "module m_r46_el1\n  abstract interface\n    elemental integer function ef(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  procedure(ef) :: g\n  interface\n    subroutine ext_sub(dp)\n      procedure(g) :: dp\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "mod_iface_body_elem_proc_forward_order",
            "module m_r46_el2\n  interface\n    subroutine ext_sub(dp)\n      procedure(g) :: dp\n    end subroutine\n  end interface\n  procedure(ef) :: g\n  abstract interface\n    elemental integer function ef(x)\n      integer, intent(in) :: x\n    end function\n  end interface\nend module\n",
        ),
        (
            "proc_iface_body_elem_proc_chain",
            "program p\n  abstract interface\n    elemental integer function ef(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  procedure(ef) :: g\n  interface\n    subroutine ext_sub(fp)\n      procedure(g), pointer :: fp\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "block_iface_body_elem_proc_chain",
            "program p\n  block\n    abstract interface\n      elemental integer function ef(x)\n        integer, intent(in) :: x\n      end function\n    end interface\n    procedure(ef) :: g\n    interface\n      subroutine ext_sub(fp)\n        procedure(g), pointer :: fp\n      end subroutine\n    end interface\n  end block\nend program\n",
        ),
        // Bug 6: OPERATOR INTENT/VALUE & assumed-len result; ASSIGNMENT(=) INTENT/VALUE.
        (
            "operator_intent_inout",
            "module m_r46_o1\n  type :: t\n    integer :: x\n  end type\n  interface operator(.bad.)\n    module procedure bad_op\n  end interface\ncontains\n  integer function bad_op(a)\n    type(t), intent(inout) :: a\n    bad_op = a%x\n  end function\nend module\n",
        ),
        (
            "operator_missing_intent",
            "module m_r46_o2\n  type :: t\n    integer :: x\n  end type\n  interface operator(.bad.)\n    module procedure bad_op\n  end interface\ncontains\n  integer function bad_op(a)\n    type(t) :: a\n    bad_op = a%x\n  end function\nend module\n",
        ),
        (
            "operator_assumed_char_result",
            "module m_r46_o3\n  type :: t\n    integer :: x\n  end type\n  interface operator(.bad.)\n    module procedure bad_op\n  end interface\ncontains\n  character(len=*) function bad_op(a)\n    type(t), intent(in) :: a\n    bad_op = 'x'\n  end function\nend module\n",
        ),
        (
            "assignment_lhs_intent_in",
            "module m_r46_a1\n  type :: t\n    integer :: x\n  end type\n  interface assignment(=)\n    module procedure bad_asgn\n  end interface\ncontains\n  subroutine bad_asgn(lhs, rhs)\n    type(t), intent(in) :: lhs\n    integer, intent(in) :: rhs\n  end subroutine\nend module\n",
        ),
        (
            "assignment_rhs_intent_out",
            "module m_r46_a2\n  type :: t\n    integer :: x\n  end type\n  interface assignment(=)\n    module procedure bad_asgn\n  end interface\ncontains\n  subroutine bad_asgn(lhs, rhs)\n    type(t), intent(out) :: lhs\n    integer, intent(out) :: rhs\n    lhs%x = 1\n    rhs = 2\n  end subroutine\nend module\n",
        ),
        // Bug 8: Bare empty array constructors without type-spec.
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
        // Bug 9 negative: constant StructCtor NULL(MOLD) type/rank mismatch.
        (
            "const_ctor_null_mold_type_mismatch",
            "program p\n  type :: box\n    integer, pointer :: ip\n  end type\n  real, pointer :: rp\n  type(box), parameter :: b = box(null(rp))\nend program\n",
        ),
        (
            "const_ctor_null_mold_rank_mismatch",
            "program p\n  type :: box\n    integer, pointer :: ip\n  end type\n  integer, pointer :: ap(:)\n  type(box), parameter :: b = box(null(ap))\nend program\n",
        ),
    ];
    for &(name, src) in invalid_cases {
        expect_err(src, name);
    }

    // Bug 7: crafted .mod with ConstVal::Null for non-pointer Derived component must be rejected,
    // while valid Derived and C_PTR Null controls must succeed.
    let ok_derived_mod = "\
!BADC_F90_MOD v1
MODULE bad_null_field
IMPLICIT NONE
TYPE 0 inner 0 0 bad_null_field inner
FIELD x 0 0 I4
ENDTYPE
TYPE 1 outer 0 0 bad_null_field outer
FIELD in 0 0 T0
ENDTYPE
CONST ok U 1 1 U 0 1 I 4 7
";
    assert!(
        crate::fortran::modfile::deserialize_mod(ok_derived_mod).is_some(),
        "valid Derived field in .mod control must parse"
    );
    let ok_cptr_null_mod = "\
!BADC_F90_MOD v1
MODULE bad_null_field
IMPLICIT NONE
TYPE 0 outer 0 0 bad_null_field outer
FIELD cp 0 0 CP
ENDTYPE
CONST ok U 0 1 N
";
    assert!(
        crate::fortran::modfile::deserialize_mod(ok_cptr_null_mod).is_some(),
        "ConstVal::Null for C_PTR field in .mod must parse"
    );
    let bad_null_derived_mod = "\
!BADC_F90_MOD v1
MODULE bad_null_field
IMPLICIT NONE
TYPE 0 inner 0 0 bad_null_field inner
FIELD x 0 0 I4
ENDTYPE
TYPE 1 outer 0 0 bad_null_field outer
FIELD in 0 0 T0
ENDTYPE
CONST bad U 1 1 N
";
    assert!(
        crate::fortran::modfile::deserialize_mod(bad_null_derived_mod).is_none(),
        "ConstVal::Null for non-pointer Derived field in .mod must be rejected"
    );

    let exec_src = r#"
module r46_m
  use iso_c_binding
  implicit none
  type :: box
    integer, pointer :: ip => null()
  end type
  type :: box_arr
    integer, pointer :: ap(:) => null()
  end type
contains
  subroutine helper(v)
    integer, intent(inout) :: v
    v = v + 1
  end subroutine
end module

program r46_all
  use r46_m
  implicit none
  integer :: x(5)
  character(len=5) :: s
  integer :: a(-3:0), b(-2:0, 4:6)
  integer, pointer :: p
  integer, pointer :: pa(:)
  type(box), parameter :: cb1 = box(null(p))
  type(box_arr), parameter :: cb2 = box_arr(null(pa))
  integer, parameter :: n1 = size([(x(1:i), i = 1, 3)])
  integer, parameter :: n2 = size([((x(j), j = 1, i), i = 1, 3)])
  integer, parameter :: n3 = size([(x(1:i), i = 3, 3)])
  integer, parameter :: m1 = len([(s(1:i), i = 3, 3)])
  integer, parameter :: z0(0) = [integer ::]
  integer :: lb2(2), ub2(2), blk_k1, blk_k2
  type(box) :: rb1
  type(box_arr) :: rb2

  ! Bug 1: exact implied-DO SIZE/LEN.
  if (n1 /= 6 .or. n2 /= 6 .or. n3 /= 3 .or. m1 /= 3) stop 1
  if (size(z0) /= 0) stop 2

  ! Bug 3b: attribute-only POINTER in BLOCK and nested BLOCK.
  call check_blk_ptr(blk_k1, blk_k2)
  if (blk_k1 /= 4 .or. blk_k2 /= 4) stop 3

  ! Bug 5: LBOUND((a)) / UBOUND((a)) return 1 and SIZE(a) (both positional and keyword).
  a = [10, 20, 30, 40]
  b = 1
  if (lbound((a), 1) /= 1 .or. ubound((a), 1) /= 4) stop 4
  if (lbound(dim=1, array=(a)) /= 1 .or. ubound(dim=1, array=(a)) /= 4) stop 5
  if (lbound(a, 1) /= -3 .or. ubound(a, 1) /= 0) stop 6
  lb2 = lbound((b))
  ub2 = ubound((b))
  if (lb2(1) /= 1 .or. lb2(2) /= 1 .or. ub2(1) /= 3 .or. ub2(2) /= 3) stop 7

  ! Bug 9: PARAMETER StructCtor with NULL(MOLD).
  rb1 = cb1
  rb2 = cb2
  if (associated(rb1%ip) .or. associated(rb2%ap)) stop 8

  stop 460
end program r46_all

subroutine check_blk_ptr(k1_out, k2_out)
  integer, intent(out) :: k1_out, k2_out
  block
    pointer :: bp
    integer, parameter :: k1 = kind(null(bp))
    k1_out = k1
    block
      integer, parameter :: k2 = kind(null(bp))
      k2_out = k2
    end block
  end block
end subroutine check_blk_ptr
"#;
    assert_eq!(run_all(exec_src), 460);
}

#[test]
fn adversarial_round47_sema_and_modfile() {
    let expect_err = |src: &str, name: &str| {
        let res = compile_source_with_options(src, &CompileOptions::default());
        assert!(
            res.is_err(),
            "expected sema error for round 47 case `{name}`, got Ok"
        );
    };

    let invalid_cases: &[(&str, &str)] = &[
        // Bug 1 negative: per-trip fallback still rejects incompatible types/char lengths/unknown calls.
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
        // Bug 2 negative: constant ArrayCtor zero-trip implied-DO still validates types and items.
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
        // Bug 3 negative: PROCEDURE(iname) validation and sig_explicit_procs in INTERFACE bodies.
        (
            "iface_body_proc_unknown_iface",
            "module m_r47_i1\n  interface\n    subroutine ext(cb)\n      procedure(no_such_iface) :: cb\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_proc_implicit_external",
            "module m_r47_i2\n  interface\n    subroutine ext(cb)\n      external :: imp\n      procedure(imp) :: cb\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_proc_shadowed_by_var",
            "module m_r47_i3\n  abstract interface\n    subroutine f()\n    end subroutine\n  end interface\n  interface\n    subroutine ext(cb)\n      integer :: f\n      procedure(f) :: cb\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_proc_shadowed_by_dim",
            "module m_r47_i4\n  abstract interface\n    subroutine f()\n    end subroutine\n  end interface\n  interface\n    subroutine ext(cb)\n      dimension :: f(2)\n      procedure(f) :: cb\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_generic_via_unknown_proc",
            "module m_r47_i5\n  interface\n    subroutine ext()\n      procedure(no_such) :: p\n      interface g\n        procedure :: p\n      end interface\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_cyclic_proc_decls",
            "module m_r47_i6\n  interface\n    subroutine ext(p1, p2)\n      procedure(p2) :: p1\n      procedure(p1) :: p2\n    end subroutine\n  end interface\nend module\n",
        ),
        // Bug 4 negative: hir_expr_alloc_ptr rejects non-designator Field bases.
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
        // Bug 5 negative: declaration-order POINTER/ALLOCATABLE in NULL(MOLD).
        (
            "mod_null_mold_before_ptr_stmt",
            "module m_r47_d1\n  integer :: m\n  integer, parameter :: k = kind(null(m))\n  pointer :: m\nend module\n",
        ),
        (
            "mod_use_nonptr_hybrid_mold",
            "module m_r47_d2_base\n  real(8) :: m\nend module\nmodule m_r47_d2\n  use m_r47_d2_base, only: m\n  integer, parameter :: k = kind(null(m))\n  integer :: m\n  pointer :: m\nend module\n",
        ),
        (
            "mod_use_ptr_shadowed_before_ptr",
            "module m_r47_d3_base\n  real(8), pointer :: m\nend module\nmodule m_r47_d3\n  use m_r47_d3_base, only: m\n  integer :: m\n  integer, parameter :: k = kind(null(m))\n  pointer :: m\nend module\n",
        ),
        (
            "proc_null_mold_before_ptr_stmt",
            "program p\n  integer :: m\n  integer, parameter :: k = kind(null(m))\n  pointer :: m\nend program\n",
        ),
        (
            "proc_host_nonptr_hybrid_mold",
            "module m_r47_d4\n  real(8) :: m\ncontains\n  subroutine s()\n    integer, parameter :: k = kind(null(m))\n    integer :: m\n    pointer :: m\n  end subroutine\nend module\n",
        ),
        (
            "block_host_nonptr_hybrid_mold",
            "program p\n  real(8) :: m\n  block\n    integer, parameter :: k = kind(null(m))\n    integer :: m\n    pointer :: m\n  end block\nend program\n",
        ),
        (
            "iface_body_hybrid_mold",
            "module m_r47_d5\n  real(8) :: m\n  interface\n    subroutine ext(x)\n      integer, parameter :: k = kind(null(m))\n      integer :: m\n      pointer :: m\n      integer :: x(k)\n    end subroutine\n  end interface\nend module\n",
        ),
        // Bug 6 negative: ALLOCATED(SCALAR=array) and ALLOCATED(ARRAY=scalar).
        (
            "allocated_scalar_kw_on_array",
            "program p\n  integer, allocatable :: a(:)\n  print *, allocated(scalar=a)\nend program\n",
        ),
        (
            "allocated_array_kw_on_scalar",
            "program p\n  integer, allocatable :: s\n  print *, allocated(array=s)\nend program\n",
        ),
    ];
    for &(name, src) in invalid_cases {
        expect_err(src, name);
    }

    let exec_src = r#"
module r47_m
  implicit none
  type :: pair_t
    integer :: a, b
  end type
  type :: box_t
    integer, pointer :: ip => null()
  end type
  type :: wrap_t
    integer, allocatable :: ia
  end type
  type(box_t), target :: g_box
  integer, target :: g_val = 42
  pointer :: m_ptr
  integer(8) :: m_ptr
  integer, parameter :: m_k1 = kind(null(m_ptr))
  integer(4) :: m_ptr2
  pointer :: m_ptr2
  integer, parameter :: m_k2 = kind(null(m_ptr2))
  abstract interface
    integer function abs_cb(x)
      integer, intent(in) :: x
    end function
  end interface
  interface
    subroutine ext_with_cb(cb)
      procedure(abs_cb) :: cb
    end subroutine
    subroutine ext_chain()
      interface
        integer function f(x)
          integer, intent(in) :: x
        end function
      end interface
      procedure(f) :: p1
      procedure(p1) :: p2
      interface g
        procedure :: p2
      end interface
    end subroutine
    subroutine ext_self(p)
      procedure(ext_self), pointer :: p
    end subroutine
  end interface
contains
  function get_gbox_ptr() result(bp)
    type(box_t), pointer :: bp
    bp => g_box
  end function
end module

program r47_all
  use r47_m
  implicit none
  integer :: x(5)
  character(len=5) :: s
  integer, allocatable :: sc, arr(:)
  type(box_t), parameter :: pb = box_t(null())
  type(box_t) :: b
  type(wrap_t) :: w
  pointer :: p1
  integer(8) :: p1
  integer, parameter :: k_p1 = kind(null(p1))
  integer(4) :: p2
  pointer :: p2
  integer, parameter :: k_p2 = kind(null(p2))
  ! Bug 1: symbolic & per-trip implied-DO inquiry expressions.
  integer, parameter :: s_abs = size([(abs(i), i = 1, 5)])
  integer, parameter :: k_abs = kind([(abs(i), i = 1, 5)])
  integer, parameter :: s_r8 = size([(real(i, 8), i = 1, 4)])
  integer, parameter :: k_r8 = kind([(real(i, 8), i = 1, 4)])
  integer, parameter :: s_ctor = size([(pair_t(i, i + 1), i = 1, 3)])
  integer, parameter :: s_pertrip = size([(x(1:i), i = 1, 3)])
  integer, parameter :: l_pertrip = len([(s(1:i), i = 1, 3)])
  integer, parameter :: s_big = size([(x(1), i = 1, 100000)])
  ! Bug 2: zero-trip constant ArrayCtor preserves element type/kind/char-len.
  real(8), parameter :: z1(0) = [(real(i, 8), i = 1, 0)]
  character(len=3), parameter :: z2(0) = [('abc', i = 1, 0)]
  integer, parameter :: k_z3 = kind([(1_8, i = 1, 0)])
  integer, parameter :: k_z4 = kind([1_4, (2_8, i = 1, 0)])
  integer :: blk_k, i

  if (s_abs /= 5 .or. k_abs /= 4) stop 1
  if (s_r8 /= 4 .or. k_r8 /= 8) stop 2
  if (s_ctor /= 3 .or. s_pertrip /= 6 .or. l_pertrip /= 3 .or. s_big /= 100000) stop 3
  if (size(z1) /= 0 .or. kind(z1) /= 8) stop 4
  if (size(z2) /= 0 .or. len(z2) /= 3) stop 5
  if (k_z3 /= 8 .or. k_z4 /= 8) stop 6
  if (m_k1 /= 8 .or. m_k2 /= 4 .or. k_p1 /= 8 .or. k_p2 /= 4) stop 7

  ! Bug 4: valid lvalue designators (variables & pointer-returning functions) still work.
  b = pb
  if (associated(b%ip)) stop 8
  g_box%ip => g_val
  if (.not. associated(get_gbox_ptr()%ip, g_val)) stop 9
  if (allocated(w%ia)) stop 10
  allocate(w%ia, source=19)
  if (.not. allocated(w%ia) .or. w%ia /= 19) stop 11

  ! Bug 5: valid declaration-order POINTER in BLOCK.
  blk_k = 0
  block
    pointer :: bm
    integer(8) :: bm
    integer, parameter :: bk = kind(null(bm))
    blk_k = bk
  end block
  if (blk_k /= 8) stop 12

  ! Bug 6: ALLOCATED(SCALAR=...) and ALLOCATED(ARRAY=...) on matching ranks.
  if (allocated(scalar=sc) .or. allocated(array=arr)) stop 13
  allocate(sc, source=7)
  allocate(arr(3), source=[1, 2, 3])
  if (.not. allocated(scalar=sc) .or. .not. allocated(array=arr)) stop 14
  if (.not. allocated(sc) .or. .not. allocated(arr)) stop 15
  deallocate(sc, arr)
  if (allocated(scalar=sc) .or. allocated(array=arr)) stop 16

  stop 470
end program r47_all
"#;
    assert_eq!(run_all(exec_src), 470);
}

#[test]
fn adversarial_round48_sema_and_modfile() {
    let expect_err = |src: &str, name: &str| {
        let res = compile_source_with_options(src, &CompileOptions::default());
        assert!(
            res.is_err(),
            "expected sema error for round 48 case `{name}`, got Ok"
        );
    };

    let invalid_cases: &[(&str, &str)] = &[
        // Bug 1: zero-trip constant ArrayCtor must reject non-constant items/bounds/alloc-comps,
        // and infer_struct_ctor_type must reject non-conforming constant array extents.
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
            "size_ctor_array_extent_mismatch",
            "program p\n  implicit none\n  type :: t\n    integer :: a(3)\n  end type\n  integer, parameter :: n = size([t([1, 2])])\nend program\n",
        ),
        (
            "zero_trip_ctor_array_extent_mismatch",
            "program p\n  implicit none\n  type :: t\n    integer :: a(3)\n  end type\n  type(t), parameter :: arr(0) = [(t([1, 2]), i = 1, 0)]\nend program\n",
        ),
        // Bug 2: F90 PARAMETER and generic INTERFACE shadowing enclosing ABSTRACT INTERFACE in INTERFACE body.
        (
            "iface_body_f90_param_shadows_abs_iface",
            "module m_r48_b2a\n  implicit none\n  abstract interface\n    subroutine s()\n    end subroutine\n  end interface\n  interface\n    subroutine ext(cb)\n      integer, parameter :: s = 1\n      procedure(s) :: cb\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_generic_shadows_abs_iface",
            "module m_r48_b2b\n  implicit none\n  abstract interface\n    subroutine g()\n    end subroutine\n  end interface\n  interface\n    subroutine ext(cb)\n      interface g\n        subroutine s1()\n        end subroutine\n      end interface\n      procedure(g) :: cb\n    end subroutine\n  end interface\nend module\n",
        ),
        // Bug 3: collect_scope_proc_hints must drop shadowed host/parent ABSTRACT INTERFACEs before Pass A.
        (
            "host_generic_shadows_abs_iface_for_nested_iface",
            "module m_r48_b3a\n  implicit none\n  abstract interface\n    subroutine g(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\ncontains\n  subroutine host()\n    interface g\n      module procedure s1\n    end interface\n    interface\n      subroutine caller(cb)\n        procedure(g) :: cb\n      end subroutine\n    end interface\n  contains\n    subroutine s1(x)\n      integer, intent(in) :: x\n    end subroutine\n  end subroutine\nend module\n",
        ),
        (
            "block_generic_shadows_abs_iface_for_nested_iface",
            "program p\n  implicit none\n  abstract interface\n    subroutine g(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\n  block\n    interface g\n      subroutine s1(x)\n        integer, intent(in) :: x\n      end subroutine\n    end interface\n    interface\n      subroutine caller(cb)\n        procedure(g) :: cb\n      end subroutine\n    end interface\n  end block\nend program\n",
        ),
        (
            "submodule_generic_shadows_parent_abs_iface",
            "module m_r48_b3c\n  implicit none\n  abstract interface\n    subroutine g(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\nend module\nsubmodule (m_r48_b3c) sm_r48_b3c\n  interface g\n    subroutine s1(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\n  interface\n    subroutine caller(cb)\n      procedure(g) :: cb\n    end subroutine\n  end interface\nend submodule\n",
        ),
        // Bug 4: refreshed submodule snapshot hides parent constant shadowed by submodule CONTAINS proc.
        (
            "submodule_contains_shadows_parent_const_in_iface",
            "module m_r48_b4\n  implicit none\n  integer, parameter :: c = 5\nend module\nsubmodule (m_r48_b4) sm_r48_b4\n  interface\n    module subroutine foo()\n      integer, parameter :: k = c\n    end subroutine\n  end interface\ncontains\n  subroutine c()\n  end subroutine\nend submodule\n",
        ),
        // Bug 5: local generic INTERFACE shadows host/parent constants, var_types, and ptr_alloc.
        (
            "proc_generic_shadows_host_const",
            "module m_r48_b5a\n  implicit none\n  integer, parameter :: g1 = 42\ncontains\n  subroutine s()\n    interface g1\n      subroutine s1()\n      end subroutine\n    end interface\n    integer, parameter :: k1 = g1\n  end subroutine\nend module\n",
        ),
        (
            "proc_generic_shadows_host_var_kind",
            "module m_r48_b5b\n  implicit none\n  integer(8), pointer :: g2\ncontains\n  subroutine s()\n    interface g2\n      subroutine s2()\n      end subroutine\n    end interface\n    integer, parameter :: k2 = kind(g2)\n  end subroutine\nend module\n",
        ),
        (
            "proc_generic_shadows_host_ptr_null",
            "module m_r48_b5c\n  implicit none\n  integer(8), pointer :: g2\ncontains\n  subroutine s()\n    interface g2\n      subroutine s2()\n      end subroutine\n    end interface\n    integer, parameter :: k3 = kind(null(g2))\n  end subroutine\nend module\n",
        ),
        (
            "block_generic_shadows_host_ptr_null",
            "program p\n  implicit none\n  integer(8), pointer :: g2\n  block\n    interface g2\n      subroutine s2()\n      end subroutine\n    end interface\n    integer, parameter :: k3 = kind(null(g2))\n  end block\nend program\n",
        ),
        (
            "iface_body_generic_shadows_mod_const",
            "module m_r48_b5d\n  implicit none\n  integer, parameter :: g1 = 5\n  interface\n    subroutine ext()\n      interface g1\n        subroutine s1()\n        end subroutine\n      end interface\n      integer, parameter :: k = g1\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "submodule_generic_shadows_parent_const",
            "module m_r48_b5e\n  implicit none\n  integer, parameter :: g1 = 42\nend module\nsubmodule (m_r48_b5e) sm_r48_b5e\n  interface g1\n    subroutine s1()\n    end subroutine\n  end interface\n  integer, parameter :: k1 = g1\nend submodule\n",
        ),
        // Bug 6: self-referencing PARAMETER declarations in BLOCK, INTERFACE body, and SUBMODULE.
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
            "module m_r48_b6a\n  implicit none\n  integer, parameter :: k = 10\n  interface\n    subroutine ext(a)\n      integer, parameter :: k = k + 1\n      integer :: a(k)\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_self_ref_f77_param_ptr",
            "module m_r48_b6b\n  implicit none\n  integer(8), pointer :: kp\n  interface\n    subroutine ext(b)\n      parameter (kp = kind(null(kp)))\n      integer :: b(kp)\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "submodule_self_ref_param",
            "module m_r48_b6c\n  implicit none\n  integer, parameter :: k = 10\nend module\nsubmodule (m_r48_b6c) sm_r48_b6c\n  integer, parameter :: k = k + 1\nend submodule\n",
        ),
        (
            "submodule_self_ref_f77_param",
            "module m_r48_b6d\n  implicit none\n  integer, parameter :: k = 10\nend module\nsubmodule (m_r48_b6d) sm_r48_b6d\n  parameter (k = k + 1)\nend submodule\n",
        ),
        // Bug 7: statement functions block intrinsic folding in BLOCK and internal CONTAINS.
        (
            "stmt_fn_blocks_intr_in_block",
            "program p\n  abs(x) = x + 1.0\n  block\n    integer, parameter :: k = int(abs(-5.0))\n  end block\nend program\n",
        ),
        (
            "stmt_fn_blocks_intr_in_contains",
            "program p\n  abs(x) = x + 1.0\n  call sub()\ncontains\n  subroutine sub()\n    integer, parameter :: k2 = int(abs(-5.0))\n  end subroutine\nend program\n",
        ),
    ];
    for &(name, src) in invalid_cases {
        expect_err(src, name);
    }

    let exec_src = r#"
module r48_m
  implicit none
  type :: pbox_t
    integer, pointer :: ip => null()
  end type
  type :: arr3_t
    integer :: a(3)
  end type
  interface pbox_t
    module procedure make_pbox
  end interface
  interface self_g
    module procedure self_g
  end interface
  interface
    module subroutine foo(v)
      integer, intent(inout) :: v
      interface g
        procedure :: sub1
      end interface
    end subroutine
  end interface
contains
  subroutine sub1(x)
    integer, intent(inout) :: x
    x = x + 10
  end subroutine

  type(pbox_t) function make_pbox(tag)
    integer, intent(in) :: tag
    make_pbox%ip => null()
    if (tag < 0) make_pbox%ip => null()
  end function

  integer function self_g(x)
    integer, intent(in) :: x
    integer, parameter :: ks = kind(self_g)
    self_g = x + ks
  end function
end module

submodule (r48_m) r48_sm
contains
  module subroutine foo(v)
    integer, intent(inout) :: v
    call sub1(v)
  end subroutine
end submodule

program r48_all
  use r48_m
  implicit none
  character(len=5) :: s
  integer :: x, v, blk_k, con_k, i, j
  integer, pointer :: qp
  integer, parameter :: p3(3) = [10, 20, 30]
  integer, parameter :: a1(0) = [(len(s), i = 1, 0)]
  integer, parameter :: a2(0) = [(kind(x + i), i = 1, 0)]
  integer, parameter :: a3(0) = [((j, j = 1, i), i = 1, 0)]
  integer, parameter :: a4(0) = [(p3(i), i = 1, 0)]
  type(pbox_t), parameter :: a5(0) = [(pbox_t(null(qp)), i = 1, 0)]
  type(arr3_t), parameter :: a6(0) = [(arr3_t([1, 2, 3]), i = 1, 0)]
  integer, parameter :: s_ok = size([arr3_t([1, 2, 3]), arr3_t(7)])
  type(pbox_t) :: bx
  real :: sf_val

  if (size(a1) /= 0 .or. size(a2) /= 0 .or. size(a3) /= 0) stop 1
  if (size(a4) /= 0 .or. size(a5) /= 0 .or. size(a6) /= 0) stop 2
  if (s_ok /= 2) stop 3

  v = 5
  call foo(v)
  if (v /= 15) stop 4

  bx = pbox_t(1)
  if (associated(bx%ip)) stop 5
  if (self_g(3) /= 7) stop 6

  call check_stmt_fn_override(sf_val, blk_k, con_k)
  if (abs(sf_val + 4.0) > 1.0e-5 .or. blk_k /= 5 .or. con_k /= 5) stop 7

  stop 480
end program r48_all

subroutine check_stmt_fn_override(sf_out, blk_out, con_out)
  real, intent(out) :: sf_out
  integer, intent(out) :: blk_out, con_out
  abs(x) = x + 1.0
  sf_out = abs(-5.0)
  block
    intrinsic :: abs
    integer, parameter :: k = int(abs(-5.0))
    blk_out = k
  end block
  call inner_sub(con_out)
contains
  subroutine inner_sub(out_k)
    integer, intent(out) :: out_k
    intrinsic :: abs
    integer, parameter :: k2 = int(abs(-5.0))
    out_k = k2
  end subroutine
end subroutine check_stmt_fn_override
"#;
    assert_eq!(run_all(exec_src), 480);
}

#[test]
fn adversarial_round49_sema_and_modfile() {
    let expect_err = |src: &str, name: &str| {
        let res = compile_source_with_options(src, &CompileOptions::default());
        assert!(
            res.is_err(),
            "expected sema error for round 49 case `{name}`, got Ok"
        );
    };

    let invalid_cases: &[(&str, &str)] = &[
        // Bug 3: PARAMETER invoking same-named intrinsic in own init; self-ref ptr_alloc before char_len/dims.
        (
            "param_self_sin",
            "program p\n  implicit none\n  real(8), parameter :: sin = sin(0.0d0)\nend program\n",
        ),
        (
            "mod_param_self_sin",
            "module m_r49_sin\n  implicit none\n  real(8), parameter :: sin = sin(0.0d0)\nend module\n",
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
            "module m_r49_cptr\n  character*(kind(null(x))), pointer :: x\nend module\n",
        ),
        (
            "iface_char_len_self_null_ptr",
            "module m_r49_icptr\n  interface\n    subroutine s(x)\n      character*(kind(null(x))), pointer :: x\n    end subroutine\n  end interface\nend module\n",
        ),
        // Bug 5: ExprKind::Member must not leak ConstVal::Null (C_PTR) for ptr/alloc fields of PARAMETER structs.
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
        // Bug 6: invalid literal KindSpec, StringLit kind, and overflowing BOZ literal.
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
        // Bug 7: ArrayCtor type-spec CharLenSpec::Expr must be scalar integer (and constant under require_const).
        (
            "ac_typespec_non_int_charlen",
            "program p\n  implicit none\n  integer, parameter :: bad = size([character(len='abc') :: 'a', 'b'])\nend program\n",
        ),
        (
            "zero_trip_ac_typespec_runtime_charlen",
            "program p\n  implicit none\n  integer :: n\n  character(len=3), parameter :: bad(0) = [character(len=3) :: ([character(len=n) :: ], i = 1, 0)]\nend program\n",
        ),
        // Bug 8: SELECT CASE non-constant selectors and overlapping ranges.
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
        // Bug 9: ALLOCATE type-spec with SOURCE/MOLD and SOURCE/MOLD type & char-len compatibility.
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
        // Bug 10: EOSHIFT, ICHAR/IACHAR length, specific conversion intrinsics, CHAR/ACHAR kind.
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
        (
            "char_kind2_exec",
            "program p\n  implicit none\n  print *, char(65, kind=2)\nend program\n",
        ),
        (
            "achar_kind2_exec",
            "program p\n  implicit none\n  print *, achar(65, kind=2)\nend program\n",
        ),
        // Bug 11: FORALL / DO CONCURRENT read-only indices, zero step, non-integer declared index.
        (
            "forall_modify_index",
            "program p\n  implicit none\n  forall (integer :: i = 1:5)\n    i = 2\n  end forall\nend program\n",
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
            "forall_non_int_index",
            "program p\n  implicit none\n  real :: x\n  integer :: a(5)\n  forall (x = 1:5) a(1) = 1\nend program\n",
        ),
        (
            "ac_implied_do_non_int_index",
            "program p\n  implicit none\n  real :: x\n  integer :: a(5)\n  a = [(1, x = 1, 5)]\nend program\n",
        ),
        // Bug 12: INTERFACE body generic conflicts and OPERATOR/ASSIGNMENT validation.
        (
            "iface_body_generic_conflicts_dummy",
            "program p\n  implicit none\n  interface\n    subroutine h(f)\n      integer :: f\n      interface f\n        subroutine g()\n        end subroutine\n      end interface\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "iface_body_bad_assignment",
            "program p\n  implicit none\n  interface\n    subroutine h()\n      interface assignment(=)\n        subroutine bad_assign(x)\n          integer, intent(out) :: x\n        end subroutine\n      end interface\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "iface_body_bad_operator",
            "program p\n  implicit none\n  interface\n    subroutine h()\n      interface operator(.op.)\n        subroutine bad_op(x)\n          integer, intent(in) :: x\n        end subroutine\n      end interface\n    end subroutine\n  end interface\nend program\n",
        ),
        // Bug 13: Pointer initializer => NULL(MOLD) forbidden in procedures and BLOCK.
        (
            "proc_ptr_init_null_mold",
            "program p\n  implicit none\n  integer, pointer :: q\n  integer, pointer :: r => null(q)\nend program\n",
        ),
        (
            "block_ptr_init_null_mold",
            "program p\n  implicit none\n  block\n    integer, pointer :: q\n    integer, pointer :: r => null(q)\n  end block\nend program\n",
        ),
    ];
    for &(name, src) in invalid_cases {
        expect_err(src, name);
    }

    // Bug 2: huge fixed-length CHARACTER statement-function arg must compile in O(1) memory without OOM.
    let big_char_sf = "\
program p
  implicit none
  character(len=200000000) :: x
  integer :: f
  f(x) = len(x) + len(x) + len(x) + len(x) + len(x)
  print *, f('a')
end program
";
    assert!(
        compile_source_with_options(big_char_sf, &CompileOptions::default()).is_ok(),
        "large fixed-length CHARACTER statement function must compile without OOM"
    );

    let exec_src = r#"
module r49_m
  use iso_c_binding, only: c_ptr, c_null_ptr, c_associated
  implicit none
  type :: cbox_t
    integer, pointer :: ip => null()
    type(c_ptr) :: cp = c_null_ptr
  end type
  type :: cell_t
    integer :: v = 0
  end type
  integer(8), parameter :: m_k = kind(m_k)
  integer, parameter :: m_a(5) = size(m_a)
  character(len=5), parameter :: m_s = repeat('a', len(m_s))
  integer(8) :: m_x = kind(m_x)
  type(cbox_t), parameter :: m_cb = cbox_t()
  type(c_ptr), parameter :: m_cp = m_cb%cp
end module

program r49_all
  use iso_c_binding, only: c_associated
  use r49_m
  implicit none
  integer, parameter :: ck = 1, rk = 8
  integer(8), parameter :: k_self = kind(k_self)
  integer, parameter :: a_self(5) = size(a_self)
  character(len=5), parameter :: s_self = repeat('b', len(s_self))
  integer(8) :: x_self = kind(x_self)
  integer, parameter :: c2 = 2
  character(len=2) :: x2
  character(len=1) :: c_a
  character(len=3) :: c_b, str_k
  integer :: sf_len, sf_len2, imp_k, blk_k, hit, i
  integer :: arr(4)
  character(len=:), allocatable :: def_s
  character(len=3), allocatable :: fix_s
  character(len=2) :: ca(2)
  type(cell_t) :: cells(2), shifted(2)
  real(rk) :: r8v
  sf_len(x2) = len([character(len=5) :: x2])
  sf_len2(c_a, c_b) = len([c_a, c_b])

  ! Bug 1: statement-function expansion preserves explicit [character(len=5) :: x] length.
  if (sf_len('ab') /= 5) stop 1
  if (sf_len2('x', 'yzz') /= 3) stop 2

  ! Bug 3: self-referential inquiries across module, program (implicit & explicit), and BLOCK.
  if (m_k /= 8 .or. m_a(1) /= 5 .or. m_s /= 'aaaaa' .or. m_x /= 8) stop 3
  if (k_self /= 8 .or. a_self(5) /= 5 .or. s_self /= 'bbbbb' .or. x_self /= 8) stop 4
  call check_implicit_self_kind(imp_k)
  if (imp_k /= 8) stop 5
  blk_k = 0
  block
    integer(8), parameter :: bk = kind(bk)
    blk_k = int(bk)
  end block
  if (blk_k /= 8) stop 6

  ! Bug 4: host statement function blocks intrinsic folding in CONTAINS return-type ABI.
  call check_stmt_fn_contains_abi(hit)
  if (hit /= 4) stop 7

  ! Bug 5: non-pointer TYPE(C_PTR) component of PARAMETER struct still works.
  if (c_associated(m_cp)) stop 8

  ! Bug 6: valid literal kinds (including character kind=1).
  r8v = 1.5_rk
  str_k = ck_'xyz'
  if (abs(r8v - 1.5d0) > 1.0d-12 .or. str_k /= 1_'xyz') stop 9

  ! Bug 8: valid SELECT CASE with empty range, open ranges, and distinct blank-padded chars.
  hit = 0
  select case (2)
  case (5:1)
    hit = 1
  case (c2:4)
    hit = 2
  case (:0)
    hit = 3
  end select
  if (hit /= 2) stop 10
  hit = 0
  select case ('a  ')
  case ('ab')
    hit = 1
  case ('a')
    hit = 2
  end select
  if (hit /= 2) stop 11

  ! Bug 9: valid ALLOCATE SOURCE/MOLD for deferred and matching fixed-length CHARACTER.
  allocate(def_s, source='hello')
  allocate(fix_s, mold='xyz')
  if (len(def_s) /= 5 .or. def_s /= 'hello' .or. len(fix_s) /= 3) stop 12

  ! Bug 10: valid EOSHIFT, ICHAR/IACHAR, specific conversion intrinsics, CHAR(kind=1).
  cells = [cell_t(10), cell_t(20)]
  shifted = eoshift(cells, 1, boundary=cell_t(99))
  if (shifted(1)%v /= 20 .or. shifted(2)%v /= 99) stop 13
  ca = ['ab', 'cd']
  ca = eoshift(ca, 1, boundary='ef')
  if (ca(1) /= 'cd' .or. ca(2) /= 'ef') stop 14
  if (ichar('A') /= 65 .or. iachar('A') /= 65 .or. char(65, kind=1) /= 'A') stop 15
  if (ifix(3.9) /= 3 .or. abs(float(4) - 4.0) > 1.0e-6 .or. abs(dfloat(5) - 5.0d0) > 1.0d-12) stop 16

  ! Bug 11: valid FORALL and DO CONCURRENT reading read-only construct index.
  arr = 0
  forall (integer :: j = 1:4)
    arr(j) = j * 2
  end forall
  do concurrent (integer :: k = 1:4:1)
    arr(k) = arr(k) + k
  end do
  if (any(arr /= [3, 6, 9, 12])) stop 17

  stop 490
end program r49_all

subroutine check_implicit_self_kind(out_k)
  integer, intent(out) :: out_k
  integer(8), parameter :: k = kind(k)
  out_k = int(k)
end subroutine check_implicit_self_kind

subroutine check_stmt_fn_contains_abi(out_len)
  integer, intent(out) :: out_len
  abs(x) = x + 1.0
  out_len = len(make_str())
contains
  character(len=int(abs(3.0))) function make_str()
    make_str = 'abcd'
  end function
end subroutine check_stmt_fn_contains_abi
"#;
    assert_eq!(run_all(exec_src), 490);
}

#[test]
fn adversarial_round50_sema_and_modfile() {
    let expect_err = |src: &str, label: &str| {
        let file = parse(src, SourceForm::Free).unwrap_or_else(|e| panic!("parse {label}: {e:?}"));
        let errs = analyze_units(
            &[SourceUnit {
                file_name: format!("r50_{label}.f90"),
                external_only: false,
                file,
            }],
            SemaOptions::default(),
        )
        .expect_err(&format!("{label}: expected sema error"));
        assert!(
            errs.iter().any(|d| d.phase == Phase::Sema),
            "{label}: expected Phase::Sema, got {errs:?}"
        );
    };

    let invalid_cases: &[(&str, &str)] = &[
        // Bug 2: self-referential function headers, standalone DIMENSION/COMMON, and TypeSpec kind=.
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
        // Bug 3: initialized scalar module variable cannot fold same-named intrinsic in own init.
        (
            "mod_var_self_intrinsic_init",
            "module m\n  implicit none\n  real(8) :: sin = sin(0.0d0)\nend module\n",
        ),
        // Bug 4: invalid CHARACTER kinds in TypeSpec and CHAR/ACHAR (kind <= 0).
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
        // Bug 5: compound constant zero steps/strides across DO, DO CONCURRENT, FORALL, AC, IO, sections.
        (
            "do_compound_zero_step",
            "program p\n  implicit none\n  integer :: i\n  do i = 1, 5, 1 - 1\n  end do\nend program\n",
        ),
        (
            "dc_compound_zero_step",
            "program p\n  implicit none\n  do concurrent (integer :: j = 1:5:1-1)\n  end do\nend program\n",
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
            "section_compound_zero_stride",
            "program p\n  implicit none\n  integer :: a(5)\n  print *, a(1:5:1-1)\nend program\n",
        ),
        // Bug 6: non-integer FORALL / array-constructor implied-DO indices (const & implicit).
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
        // Bug 7: active DO and untyped DO CONCURRENT variable protection.
        (
            "do_assign_active_var",
            "program p\n  implicit none\n  integer :: i\n  do i = 1, 5\n    i = 2\n  end do\nend program\n",
        ),
        (
            "dc_untyped_assign_active_var",
            "program p\n  implicit none\n  integer :: i\n  do concurrent (i = 1:5)\n    i = 2\n  end do\nend program\n",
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
            "io_read_implied_var",
            "program p\n  implicit none\n  integer :: i\n  character(len=16) :: buf = '1 2 3'\n  read(buf, *) (i, i = 1, 3)\nend program\n",
        ),
        // Bug 8: INTERFACE body generic conflict checks (fn name, result name, USE abstract, proc ptr).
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
            "module m_abs50\n  abstract interface\n    subroutine af()\n    end subroutine\n  end interface\nend module\nprogram p\n  implicit none\n  interface\n    subroutine h3()\n      use m_abs50, only: af\n      interface af\n        subroutine g()\n        end subroutine\n      end interface\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "iface_generic_conflicts_proc_ptr",
            "program p\n  implicit none\n  interface\n    subroutine h4()\n      procedure(), pointer :: fp\n      interface fp\n        subroutine g()\n        end subroutine\n      end interface\n    end subroutine\n  end interface\nend program\n",
        ),
        // Bug 11: MVBITS requires matching INTEGER kinds for FROM and TO.
        (
            "mvbits_kind_mismatch",
            "program p\n  implicit none\n  integer(4) :: src = 15_4\n  integer(8) :: dst = 0_8\n  call mvbits(src, 0, 4, dst, 0)\nend program\n",
        ),
        // Bug 12: DIM/IDIM/DDIM keyword names are X, Y (not A, B).
        (
            "dim_wrong_keywords",
            "subroutine s(u, v)\n  real, intent(in) :: u, v\n  integer, parameter :: bad = kind(dim(a=u, b=v))\nend subroutine\n",
        ),
    ];
    for &(name, src) in invalid_cases {
        expect_err(src, name);
    }

    // Bug 5 diagnostic quality: ill-typed DO step must not emit a spurious zero-step error.
    let bad_step = parse(
        "program p\n  implicit none\n  integer :: i\n  do i = 1, 5, 'x'\n  end do\nend program\n",
        SourceForm::Free,
    )
    .expect("parse bad_step");
    let bad_step_errs = analyze_units(
        &[SourceUnit {
            file_name: String::from("r50_bad_step.f90"),
            external_only: false,
            file: bad_step,
        }],
        SemaOptions::default(),
    )
    .expect_err("ill-typed DO step must fail");
    assert!(
        !bad_step_errs
            .iter()
            .any(|e| e.message.contains("cannot be zero")),
        "ill-typed DO step must not trigger bogus zero-step diagnostic: {bad_step_errs:?}"
    );

    // Bug 9: default-integer intrinsics honor default_int_kind = 8 at both compile time and runtime.
    let i8_src = r#"
program r50_i8
  implicit none
  character(len=1) :: c = 'A'
  integer :: a(3) = [10, 30, 20]
  logical :: m(3) = [.true., .false., .true.]
  real :: x = 4.0
  integer :: acc
  integer, parameter :: k_sym = kind(ichar(c))
  integer, parameter :: k_lit = kind(ichar('A'))
  integer, parameter :: k_len = kind(len(c))
  integer, parameter :: k_lt = kind(len_trim('ab '))
  integer, parameter :: k_sz = kind(size(a))
  integer, parameter :: k_kd = kind(kind(x))
  integer, parameter :: k_si = kind(selected_int_kind(4))
  integer, parameter :: k_sr = kind(selected_real_kind(6))
  integer, parameter :: k_dg = kind(digits(x))
  if (k_sym /= 8 .or. k_lit /= 8 .or. k_len /= 8 .or. k_lt /= 8) stop 1
  if (k_sz /= 8 .or. k_kd /= 8 .or. k_si /= 8 .or. k_sr /= 8 .or. k_dg /= 8) stop 2
  acc = 0
  call add_int(size(a), acc)
  call add_int(len(c), acc)
  call add_int(ichar(c), acc)
  call add_int(count(m), acc)
  call add_int(maxloc(a, 1), acc)
  call add_int(index(c, 'A'), acc)
  call add_int(exponent(x), acc)
  call add_int(leadz(1_8), acc)
  call add_int(command_argument_count(), acc)
  if (acc < 3 + 1 + 65 + 2 + 2 + 1 + 3 + 63) stop 3
  stop 501
contains
  subroutine add_int(n, s)
    integer, intent(in) :: n
    integer, intent(inout) :: s
    s = s + n
  end subroutine add_int
end program r50_i8
"#;
    let i8_opts = CompileOptions {
        default_int_kind: 8,
        ..CompileOptions::default()
    };
    assert_eq!(run_all_opts(i8_src, &i8_opts), 501);

    // Positive checks for Bugs 1, 4, 7 (BLOCK shadowing), 12 (DIM x=, y=), and Simplifications 1-3.
    let exec_src = r#"
subroutine check_dim_kw(u, v, kout)
  real, intent(in) :: u, v
  integer, intent(out) :: kout
  integer, parameter :: k_dim = kind(dim(x=u, y=v))
  kout = k_dim
end subroutine check_dim_kw

program r50_all
  implicit none
  character(len=0), parameter :: empty_rep = repeat('', huge(1_8))
  character(len=0), parameter :: zero_rep = repeat('abc', 0)
  character(len=3, kind=1) :: ck1
  integer :: i, s, dk, sc
  if (len(empty_rep) /= 0 .or. len(zero_rep) /= 0) stop 1
  ck1 = char(65, kind=1) // 'bc'
  if (ck1 /= 'Abc') stop 2
  call check_dim_kw(3.0, 1.0, dk)
  if (dk /= 4) stop 3
  ! Active DO variable may still be shadowed inside BLOCK.
  s = 0
  do i = 1, 4
    block
      integer :: i
      i = 10
      s = s + i
    end block
    s = s + i
  end do
  if (s /= 50) stop 4
  ! SELECT CASE using shared record_case_range + fortran_str_cmp.
  sc = 0
  select case ('b ')
  case ('z':'a')
    sc = -1
  case ('a')
    sc = 1
  case ('b':'c')
    sc = 2
  end select
  if (sc /= 2) stop 5
  stop 500
end program r50_all
"#;
    assert_eq!(run_all(exec_src), 500);
}
