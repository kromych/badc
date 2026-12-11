//! Adversarial regression tests (Rounds 21-26) for the Fortran 90/77 frontend.

use super::*;
use alloc::string::String;
use alloc::vec::Vec;

#[test]
fn adversarial_round21_sema_modfile_and_irgen() {
    // 1. Negative Phase::Sema checks for Round 21 diagnostics.
    let bad_cases = [
        (
            "r21_sub_scalar_param.f90",
            "program p\n  integer, parameter :: x = 5\n  print *, x(1)\nend program p\n",
        ),
        (
            "r21_sub_scalar_field.f90",
            "program p\n  type :: t\n    integer :: x\n  end type t\n  type(t) :: o\n  o%x = 1\n  print *, o%x(1)\nend program p\n",
        ),
        (
            "r21_sub_too_many.f90",
            "program p\n  integer :: a(4) = [1, 2, 3, 4]\n  print *, a(1, 2, 3)\nend program p\n",
        ),
        (
            "r21_sub_too_few.f90",
            "program p\n  integer :: m(2, 2)\n  m = 1\n  print *, m(1)\nend program p\n",
        ),
        (
            "r21_vec_sub_rank2.f90",
            "program p\n  integer :: a(4) = [1, 2, 3, 4], idx(2, 2)\n  idx = 1\n  print *, a(idx)\nend program p\n",
        ),
        (
            "r21_char_substr_stride.f90",
            "program p\n  character(len=6) :: s = 'abcdef'\n  print *, s(1:5:2)\nend program p\n",
        ),
        (
            "r21_assign_rank_mismatch.f90",
            "program p\n  integer :: a(2, 2), b(4)\n  b = [1, 2, 3, 4]\n  a = b\nend program p\n",
        ),
        (
            "r21_assign_scalar_arr.f90",
            "program p\n  integer :: x, b(4)\n  b = [1, 2, 3, 4]\n  x = b\nend program p\n",
        ),
        (
            "r21_binop_rank_mismatch.f90",
            "program p\n  integer :: a(2, 2), b(4)\n  a = 1; b = 2\n  print *, a + b\nend program p\n",
        ),
        (
            "r21_elem_rank_mismatch.f90",
            "program p\n  integer :: a(2, 2), b(4)\n  a = 1; b = 2\n  print *, max(a, b)\nend program p\n",
        ),
        (
            "r21_read_param_arr.f90",
            "program p\n  integer, parameter :: a(2) = [1, 2]\n  read *, a(1)\nend program p\n",
        ),
        (
            "r21_read_lit.f90",
            "program p\n  read *, 42\nend program p\n",
        ),
        (
            "r21_iostat_param_arr.f90",
            "program p\n  integer, parameter :: a(2) = [1, 2]\n  open(10, file='/tmp/x', iostat=a(1))\nend program p\n",
        ),
        (
            "r21_write_param_str.f90",
            "program p\n  character(len=8), parameter :: s = '12345678'\n  write(s, *) 42\nend program p\n",
        ),
        (
            "r21_write_lit_str.f90",
            "program p\n  write('12345678', *) 42\nend program p\n",
        ),
        (
            "r21_proc_dup_param_var.f90",
            "program p\n  integer, parameter :: x = 10\n  integer :: x = 5\n  print *, x\nend program p\n",
        ),
        (
            "r21_proc_f77_param_init.f90",
            "program p\n  integer :: x = 5\n  parameter (x = 10)\n  print *, x\nend program p\n",
        ),
        (
            "r21_proc_dup_f77_param.f90",
            "program p\n  parameter (x = 1)\n  parameter (x = 2)\n  print *, x\nend program p\n",
        ),
        (
            "r21_proc_type_var_collide.f90",
            "program p\n  type :: t\n    integer :: a\n  end type t\n  integer :: t\n  t = 1\nend program p\n",
        ),
        (
            "r21_block_dup_param_var.f90",
            "program p\n  block\n    integer, parameter :: x = 10\n    integer :: x = 5\n    print *, x\n  end block\nend program p\n",
        ),
        (
            "r21_block_f77_param_init.f90",
            "program p\n  block\n    integer :: x = 5\n    parameter (x = 10)\n    print *, x\n  end block\nend program p\n",
        ),
        (
            "r21_block_type_var_collide.f90",
            "program p\n  block\n    type :: t\n      integer :: a\n    end type t\n    integer :: t\n    t = 1\n  end block\nend program p\n",
        ),
    ];
    for (fname, code) in bad_cases {
        let f = parse(code, SourceForm::Free).unwrap_or_else(|e| panic!("parse {fname}: {e:?}"));
        let err = analyze_units(
            &[SourceUnit {
                file_name: String::from(fname),
                external_only: false,
                file: f,
            }],
            SemaOptions::default(),
        )
        .expect_err(&alloc::format!("{fname} must fail sema"));
        assert!(
            err.iter().any(|d| d.phase == Phase::Sema),
            "{fname} expected Phase::Sema, got {err:?}"
        );
    }

    // 2. Imported non-numeric PARAMETER assignment reports a single error (no spurious type mismatch).
    let imp_p_src = "module m_r21_ps\n  character(len=5), parameter :: s = 'hello'\nend module m_r21_ps\nprogram p\n  use m_r21_ps\n  s = 'world'\nend program p\n";
    let imp_pf = parse(imp_p_src, SourceForm::Free).expect("parse imp_p_src");
    let imp_err = analyze_units(
        &[SourceUnit {
            file_name: String::from("r21_imp_ps.f90"),
            external_only: false,
            file: imp_pf,
        }],
        SemaOptions::default(),
    )
    .expect_err("assigning imported PARAMETER must fail sema");
    assert_eq!(imp_err.len(), 1, "expected 1 error, got {imp_err:?}");

    // 3. Deep 5,000-type .mod chain succeeds without stack overflow or quadratic blowup.
    let mut chain_mod = String::from("!BADC_F90_MOD v1\nMODULE m_r21_chain\n");
    let chain_n = 5_000usize;
    for i in 0..chain_n {
        use core::fmt::Write;
        let _ = writeln!(chain_mod, "TYPE {i} t{i} 0 0 m_r21_chain t{i}");
        if i + 1 < chain_n {
            let _ = writeln!(chain_mod, "FIELD f 0 0 T{}", i + 1);
        } else {
            let _ = writeln!(chain_mod, "FIELD f 0 0 I4");
        }
        chain_mod.push_str("ENDTYPE\n");
    }
    let chain_iface = crate::fortran::modfile::deserialize_mod(&chain_mod)
        .expect("5000-deep valid .mod chain must deserialize");
    let use_chain = parse(
        "program p\n  use m_r21_chain\n  type(t0) :: x\n  print *, storage_size(x)\nend program p\n",
        SourceForm::Free,
    )
    .unwrap();
    let mut copts = SemaOptions::default();
    copts.external_modules.push(chain_iface);
    analyze_units(
        &[SourceUnit {
            file_name: String::from("r21_chain.f90"),
            external_only: false,
            file: use_chain,
        }],
        copts,
    )
    .expect("importing 5000-deep .mod chain must succeed without stack overflow");

    // 4. Conflicting duplicate DerivedId in .mod rejected by deserialize_mod;
    //    duplicate (origin_mod, origin_name) and oversized/mismatched FIELD default_init rejected by import.
    let dup_id_mod = "!BADC_F90_MOD v1\nMODULE evil\nTYPE 0 a 0 0 evil a\nFIELD x 0 0 T0\nENDTYPE\nTYPE 0 b 0 0 evil b\nFIELD y 0 0 I4\nENDTYPE\n";
    assert!(
        crate::fortran::modfile::deserialize_mod(dup_id_mod).is_none(),
        "conflicting duplicate DerivedId must be rejected"
    );

    let dup_orig_mod = "!BADC_F90_MOD v1\nMODULE evil_o\nTYPE 0 k1 0 0 evil_o a\nFIELD x 0 0 I4\nENDTYPE\nTYPE 1 k2 0 0 evil_o a\nFIELD y 0 0 R8\nENDTYPE\n";
    let dup_orig_iface =
        crate::fortran::modfile::deserialize_mod(dup_orig_mod).expect("parse dup_orig_mod");
    let use_do = parse("program p\n  use evil_o\nend program p\n", SourceForm::Free).unwrap();
    let mut dopts = SemaOptions::default();
    dopts.external_modules.push(dup_orig_iface);
    assert!(
        analyze_units(
            &[SourceUnit {
                file_name: String::from("r21_dup_orig.f90"),
                external_only: false,
                file: use_do,
            }],
            dopts,
        )
        .is_err(),
        "duplicate (origin_mod, origin_name) in .mod must fail sema"
    );

    let mut oom_mod = String::from(
        "!BADC_F90_MOD v1\nMODULE evil_def\nTYPE 0 big 0 0 evil_def big\nFIELD x 0 0 I4@E1:60000000\nENDTYPE\nTYPE 1 outer 0 0 evil_def outer\nFIELD y 0 0 T0@E1:1000 | A T0 1:1000 1000",
    );
    for _ in 0..1000 {
        oom_mod.push_str(" U 0 1 I 4 0");
    }
    oom_mod.push_str("\nENDTYPE\n");
    let oom_iface = crate::fortran::modfile::deserialize_mod(&oom_mod).expect("parse oom_mod");
    let use_oom = parse(
        "program p\n  use evil_def\n  type(outer) :: o\n  o = outer()\nend program p\n",
        SourceForm::Free,
    )
    .unwrap();
    let mut oopts = SemaOptions::default();
    oopts.external_modules.push(oom_iface);
    assert!(
        analyze_units(
            &[SourceUnit {
                file_name: String::from("r21_oom_def.f90"),
                external_only: false,
                file: use_oom,
            }],
            oopts,
        )
        .is_err(),
        "oversized/mismatched FIELD default_init in .mod must fail sema"
    );

    // 5. Runtime execution across native -O --verify-ssa, JIT (-O0/-O), and --interp.
    let src = r#"
module m_r21_imp
  implicit none
  integer, parameter :: mod_a(2, 3) = reshape([1, 2, 3, 4, 5, 6], [2, 3])
end module m_r21_imp

subroutine r21_spec_uninf(m, idx, out_n)
  implicit none
  integer, intent(in) :: m(4, 5), idx(3)
  integer, intent(out) :: out_n
  integer :: b(size(m(:, idx + 1)))
  out_n = size(b)
end subroutine r21_spec_uninf

subroutine r21_assumed_size(a, out_s)
  implicit none
  integer, intent(in) :: a(5:*)
  integer, intent(out) :: out_s
  out_s = sum(a(6:8))
end subroutine r21_assumed_size

program r21_all
  use m_r21_imp
  implicit none
  abstract interface
    real(4) function r4_fn(x)
      real(4), intent(in) :: x
    end function r4_fn
  end interface
  integer, parameter :: n_imp = size(mod_a(:, 1))
  integer, parameter :: n_imp2 = size(mod_a(1, :))
  integer :: m45(4, 5), idx3(3), sa(5:2), sz(0), buf(6), out_n, out_s
  integer, allocatable :: a(:), b(:), mat(:,:), z(:)
  integer :: sh(2)
  real(4) :: base_r4, y1, y2
  procedure(r4_fn), pointer :: fp
  character(len=16) :: ibuf

  ! 1. USE-imported PARAMETER array section sizing.
  if (n_imp /= 2 .or. n_imp2 /= 3) stop 1

  ! 2. Uninferred vector-subscript expression `idx + 1` in spec-expr SIZE(m(:, idx + 1)).
  m45 = 1
  idx3 = [1, 2, 3]
  call r21_spec_uninf(m45, idx3, out_n)
  if (out_n /= 12) stop 2

  ! 3. Zero-sized arrays with non-1 bounds & negative stride (allocatable + static + vector sub)
  !    plus assumed-size `a(5:*)` still slicing as expected.
  allocate(a(5:2), b(-5:-10), mat(5:2, 3), z(0))
  if (size(a(lbound(a, 1):)) /= 0) stop 3
  if (size(b(:ubound(b, 1))) /= 0) stop 4
  if (size(z(::-1)) /= 0) stop 5
  sh = shape(mat(lbound(mat, 1):, [1, 2]))
  if (sh(1) /= 0 .or. sh(2) /= 2) stop 6
  if (size(sa(lbound(sa, 1):)) /= 0) stop 7
  if (size(sz(::-1)) /= 0) stop 8
  buf = [10, 20, 30, 40, 50, 60]
  call r21_assumed_size(buf, out_s)
  if (out_s /= 90) stop 9

  ! 4. Devirtualized & inlined static-link thunk returning REAL(4) under -O.
  base_r4 = 1.5_4
  y1 = apply_r4(inner_r4, 2.0_4)
  fp => inner_r4
  y2 = fp(4.0_4)
  if (abs(y1 - 3.5_4) > 1.0e-5_4) stop 10
  if (abs(y2 - 5.5_4) > 1.0e-5_4) stop 11

  ! 5. READ from constant/PARAMETER internal file still works (only WRITE is forbidden).
  ibuf = '42'
  read ('77', *) out_n
  if (out_n /= 77) stop 12

  stop 211
contains
  real(4) function inner_r4(x)
    real(4), intent(in) :: x
    write(ibuf, '(F6.2)') x
    inner_r4 = x + base_r4
  end function inner_r4

  real(4) function apply_r4(f, v)
    real(4), external :: f
    real(4), intent(in) :: v
    apply_r4 = f(v)
  end function apply_r4
end program r21_all
"#;
    assert_eq!(run_all(src), 211);
}

#[test]
fn adversarial_round22_sema_modfile_and_irgen() {
    use crate::fortran::diag::Phase;
    use crate::fortran::modfile::{deserialize_mod, serialize_mod};
    use crate::fortran::parser::parse;
    use crate::fortran::sema::{SemaOptions, SourceUnit, analyze_units};

    let assert_sema_err = |name: &str, src: &str| {
        let pf = parse(src, SourceForm::Free)
            .unwrap_or_else(|e| panic!("{name} failed to parse: {e:?}"));
        let res = analyze_units(
            &[SourceUnit {
                file_name: String::from(name),
                external_only: false,
                file: pf,
            }],
            SemaOptions::default(),
        );
        assert!(
            res.is_err(),
            "{name} should fail semantic analysis, but succeeded"
        );
        let errs = res.unwrap_err();
        assert!(
            errs.iter().any(|e| e.phase == Phase::Sema),
            "{name} expected Phase::Sema error, got: {errs:?}"
        );
    };

    // P2-4: strided CHARACTER substring on array-of-struct component.
    assert_sema_err(
        "r22_strided_comp_substr.f90",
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
    );

    // P2-6: StructCtor keyword, duplicate, arity, base type, and rank validation.
    for (tag, expr) in [
        ("r22_sctor_kw.f90", "t(nope=1)"),
        ("r22_sctor_dup.f90", "t(x=1, x=2)"),
        ("r22_sctor_arity.f90", "t(1, a, 99)"),
        ("r22_sctor_type.f90", "t('abc', a)"),
        ("r22_sctor_rank.f90", "t(1, [1, 2, 3, 4])"),
    ] {
        let src = format!(
            "program p\n  implicit none\n  type :: t\n    integer :: x\n    integer :: a(2, 2)\n  end type\n  integer :: a(2, 2) = 1\n  type(t) :: v\n  v = {expr}\nend program\n"
        );
        assert_sema_err(tag, &src);
    }

    // P2-7: assignment to PARAMETER array at start of body must not become a statement function.
    assert_sema_err(
        "r22_param_stmtfunc.f90",
        r#"
program p
  implicit none
  integer, parameter :: a(3) = [10, 20, 30]
  integer :: i = 1
  a(i) = 99
  print *, a(1)
end program
"#,
    );

    // P2-8: non-modifiable rvalues as assignment, READ, or internal WRITE targets.
    for (tag, stmt) in [
        ("r22_write_concat.f90", "write('a' // 'b', *) x"),
        ("r22_read_expr.f90", "read(*, *) x + 1"),
        ("r22_paren_lhs.f90", "(x) = 2"),
        ("r22_fn_lhs.f90", "mk(1) = 2"),
    ] {
        let src = format!(
            "program p\n  implicit none\n  integer :: x = 1\n  {stmt}\ncontains\n  integer function mk(k)\n    integer, intent(in) :: k\n    mk = k\n  end function\nend program\n"
        );
        assert_sema_err(tag, &src);
    }

    // P2-9: PointerAssign attribute, rank, and base type validation.
    for (tag, stmt) in [
        ("r22_ptr_nonptr.f90", "x => a(1)"),
        ("r22_ptr_rank.f90", "q2 => a"),
        ("r22_ptr_type.f90", "rp => a(1)"),
    ] {
        let src = format!(
            "program p\n  implicit none\n  integer :: x\n  integer, target :: a(4)\n  integer, pointer :: q2(:,:)\n  real, pointer :: rp\n  {stmt}\nend program\n"
        );
        assert_sema_err(tag, &src);
    }

    // P2-10: Allocate / Deallocate / Nullify attribute, bounds rank, and SOURCE/MOLD validation.
    for (tag, stmt) in [
        ("r22_alloc_non.f90", "allocate(x)"),
        ("r22_dealloc_non.f90", "deallocate(x)"),
        ("r22_nullify_non.f90", "nullify(x)"),
        ("r22_alloc_bounds.f90", "allocate(a2(4))"),
        ("r22_alloc_nobounds.f90", "allocate(a2)"),
        ("r22_alloc_src_rank.f90", "allocate(a2, source=b1)"),
        ("r22_alloc_src_type.f90", "allocate(a1(2), source='hi')"),
    ] {
        let src = format!(
            "program p\n  implicit none\n  integer :: x, b1(4) = 1\n  integer, allocatable :: a1(:), a2(:,:)\n  {stmt}\nend program\n"
        );
        assert_sema_err(tag, &src);
    }

    // P2-11: elemental rank conformability & assumed-shape descriptor rank checks.
    for (tag, stmt) in [
        ("r22_elem_rank.f90", "c2 = add2(a2, b1)"),
        ("r22_desc_rank.f90", "call takes_2d(b1)"),
        ("r22_defassign_rank.f90", "s = b1"),
    ] {
        let src = format!(
            r#"
module r22_m11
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
  use r22_m11
  implicit none
  integer :: a2(2, 2) = 1, b1(4) = 2, c2(2, 2)
  type(box) :: s
  {stmt}
end program
"#
        );
        assert_sema_err(tag, &src);
    }

    // P2-12: PACK / UNPACK rank validation.
    for (tag, stmt) in [
        ("r22_unpack_field.f90", "out2 = unpack(v, m2, f1)"),
        ("r22_unpack_smask.f90", "out2 = unpack(v, .true., 0)"),
        ("r22_pack_scalar.f90", "v = pack(1, .true.)"),
        ("r22_pack_mrank.f90", "v = pack(out2, m1)"),
    ] {
        let src = format!(
            "program p\n  implicit none\n  integer :: v(4) = [1,2,3,4], f1(4) = 0, out2(2,2) = 0\n  logical :: m2(2,2) = .true., m1(4) = .true.\n  {stmt}\nend program\n"
        );
        assert_sema_err(tag, &src);
    }

    // P2-13: array, POINTER, or ALLOCATABLE component of an array of derived types.
    for (tag, stmt) in [
        ("r22_arr_ptr_comp.f90", "b%p = 42"),
        ("r22_arr_arr_comp.f90", "print *, b%v"),
    ] {
        let src = format!(
            "program p\n  implicit none\n  type :: box\n    integer, pointer :: p => null()\n    integer :: v(3)\n  end type\n  type(box) :: b(2)\n  {stmt}\nend program\n"
        );
        assert_sema_err(tag, &src);
    }

    // P2-14: oversized CharLen::Const rejected.
    assert_sema_err(
        "r22_huge_ac_char.f90",
        "program p\n  print *, [character(len=2000000000) :: 'a']\nend program\n",
    );
    assert_sema_err(
        "r22_huge_ent_char.f90",
        "program p\n  character :: s*300000000\n  print *, len(s)\nend program\n",
    );

    // P2-15: derived component CharLen, non-const bounds, invalid default, DataVals.
    for (tag, comp) in [
        ("r22_comp_defchar.f90", "character(len=:) :: s"),
        ("r22_comp_dynarr.f90", "integer :: a(n)"),
        ("r22_comp_baddef.f90", "integer :: x = 'not_int'"),
        ("r22_comp_dataval.f90", "integer :: x /1/"),
    ] {
        let src = format!(
            "program p\n  implicit none\n  integer :: n = 5\n  type :: bad\n    {comp}\n  end type\n  type(bad) :: b\nend program\n"
        );
        assert_sema_err(tag, &src);
    }

    // P2-17: non-integer/keyword/zero-stride subscripts and non-scalar substring bounds.
    for (tag, expr) in [
        ("r22_sub_real_vec.f90", "a([1.5, 2.5])"),
        ("r22_sub_zero_stride.f90", "a(1:5:0)"),
        ("r22_sub_kw.f90", "a(foo=3)"),
        ("r22_sub_char.f90", "a('x')"),
        ("r22_substr_arr.f90", "s([1, 2]:3)"),
    ] {
        let src = format!(
            "program p\n  implicit none\n  integer :: a(5) = [1,2,3,4,5]\n  character(len=5) :: s = 'hello'\n  print *, {expr}\nend program\n"
        );
        assert_sema_err(tag, &src);
    }

    // P2-18: PARAMETER dummy/result collision, invalid DO var/bounds, WHERE rank mismatch.
    assert_sema_err(
        "r22_param_dummy.f90",
        "subroutine s(x)\n  implicit none\n  integer, parameter :: x = 5\n  print *, x\nend subroutine\n",
    );
    assert_sema_err(
        "r22_param_result.f90",
        "function f() result(r)\n  implicit none\n  integer, parameter :: r = 5\nend function\n",
    );
    assert_sema_err(
        "r22_do_arr_var.f90",
        "program p\n  implicit none\n  integer :: a(3)\n  do a = 1, 5\n  end do\nend program\n",
    );
    assert_sema_err(
        "r22_do_arr_bound.f90",
        "program p\n  implicit none\n  integer :: i\n  do i = [1, 2], 5\n  end do\nend program\n",
    );
    assert_sema_err(
        "r22_where_rank.f90",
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
    );

    // P2-5: .mod round-trip of NaN default initializer re-exported under two aliases.
    let nan_mod_src = r#"
module r22_nan1
  implicit none
  type :: t
    real :: x = 0.0 / 0.0
  end type
end module
module r22_nan2
  use r22_nan1, only: t, t2 => t
end module
"#;
    let nan_pf = parse(nan_mod_src, SourceForm::Free).expect("parse r22_nan");
    let nan_out = analyze_units(
        &[SourceUnit {
            file_name: String::from("r22_nan.f90"),
            external_only: false,
            file: nan_pf,
        }],
        SemaOptions::default(),
    )
    .expect("NaN default re-export should compile");
    let m2_iface = nan_out
        .1
        .iter()
        .find(|m| m.name == "r22_nan2")
        .expect("r22_nan2 interface");
    let ser = serialize_mod(m2_iface);
    assert!(
        deserialize_mod(&ser).is_some(),
        "NaN default duplicate DerivedId should round-trip"
    );

    // P2-15: .mod validation rejects invalid FIELD types and nested/mismatched "A" constants.
    for bad_mod in [
        "!BADC_F90_MOD v1\nMODULE bm1\nTYPE 0 t 0 0 bm1 t\nFIELD f 0 0 V\nENDTYPE\n",
        "!BADC_F90_MOD v1\nMODULE bm2\nTYPE 0 t 0 0 bm2 t\nFIELD f 0 0 P\nENDTYPE\n",
        "!BADC_F90_MOD v1\nMODULE bm3\nTYPE 0 t 0 0 bm3 t\nFIELD f 0 0 S:\nENDTYPE\n",
        "!BADC_F90_MOD v1\nMODULE bm4\nTYPE 0 t 0 0 bm4 t\nFIELD f 0 0 I4@A:\nENDTYPE\n",
        "!BADC_F90_MOD v1\nMODULE bm5\nCONST a A I4 1:1 1 A I4 1:2 2 I 4 1 I 4 2\n",
        "!BADC_F90_MOD v1\nMODULE bm6\nCONST a A I4 1:1 1 C 2 hi\n",
    ] {
        assert!(
            deserialize_mod(bad_mod).is_none(),
            "malformed .mod should be rejected:\n{bad_mod}"
        );
    }

    // P2-6: .mod imported default_init rank mismatch rejected at deserialization.
    let bad_def_mod = "!BADC_F90_MOD v1\nMODULE r22_baddef\nTYPE 0 t 0 0 r22_baddef t\nFIELD a 0 0 I4@E1:2,1:2 | A I4 1:4 4 I 4 1 I 4 2 I 4 3 I 4 4\nENDTYPE\n";
    assert!(
        deserialize_mod(bad_def_mod).is_none(),
        "rank-mismatched default_init should be rejected"
    );

    // Execution tests: P2-1, P2-2, P2-3, P2-14, P2-16, P3-1, P3-2, P3-3, P3-4.
    let mut deep_defs = String::new();
    deep_defs.push_str("  type :: a0\n    integer, allocatable :: v(:)\n  end type\n");
    deep_defs.push_str("  type :: d0\n    integer :: v\n  end type\n");
    for i in 1..=16 {
        deep_defs.push_str(&format!(
            "  type :: a{i}\n    type(a{}) :: f\n  end type\n",
            i - 1
        ));
        deep_defs.push_str(&format!(
            "  type :: d{i}\n    type(d{}) :: f\n  end type\n",
            i - 1
        ));
    }
    deep_defs.push_str("  type :: d17\n    integer :: y = 99\n    type(d16) :: a\n  end type\n");
    let mut data_targets = String::new();
    for i in 1..=200 {
        if i > 1 {
            data_targets.push_str(", ");
        }
        data_targets.push_str(&format!("da({i})"));
    }

    let exec_src = format!(
        r#"
module r22_mod
  implicit none
  type :: pt
    integer :: x
    integer :: pad
  end type
{deep_defs}
contains
  elemental subroutine inc_it(x)
    integer, intent(inout) :: x
    x = x + 10
  end subroutine

  elemental integer function elem_opt(x, opt)
    integer, intent(in) :: x
    integer, intent(in), optional :: opt
    if (present(opt)) then
      elem_opt = x + opt
    else
      elem_opt = x * 10
    end if
  end function

  integer function check_opt_arr(a)
    integer, intent(in), optional :: a(:)
    if (present(a)) then
      check_opt_arr = sum(a)
    else
      check_opt_arr = -7
    end if
  end function

  integer function check_opt_exp(a, n)
    integer, intent(in) :: n
    integer, intent(in), optional :: a(n)
    if (present(a)) then
      check_opt_exp = sum(a)
    else
      check_opt_exp = -9
    end if
  end function

  integer function check_opt_char(s)
    character(len=*), intent(in), optional :: s
    if (present(s)) then
      check_opt_char = len(s)
    else
      check_opt_char = -5
    end if
  end function

  subroutine test_infer_expr(a, i, j, out_n, out_k)
    integer, intent(in) :: a(10, 20), i, j
    integer, intent(out) :: out_n, out_k
    integer, parameter :: n = size(a(i + 1, :))
    integer, parameter :: k = kind(a(i + 1, j))
    out_n = n
    out_k = k
  end subroutine

  subroutine test_deep_zero(ok)
    logical, intent(out) :: ok
    type(a16) :: x
    type(d17) :: v
    ok = (.not. allocated(x%f%f%f%f%f%f%f%f%f%f%f%f%f%f%f%f%v)) .and. (v%y == 99)
    allocate(x%f%f%f%f%f%f%f%f%f%f%f%f%f%f%f%f%v(2))
    x%f%f%f%f%f%f%f%f%f%f%f%f%f%f%f%f%v = [3, 4]
    if (sum(x%f%f%f%f%f%f%f%f%f%f%f%f%f%f%f%f%v) /= 7) ok = .false.
  end subroutine
end module

program r22_all
  use r22_mod
  implicit none
  integer, parameter :: big(16384) = [(i, i = 1, 16384)]
  integer :: i, da(200)
  data {data_targets} /200 * 3/
  type(pt) :: pts(4)
  integer :: idx(2)
  logical :: mask2(2)
  integer, pointer :: p(:), q(:)
  integer, allocatable :: uarr(:), uscal
  integer, pointer :: parr(:), pscal
  character(len=:), allocatable :: ustr
  character(len=5) :: s5
  integer :: m1020(10, 20), on, ok_k, ev(2)
  logical :: deep_ok

  ! P2-1 & P2-2: 17-level zero-init and depth-0 default alongside 17-level field.
  call test_deep_zero(deep_ok)
  if (.not. deep_ok) stop 1

  ! P2-3: compound subscript in infer_expr_type PARAMETER inquiry.
  m1020 = 0
  call test_infer_expr(m1020, 2, 3, on, ok_k)
  if (on /= 20 .or. ok_k /= 4) stop 2

  ! P2-14: huge constant substring falls back to Dynamic without gigabyte stack slot.
  s5 = 'hello'
  if (.false.) print *, s5(1:1000000000)

  ! P2-16: large PARAMETER + many DATA targets without O(N*M) cloning.
  if (big(16384) /= 16384 .or. sum(da) /= 600) stop 3

  ! P3-1: elemental INTENT(INOUT) on strided vector-subscripted struct component (unmasked + WHERE).
  do i = 1, 4
    pts(i)%x = i
    pts(i)%pad = 100 + i
  end do
  idx = [2, 4]
  call inc_it(pts(idx)%x)
  if (pts(1)%x /= 1 .or. pts(2)%x /= 12 .or. pts(3)%x /= 3 .or. pts(4)%x /= 14) stop 4
  if (pts(1)%pad /= 101 .or. pts(2)%pad /= 102 .or. pts(3)%pad /= 103 .or. pts(4)%pad /= 104) stop 5
  mask2 = [.false., .true.]
  where (mask2)
    pts(idx)%x = elem_opt(pts(idx)%x)
  end where
  if (pts(2)%x /= 12 .or. pts(4)%x /= 140 .or. pts(4)%pad /= 104) stop 6

  ! P3-2: MVBITS on strided vector-subscripted struct component.
  do i = 1, 4
    pts(i)%x = 0
    pts(i)%pad = 200 + i
  end do
  call mvbits(15, 0, 4, pts(idx)%x, 0)
  if (pts(1)%x /= 0 .or. pts(2)%x /= 15 .or. pts(3)%x /= 0 .or. pts(4)%x /= 15) stop 7
  if (pts(1)%pad /= 201 .or. pts(2)%pad /= 202 .or. pts(3)%pad /= 203 .or. pts(4)%pad /= 204) stop 8

  ! P3-3: ALLOCATE(p, SOURCE=p) and ALLOCATE(p(1:5), q, MOLD=p) descriptor snapshot.
  allocate(p(1:3))
  p = [10, 20, 30]
  allocate(p, source=p)
  if (size(p) /= 3 .or. p(1) /= 10 .or. p(2) /= 20 .or. p(3) /= 30) stop 9
  allocate(p(1:5), q, mold=p)
  if (size(p) /= 5 .or. size(q) /= 3) stop 10
  deallocate(p, q)

  ! P3-4: unallocated ALLOCATABLE / disassociated POINTER passed to non-alloc/ptr OPTIONAL dummies.
  nullify(parr, pscal)
  if (check_opt_arr(uarr) /= -7 .or. check_opt_arr(parr) /= -7) stop 11
  if (check_opt_exp(uarr, 2) /= -9 .or. check_opt_exp(parr, 2) /= -9) stop 12
  if (check_opt_char(ustr) /= -5) stop 13
  ev = elem_opt([3, 4], uscal)
  if (ev(1) /= 30 .or. ev(2) /= 40) stop 14
  ev = elem_opt([3, 4], pscal)
  if (ev(1) /= 30 .or. ev(2) /= 40) stop 15
  ev = elem_opt([3, 4], uarr)
  if (ev(1) /= 30 .or. ev(2) /= 40) stop 16
  allocate(uarr(2), uscal, parr(2), pscal)
  uarr = [5, 6]
  uscal = 2
  parr = [7, 8]
  pscal = 3
  allocate(character(len=4) :: ustr)
  ustr = 'abcd'
  if (check_opt_arr(uarr) /= 11 .or. check_opt_arr(parr) /= 15) stop 17
  if (check_opt_exp(uarr, 2) /= 11 .or. check_opt_exp(parr, 2) /= 15) stop 18
  if (check_opt_char(ustr) /= 4) stop 19
  ev = elem_opt([3, 4], uscal)
  if (ev(1) /= 5 .or. ev(2) /= 6) stop 20
  ev = elem_opt([3, 4], parr)
  if (ev(1) /= 10 .or. ev(2) /= 12) stop 21
  deallocate(uarr, uscal, parr, pscal, ustr)

  stop 222
end program r22_all
"#
    );
    assert_eq!(run_all(&exec_src), 222);
}

#[test]
fn adversarial_round23_sema_modfile_and_irgen() {
    use crate::fortran::modfile::deserialize_mod;
    use crate::fortran::parser::parse;
    use crate::fortran::sema::{SemaOptions, SourceUnit, analyze_units};
    use crate::fortran::token::SourceForm;

    let mut bad_cases: Vec<(&str, String)> = vec![
        // P2-1.1: c_null_ptr and NULL(mold) must not bypass pointer/call checks.
        (
            "c_null_ptr to pointer assign",
            String::from(
                "program p\n  use iso_c_binding\n  integer, pointer :: ip(:)\n  ip => c_null_ptr\nend program\n",
            ),
        ),
        (
            "c_null_ptr to int pointer component",
            String::from(
                "program p\n  use iso_c_binding\n  type :: b\n    integer, pointer :: q\n  end type\n  type(b) :: v\n  v = b(q = c_null_ptr)\nend program\n",
            ),
        ),
        (
            "c_null_ptr to assumed-shape array dummy",
            String::from(
                "module m\ncontains\n  subroutine s(a)\n    integer, intent(in) :: a(:)\n  end subroutine\nend module\nprogram p\n  use m\n  use iso_c_binding\n  call s(c_null_ptr)\nend program\n",
            ),
        ),
        (
            "NULL(mold) rank mismatch in pointer assign",
            String::from(
                "program p\n  integer, pointer :: p1(:), p2(:, :)\n  p1 => null(p2)\nend program\n",
            ),
        ),
        (
            "NULL(mold) type mismatch in struct ctor",
            String::from(
                "program p\n  type :: b\n    integer, pointer :: q\n  end type\n  real, pointer :: rp\n  type(b) :: v\n  v = b(q = null(rp))\nend program\n",
            ),
        ),
        // P2-2.1: WHERE body statement rank and kind checks.
        (
            "WHERE body rank mismatch",
            String::from(
                "program p\n  logical :: m(2, 2) = .true.\n  integer :: a(4) = 0\n  where (m)\n    a = 1\n  end where\nend program\n",
            ),
        ),
        (
            "nested WHERE rank mismatch",
            String::from(
                "program p\n  logical :: m1(4) = .true., m2(2, 2) = .true.\n  integer :: a(2, 2) = 0\n  where (m1)\n    where (m2)\n      a = 1\n    end where\n  end where\nend program\n",
            ),
        ),
        (
            "scalar assignment inside WHERE",
            String::from(
                "program p\n  logical :: m(3) = .true.\n  integer :: s = 0\n  where (m)\n    s = 1\n  end where\nend program\n",
            ),
        ),
        (
            "PRINT inside WHERE",
            String::from(
                "program p\n  logical :: m(3) = .true.\n  where (m)\n    print *, 1\n  end where\nend program\n",
            ),
        ),
        // P2-2.2: intrinsic subroutines and array/inquiry intrinsics.
        (
            "MOVE_ALLOC non-allocatable",
            String::from("program p\n  integer :: a, b\n  call move_alloc(a, b)\nend program\n"),
        ),
        (
            "MOVE_ALLOC rank mismatch",
            String::from(
                "program p\n  integer, allocatable :: a(:), b(:, :)\n  call move_alloc(a, b)\nend program\n",
            ),
        ),
        (
            "MOVE_ALLOC type mismatch",
            String::from(
                "program p\n  integer, allocatable :: a(:)\n  real, allocatable :: b(:)\n  call move_alloc(a, b)\nend program\n",
            ),
        ),
        (
            "C_F_POINTER non-pointer fptr",
            String::from(
                "program p\n  use iso_c_binding\n  integer :: x\n  call c_f_pointer(c_null_ptr, x)\nend program\n",
            ),
        ),
        (
            "C_F_POINTER array missing shape",
            String::from(
                "program p\n  use iso_c_binding\n  integer, pointer :: fp(:)\n  call c_f_pointer(c_null_ptr, fp)\nend program\n",
            ),
        ),
        (
            "C_F_POINTER non-cptr first arg",
            String::from(
                "program p\n  use iso_c_binding\n  integer, pointer :: fp\n  call c_f_pointer(42, fp)\nend program\n",
            ),
        ),
        (
            "MVBITS rank mismatch",
            String::from(
                "program p\n  integer :: a(4), b(2, 2)\n  call mvbits(a, 0, 4, b, 0)\nend program\n",
            ),
        ),
        (
            "MVBITS non-lvalue TO",
            String::from("program p\n  call mvbits(1, 0, 1, 2, 0)\nend program\n"),
        ),
        (
            "DATE_AND_TIME literal output",
            String::from("program p\n  call date_and_time(date='12345678')\nend program\n"),
        ),
        (
            "GET_COMMAND_ARGUMENT literal output",
            String::from("program p\n  call get_command_argument(0, '12345678')\nend program\n"),
        ),
        (
            "SUM MASK rank mismatch",
            String::from(
                "program p\n  integer :: a(2, 2) = 1\n  logical :: m(4) = .true.\n  print *, sum(a, mask=m)\nend program\n",
            ),
        ),
        (
            "CSHIFT SHIFT rank mismatch",
            String::from(
                "program p\n  integer :: a(2, 2, 2) = 1, s(2) = 1\n  print *, cshift(a, s)\nend program\n",
            ),
        ),
        (
            "RESHAPE rank-2 SHAPE",
            String::from(
                "program p\n  integer :: a(4) = 1, s(2, 2) = 1\n  print *, reshape(a, s)\nend program\n",
            ),
        ),
        (
            "SPREAD exceeding rank 15",
            String::from(
                "program p\n  integer :: a(1,1,1,1,1,1,1,1,1,1,1,1,1,1,1)\n  print *, spread(a, 1, 1)\nend program\n",
            ),
        ),
        (
            "DOT_PRODUCT rank-2 args",
            String::from(
                "program p\n  integer :: a(2, 2) = 1, b(2, 2) = 1\n  print *, dot_product(a, b)\nend program\n",
            ),
        ),
        (
            "ALLOCATED non-allocatable",
            String::from("program p\n  integer :: x = 1\n  print *, allocated(x)\nend program\n"),
        ),
        (
            "ASSOCIATED non-pointer",
            String::from(
                "program p\n  integer :: a(1) = 1, b(1) = 1\n  print *, associated(a, b)\nend program\n",
            ),
        ),
        (
            "PRESENT non-optional",
            String::from("program p\n  integer :: x = 1\n  print *, present(x)\nend program\n"),
        ),
        // P2-2.3: slot modifiability and pointer targets.
        (
            "pointer assign to PARAMETER field",
            String::from(
                "program p\n  type :: box\n    integer, pointer :: q\n  end type\n  type(box), parameter :: b = box(null())\n  integer, target :: x = 7\n  b%q => x\nend program\n",
            ),
        ),
        (
            "ALLOCATE on PARAMETER field",
            String::from(
                "program p\n  type :: box\n    integer, pointer :: q\n  end type\n  type(box), parameter :: b = box(null())\n  allocate(b%q)\nend program\n",
            ),
        ),
        (
            "pointer assign to literal rvalue",
            String::from(
                "program p\n  integer, pointer :: ptr => null()\n  ptr => 42\nend program\n",
            ),
        ),
        (
            "pointer assign to parenthesized var",
            String::from(
                "program p\n  integer, target :: x = 1\n  integer, pointer :: ptr => null()\n  ptr => (x)\nend program\n",
            ),
        ),
        (
            "pointer assign to vector subscript",
            String::from(
                "program p\n  integer, target :: a(4) = [1, 2, 3, 4]\n  integer :: idx(2) = [3, 1]\n  integer, pointer :: ptr(:) => null()\n  ptr => a(idx)\nend program\n",
            ),
        ),
        (
            "struct ctor pointer field with rvalue",
            String::from(
                "program p\n  type :: box\n    integer, pointer :: q\n  end type\n  type(box) :: b\n  b = box(q = 42)\nend program\n",
            ),
        ),
        // P2-2.4: call marshaling, ALLOCATABLE/POINTER/VALUE dummies, ELEMENTAL, generics.
        (
            "missing required arg",
            String::from(
                "module m\ncontains\n  subroutine f(x, y)\n    integer, intent(in) :: x, y\n  end subroutine\nend module\nprogram p\n  use m\n  call f(1)\nend program\n",
            ),
        ),
        (
            "non-allocatable to ALLOCATABLE dummy",
            String::from(
                "module m\ncontains\n  subroutine take_a(a)\n    integer, allocatable, intent(inout) :: a\n  end subroutine\nend module\nprogram p\n  use m\n  integer :: v = 5\n  call take_a(v)\nend program\n",
            ),
        ),
        (
            "array to scalar VALUE dummy",
            String::from(
                "module m\ncontains\n  subroutine take_v(x)\n    integer, value :: x\n  end subroutine\nend module\nprogram p\n  use m\n  integer :: a(2) = [1, 2]\n  call take_v(a)\nend program\n",
            ),
        ),
        (
            "ELEMENTAL array dummy",
            String::from(
                "module m\ncontains\n  elemental subroutine bad_e(a)\n    integer, intent(inout) :: a(:)\n  end subroutine\nend module\n",
            ),
        ),
        (
            "ELEMENTAL sub scalar INTENT(OUT) with array INTENT(IN)",
            String::from(
                "module m\ncontains\n  elemental subroutine esub(x, y)\n    integer, intent(in) :: x\n    integer, intent(out) :: y\n    y = x\n  end subroutine\nend module\nprogram p\n  use m\n  integer :: a(3) = [1, 2, 3], s = 0\n  call esub(a, s)\nend program\n",
            ),
        ),
        (
            "unmatched generic subroutine call",
            String::from(
                "module m\n  interface gen\n    module procedure s_int\n  end interface\ncontains\n  subroutine s_int(x)\n    integer, intent(in) :: x\n  end subroutine\nend module\nprogram p\n  use m\n  call gen('abc')\nend program\n",
            ),
        ),
        // P2-2.5: non-NULL pointer init in module / derived component.
        (
            "module non-NULL pointer init",
            String::from(
                "module m\n  integer, target :: t = 42\n  integer, pointer :: p => t\nend module\n",
            ),
        ),
        (
            "module non-NULL proc pointer init",
            String::from(
                "module m\n  abstract interface\n    integer function fn(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  procedure(fn), pointer :: fp => inc\ncontains\n  integer function inc(x)\n    integer, intent(in) :: x\n    inc = x + 1\n  end function\nend module\n",
            ),
        ),
        (
            "derived component non-NULL pointer init",
            String::from(
                "module m\n  integer, target :: t = 1\n  type :: box\n    integer, pointer :: p => t\n  end type\nend module\n",
            ),
        ),
        // P2-3.1..3.4: const StructCtor, entity *len, EntityInit/DATA/EQUIVALENCE/COMMON, control/ALLOCATE/ArrayCtor.
        (
            "const StructCtor duplicate keyword",
            String::from(
                "program p\n  type :: t\n    integer :: a, b\n  end type\n  type(t), parameter :: v = t(a=1, a=2)\nend program\n",
            ),
        ),
        (
            "const StructCtor positional after keyword",
            String::from(
                "program p\n  type :: t\n    integer :: a, b\n  end type\n  type(t), parameter :: v = t(a=1, 2)\nend program\n",
            ),
        ),
        (
            "non-CHARACTER *len entity specifier",
            String::from("program p\n  integer :: x*8\n  print *, x\nend program\n"),
        ),
        (
            "incompatible scalar EntityInit",
            String::from("program p\n  integer :: x = 'hello'\nend program\n"),
        ),
        (
            "shape-mismatched array EntityInit",
            String::from("program p\n  integer :: a(2) = [1, 2, 3, 4]\nend program\n"),
        ),
        (
            "DATA on PARAMETER",
            String::from(
                "program p\n  integer, parameter :: k = 5\n  data k / 99 /\nend program\n",
            ),
        ),
        (
            "EQUIVALENCE on PARAMETER",
            String::from(
                "program p\n  integer, parameter :: k = 5\n  integer :: x\n  equivalence (k, x)\nend program\n",
            ),
        ),
        (
            "COMMON on PARAMETER",
            String::from(
                "program p\n  integer, parameter :: k = 5\n  common /blk/ k\nend program\n",
            ),
        ),
        (
            "COMMON on ALLOCATABLE",
            String::from(
                "program p\n  integer, allocatable :: a(:)\n  common /blk/ a\nend program\n",
            ),
        ),
        (
            "ALLOCATE on procedure pointer",
            String::from(
                "program p\n  abstract interface\n    subroutine s()\n    end subroutine\n  end interface\n  procedure(s), pointer :: fp => null()\n  allocate(fp)\nend program\n",
            ),
        ),
        (
            "ALLOCATE missing upper bound",
            String::from(
                "program p\n  integer, allocatable :: a(:)\n  allocate(a(:))\nend program\n",
            ),
        ),
        (
            "ALLOCATE incompatible MOLD",
            String::from(
                "program p\n  character(len=:), allocatable :: cs(:)\n  integer :: ia(3) = [1, 2, 3]\n  allocate(cs, mold=ia)\nend program\n",
            ),
        ),
        (
            "IF with array condition",
            String::from(
                "program p\n  integer :: a(2) = [1, 2], b(2) = [1, 2]\n  if (a == b) print *, 1\nend program\n",
            ),
        ),
        (
            "SELECT CASE with REAL",
            String::from(
                "program p\n  select case (1.5)\n  case default\n  end select\nend program\n",
            ),
        ),
        (
            "value assignment to procedure pointer",
            String::from(
                "program p\n  abstract interface\n    subroutine s()\n    end subroutine\n  end interface\n  procedure(s), pointer :: fp1 => null(), fp2 => null()\n  fp1 = fp2\nend program\n",
            ),
        ),
        (
            "mixed incompatible ArrayCtor",
            String::from("program p\n  print *, [1, 'hello']\nend program\n"),
        ),
    ];

    // P2-5.1: 30-level chained statement-function bomb must fail immediately without hang/OOM.
    let mut bomb = String::from("program p\n  implicit none\n  integer :: x, y\n");
    for i in 0..=30 {
        bomb.push_str(&format!("  integer :: f{i:02}\n"));
    }
    bomb.push_str("  f00(x) = x + 1\n");
    for i in 1..=30 {
        bomb.push_str(&format!(
            "  f{i:02}(x) = f{:02}(x) + f{:02}(x)\n",
            i - 1,
            i - 1
        ));
    }
    bomb.push_str("  y = f30(1)\n  print *, y\nend program\n");
    bad_cases.push(("chained statement-function bomb", bomb));

    for (label, code) in &bad_cases {
        let pf = parse(code, SourceForm::Free)
            .unwrap_or_else(|e| panic!("Round 23 case ({label}) should parse: {e:?}"));
        let res = analyze_units(
            &[SourceUnit {
                file_name: String::from("r23_bad.f90"),
                external_only: false,
                file: pf,
            }],
            SemaOptions::default(),
        );
        assert!(
            res.is_err(),
            "Round 23 invalid program ({label}) should fail sema"
        );
    }

    // P2-4.1: crafted .mod validation holes rejected at deserialization or import.
    for bad_mod in [
        "!BADC_F90_MOD v1\nMODULE bm1\nTYPE 0 t 0 0 bm1 t\nBOGUS 1 2 3\nENDTYPE\n",
        "!BADC_F90_MOD v1\nMODULE bm2\nPROC f f F I4 0 0 0 1 0\nBOGUS 1\nENDPROC\n",
        "!BADC_F90_MOD v1\nMODULE bm3\nTYPE 0 t 0 0 bm3 t\nFIELD a 0 0 I4\nENDTYPE\nTYPE 0 t 0 0 bm3 t\nFIELD b 0 0 I4\nENDTYPE\n",
        "!BADC_F90_MOD v1\nMODULE bm4\nVAR v v 0 0 V\n",
        "!BADC_F90_MOD v1\nMODULE bm5\nVAR v v 0 0 P\n",
        "!BADC_F90_MOD v1\nMODULE bm6\nVAR v v 0 0 S*\n",
        "!BADC_F90_MOD v1\nMODULE bm7\nTYPE 0 t 0 0 bm7 t\nFIELD a 0 0 I4\nFIELD a 0 0 I4\nENDTYPE\n",
        "!BADC_F90_MOD v1\nMODULE bm8\nTYPE 0 t 0 0 bm8 t\nFIELD a 1 1 I4\nENDTYPE\n",
        "!BADC_F90_MOD v1\nMODULE bm9\nPROC s s S I4 0 0 0 1 0\nENDPROC\n",
        "!BADC_F90_MOD v1\nMODULE bm10\nPROC f f F V 0 0 0 1 0\nENDPROC\n",
        "!BADC_F90_MOD v1\nMODULE bm11\nIMPLICIT a:V\n",
        "!BADC_F90_MOD v1\nMODULE bm12\nCONST a A I4 1:1 1 I 8 1\n",
        "!BADC_F90_MOD v1\nMODULE bm13\nTYPE 0 t 0 0 bm13 t\nFIELD a 0 0 I4\nENDTYPE\nCONST s U 0 0\n",
        "!BADC_F90_MOD v1\nMODULE bm14\nTYPE 0 t 0 0 bm14 t\nFIELD a 0 0 I4\nENDTYPE\nCONST s U 0 1 C 2 hi\n",
    ] {
        assert!(
            deserialize_mod(bad_mod).is_none(),
            "malformed .mod should be rejected:\n{bad_mod}"
        );
    }

    // P2-4.1: oversized imported VAR rejected during import.
    let big_var_mod =
        "!BADC_F90_MOD v1\nMODULE r23_bigvar\nVAR big __r23_big 0 0 R8@E1:200000000\n";
    let big_iface = deserialize_mod(big_var_mod).expect("parse big_var_mod");
    let use_big = parse(
        "program p\n  use r23_bigvar\n  print *, size(big)\nend program\n",
        SourceForm::Free,
    )
    .expect("parse use_big");
    let mut bopts = SemaOptions::default();
    bopts.external_modules.push(big_iface);
    assert!(
        analyze_units(
            &[SourceUnit {
                file_name: String::from("r23_bigvar.f90"),
                external_only: false,
                file: use_big,
            }],
            bopts,
        )
        .is_err(),
        "oversized imported VAR must fail sema"
    );

    // Execution tests: P2-1.1 (box(c_null_ptr)), P2-2.2 (ASSOCIATED proc ptr), P2-3.1 (KIND/LEN),
    // and P3-1 through P3-6 across native -O --verify-ssa, JIT (-O0/-O), and --interp.
    let exec_src = r#"
module m_r23
  use iso_c_binding, only: c_ptr, c_null_ptr, c_associated
  implicit none
  type :: cbox
    type(c_ptr) :: cp
  end type cbox
  abstract interface
    integer function unary_i(x)
      integer, intent(in) :: x
    end function unary_i
    integer function opt_arr_i(a)
      integer, intent(in), optional :: a(:)
    end function opt_arr_i
  end interface
  integer :: g_idx_calls = 0
contains
  integer function inc1(x)
    integer, intent(in) :: x
    inc1 = x + 1
  end function inc1

  integer function inc2(x)
    integer, intent(in) :: x
    inc2 = x + 2
  end function inc2

  elemental integer function add_opt(a, b)
    integer, intent(in) :: a
    integer, intent(in), optional :: b
    if (present(b)) then
      add_opt = a + b
    else
      add_opt = a * 10
    end if
  end function add_opt

  elemental subroutine swap_i(x, y)
    integer, intent(inout) :: x, y
    integer :: t
    t = x
    x = y
    y = t
  end subroutine swap_i

  function get_idx() result(r)
    integer :: r(2)
    g_idx_calls = g_idx_calls + 1
    r = [3, 1]
  end function get_idx

  integer function opt_scal_fn(x)
    integer, intent(in), optional :: x
    if (present(x)) then
      opt_scal_fn = x
    else
      opt_scal_fn = -11
    end if
  end function opt_scal_fn

  integer function opt_arr_fn(a)
    integer, intent(in), optional :: a(:)
    if (present(a)) then
      opt_arr_fn = sum(a)
    else
      opt_arr_fn = -22
    end if
  end function opt_arr_fn

  integer function opt_char_pair(a, b)
    character(len=*), intent(in), optional :: a
    character(len=*), intent(in) :: b
    if (present(a)) then
      opt_char_pair = len(a) * 100 + len(b)
    else
      opt_char_pair = len(b)
    end if
  end function opt_char_pair

  integer function opt_cptr_fn(p)
    type(c_ptr), intent(in), optional :: p
    if (present(p)) then
      if (c_associated(p)) then
        opt_cptr_fn = 2
      else
        opt_cptr_fn = 1
      end if
    else
      opt_cptr_fn = 0
    end if
  end function opt_cptr_fn

  integer function take_opt_proc(f)
    procedure(unary_i), optional :: f
    if (present(f)) then
      take_opt_proc = f(10)
    else
      take_opt_proc = -33
    end if
  end function take_opt_proc

  integer function fwd_opt_pptr(p)
    procedure(unary_i), pointer, optional :: p
    fwd_opt_pptr = take_opt_proc(p)
  end function fwd_opt_pptr

  subroutine test_dyn_char_mold(n, out_len, out_sz)
    integer, intent(in) :: n
    integer, intent(out) :: out_len, out_sz
    character(len=n), allocatable :: a(:)
    character(len=:), allocatable :: b(:)
    allocate(b(4), mold=a)
    out_len = len(b)
    out_sz = size(b)
    deallocate(b)
  end subroutine test_dyn_char_mold
end module m_r23

program r23_all
  use m_r23
  use iso_c_binding, only: c_null_ptr, c_associated
  implicit none
  type(cbox) :: cb
  real(8) :: r8a(3)
  character(len=2) :: s2
  character(len=5) :: s5
  integer :: i, a(4), b(4), out4(4), idx(2), dlen, dsz
  integer, parameter :: k_imp = kind([r8a(1), r8a(2), r8a(3)])
  integer, parameter :: k_do = kind([(r8a(i), i = 1, 3)])
  integer, parameter :: l_ac = len([s2, s5])
  integer, allocatable :: u_scal, u_arr(:)
  logical :: m4(4)
  character(len=5), allocatable :: ca5(:)
  character(len=:), allocatable :: cdef(:), cdef2(:)
  character(len=16) :: rbuf
  procedure(unary_i), pointer :: fp => null()
  procedure(opt_arr_i), pointer :: fp_opt => null()

  ! P2-1.1: box(c_null_ptr) compiles and produces null c_ptr.
  cb = cbox(c_null_ptr)
  if (c_associated(cb%cp)) stop 1

  ! P2-2.2: ASSOCIATED(proc_ptr, target_proc).
  if (associated(fp, inc1)) stop 2
  fp => inc1
  if (.not. associated(fp, inc1) .or. associated(fp, inc2)) stop 3

  ! P2-3.1: KIND of implied-DO array constructor and LEN of mixed-len char array ctor.
  if (k_imp /= 8 .or. k_do /= 8 .or. l_ac /= 5) stop 4

  ! P3-1: WHERE with unallocated ALLOCATABLE / NULL() optional args in elemental calls.
  m4 = [.true., .false., .true., .false.]
  a = [1, 2, 3, 4]
  out4 = -1
  where (m4) out4 = add_opt(a, u_scal)
  if (any(out4 /= [10, -1, 30, -1])) stop 5
  out4 = -1
  where (m4) out4 = add_opt(a, u_arr)
  if (any(out4 /= [10, -1, 30, -1])) stop 6
  out4 = -1
  where (m4) out4 = add_opt(a, null())
  if (any(out4 /= [10, -1, 30, -1])) stop 7

  ! P3-2: self-aliasing vector-subscript writes, WHERE, elemental call, MVBITS, and READ.
  a = [2, 3, 4, 1]
  a(a) = [10, 20, 30, 40]
  if (any(a /= [40, 10, 20, 30])) stop 8
  a = [2, 3, 4, 1]
  a(a) = 99
  if (any(a /= [99, 99, 99, 99])) stop 9
  a = [2, 3, 4, 1]
  where ([.true., .false., .true., .false.]) a(a) = [50, 60, 70, 80]
  if (any(a /= [2, 50, 4, 70])) stop 10
  b = [10, 20, 30, 40]
  g_idx_calls = 0
  idx = [100, 200]
  call swap_i(b(get_idx()), idx)
  if (g_idx_calls /= 1 .or. any(b /= [200, 20, 100, 40]) .or. any(idx /= [30, 10])) stop 11
  a = [2, 1, 0, 0]
  call mvbits([15, 7], 0, 4, a(a(1:2)), 4)
  if (a(1) /= 2 + 7 * 16 .or. a(2) /= 1 + 15 * 16) stop 12
  a = [3, 1, 2, 4]
  rbuf = '70 80 90 100'
  read(rbuf, *) a(a)
  if (any(a /= [80, 90, 70, 100])) stop 13

  ! P3-3: NULL() passed to non-pointer OPTIONAL dummies (scalar, array, char+char, elemental)
  ! while c_null_ptr still counts as PRESENT.
  if (opt_scal_fn(null()) /= -11) stop 14
  if (opt_arr_fn(null()) /= -22) stop 15
  if (opt_char_pair(null(), 'hello') /= 5) stop 16
  if (opt_char_pair('ab', 'hello') /= 205) stop 17
  out4 = add_opt([1, 2, 3, 4], null())
  if (any(out4 /= [10, 20, 30, 40])) stop 18
  if (opt_cptr_fn(c_null_ptr) /= 1 .or. opt_cptr_fn(null()) /= 0) stop 19

  ! P3-4: unallocated ALLOCATABLE passed to OPTIONAL assumed-shape via ProcPtr.
  fp_opt => opt_arr_fn
  if (fp_opt(u_arr) /= -22) stop 20
  allocate(u_arr(2))
  u_arr = [7, 8]
  if (fp_opt(u_arr) /= 15) stop 21
  deallocate(u_arr)

  ! P3-5: forwarding absent PROCEDURE, POINTER, OPTIONAL dummy without SIGSEGV.
  if (fwd_opt_pptr() /= -33) stop 22
  if (fwd_opt_pptr(fp) /= 11) stop 23

  ! P3-6: unallocated fixed/dynamic-len CHARACTER ALLOCATABLE array as MOLD=,
  ! plus multi-object deferred CHARACTER MOLD=p snapshot.
  allocate(cdef(3), mold=ca5)
  if (len(cdef) /= 5 .or. size(cdef) /= 3) stop 24
  deallocate(cdef)
  call test_dyn_char_mold(7, dlen, dsz)
  if (dlen /= 7 .or. dsz /= 4) stop 25
  allocate(character(len=6) :: cdef(2))
  allocate(cdef(5), cdef2, mold=cdef)
  if (len(cdef) /= 6 .or. size(cdef) /= 5 .or. len(cdef2) /= 6 .or. size(cdef2) /= 2) stop 26
  deallocate(cdef, cdef2)

  stop 233
end program r23_all
"#;
    assert_eq!(run_all(exec_src), 233);
}

#[test]
fn adversarial_round24_sema_modfile_and_irgen() {
    let invalid_cases: Vec<(&str, String)> = vec![
        // P2-1: ELEMENTAL call with only NULL(array_mold).
        (
            "elemental fn only null(array_mold)",
            String::from(
                "module m\ncontains\n  elemental integer function f(x, opt)\n    integer, intent(in) :: x\n    integer, intent(in), optional :: opt\n    f = x\n  end function\nend module\nprogram p\n  use m\n  integer, pointer :: p1(:) => null()\n  integer :: a(3)\n  a = f(1, null(p1))\nend program\n",
            ),
        ),
        (
            "elemental generic only null(array_mold)",
            String::from(
                "module m\n  interface g\n    module procedure f\n  end interface\ncontains\n  elemental integer function f(x, opt)\n    integer, intent(in) :: x\n    integer, intent(in), optional :: opt\n    f = x\n  end function\nend module\nprogram p\n  use m\n  integer, pointer :: p1(:) => null()\n  integer :: a(3)\n  a = g(1, null(p1))\nend program\n",
            ),
        ),
        // P2-2: NULL() passed to non-INTENT(IN) POINTER/ALLOCATABLE OPTIONAL dummies.
        (
            "null() to POINTER OPTIONAL INTENT(OUT)",
            String::from(
                "program p\n  call s(null())\ncontains\n  subroutine s(q)\n    integer, pointer, optional, intent(out) :: q\n  end subroutine\nend program\n",
            ),
        ),
        (
            "null() to ALLOCATABLE OPTIONAL",
            String::from(
                "program p\n  call s(null())\ncontains\n  subroutine s(a)\n    integer, allocatable, optional, intent(in) :: a(:)\n  end subroutine\nend program\n",
            ),
        ),
        // P2-3: Explicit-interface non-descriptor argument validation.
        (
            "integer to character(*) dummy",
            String::from(
                "program p\n  integer :: x = 42\n  call s(x)\ncontains\n  subroutine s(c)\n    character(len=*), intent(in) :: c\n  end subroutine\nend program\n",
            ),
        ),
        (
            "integer to procedure dummy",
            String::from(
                "program p\n  integer :: x = 42\n  call s(x)\ncontains\n  subroutine s(f)\n    external :: f\n  end subroutine\nend program\n",
            ),
        ),
        (
            "procedure to integer dummy",
            String::from(
                "program p\n  call s(callee)\ncontains\n  subroutine callee()\n  end subroutine\n  subroutine s(x)\n    integer, intent(in) :: x\n  end subroutine\nend program\n",
            ),
        ),
        (
            "mismatched derived types on non-descriptor dummy",
            String::from(
                "program p\n  type :: t1\n    integer :: a\n  end type\n  type :: t2\n    integer :: b(10)\n  end type\n  type(t1) :: x\n  call s(x)\ncontains\n  subroutine s(y)\n    type(t2), intent(in) :: y\n  end subroutine\nend program\n",
            ),
        ),
        (
            "array to non-elemental scalar dummy",
            String::from(
                "program p\n  integer :: a(3) = [1, 2, 3]\n  call s(a)\ncontains\n  subroutine s(x)\n    integer, intent(in) :: x\n  end subroutine\nend program\n",
            ),
        ),
        // P2-4: Storage/attribute declaration validation.
        (
            "non-AP deferred character function result",
            String::from(
                "program p\ncontains\n  function bad()\n    character(len=:) :: bad\n  end function\nend program\n",
            ),
        ),
        (
            "non-AP deferred character local",
            String::from("program p\n  character(len=:) :: s\nend program\n"),
        ),
        (
            "IMPLICIT deferred character",
            String::from("program p\n  implicit character(len=:) (c)\n  c = 'a'\nend program\n"),
        ),
        (
            "IMPLICIT assumed character",
            String::from("program p\n  implicit character(len=*) (c)\n  c = 'a'\nend program\n"),
        ),
        (
            "non-dummy assumed-shape local",
            String::from("program p\n  integer :: a(:)\nend program\n"),
        ),
        (
            "non-dummy assumed-size local",
            String::from("program p\n  integer :: a(*)\nend program\n"),
        ),
        (
            "non-dummy assumed-length character local",
            String::from("program p\n  character(len=*) :: s\nend program\n"),
        ),
        (
            "module var non-const array bounds",
            String::from("module m\n  integer :: n = 3\n  integer :: a(n)\nend module\n"),
        ),
        (
            "module var dynamic character len",
            String::from("module m\n  integer :: n = 3\n  character(len=n) :: s\nend module\n"),
        ),
        (
            "ALLOCATABLE and POINTER together",
            String::from("program p\n  integer, allocatable, pointer :: x\nend program\n"),
        ),
        (
            "VALUE and POINTER together",
            String::from("subroutine s(p)\n  integer, value, pointer :: p\nend subroutine\n"),
        ),
        (
            "VALUE and assumed-size array",
            String::from("subroutine s(a)\n  integer, value :: a(*)\nend subroutine\n"),
        ),
        (
            "VALUE and PROCEDURE dummy",
            String::from("subroutine s(f)\n  external :: f\n  value :: f\nend subroutine\n"),
        ),
        (
            "ALLOCATABLE with explicit bounds",
            String::from("program p\n  integer, allocatable :: a(10)\nend program\n"),
        ),
        (
            "PROCEDURE pointer with data-vals init",
            String::from(
                "program p\n  procedure(s), pointer :: fp /42/\ncontains\n  subroutine s()\n  end subroutine\nend program\n",
            ),
        ),
        (
            "dummy argument with explicit init",
            String::from("subroutine s(x)\n  integer :: x = 1\nend subroutine\n"),
        ),
        (
            "automatic array with explicit init in proc",
            String::from(
                "subroutine s(n)\n  integer, intent(in) :: n\n  integer :: a(n) = 1\nend subroutine\n",
            ),
        ),
        (
            "automatic array with data-vals in BLOCK",
            String::from(
                "subroutine s(n)\n  integer, intent(in) :: n\n  block\n    integer :: a(n) /42/\n  end block\nend subroutine\n",
            ),
        ),
        // P2-5: Fixed-length CHARACTER mismatch.
        (
            "pointer assign fixed char len mismatch",
            String::from(
                "program p\n  character(len=2), target :: s = 'hi'\n  character(len=5), pointer :: q\n  q => s\nend program\n",
            ),
        ),
        (
            "MOVE_ALLOC fixed char len mismatch",
            String::from(
                "program p\n  character(len=2), allocatable :: a\n  character(len=5), allocatable :: b\n  allocate(a)\n  call move_alloc(a, b)\nend program\n",
            ),
        ),
        (
            "StructCtor pointer fixed char len mismatch",
            String::from(
                "program p\n  type :: t\n    character(len=5), pointer :: q\n  end type\n  character(len=2), target :: s = 'hi'\n  type(t) :: v\n  v = t(s)\nend program\n",
            ),
        ),
        (
            "POINTER dummy fixed char len mismatch",
            String::from(
                "program p\n  character(len=2), target :: s = 'hi'\n  call sub(s)\ncontains\n  subroutine sub(q)\n    character(len=5), pointer, intent(in) :: q\n  end subroutine\nend program\n",
            ),
        ),
        (
            "MERGE fixed char len mismatch",
            String::from(
                "program p\n  character(len=5) :: s\n  s = merge('ab', 'cde', .true.)\nend program\n",
            ),
        ),
        // P2-6: COMMON / EQUIVALENCE / DATA validation.
        (
            "module COMMON pointer",
            String::from("module m\n  integer, pointer :: p\n  common /c/ p\nend module\n"),
        ),
        (
            "proc COMMON duplicate var",
            String::from("program p\n  integer :: a\n  common /c/ a, a\nend program\n"),
        ),
        (
            "proc EQUIVALENCE pointer",
            String::from(
                "program p\n  integer, pointer :: q\n  integer :: x\n  equivalence (q, x)\nend program\n",
            ),
        ),
        (
            "proc EQUIVALENCE conflicting offsets",
            String::from(
                "program p\n  integer :: a(3), b\n  equivalence (a(1), b), (a(2), b)\nend program\n",
            ),
        ),
        (
            "proc EQUIVALENCE cross-COMMON",
            String::from(
                "program p\n  integer :: a, b\n  common /c1/ a\n  common /c2/ b\n  equivalence (a, b)\nend program\n",
            ),
        ),
        (
            "proc EQUIVALENCE negative COMMON extension",
            String::from(
                "program p\n  integer :: a, b(2)\n  common /c/ a\n  equivalence (a, b(2))\nend program\n",
            ),
        ),
        (
            "proc DATA allocatable",
            String::from(
                "program p\n  integer, allocatable :: a(:)\n  data a / 1 /\nend program\n",
            ),
        ),
        (
            "proc DATA pointer non-null",
            String::from("program p\n  integer, pointer :: q\n  data q / 42 /\nend program\n"),
        ),
        (
            "module DATA pointer non-null",
            String::from("module m\n  integer, pointer :: q\n  data q / 42 /\nend module\n"),
        ),
        // P2-7: Intrinsics validation & keyword checking.
        (
            "MERGE derived mismatch",
            String::from(
                "program p\n  type :: t1\n    integer :: a\n  end type\n  type :: t2\n    integer :: b(8)\n  end type\n  type(t1) :: x\n  type(t2) :: y\n  x = merge(x, y, .true.)\nend program\n",
            ),
        ),
        (
            "MERGE non-logical mask",
            String::from("program p\n  integer :: x\n  x = merge(1, 2, 3)\nend program\n"),
        ),
        (
            "PACK missing MASK",
            String::from(
                "program p\n  integer :: a(2) = [1, 2]\n  print *, pack(a)\nend program\n",
            ),
        ),
        (
            "PACK mismatched VECTOR type",
            String::from(
                "program p\n  type :: t1\n    integer :: a\n  end type\n  type :: t2\n    integer :: b(4)\n  end type\n  type(t1) :: a(2)\n  type(t2) :: v(2)\n  logical :: m(2) = .true.\n  print *, size(pack(a, m, v))\nend program\n",
            ),
        ),
        (
            "UNPACK mismatched FIELD type",
            String::from(
                "program p\n  integer :: v(1) = [1]\n  logical :: m(2) = [.true., .false.]\n  real :: f(2) = [1.0, 2.0]\n  print *, unpack(v, m, f)\nend program\n",
            ),
        ),
        (
            "SIZE DIM out of range",
            String::from("program p\n  integer :: a(3)\n  print *, size(a, 99)\nend program\n"),
        ),
        (
            "LBOUND DIM zero",
            String::from("program p\n  integer :: a(3)\n  print *, lbound(a, 0)\nend program\n"),
        ),
        (
            "SUM DIM out of range",
            String::from(
                "program p\n  integer :: a(3) = [1, 2, 3]\n  print *, sum(a, 2)\nend program\n",
            ),
        ),
        (
            "NULL with non-pointer mold",
            String::from("program p\n  integer, pointer :: q\n  q => null(42)\nend program\n"),
        ),
        (
            "assignment RHS null()",
            String::from("program p\n  integer :: x\n  x = null()\nend program\n"),
        ),
        (
            "unknown intrinsic keyword",
            String::from("program p\n  print *, abs(foo=1)\nend program\n"),
        ),
        (
            "excess args to command_argument_count",
            String::from("program p\n  print *, command_argument_count(1)\nend program\n"),
        ),
        // P2-8: I/O output specifiers & ASSIGN label TO var.
        (
            "IOSTAT non-integer char",
            String::from(
                "program p\n  character(len=1) :: c\n  write(*, *, iostat=c) 1\nend program\n",
            ),
        ),
        (
            "INQUIRE EXIST non-logical",
            String::from("program p\n  integer :: x\n  inquire(file='a', exist=x)\nend program\n"),
        ),
        (
            "IOSTAT INTENT(IN) dummy",
            String::from(
                "subroutine s(ios)\n  integer, intent(in) :: ios\n  write(*, *, iostat=ios) 1\nend subroutine\n",
            ),
        ),
        (
            "ASSIGN label to char",
            String::from(
                "program p\n  character(len=1) :: c\n  assign 10 to c\n10 continue\nend program\n",
            ),
        ),
        (
            "assigned GOTO on char",
            String::from(
                "program p\n  character(len=1) :: c\n  go to c, (10)\n10 continue\nend program\n",
            ),
        ),
        // P2-9: INTERFACE OPERATOR / ASSIGNMENT kind & arity.
        (
            "INTERFACE OPERATOR with subroutine",
            String::from(
                "module m\n  type :: t\n    integer :: x\n  end type\n  interface operator(+)\n    module procedure s\n  end interface\ncontains\n  subroutine s(a, b)\n    type(t), intent(in) :: a, b\n  end subroutine\nend module\n",
            ),
        ),
        (
            "INTERFACE ASSIGNMENT with function",
            String::from(
                "module m\n  type :: t\n    integer :: x\n  end type\n  interface assignment(=)\n    module procedure f\n  end interface\ncontains\n  integer function f(a, b)\n    type(t), intent(out) :: a\n    type(t), intent(in) :: b\n    f = 0\n  end function\nend module\n",
            ),
        ),
        // P2-10: pointer init rank mismatch & paren null().
        (
            "decl pointer init null(wrong rank)",
            String::from(
                "program p\n  integer, pointer :: p2(:, :), p1(:) => null(p2)\nend program\n",
            ),
        ),
        (
            "decl pointer init parenthesized null()",
            String::from("program p\n  integer, pointer :: q => (null())\nend program\n"),
        ),
        // P2-12: Nested empty ArrayCtor DoS & cumulative stmt-fn node budget.
        (
            "nested empty ArrayCtor step budget DoS",
            String::from(
                "program p\n  integer, parameter :: a(0) = [([([(1, k=1,0)], j=1,65536)], i=1,65536)]\nend program\n",
            ),
        ),
        (
            "cumulative stmt-fn expansion budget",
            String::from(
                "program p\n  integer :: i, x\n  f0(i) = i + i + i + i\n  f1(i) = f0(i) + f0(i) + f0(i) + f0(i)\n  f2(i) = f1(i) + f1(i) + f1(i) + f1(i)\n  f3(i) = f2(i) + f2(i) + f2(i) + f2(i)\n  f4(i) = f3(i) + f3(i) + f3(i) + f3(i)\n  f5(i) = f4(i) + f4(i) + f4(i) + f4(i)\n  f6(i) = f5(i) + f5(i) + f5(i) + f5(i)\n  f7(i) = f6(i) + f6(i) + f6(i) + f6(i)\n  x = f7(1)\nend program\n",
            ),
        ),
        // P2-14: SELECT CASE selectors & DO control var.
        (
            "SELECT CASE mismatched selector type",
            String::from(
                "program p\n  integer :: i = 0\n  select case (i)\n  case ('a')\n    print *, 1\n  end select\nend program\n",
            ),
        ),
        (
            "SELECT CASE range on LOGICAL",
            String::from(
                "program p\n  logical :: l = .true.\n  select case (l)\n  case (.false.:.true.)\n    print *, 1\n  end select\nend program\n",
            ),
        ),
        (
            "SELECT CASE duplicate CASE DEFAULT",
            String::from(
                "program p\n  integer :: i = 0\n  select case (i)\n  case default\n  case default\n  end select\nend program\n",
            ),
        ),
        (
            "DO control var PARAMETER",
            String::from(
                "program p\n  integer, parameter :: i = 5\n  do i = 1, 3\n  end do\nend program\n",
            ),
        ),
        (
            "DO control var INTENT(IN)",
            String::from(
                "subroutine s(i)\n  integer, intent(in) :: i\n  do i = 1, 3\n  end do\nend subroutine\n",
            ),
        ),
    ];

    for (label, src) in &invalid_cases {
        let file = parse(src, SourceForm::Free)
            .unwrap_or_else(|e| panic!("parse failed for {label}: {e:?}"));
        let err = analyze_units(
            &[SourceUnit {
                file_name: String::from("r24_bad.f90"),
                external_only: false,
                file,
            }],
            SemaOptions::default(),
        )
        .err()
        .unwrap_or_else(|| panic!("expected Phase::Sema error for: {label}"));
        assert!(
            err.iter().any(|d| d.phase == Phase::Sema),
            "expected Phase::Sema for {label}, got {err:?}"
        );
    }

    // P2-9 & P2-11: Crafted .mod validation holes rejected by deserialize_mod (with valid baseline).
    let good_mod = "!BADC_F90_MOD v1\nMODULE r24m\nIMPLICIT NONE\nTYPE 0 t 0 0 r24m t\nFIELD x 0 0 I4\nENDTYPE\nPROC s s s_ S 0 0 1 0 0 - V\nPARAM a 0 0 0 0 0 - I4@E1:4\nPDIM a 1:4\nENDPROC\n";
    assert!(
        deserialize_mod(good_mod).is_some(),
        "baseline .mod must parse"
    );
    let bad_mods = [
        "!BADC_F90_MOD v1\nMODULE r24m\nIMPLICIT NONE\nPROC s s s_ S 0 0 1 0 0 - V\nPARAM * 0 0 0 0 1 - T99999\nENDPROC\n",
        "!BADC_F90_MOD v1\nMODULE r24m\nIMPLICIT NONE\nPROC f f f_ F 0 0 1 0 0 - I4\nPARAM * 0 0 0 0 1 - I4\nENDPROC\n",
        "!BADC_F90_MOD v1\nMODULE r24m\nIMPLICIT NONE\nTYPE 0 t 0 0 r24m t\nFIELD fp 0 1 P@D:?\nENDTYPE\n",
        "!BADC_F90_MOD v1\nMODULE r24m\nIMPLICIT NONE\nPROC f f f_ F 0 0 1 0 0 - P\nENDPROC\n",
        "!BADC_F90_MOD v1\nMODULE r24m\nIMPLICIT NONE\nPROC f f f_ F 0 0 1 0 0 - S:\nENDPROC\n",
        "!BADC_F90_MOD v1\nMODULE r24m\nIMPLICIT NONE\nPROC f f f_ F 0 0 1 0 1 - S*\nENDPROC\n",
        "!BADC_F90_MOD v1\nMODULE r24m\nIMPLICIT NONE\nPROC s s s_ S 0 0 1 0 0 - V\nPARAM p 0 1 0 0 0 - P\nENDPROC\n",
        "!BADC_F90_MOD v1\nMODULE r24m\nIMPLICIT NONE\nPROC s s s_ S 0 0 1 0 0 - V\nPARAM a 0 0 0 0 0 - I4@E1:4\nPDIM a 1:2,1:2\nENDPROC\n",
        "!BADC_F90_MOD v1\nMODULE r24m\nIMPLICIT NONE\nVAR a a_ 0 0 I4@D1:10\n",
        "!BADC_F90_MOD v1\nMODULE r24m\nIMPLICIT NONE\nVAR a a_ 0 0 I4@E:?\n",
        "!BADC_F90_MOD v1\nMODULE r24m\nIMPLICIT i:S:\n",
        "!BADC_F90_MOD v1\nMODULE r24m\nIMPLICIT NONE\nVAR p p_ 0 1 I4 COMMON=blk:0\n",
        "!BADC_F90_MOD v1\nMODULE r24m\nIMPLICIT NONE\nOP + s s_ S 0 0 1 0 0 - V\nENDPROC\n",
        "!BADC_F90_MOD v1\nMODULE r24m\nIMPLICIT NONE\nASSIGN = f f_ F 0 0 1 0 0 - I4\nPARAM a 0 0 0 0 0 - I4\nPARAM b 0 0 0 0 0 - I4\nENDPROC\n",
        "!BADC_F90_MOD v1\nMODULE r24m\nIMPLICIT NONE\nTYPE 0 a 0 0 r24m a\nFIELD x 0 0 I4\nENDTYPE\nTYPE 1 b 0 0 r24m b\nFIELD y 0 0 I8\nENDTYPE\nTYPE 2 c 0 0 r24m c\nFIELD f 0 0 T0 | U 1 1 I 8 0\nENDTYPE\n",
    ];
    for (idx, txt) in bad_mods.iter().enumerate() {
        assert!(
            deserialize_mod(txt).is_none(),
            "crafted .mod #{idx} must be rejected:\n{txt}"
        );
    }

    // P2-11: Cross-module reused_ids structural mismatch must emit Phase::Sema.
    let mod_a = deserialize_mod(
        "!BADC_F90_MOD v1\nMODULE m_a\nIMPLICIT NONE\nTYPE 0 shared 0 0 m_orig shared\nFIELD x 0 0 I4\nENDTYPE\n",
    )
    .expect("mod_a");
    let mod_b = deserialize_mod(
        "!BADC_F90_MOD v1\nMODULE m_b\nIMPLICIT NONE\nTYPE 0 shared 0 0 m_orig shared\nFIELD x 0 0 I8\nENDTYPE\n",
    )
    .expect("mod_b");
    let use_both = parse(
        "program p\n  use m_a\n  use m_b\nend program\n",
        SourceForm::Free,
    )
    .expect("parse");
    let mut opts = SemaOptions::default();
    opts.external_modules.push(mod_a);
    opts.external_modules.push(mod_b);
    let reuse_err = analyze_units(
        &[SourceUnit {
            file_name: String::from("r24_reuse.f90"),
            external_only: false,
            file: use_both,
        }],
        opts,
    )
    .expect_err("conflicting reused_ids derived type across modules must fail");
    assert!(reuse_err.iter().any(|d| d.phase == Phase::Sema));

    // Runtime execution test for all P3-1..P3-6 and P2-10/P2-13 fixes.
    let exec_src = r#"
module r24_mod
  implicit none
  integer :: touch_cnt = 0
  integer, target :: g_t = 77
  integer, target :: g_arr(3) = [10, 20, 30]

  type :: r24_box
    integer, allocatable :: x
    character(len=:), allocatable :: c
  end type r24_box

  type :: r24_item
    integer :: tag = 0
    integer, allocatable :: v(:)
  end type r24_item

  type :: r24_row_item
    integer :: tag = 0
    integer, allocatable :: v(:)
  end type r24_row_item

  interface assignment(=)
    module procedure assign_item_elem
    module procedure assign_row_1d
  end interface
contains
  function make_empty_box() result(b)
    type(r24_box) :: b
  end function make_empty_box

  function null_iptr() result(p)
    integer, pointer :: p
    p => null()
  end function null_iptr

  function some_iptr() result(p)
    integer, pointer :: p
    p => g_t
  end function some_iptr

  function null_aptr() result(p)
    integer, pointer :: p(:)
    p => null()
  end function null_aptr

  function some_aptr() result(p)
    integer, pointer :: p(:)
    p => g_arr
  end function some_aptr

  integer function opt_scal(x)
    integer, intent(in), optional :: x
    if (present(x)) then
      opt_scal = x
    else
      opt_scal = -10
    end if
  end function opt_scal

  integer function opt_ashape(a)
    integer, intent(in), optional :: a(:)
    if (present(a)) then
      opt_ashape = sum(a)
    else
      opt_ashape = -20
    end if
  end function opt_ashape

  integer function opt_eshape(a)
    integer, intent(in), optional :: a(3)
    if (present(a)) then
      opt_eshape = a(1) + a(2) + a(3)
    else
      opt_eshape = -30
    end if
  end function opt_eshape

  elemental integer function elem_opt(x, opt)
    integer, intent(in) :: x
    integer, intent(in), optional :: opt
    if (present(opt)) then
      elem_opt = x + opt
    else
      elem_opt = x * 10
    end if
  end function elem_opt

  integer function check_cstar_ptr(p)
    character(len=*), pointer, intent(in) :: p
    if (associated(p)) then
      check_cstar_ptr = 1000 + len(p)
    else
      check_cstar_ptr = len(p)
    end if
  end function check_cstar_ptr

  integer function check_cstar_arr_ptr(p)
    character(len=*), pointer, intent(in) :: p(:)
    if (associated(p)) then
      check_cstar_arr_ptr = 1000 + len(p)
    else
      check_cstar_arr_ptr = len(p)
    end if
  end function check_cstar_arr_ptr

  subroutine test_dyn_char_null_and_transfer(n, out_null_len, out_sz, out_len, out_ok)
    integer, intent(in) :: n
    integer, intent(out) :: out_null_len, out_sz, out_len, out_ok
    character(len=n), pointer :: cp => null()
    character(len=n), allocatable :: cmold(:)
    character(len=n), allocatable :: tres(:)
    out_null_len = check_cstar_ptr(null(cp))
    tres = transfer('ABCDEF', cmold)
    out_sz = size(tres)
    out_len = len(tres)
    if (out_sz == 3 .and. out_len == 2 .and. tres(1) == 'AB' .and. tres(2) == 'CD' .and. tres(3) == 'EF') then
      out_ok = 1
    else
      out_ok = 0
    end if
  end subroutine test_dyn_char_null_and_transfer

  elemental subroutine assign_item_elem(lhs, rhs)
    type(r24_item), intent(out) :: lhs
    type(r24_item), intent(in) :: rhs
    lhs%tag = rhs%tag + 100
    if (allocated(rhs%v)) then
      allocate(lhs%v(size(rhs%v)))
      lhs%v = rhs%v
    end if
  end subroutine assign_item_elem

  subroutine assign_row_1d(lhs, rhs)
    type(r24_row_item), intent(out) :: lhs(:)
    type(r24_row_item), intent(in) :: rhs(:)
    integer :: k
    do k = 1, size(lhs)
      lhs(k)%tag = rhs(k)%tag + 1000
      if (allocated(rhs(k)%v)) then
        allocate(lhs(k)%v(size(rhs(k)%v)))
        lhs(k)%v = rhs(k)%v * 2
      end if
    end do
  end subroutine assign_row_1d

  elemental subroutine touch(x)
    integer, intent(inout) :: x
    x = x + 1
  end subroutine touch

  subroutine call_touch_opt(a)
    integer, intent(inout), optional :: a(:)
    call touch(a)
  end subroutine call_touch_opt
end module r24_mod

program r24_all
  use r24_mod
  implicit none
  ! P2-13: empty implied-DO ArrayCtor type inference & LOGICAL kind promotion.
  character(len=3), parameter :: a0(0) = [('abc', i = 1, 0)]
  integer, parameter :: k_d0 = kind([(1.0d0, i = 1, 0)])
  integer, parameter :: k_log = kind([.true._1, .false._4])
  ! Valid DATA pointer NULL().
  integer, pointer :: dp_s, dp_a(:)
  data dp_s / null() /, dp_a / null() /

  integer :: i, out_nl, out_sz, out_len, out_ok
  integer, allocatable :: u_i, x_i, arr_i(:), u_arr(:)
  character(len=5), allocatable :: u_c5
  character(len=:), allocatable :: c_out
  character(len=5), pointer :: c5p => null(), c5ap(:) => null()
  integer :: out3(3), w3(3)
  type(r24_item) :: items(5)
  type(r24_row_item) :: rows(3, 2)
  integer :: vidx(2)

  ! 1. P2-10 (scoped variable named `null`), P2-13, ALLOCATED(SCALAR=...), and DATA pointer NULL().
  block
    integer, target :: null = 42
    integer, pointer :: q_var => null
    if (.not. associated(q_var) .or. q_var /= 42) stop 1
  end block
  if (size(a0) /= 0 .or. len(a0) /= 3 .or. k_d0 /= 8 .or. k_log /= 4) stop 2
  if (associated(dp_s) .or. associated(dp_a)) stop 3
  if (allocated(scalar=u_i)) stop 4

  ! 2. P3-1: ALLOCATE(..., MOLD=unallocated scalar & function-temp unallocated component).
  allocate(x_i, mold=u_i)
  if (.not. allocated(scalar=x_i)) stop 5
  x_i = 19
  if (x_i /= 19) stop 6
  deallocate(x_i)
  allocate(arr_i(3), mold=u_i)
  arr_i = [4, 5, 6]
  if (sum(arr_i) /= 15) stop 7
  deallocate(arr_i)
  allocate(c_out, mold=u_c5)
  if (len(c_out) /= 5) stop 8
  deallocate(c_out)
  allocate(x_i, mold=make_empty_box()%x)
  if (.not. allocated(x_i)) stop 9
  deallocate(x_i)
  allocate(c_out, mold=make_empty_box()%c)
  if (.not. allocated(c_out)) stop 10
  deallocate(c_out)

  ! 3. P3-2: Disassociated/associated pointer-returning calls to OPTIONAL dummies.
  if (opt_scal(null_iptr()) /= -10 .or. opt_scal(some_iptr()) /= 77) stop 11
  if (opt_ashape(null_aptr()) /= -20 .or. opt_ashape(some_aptr()) /= 60) stop 12
  if (opt_eshape(null_aptr()) /= -30 .or. opt_eshape(some_aptr()) /= 60) stop 13
  out3 = elem_opt([1, 2, 3], null_iptr())
  if (any(out3 /= [10, 20, 30])) stop 14
  out3 = elem_opt([1, 2, 3], some_iptr())
  if (any(out3 /= [78, 79, 80])) stop 15
  out3 = elem_opt([1, 2, 3], null_aptr())
  if (any(out3 /= [10, 20, 30])) stop 16
  out3 = elem_opt([1, 2, 3], some_aptr())
  if (any(out3 /= [11, 22, 33])) stop 17
  w3 = -1
  where ([.true., .false., .true.]) w3 = elem_opt([1, 2, 3], null_aptr())
  if (any(w3 /= [10, -1, 30])) stop 18

  ! 4. P3-3 & P3-4: NULL(char_mold) LEN preservation & TRANSFER with unallocated dynamic char MOLD.
  if (check_cstar_ptr(null(c5p)) /= 5) stop 19
  if (check_cstar_arr_ptr(null(c5ap)) /= 5) stop 20
  call test_dyn_char_null_and_transfer(2, out_nl, out_sz, out_len, out_ok)
  if (out_nl /= 2 .or. out_sz /= 3 .or. out_len /= 2 .or. out_ok /= 1) stop 21

  ! 5. P3-5: FORALL with elemental, whole-array, and WHERE-masked defined ASSIGNMENT(=).
  do i = 1, 5
    items(i)%tag = i
    allocate(items(i)%v(2))
    items(i)%v = [i, i * 10]
  end do
  forall (i = 2:5)
    items(i) = items(i - 1)
  end forall
  if (items(1)%tag /= 1 .or. items(2)%tag /= 101 .or. items(3)%tag /= 102 .or. items(5)%tag /= 104) stop 22
  if (any(items(5)%v /= [4, 40])) stop 23
  ! WHERE inside FORALL with vector-subscript LHS & defined assignment.
  vidx = [4, 2]
  forall (i = 1:1)
    where ([.true., .false.])
      items(vidx) = items([1, 5])
    end where
  end forall
  if (items(4)%tag /= 101 .or. items(2)%tag /= 101) stop 24
  ! Whole-array non-elemental defined assignment inside FORALL.
  do i = 1, 3
    rows(i, 1)%tag = i
    rows(i, 2)%tag = i + 10
    allocate(rows(i, 1)%v(1), rows(i, 2)%v(1))
    rows(i, 1)%v = [i]
    rows(i, 2)%v = [i + 10]
  end do
  forall (i = 1:3)
    rows(i, :) = rows(4 - i, :)
  end forall
  if (rows(1, 1)%tag /= 1003 .or. rows(3, 1)%tag /= 1001 .or. rows(2, 2)%tag /= 1012) stop 25
  if (rows(1, 1)%v(1) /= 6 .or. rows(3, 2)%v(1) /= 22) stop 26

  ! 6. P3-6: ELEMENTAL subroutine with unallocated ALLOCATABLE or absent OPTIONAL array (0 iterations).
  call touch(u_arr)
  call call_touch_opt()

  stop 244
end program r24_all
"#;
    assert_eq!(run_all(exec_src), 244);
}

#[test]
fn adversarial_round25_sema_modfile_and_irgen() {
    let invalid_cases: Vec<(&str, String)> = vec![
        // P2-1: NULL([MOLD]) rejected in intrinsic, operator, constructor, subscript, I/O, and control-flow contexts.
        (
            "NULL(arr_ptr) in elemental MAX",
            String::from(
                "program p\n  integer, pointer :: q(:)\n  integer :: a(2) = [1, 2], b(2)\n  b = max(a, null(q))\nend program\n",
            ),
        ),
        (
            "NULL(arr_ptr) in MERGE",
            String::from(
                "program p\n  integer, pointer :: q(:)\n  integer :: a(2) = [1, 2], b(2)\n  b = merge(a, null(q), [.true., .false.])\nend program\n",
            ),
        ),
        (
            "NULL(arr_ptr) in SUM",
            String::from(
                "program p\n  integer, pointer :: q(:)\n  print *, sum(null(q))\nend program\n",
            ),
        ),
        (
            "NULL(arr_ptr) in binary op",
            String::from(
                "program p\n  integer, pointer :: q(:)\n  integer :: a(2) = [1, 2], b(2)\n  b = null(q) + a\nend program\n",
            ),
        ),
        (
            "NULL(ip) in unary op",
            String::from(
                "program p\n  integer, pointer :: q\n  integer :: x\n  x = -null(q)\nend program\n",
            ),
        ),
        (
            "NULL(ip) in array constructor",
            String::from(
                "program p\n  integer, pointer :: q\n  integer :: a(1)\n  a = [null(q)]\nend program\n",
            ),
        ),
        (
            "NULL(ip) in PRINT",
            String::from("program p\n  integer, pointer :: q\n  print *, null(q)\nend program\n"),
        ),
        (
            "NULL(lp) in IF condition",
            String::from(
                "program p\n  logical, pointer :: q\n  if (null(q)) stop 1\nend program\n",
            ),
        ),
        (
            "NULL(lp) in DO WHILE",
            String::from(
                "program p\n  logical, pointer :: q\n  do while (null(q))\n  end do\nend program\n",
            ),
        ),
        (
            "NULL(ip) in SELECT CASE",
            String::from(
                "program p\n  integer, pointer :: q\n  select case (null(q))\n  case (1)\n  end select\nend program\n",
            ),
        ),
        (
            "NULL(lp_arr) in WHERE mask",
            String::from(
                "program p\n  logical, pointer :: q(:)\n  integer :: a(2)\n  where (null(q)) a = 1\nend program\n",
            ),
        ),
        (
            "NULL(lp) in FORALL mask",
            String::from(
                "program p\n  logical, pointer :: q\n  integer :: i, a(2)\n  forall (i = 1:2, null(q)) a(i) = 1\nend program\n",
            ),
        ),
        (
            "NULL(ip) in array subscript",
            String::from(
                "program p\n  integer, pointer :: q\n  integer :: a(2)\n  a(null(q)) = 1\nend program\n",
            ),
        ),
        (
            "NULL(ip) in implicit-interface call",
            String::from(
                "program p\n  integer, pointer :: q\n  call ext_sub(null(q))\nend program\n",
            ),
        ),
        (
            "NULL(dt_ptr) component reference",
            String::from(
                "program p\n  type :: t\n    integer :: v\n  end type\n  type(t), pointer :: q\n  print *, null(q)%v\nend program\n",
            ),
        ),
        (
            "NULL(cp) substring reference",
            String::from(
                "program p\n  character(len=4), pointer :: q\n  print *, null(q)(1:2)\nend program\n",
            ),
        ),
        // P2-2: INTENT(IN) enforcement on real mutations (value and pointer/allocatable slot).
        (
            "INTENT(IN) scalar assignment",
            String::from("subroutine s(x)\n  integer, intent(in) :: x\n  x = 1\nend subroutine\n"),
        ),
        (
            "INTENT(IN) array element assignment",
            String::from(
                "subroutine s(x)\n  integer, intent(in) :: x(2)\n  x(1) = 42\nend subroutine\n",
            ),
        ),
        (
            "INTENT(IN) derived component assignment",
            String::from(
                "subroutine s(b)\n  type :: box\n    integer :: v\n  end type\n  type(box), intent(in) :: b\n  b%v = 1\nend subroutine\n",
            ),
        ),
        (
            "INTENT(IN) array element IOSTAT",
            String::from(
                "subroutine s(x)\n  integer, intent(in) :: x(2)\n  write(*, *, iostat=x(1)) 1\nend subroutine\n",
            ),
        ),
        (
            "INTENT(IN) internal WRITE unit",
            String::from(
                "subroutine s(buf)\n  character(len=*), intent(in) :: buf\n  write(buf, *) 1\nend subroutine\n",
            ),
        ),
        (
            "POINTER INTENT(IN) pointer assign LHS",
            String::from(
                "subroutine s(p)\n  integer, pointer, intent(in) :: p\n  integer, target :: t\n  p => t\nend subroutine\n",
            ),
        ),
        (
            "POINTER INTENT(IN) ALLOCATE",
            String::from(
                "subroutine s(p)\n  integer, pointer, intent(in) :: p\n  allocate(p)\nend subroutine\n",
            ),
        ),
        (
            "POINTER INTENT(IN) DEALLOCATE",
            String::from(
                "subroutine s(p)\n  integer, pointer, intent(in) :: p\n  deallocate(p)\nend subroutine\n",
            ),
        ),
        (
            "POINTER INTENT(IN) NULLIFY",
            String::from(
                "subroutine s(p)\n  integer, pointer, intent(in) :: p\n  nullify(p)\nend subroutine\n",
            ),
        ),
        (
            "ALLOCATABLE INTENT(IN) ALLOCATE",
            String::from(
                "subroutine s(a)\n  integer, allocatable, intent(in) :: a(:)\n  allocate(a(3))\nend subroutine\n",
            ),
        ),
        (
            "ALLOCATABLE INTENT(IN) MOVE_ALLOC",
            String::from(
                "subroutine s(a)\n  integer, allocatable, intent(in) :: a(:)\n  integer, allocatable :: b(:)\n  call move_alloc(a, b)\nend subroutine\n",
            ),
        ),
        (
            "INTENT(IN) derived pointer component pointer assign",
            String::from(
                "subroutine s(b)\n  type :: box\n    integer, pointer :: p\n  end type\n  type(box), intent(in) :: b\n  integer, target :: t\n  b%p => t\nend subroutine\n",
            ),
        ),
        (
            "INTENT(IN) passed to INTENT(OUT)",
            String::from(
                "module m\ncontains\n  subroutine g(y)\n    integer, intent(out) :: y\n    y = 1\n  end subroutine\n  subroutine f(x)\n    integer, intent(in) :: x\n    call g(x)\n  end subroutine\nend module\n",
            ),
        ),
        (
            "POINTER INTENT(IN) passed to non-INTENT(IN) POINTER",
            String::from(
                "module m\ncontains\n  subroutine g(q)\n    integer, pointer :: q\n    nullify(q)\n  end subroutine\n  subroutine f(p)\n    integer, pointer, intent(in) :: p\n    call g(p)\n  end subroutine\nend module\n",
            ),
        ),
        (
            "ALLOCATABLE INTENT(IN) passed to non-INTENT(IN) ALLOCATABLE",
            String::from(
                "module m\ncontains\n  subroutine g(b)\n    integer, allocatable :: b(:)\n    if (allocated(b)) deallocate(b)\n  end subroutine\n  subroutine f(a)\n    integer, allocatable, intent(in) :: a(:)\n    call g(a)\n  end subroutine\nend module\n",
            ),
        ),
        // P2-4: SubprogramKind mismatch (CALL function / subroutine in expression).
        (
            "CALL module function",
            String::from(
                "module m\ncontains\n  function make_arr() result(a)\n    integer :: a(4)\n    a = 1\n  end function\nend module\nprogram p\n  use m\n  call make_arr()\nend program\n",
            ),
        ),
        (
            "call module subroutine as function",
            String::from(
                "module m\ncontains\n  subroutine noop(x)\n    integer, intent(in) :: x\n  end subroutine\nend module\nprogram p\n  use m\n  print *, noop(1)\nend program\n",
            ),
        ),
        (
            "CALL generic containing only function",
            String::from(
                "module m\n  interface g\n    module procedure f\n  end interface\ncontains\n  integer function f(x)\n    integer, intent(in) :: x\n    f = x\n  end function\nend module\nprogram p\n  use m\n  call g(1)\nend program\n",
            ),
        ),
        (
            "call generic containing only subroutine as function",
            String::from(
                "module m\n  interface g\n    module procedure s\n  end interface\ncontains\n  subroutine s(x)\n    integer, intent(in) :: x\n  end subroutine\nend module\nprogram p\n  use m\n  print *, g(1)\nend program\n",
            ),
        ),
        (
            "CALL function procedure pointer",
            String::from(
                "program p\n  abstract interface\n    integer function fi(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  procedure(fi), pointer :: fp => null()\n  call fp(1)\nend program\n",
            ),
        ),
        (
            "call subroutine procedure pointer as function",
            String::from(
                "program p\n  abstract interface\n    subroutine si(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\n  procedure(si), pointer :: fp => null()\n  print *, fp(1)\nend program\n",
            ),
        ),
        (
            "CALL defined external function",
            String::from(
                "integer function ef(x)\n  integer :: x\n  ef = x\nend function\nprogram p\n  call ef(1)\nend program\n",
            ),
        ),
        (
            "call defined external subroutine as function",
            String::from(
                "subroutine es(x)\n  integer :: x\nend subroutine\nprogram p\n  print *, es(1)\nend program\n",
            ),
        ),
        // P2-5: Mixed array dimensions and rank > 15.
        (
            "mixed explicit and deferred assumed-shape",
            String::from("subroutine s(a)\n  integer :: a(5, :)\nend subroutine\n"),
        ),
        (
            "non-trailing assumed-size star",
            String::from("subroutine s(a)\n  integer :: a(*, 5)\nend subroutine\n"),
        ),
        (
            "multiple assumed-size stars",
            String::from("subroutine s(a)\n  integer :: a(*, *)\nend subroutine\n"),
        ),
        (
            "rank 16 array exceeds ISO max 15",
            String::from(
                "program p\n  integer :: a(1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1)\nend program\n",
            ),
        ),
        // P2-6: Empty ArrayCtor with unrepresentable non-const char len or procedure pointer in PARAMETER.
        (
            "empty ArrayCtor deferred-char PARAMETER",
            String::from(
                "module m\n  implicit none\n  character(len=:), allocatable :: s\n  parameter (p = [(s, i = 1, 0)])\nend module\n",
            ),
        ),
        (
            "empty ArrayCtor procedure pointer PARAMETER",
            String::from(
                "module m\n  implicit none\n  procedure(), pointer :: fp\n  parameter (p = [(fp, i = 1, 0)])\nend module\n",
            ),
        ),
        // P2-7: PROCEDURE arrays, ALLOCATABLE, and non-pointer module initializers.
        (
            "module PROCEDURE array",
            String::from("module m\n  procedure(), pointer :: gp(5)\nend module\n"),
        ),
        (
            "module PROCEDURE ALLOCATABLE",
            String::from("module m\n  procedure(), allocatable :: ga\nend module\n"),
        ),
        (
            "dummy PROCEDURE array",
            String::from(
                "module m\ncontains\n  subroutine s(p)\n    procedure(), pointer :: p(:)\n  end subroutine\nend module\n",
            ),
        ),
        (
            "EXTERNAL dummy with DIMENSION",
            String::from(
                "module m\ncontains\n  subroutine s(p)\n    external :: p\n    dimension :: p(5)\n  end subroutine\nend module\n",
            ),
        ),
        (
            "module non-POINTER PROCEDURE initializer",
            String::from(
                "module m\n  abstract interface\n    subroutine f()\n    end subroutine\n  end interface\n  procedure(f) :: p => null()\nend module\n",
            ),
        ),
        // P2-8: Alternate-return on FUNCTION and CallArg::Triplet / AltReturn misuse.
        (
            "alternate-return dummy on FUNCTION",
            String::from("integer function f(*)\n  f = 1\nend function\n"),
        ),
        (
            "alternate RETURN in FUNCTION",
            String::from("integer function f()\n  f = 1\n  return 1\nend function\n"),
        ),
        (
            "non-INTEGER alternate RETURN",
            String::from("subroutine s(*)\n  return 'x'\nend subroutine\n"),
        ),
        (
            "subscript triplet as function call argument",
            String::from(
                "module m\ncontains\n  integer function g(x)\n    integer, intent(in) :: x\n    g = x\n  end function\nend module\nprogram p\n  use m\n  print *, g(1:3)\nend program\n",
            ),
        ),
        (
            "subscript triplet as subroutine call argument",
            String::from("program p\n  call ext_s(1:3)\nend program\n"),
        ),
        (
            "alternate-return in function call",
            String::from(
                "module m\ncontains\n  integer function g(x)\n    integer, intent(in) :: x\n    g = x\n  end function\nend module\nprogram p\n  use m\n  print *, g(*10)\n10 continue\nend program\n",
            ),
        ),
        // P2-9: Function result in entity init, PROCEDURE init, DATA, and EQUIVALENCE.
        (
            "function result entity initializer",
            String::from("integer function f() result(r)\n  integer :: r = 0\nend function\n"),
        ),
        (
            "function result PROCEDURE initializer",
            String::from(
                "function f() result(r)\n  procedure(), pointer :: r => null()\nend function\n",
            ),
        ),
        (
            "function result in DATA",
            String::from(
                "integer function f() result(r)\n  integer :: r\n  data r / 1 /\nend function\n",
            ),
        ),
        (
            "function result in EQUIVALENCE",
            String::from(
                "integer function f() result(r)\n  integer :: r, x\n  equivalence (r, x)\n  r = 1\nend function\n",
            ),
        ),
        // P2-10: Dynamic CHARACTER length, PARAMETER CharLen::Dynamic, MAX/MIN, KIND=, control-flow.
        (
            "non-INTEGER CHARACTER length",
            String::from(
                "subroutine s(c)\n  character(len=*), intent(in) :: c\n  character(len=c) :: bad\nend subroutine\n",
            ),
        ),
        (
            "array CHARACTER length",
            String::from(
                "subroutine s(a)\n  integer, intent(in) :: a(2)\n  character(len=a) :: bad\nend subroutine\n",
            ),
        ),
        (
            "PARAMETER with dynamic CHARACTER length",
            String::from(
                "subroutine s(n)\n  integer, intent(in) :: n\n  character(len=n), parameter :: p = 'abc'\nend subroutine\n",
            ),
        ),
        (
            "MAX with 1 argument",
            String::from("program p\n  print *, max(1)\nend program\n"),
        ),
        (
            "MAX duplicate keyword a1",
            String::from("program p\n  print *, max(a1=1, a1=2)\nend program\n"),
        ),
        (
            "MAX positional plus duplicate a1",
            String::from("program p\n  print *, max(1, a1=2)\nend program\n"),
        ),
        (
            "MAX positional after keyword",
            String::from("program p\n  print *, max(a2=2, 1)\nend program\n"),
        ),
        (
            "MAX leading-zero keyword a01",
            String::from("program p\n  print *, max(a01=1, a2=2)\nend program\n"),
        ),
        (
            "MAX missing required A2",
            String::from("program p\n  print *, max(a1=1, a3=3)\nend program\n"),
        ),
        (
            "MAX mixed numeric and character",
            String::from("program p\n  print *, max(1, 'abc')\nend program\n"),
        ),
        (
            "MAX on COMPLEX arguments",
            String::from("program p\n  print *, max((1.0, 2.0), (3.0, 4.0))\nend program\n"),
        ),
        (
            "MAX on LOGICAL arguments",
            String::from("program p\n  print *, max(.true., .false.)\nend program\n"),
        ),
        (
            "elemental KIND= array",
            String::from("program p\n  print *, int(1.5, kind=[4, 8])\nend program\n"),
        ),
        (
            "elemental KIND= non-constant",
            String::from(
                "program p\n  integer :: k = 4\n  print *, int(1.5, kind=k)\nend program\n",
            ),
        ),
        (
            "arithmetic IF with CHARACTER",
            String::from("program p\n  if ('abc') 10, 10, 10\n10 continue\nend program\n"),
        ),
        (
            "computed GOTO with REAL",
            String::from("program p\n  goto (10, 10), 1.5\n10 continue\nend program\n"),
        ),
        (
            "STOP with LOGICAL",
            String::from("program p\n  stop .true.\nend program\n"),
        ),
    ];
    for (desc, src) in &invalid_cases {
        let file = parse(src, SourceForm::Free)
            .unwrap_or_else(|e| panic!("parse failed for {desc}: {e:?}"));
        let res = analyze_units(
            &[SourceUnit {
                file_name: String::from("r25_bad.f90"),
                external_only: false,
                file,
            }],
            SemaOptions::default(),
        );
        assert!(
            res.is_err(),
            "expected sema error for `{desc}`, but compiled cleanly:\n{src}"
        );
    }

    // P2-3: Crafted .mod tests: exponential 32-level DAG (must finish fast), cyclic pointer pair
    // (must succeed), and BIND(C) type-name / field-name mismatches (must fail).
    {
        let mut dag = String::from("!BADC_F90_MOD v1\nMODULE dos_mod\nIMPLICIT NONE\n");
        for i in 0..31 {
            dag.push_str(&format!("TYPE {i} t{i} 0 1 m t{i}\n"));
            for k in 0..4 {
                dag.push_str(&format!("FIELD f{k} 0 1 T{}\n", i + 1));
            }
            dag.push_str("ENDTYPE\n");
        }
        dag.push_str("TYPE 31 t31 0 1 m t31\nFIELD x 0 0 I4\nENDTYPE\n");
        for i in 0..31 {
            let id = 32 + i;
            dag.push_str(&format!("TYPE {id} __dep_{id} 0 1 m2 t{i}\n"));
            for k in 0..4 {
                dag.push_str(&format!("FIELD f{k} 0 1 T{}\n", id + 1));
            }
            dag.push_str("ENDTYPE\n");
        }
        dag.push_str("TYPE 63 __dep_63 0 1 m2 t31\nFIELD x 0 0 I4\nENDTYPE\n");
        dag.push_str("TYPE 64 wrap 0 0 m wrap\nFIELD f 0 0 T0 | U 32 4 N N N N\nENDTYPE\n");
        assert!(
            modfile::deserialize_mod(&dag).is_some(),
            "32-level compatible BIND(C) DAG .mod should deserialize quickly and succeed"
        );

        let cyclic_ok = "\
!BADC_F90_MOD v1
MODULE cyc_mod
IMPLICIT NONE
TYPE 0 node 0 1 m1 node
FIELD v 0 0 I4
FIELD next 0 1 T0
ENDTYPE
TYPE 1 __dep_1 0 1 m2 node
FIELD v 0 0 I4
FIELD next 0 1 T1
ENDTYPE
TYPE 2 holder 0 0 m1 holder
FIELD h 0 0 T0 | U 1 2 I 4 7 N
ENDTYPE
";
        assert!(
            modfile::deserialize_mod(cyclic_ok).is_some(),
            "compatible cyclic BIND(C) pointer types should deserialize"
        );

        let bind_name_mismatch = "\
!BADC_F90_MOD v1
MODULE bad_bind_mod
IMPLICIT NONE
TYPE 0 a 0 1 m a
FIELD x 0 0 I4
ENDTYPE
TYPE 1 b 0 1 m b
FIELD x 0 0 I4
ENDTYPE
TYPE 2 c 0 0 m c
FIELD f 0 0 T0 | U 1 1 I 4 0
ENDTYPE
";
        assert!(
            modfile::deserialize_mod(bind_name_mismatch).is_none(),
            "BIND(C) type-name mismatch must be rejected"
        );

        let field_name_mismatch = "\
!BADC_F90_MOD v1
MODULE bad_field_mod
IMPLICIT NONE
TYPE 0 a 1 0 m a
FIELD x 0 0 I4
ENDTYPE
TYPE 1 __dep_1 1 0 m2 a
FIELD y 0 0 I4
ENDTYPE
TYPE 2 c 0 0 m c
FIELD f 0 0 T0 | U 1 1 I 4 0
ENDTYPE
";
        assert!(
            modfile::deserialize_mod(field_name_mismatch).is_none(),
            "SEQUENCE field-name mismatch must be rejected"
        );
    }

    // P2-6: Deeply nested empty array constructor (depth 22) must not trigger 2^d blowup.
    {
        let mut nested = String::from("[(1, i = 1, 0)]");
        for _ in 0..22 {
            nested = format!("[{nested}]");
        }
        let src = format!(
            "program p\n  integer, parameter :: a(0) = {nested}\n  if (size(a) /= 0) stop 1\nend program\n"
        );
        let file = parse(&src, SourceForm::Free).expect("parse nested empty ArrayCtor");
        let res = analyze_units(
            &[SourceUnit {
                file_name: String::from("r25_nested.f90"),
                external_only: false,
                file,
            }],
            SemaOptions::default(),
        );
        assert!(
            res.is_ok(),
            "depth-22 nested empty ArrayCtor failed: {res:?}"
        );
    }

    // Full runtime execution covering P2-2 (valid POINTER, INTENT(IN) target mutations &
    // INTENT(IN), TARGET pointer viewing), P2-9 (BLOCK-local DATA shadowing result), P2-10
    // (MAX keyword args), and all 8 Partition 3 IRGen fixes (P3-1 .. P3-8).
    let exec_src = r#"
module r25_mod
  implicit none
  type :: r25_box
    integer :: tag = 0
    integer, allocatable :: v(:)
  end type r25_box

  type :: r25_opt_box
    integer, allocatable :: val
    type(r25_box), allocatable :: sub
  end type r25_opt_box

  type :: r25_node
    integer :: val = 0
    type(r25_node), allocatable :: next
  end type r25_node

  type :: r25_cell
    integer :: n = 0
  end type r25_cell

  type :: r25_row
    integer :: vals(3) = 0
  end type r25_row

  type :: r25_slot
    integer :: flag = 0
    integer :: sumv = 0
  end type r25_slot

  interface assignment(=)
    module procedure assign_box_val
    module procedure assign_box_f32
    module procedure assign_cell_from_arr
    module procedure assign_arr_expl
    module procedure assign_slot_ptr_scal
    module procedure assign_slot_ptr_arr
    module procedure assign_slot_ptr_char
  end interface

contains
  ! P3-1: ELEMENTAL defined assignment with VALUE derived (allocatable comp) & VALUE REAL(4).
  elemental subroutine assign_box_val(lhs, rhs)
    type(r25_box), intent(out) :: lhs
    type(r25_box), value :: rhs
    lhs%tag = rhs%tag + 50
    if (allocated(rhs%v)) then
      allocate(lhs%v(size(rhs%v)))
      lhs%v = rhs%v + 1
    end if
  end subroutine assign_box_val

  elemental subroutine assign_box_f32(lhs, rhs)
    type(r25_box), intent(out) :: lhs
    real(4), value :: rhs
    lhs%tag = int(rhs * 10.0_4)
  end subroutine assign_box_f32

  ! P3-3: Non-elemental defined assignment with scalar LHS and 1D array RHS.
  subroutine assign_cell_from_arr(lhs, rhs)
    type(r25_cell), intent(out) :: lhs
    integer, intent(in) :: rhs(:)
    lhs%n = sum(rhs)
  end subroutine assign_cell_from_arr

  ! P3-4: Non-elemental defined assignment with explicit-shape 1D dummies (needs copy-in/out).
  subroutine assign_arr_expl(lhs, rhs)
    type(r25_row), intent(inout) :: lhs(2)
    integer, intent(in) :: rhs(3)
    lhs(1)%vals = rhs
    lhs(2)%vals = rhs * 2
  end subroutine assign_arr_expl

  ! P3-5: Non-elemental defined assignment with POINTER, INTENT(IN) scalar/array RHS.
  subroutine assign_slot_ptr_scal(lhs, rhs)
    type(r25_slot), intent(out) :: lhs
    integer, pointer, intent(in) :: rhs
    if (associated(rhs)) then
      lhs%flag = 1
      lhs%sumv = rhs
    else
      lhs%flag = 0
      lhs%sumv = -7
    end if
  end subroutine assign_slot_ptr_scal

  subroutine assign_slot_ptr_arr(lhs, rhs)
    type(r25_slot), intent(out) :: lhs
    integer, pointer, intent(in) :: rhs(:)
    if (associated(rhs)) then
      lhs%flag = 2
      lhs%sumv = sum(rhs)
    else
      lhs%flag = 0
      lhs%sumv = -9
    end if
  end subroutine assign_slot_ptr_arr

  subroutine assign_slot_ptr_char(lhs, rhs)
    type(r25_slot), intent(out) :: lhs
    character(len=:), pointer, intent(in) :: rhs
    if (associated(rhs)) then
      lhs%flag = 3
      lhs%sumv = len(rhs) + ichar(rhs(1:1))
    else
      lhs%flag = 0
      lhs%sumv = -13
    end if
  end subroutine assign_slot_ptr_char

  function make_box(k) result(b)
    integer, intent(in) :: k
    type(r25_box) :: b
    b%tag = k * 10
    allocate(b%v(2))
    b%v = [k, k + 1]
  end function make_box

  function make_opt_box(fill) result(ob)
    logical, intent(in) :: fill
    type(r25_opt_box) :: ob
    if (fill) then
      allocate(ob%val)
      ob%val = 88
      allocate(ob%sub)
      ob%sub%tag = 99
      allocate(ob%sub%v(2))
      ob%sub%v = [5, 6]
    end if
  end function make_opt_box

  integer function read_opt_int(x)
    integer, intent(in), optional :: x
    if (present(x)) then
      read_opt_int = x
    else
      read_opt_int = -11
    end if
  end function read_opt_int

  integer function read_opt_box(b)
    type(r25_box), intent(in), optional :: b
    if (present(b)) then
      read_opt_box = b%tag + sum(b%v)
    else
      read_opt_box = -22
    end if
  end function read_opt_box

  ! P2-2: Valid ISO F2003 target mutations through POINTER, INTENT(IN) and viewing INTENT(IN), TARGET.
  subroutine mutate_ptr_intent_in(p, mat, acc)
    integer, pointer, intent(in) :: p
    integer, target, intent(in) :: mat(2, 3)
    integer, intent(out) :: acc
    integer, pointer :: row(:)
    integer, allocatable :: tmp(:)
    character(len=16) :: buf
    integer :: s, vals(2)
    s = 0
    do p = 1, 3
      s = s + p
    end do
    allocate(tmp(2), stat=p)
    if (p /= 0) stop 1
    deallocate(tmp)
    write(buf, '(I3)', iostat=p) 42
    if (p /= 0) stop 2
    vals = [10, 20]
    write(buf, *) (vals(p), p = 1, 2)
    p = 77
    row => mat(2, :)
    acc = s + sum(row)
  end subroutine mutate_ptr_intent_in

  ! P2-9: BLOCK-local DATA variable shadowing function result name is legal.
  integer function block_shadow_res(x) result(r)
    integer, intent(in) :: x
    r = x
    block
      integer :: r
      data r / 30 /
      r = r + 1
      if (r /= 31) stop 3
    end block
  end function block_shadow_res
end module r25_mod

program r25_all
  use r25_mod
  implicit none
  integer, target :: tgt = 0, mat(2, 3), pt_val = 12, pt_arr(3) = [3, 4, 5]
  character(len=4), target :: pt_ch = 'ABCD'
  integer, pointer :: p => null(), np => null(), ap(:) => null(), nap(:) => null()
  character(len=:), pointer :: cp => null(), ncp => null()
  integer :: i, acc, a5(5), b5(5), src6(6)
  real(4) :: f32(3), f32_a(5), f32_b(5)
  type(r25_box) :: bx(3), b_dst(3)
  type(r25_cell) :: cells(2)
  type(r25_row) :: grid(2, 2)
  type(r25_slot) :: slots(2)
  type(r25_node), allocatable :: head
  integer, allocatable :: self_s, self_a(:)

  ! 1. P2-2 & P2-9 & P2-10 valid cases.
  p => tgt
  mat = reshape([1, 4, 2, 5, 3, 6], [2, 3])
  call mutate_ptr_intent_in(p, mat, acc)
  if (tgt /= 77 .or. acc /= 21) stop 4
  if (block_shadow_res(5) /= 5) stop 5
  if (max(a2=9, a1=3, a4=7) /= 9) stop 6

  ! 2. P3-1 & P3-6: FORALL elemental VALUE derived + VALUE REAL(4) + owned derived scalar temp.
  do i = 1, 3
    bx(i) = make_box(i)
  end do
  forall (i = 2:3)
    bx(i) = bx(i - 1)
  end forall
  if (bx(1)%tag /= 60 .or. bx(2)%tag /= 110 .or. bx(3)%tag /= 120) stop 7
  if (any(bx(2)%v /= [3, 4]) .or. any(bx(3)%v /= [4, 5])) stop 8
  f32 = [1.5_4, 2.5_4, 3.5_4]
  forall (i = 1:3)
    b_dst(i) = f32(i)
  end forall
  if (b_dst(1)%tag /= 15 .or. b_dst(2)%tag /= 25 .or. b_dst(3)%tag /= 35) stop 9
  ! P3-2 Case 1: elemental array FORALL with offset owned RHS temp section.
  f32_a = [1.0_4, 2.0_4, 3.0_4, 4.0_4, 5.0_4]
  f32_b = [0.5_4, 0.5_4, 0.5_4, 0.5_4, 0.5_4]
  forall (i = 1:1)
    b_dst(:) = (f32_a + f32_b)(2:4)
  end forall
  if (b_dst(1)%tag /= 25 .or. b_dst(2)%tag /= 35 .or. b_dst(3)%tag /= 45) stop 30
  forall (i = 1:3)
    b_dst(i) = make_box(i + 2)
  end forall
  if (b_dst(1)%tag /= 80 .or. b_dst(3)%tag /= 100 .or. any(b_dst(3)%v /= [6, 7])) stop 10

  ! 3. P3-2 & P3-3: FORALL non-elemental scalar LHS + array RHS (including offset owned temp section).
  a5 = [1, 2, 3, 4, 5]
  b5 = [10, 20, 30, 40, 50]
  forall (i = 1:2)
    cells(i) = mat(i, :)
  end forall
  if (cells(1)%n /= 6 .or. cells(2)%n /= 15) stop 11
  forall (i = 1:2)
    cells(i) = (a5 + b5)(i + 1 : i + 3)
  end forall
  if (cells(1)%n /= 99 .or. cells(2)%n /= 132) stop 12

  ! 4. P3-4: FORALL non-elemental explicit-shape array LHS (strided) & strided owned temp RHS.
  src6 = [1, 2, 3, 4, 5, 6]
  forall (i = 1:2)
    grid(i, :) = (src6 + i)(1:6:2)
  end forall
  if (any(grid(1, 1)%vals /= [2, 4, 6]) .or. any(grid(1, 2)%vals /= [4, 8, 12])) stop 13
  if (any(grid(2, 1)%vals /= [3, 5, 7]) .or. any(grid(2, 2)%vals /= [6, 10, 14])) stop 14

  ! 5. P3-5: FORALL non-elemental POINTER, INTENT(IN) scalar/array RHS (associated & NULL).
  p => pt_val
  ap => pt_arr
  forall (i = 1:2)
    slots(i) = p
  end forall
  if (slots(1)%flag /= 1 .or. slots(1)%sumv /= 12 .or. slots(2)%sumv /= 12) stop 15
  forall (i = 1:2)
    slots(i) = np
  end forall
  if (slots(1)%flag /= 0 .or. slots(1)%sumv /= -7 .or. slots(2)%sumv /= -7) stop 16
  forall (i = 1:2)
    slots(i) = ap
  end forall
  if (slots(1)%flag /= 2 .or. slots(1)%sumv /= 12 .or. slots(2)%sumv /= 12) stop 17
  forall (i = 1:2)
    slots(i) = nap
  end forall
  if (slots(1)%flag /= 0 .or. slots(1)%sumv /= -9 .or. slots(2)%sumv /= -9) stop 18
  forall (i = 1:1)
    slots(i) = null(np)
  end forall
  if (slots(1)%flag /= 0 .or. slots(1)%sumv /= -7) stop 19
  cp => pt_ch
  forall (i = 1:2)
    slots(i) = cp
  end forall
  if (slots(1)%flag /= 3 .or. slots(1)%sumv /= 4 + ichar('A')) stop 31
  forall (i = 1:2)
    slots(i) = ncp
  end forall
  if (slots(1)%flag /= 0 .or. slots(1)%sumv /= -13) stop 32

  ! 6. P3-7: MOVE_ALLOC(head%next, head) linked-list pop and MOVE_ALLOC(x, x) self-move.
  allocate(head)
  head%val = 100
  allocate(head%next)
  head%next%val = 200
  allocate(head%next%next)
  head%next%next%val = 300
  call move_alloc(head%next, head)
  if (.not. allocated(head) .or. head%val /= 200) stop 20
  if (.not. allocated(head%next) .or. head%next%val /= 300) stop 21
  call move_alloc(head%next, head)
  if (.not. allocated(head) .or. head%val /= 300 .or. allocated(head%next)) stop 22
  call move_alloc(head%next, head)
  if (allocated(head)) stop 23
  allocate(self_s)
  self_s = 55
  call move_alloc(self_s, self_s)
  if (allocated(self_s)) stop 24
  allocate(self_a(3))
  self_a = [7, 8, 9]
  call move_alloc(self_a, self_a)
  if (allocated(self_a)) stop 25

  ! 7. P3-8: Unallocated/allocated scalar & derived ALLOCATABLE fields of function temps to OPTIONAL.
  if (read_opt_int(make_opt_box(.false.)%val) /= -11) stop 26
  if (read_opt_int(make_opt_box(.true.)%val) /= 88) stop 27
  if (read_opt_box(make_opt_box(.false.)%sub) /= -22) stop 28
  if (read_opt_box(make_opt_box(.true.)%sub) /= 110) stop 29

  stop 255
end program r25_all
"#;
    assert_eq!(run_all(exec_src), 255);
}

#[test]
fn adversarial_round26_sema_modfile_and_irgen() {
    let invalid_cases: Vec<(&str, String)> = vec![
        // P2-1: Invalid BIND(C, NAME="...") labels.
        (
            "BIND(C) name with embedded space",
            String::from(
                "module m\n  use iso_c_binding\n  integer(c_int), bind(c, name=\"a b\") :: v\nend module\n",
            ),
        ),
        (
            "BIND(C) name starting with digit",
            String::from("subroutine s() bind(c, name=\"1bad\")\nend subroutine\n"),
        ),
        // P2-3: Illegal ArrayCtor type-spec lengths and undeclared dynamic length.
        (
            "ArrayCtor CHARACTER(LEN=*)",
            String::from(
                "program p\n  character(len=2) :: a(1)\n  a = [character(len=*) :: 'ab']\nend program\n",
            ),
        ),
        (
            "ArrayCtor CHARACTER(LEN=:)",
            String::from(
                "program p\n  character(len=2) :: a(1)\n  a = [character(len=:) :: 'ab']\nend program\n",
            ),
        ),
        (
            "ArrayCtor undeclared dynamic length under IMPLICIT NONE",
            String::from(
                "program p\n  implicit none\n  character(len=:), allocatable :: a(:)\n  a = [character(len=undeclared) :: 'ab']\nend program\n",
            ),
        ),
        // P2-4: Subscripting scalar variables must not fall through to external or intrinsic calls.
        (
            "subscript assigned scalar variable",
            String::from("program p\n  integer :: x\n  x = 5\n  print *, x(1)\nend program\n"),
        ),
        (
            "subscript assigned scalar shadowing intrinsic SIN",
            String::from(
                "program p\n  real :: sin\n  sin = 2.0\n  print *, sin(1.0)\nend program\n",
            ),
        ),
        (
            "subscript scalar dummy argument",
            String::from(
                "subroutine s(x)\n  integer, intent(in) :: x\n  print *, x(1)\nend subroutine\n",
            ),
        ),
        (
            "subscript scalar module variable",
            String::from(
                "module m\n  integer :: g = 1\nend module\nprogram p\n  use m\n  print *, g(1)\nend program\n",
            ),
        ),
        (
            "subscript scalar CHARACTER with scalar index",
            String::from(
                "program p\n  character(len=5) :: s\n  s = 'abc'\n  print *, s(1)\nend program\n",
            ),
        ),
        // P2-5: MAX/MIN specific numeric names rejecting CHARACTER and 1-arg const MAX.
        (
            "const PARAMETER 1-arg MAX",
            String::from("program p\n  integer, parameter :: x = max(5)\nend program\n"),
        ),
        (
            "MAX0 on CHARACTER",
            String::from("program p\n  print *, max0('a', 'b')\nend program\n"),
        ),
        (
            "DMAX1 on CHARACTER",
            String::from("program p\n  print *, dmax1('x', 'y')\nend program\n"),
        ),
        // P2-6: WHERE CALL, FORALL illegal statements, duplicate FORALL index, zero stride.
        (
            "CALL elemental subroutine inside WHERE",
            String::from(
                "module m\ncontains\n  elemental subroutine touch(x)\n    integer, intent(inout) :: x\n    x = x + 1\n  end subroutine\nend module\nprogram p\n  use m\n  integer :: a(2) = [1, 2]\n  where (a > 0)\n    call touch(a)\n  end where\nend program\n",
            ),
        ),
        (
            "CALL inside FORALL",
            String::from(
                "program p\n  integer :: a(3) = [1, 2, 3], i\n  forall (i = 1:3)\n    call sub2(a(i), i)\n  end forall\ncontains\n  subroutine sub2(x, y)\n    integer, intent(inout) :: x\n    integer, intent(in) :: y\n    x = x + y\n  end subroutine\nend program\n",
            ),
        ),
        (
            "PRINT inside FORALL",
            String::from(
                "program p\n  integer :: a(3) = [1, 2, 3], i\n  forall (i = 1:3)\n    print *, a(i)\n  end forall\nend program\n",
            ),
        ),
        (
            "duplicate FORALL index variable",
            String::from(
                "program p\n  integer :: a(3), i\n  forall (i = 1:2, i = 1:3)\n    a(i) = i\n  end forall\nend program\n",
            ),
        ),
        (
            "zero FORALL stride",
            String::from(
                "program p\n  integer :: a(3), i\n  forall (i = 1:3:0)\n    a(i) = i\n  end forall\nend program\n",
            ),
        ),
        // P2-7: Parenthesized actuals and non-elemental vector-subscript actuals.
        (
            "parenthesized actual to INTENT(INOUT)",
            String::from(
                "program p\n  integer :: x = 1\n  call set_s((x))\ncontains\n  subroutine set_s(v)\n    integer, intent(inout) :: v\n    v = 99\n  end subroutine\nend program\n",
            ),
        ),
        (
            "parenthesized actual to ALLOCATABLE dummy",
            String::from(
                "program p\n  integer, allocatable :: a(:)\n  call take_a((a))\ncontains\n  subroutine take_a(v)\n    integer, allocatable, intent(in) :: v(:)\n  end subroutine\nend program\n",
            ),
        ),
        (
            "parenthesized actual to POINTER dummy",
            String::from(
                "program p\n  integer, pointer :: q => null()\n  call take_p((q))\ncontains\n  subroutine take_p(v)\n    integer, pointer :: v\n  end subroutine\nend program\n",
            ),
        ),
        (
            "parenthesized actual to POINTER INTENT(IN) dummy",
            String::from(
                "program p\n  integer, target :: x = 1\n  call take_pin((x))\ncontains\n  subroutine take_pin(v)\n    integer, pointer, intent(in) :: v\n  end subroutine\nend program\n",
            ),
        ),
        (
            "parenthesized NULL() to OPTIONAL dummy",
            String::from(
                "program p\n  call take_opt((null()))\ncontains\n  subroutine take_opt(v)\n    integer, optional :: v\n  end subroutine\nend program\n",
            ),
        ),
        (
            "vector-subscripted actual to non-elemental INTENT(INOUT)",
            String::from(
                "program p\n  integer :: a(4) = [1, 2, 3, 4], idx(2) = [3, 1]\n  call set_a(a(idx))\ncontains\n  subroutine set_a(v)\n    integer, intent(inout) :: v(2)\n    v = [8, 9]\n  end subroutine\nend program\n",
            ),
        ),
        // P2-8: NULL() in non-const init & I/O controls, KIND(NULL())/RADIX/HUGE/EPSILON/TINY errors.
        (
            "non-const local init with NULL(q)",
            String::from(
                "program p\n  integer, pointer :: q\n  integer :: x = null(q)\nend program\n",
            ),
        ),
        (
            "BLOCK local init with NULL(q)",
            String::from(
                "program p\n  integer, pointer :: q\n  block\n    integer :: x = null(q)\n  end block\nend program\n",
            ),
        ),
        (
            "OPEN with NULL(q) unit and file",
            String::from(
                "program p\n  integer, pointer :: q\n  open(unit=null(q), file=null(q))\nend program\n",
            ),
        ),
        (
            "OPEN with non-INTEGER unit",
            String::from("program p\n  open(unit='abc', file='x.dat')\nend program\n"),
        ),
        (
            "OPEN with non-CHARACTER file",
            String::from("program p\n  open(unit=10, file=123)\nend program\n"),
        ),
        (
            "KIND(NULL()) without MOLD in PARAMETER",
            String::from("program p\n  integer, parameter :: k = kind(null())\nend program\n"),
        ),
        (
            "RADIX on CHARACTER in PARAMETER",
            String::from("program p\n  integer, parameter :: r = radix('abc')\nend program\n"),
        ),
        (
            "KIND on derived type",
            String::from(
                "program p\n  type :: t\n    integer :: a\n  end type\n  type(t) :: x\n  print *, kind(x)\nend program\n",
            ),
        ),
        (
            "HUGE on CHARACTER must not fall through to external call",
            String::from("program p\n  print *, huge('abc')\nend program\n"),
        ),
        (
            "EPSILON on INTEGER must not fall through to external call",
            String::from("program p\n  print *, epsilon(1)\nend program\n"),
        ),
        (
            "TINY on INTEGER must not fall through to external call",
            String::from("program p\n  print *, tiny(1)\nend program\n"),
        ),
        // P2-9: BLOCK PROCEDURE validation and F2008 C807 forbidden declarations.
        (
            "BLOCK invalid PROCEDURE array/allocatable",
            String::from(
                "program p\n  block\n    procedure(), allocatable :: bad(5)\n  end block\nend program\n",
            ),
        ),
        (
            "BLOCK forbidden COMMON",
            String::from("program p\n  block\n    common /c/ a(4)\n  end block\nend program\n"),
        ),
        (
            "BLOCK forbidden EQUIVALENCE",
            String::from(
                "program p\n  block\n    integer :: x, y\n    equivalence (x, y)\n  end block\nend program\n",
            ),
        ),
        (
            "BLOCK forbidden INTENT",
            String::from(
                "program p\n  block\n    integer :: z\n    intent(in) :: z\n  end block\nend program\n",
            ),
        ),
        (
            "BLOCK forbidden IMPLICIT NONE",
            String::from("program p\n  block\n    implicit none\n  end block\nend program\n"),
        ),
        // P2-10: Standalone ALLOCATABLE/DIMENSION on PROCEDURE/EXTERNAL and non-pointer PROCEDURE result.
        (
            "module PROCEDURE with standalone ALLOCATABLE",
            String::from("module m\n  procedure() :: fp\n  allocatable :: fp\nend module\n"),
        ),
        (
            "module PROCEDURE with standalone DIMENSION",
            String::from("module m\n  procedure() :: fp\n  dimension :: fp(5)\nend module\n"),
        ),
        (
            "module EXTERNAL with standalone ALLOCATABLE",
            String::from("module m\n  external :: fp\n  allocatable :: fp\nend module\n"),
        ),
        (
            "proc PROCEDURE with standalone ALLOCATABLE",
            String::from(
                "subroutine s()\n  procedure() :: fp\n  allocatable :: fp\nend subroutine\n",
            ),
        ),
        (
            "proc EXTERNAL with standalone DIMENSION",
            String::from(
                "subroutine s()\n  external :: fp\n  dimension :: fp(5)\nend subroutine\n",
            ),
        ),
        (
            "non-pointer PROCEDURE function result",
            String::from("function bad() result(r)\n  procedure() :: r\nend function\n"),
        ),
        // P2-11: ALLOCATE(type_spec :: obj) validation.
        (
            "ALLOCATE mismatched type_spec REAL for INTEGER",
            String::from(
                "program p\n  integer, allocatable :: x\n  allocate(real :: x)\nend program\n",
            ),
        ),
        (
            "ALLOCATE nonexistent derived type_spec",
            String::from(
                "program p\n  integer, allocatable :: x\n  allocate(type(no_such_type) :: x)\nend program\n",
            ),
        ),
        (
            "ALLOCATE CHARACTER(LEN=*) type_spec",
            String::from(
                "program p\n  character(len=:), allocatable :: s\n  allocate(character(len=*) :: s)\nend program\n",
            ),
        ),
        (
            "ALLOCATE CHARACTER(LEN=:) type_spec",
            String::from(
                "program p\n  character(len=:), allocatable :: s\n  allocate(character(len=:) :: s)\nend program\n",
            ),
        ),
        (
            "ALLOCATE mismatched constant CHARACTER length",
            String::from(
                "program p\n  character(len=3), allocatable :: s\n  allocate(character(len=5) :: s)\nend program\n",
            ),
        ),
        // P2-12: ALLOCATABLE/POINTER deferred-shape with lower bound.
        (
            "ALLOCATABLE array with lower bound",
            String::from("program p\n  integer, allocatable :: a(0:)\nend program\n"),
        ),
        (
            "POINTER array with lower bound",
            String::from("program p\n  integer, pointer :: q(2:)\nend program\n"),
        ),
        // P2-13: Duplicate dummies, RESULT colliding with dummy, VALUE + INTENT(OUT/INOUT).
        (
            "duplicate dummy parameter",
            String::from("subroutine s(x, x)\n  integer :: x\nend subroutine\n"),
        ),
        (
            "RESULT collides with dummy parameter",
            String::from(
                "integer function f(x) result(x)\n  integer :: x\n  x = 1\nend function\n",
            ),
        ),
        (
            "function name collides with dummy without RESULT",
            String::from("integer function f(f)\n  integer :: f\n  f = 1\nend function\n"),
        ),
        (
            "VALUE with INTENT(OUT)",
            String::from(
                "subroutine s(x)\n  integer, value, intent(out) :: x\n  x = 1\nend subroutine\n",
            ),
        ),
        (
            "VALUE with INTENT(INOUT)",
            String::from(
                "subroutine s(x)\n  integer, value, intent(inout) :: x\n  x = 1\nend subroutine\n",
            ),
        ),
        // P2-14: Statement function triplet, keyword, alt-return.
        (
            "statement function with triplet arg",
            String::from(
                "program p\n  integer :: f, x\n  f(x) = x + 1\n  print *, f(1:3)\nend program\n",
            ),
        ),
        (
            "statement function with keyword arg",
            String::from(
                "program p\n  integer :: f, x\n  f(x) = x + 1\n  print *, f(x=2)\nend program\n",
            ),
        ),
        // P2-15: C_LOC, C_ASSOCIATED, TRIM, REPEAT, TRANSFER, SHAPE, TRANSPOSE, SPREAD, MAXLOC BACK=.
        (
            "C_LOC on non-variable expression",
            String::from(
                "program p\n  use iso_c_binding\n  type(c_ptr) :: cp\n  cp = c_loc(1 + 2)\nend program\n",
            ),
        ),
        (
            "C_LOC on parenthesized variable",
            String::from(
                "program p\n  use iso_c_binding\n  integer, target :: x = 1\n  type(c_ptr) :: cp\n  cp = c_loc((x))\nend program\n",
            ),
        ),
        (
            "C_ASSOCIATED on non-C_PTR",
            String::from(
                "program p\n  use iso_c_binding\n  print *, c_associated(42)\nend program\n",
            ),
        ),
        (
            "TRIM on CHARACTER array",
            String::from(
                "program p\n  character(len=4) :: a(2) = ['a   ', 'b   ']\n  print *, trim(a)\nend program\n",
            ),
        ),
        (
            "REPEAT with non-INTEGER NCOPIES",
            String::from("program p\n  print *, repeat('a', 'b')\nend program\n"),
        ),
        (
            "TRANSFER missing MOLD",
            String::from("program p\n  print *, transfer(1)\nend program\n"),
        ),
        (
            "TRANSFER non-INTEGER SIZE",
            String::from("program p\n  print *, transfer(1, 2, 'bad')\nend program\n"),
        ),
        (
            "SHAPE missing SOURCE",
            String::from("program p\n  print *, shape()\nend program\n"),
        ),
        (
            "TRANSPOSE missing MATRIX",
            String::from("program p\n  print *, transpose()\nend program\n"),
        ),
        (
            "SPREAD missing SOURCE",
            String::from("program p\n  print *, spread(dim=1, ncopies=2)\nend program\n"),
        ),
        (
            "SPREAD DIM out of range",
            String::from(
                "program p\n  integer :: a(2) = [1, 2]\n  print *, spread(a, dim=3, ncopies=2)\nend program\n",
            ),
        ),
        (
            "MAXLOC non-LOGICAL BACK",
            String::from(
                "program p\n  integer :: a(2) = [1, 2]\n  print *, maxloc(a, back=1)\nend program\n",
            ),
        ),
    ];

    for (desc, src) in &invalid_cases {
        let file = parse(src, SourceForm::Free)
            .unwrap_or_else(|e| panic!("parse failed for {desc}: {e:?}"));
        let res = analyze_units(
            &[SourceUnit {
                file_name: String::from("r26_bad.f90"),
                external_only: false,
                file,
            }],
            SemaOptions::default(),
        );
        assert!(
            res.is_err(),
            "expected sema error for `{desc}`, but compiled cleanly:\n{src}"
        );
    }

    // P2-1 & P2-2: .mod roundtrip with trimmed/empty BIND(C, NAME="...") and local derived type
    // inside a module INTERFACE body (`dt.module == None` serialized as "-").
    {
        let mod_src = r#"
module r26_mod_rt
  use iso_c_binding
  implicit none
  type :: t
    integer :: a
  end type t
  integer(c_int), bind(c, name="  r26_var  ") :: v
  integer(c_int), bind(c, name="") :: v2
  interface
    subroutine ext_local_t(x)
      type :: t
        sequence
        real :: b
      end type t
      type(t) :: x
    end subroutine ext_local_t
  end interface
contains
  integer(c_int) function f() bind(c, name="  r26_fn  ")
    f = 1
  end function f
end module r26_mod_rt
"#;
        let file = parse(mod_src, SourceForm::Free).expect("parse r26_mod_rt");
        let (_, mods) = analyze_units(
            &[SourceUnit {
                file_name: String::from("r26_mod_rt.f90"),
                external_only: false,
                file,
            }],
            SemaOptions::default(),
        )
        .expect("analyze r26_mod_rt");
        let m = &mods[0];
        assert_eq!(m.vars["v"].link_name, "r26_var");
        assert_eq!(m.vars["v2"].link_name, "__r26_mod_rt_MOD_v2");
        assert_eq!(m.procs["f"].link_name, "r26_fn");
        let encoded = modfile::serialize_mod(m);
        let decoded = modfile::deserialize_mod(&encoded)
            .expect("roundtrip .mod with BIND(C) whitespace/empty and INTERFACE local type");
        assert_eq!(decoded.vars["v"].link_name, "r26_var");
        assert_eq!(decoded.vars["v2"].link_name, "__r26_mod_rt_MOD_v2");
        assert_eq!(decoded.procs["f"].link_name, "r26_fn");

        // Import the deserialized .mod into a second compilation unit (must not conflict on `type :: t`).
        let user_src = r#"
program r26_use_rt
  use r26_mod_rt
  implicit none
  type(t) :: x
  x%a = f()
end program r26_use_rt
"#;
        let ufile = parse(user_src, SourceForm::Free).expect("parse r26_use_rt");
        let mut opts = SemaOptions::default();
        opts.external_modules.push(decoded);
        analyze_units(
            &[SourceUnit {
                file_name: String::from("r26_use_rt.f90"),
                external_only: false,
                file: ufile,
            }],
            opts,
        )
        .expect("import r26_mod_rt without derived-type conflict");

        // Crafted .mod rejections: empty PROC link_name (P2-1) and VALUE + INTENT(OUT) (P2-13).
        let bad_link = "\
!BADC_F90_MOD v1
MODULE bad_lnk
IMPLICIT NONE
PROC f f  F 0 1 1 0 0 - I4
ENDPROC
";
        assert!(
            modfile::deserialize_mod(bad_link).is_none(),
            "empty link_name in PROC must be rejected"
        );
        let bad_val_out = "\
!BADC_F90_MOD v1
MODULE bad_vo
IMPLICIT NONE
PROC s s __bad_vo_MOD_s S 0 0 1 0 0 - V
PARAM x 0 1 0 0 0 O I4
ENDPROC
";
        assert!(
            modfile::deserialize_mod(bad_val_out).is_none(),
            "VALUE + INTENT(OUT) in .mod must be rejected"
        );
    }

    // Full end-to-end runtime execution covering P3-1, P3-2, P3-3, P2-3, P2-5, and P2-9.
    let exec_src = r#"
module r26_mod
  implicit none
  type :: r26_box
    integer, allocatable :: v(:)
  end type r26_box

  type :: r26_lb_cell
    integer :: lb = 0
    integer :: ub = 0
  end type r26_lb_cell

  type :: r26_ptr_cell
    integer :: lb = 0
    integer :: ub = 0
  end type r26_ptr_cell

  abstract interface
    integer function r26_unary(x)
      integer, intent(in) :: x
    end function r26_unary
  end interface

  interface assignment(=)
    module procedure assign_lb_alloc
    module procedure assign_lb_ptr
  end interface
contains
  pure subroutine assign_lb_alloc(lhs, rhs)
    type(r26_lb_cell), intent(out) :: lhs
    integer, allocatable, intent(in) :: rhs(:)
    if (allocated(rhs)) then
      lhs%lb = lbound(rhs, 1)
      lhs%ub = ubound(rhs, 1)
    else
      lhs%lb = -99
      lhs%ub = -99
    end if
  end subroutine assign_lb_alloc

  pure subroutine assign_lb_ptr(lhs, rhs)
    type(r26_ptr_cell), intent(out) :: lhs
    integer, pointer, intent(in) :: rhs(:)
    if (associated(rhs)) then
      lhs%lb = lbound(rhs, 1)
      lhs%ub = ubound(rhs, 1)
    else
      lhs%lb = -88
      lhs%ub = -88
    end if
  end subroutine assign_lb_ptr

  ! P3-1a: PARAMETER array forwarded through INTENT(IN) assumed-shape -> INTENT(IN) explicit-shape.
  subroutine outer_ro(a, out_sum)
    integer, intent(in) :: a(:)
    integer, intent(out) :: out_sum
    call inner_ro(a, out_sum)
  end subroutine outer_ro

  subroutine inner_ro(x, out_sum)
    integer, intent(in) :: x(3)
    integer, intent(out) :: out_sum
    out_sum = sum(x)
  end subroutine inner_ro

  ! P3-1b: TARGET derived array slice passed to INTENT(IN) explicit-shape (no spurious copy-out).
  subroutine inner_box_in(y, out_sum)
    type(r26_box), intent(in) :: y(2)
    integer, intent(out) :: out_sum
    out_sum = sum(y(1)%v) + sum(y(2)%v)
  end subroutine inner_box_in

  ! P3-3: Unallocated / zero-length / non-empty deferred & dynamic CHARACTER returns to OPTIONAL.
  function make_def_char(mode) result(r)
    integer, intent(in) :: mode
    character(len=:), allocatable :: r
    if (mode == 1) then
      r = ''
    else if (mode == 2) then
      r = 'hi'
    end if
  end function make_def_char

  function make_dyn_char(n, do_alloc) result(r)
    integer, intent(in) :: n
    logical, intent(in) :: do_alloc
    character(len=n), allocatable :: r
    if (do_alloc) then
      allocate(r)
      r = 'abcd'
    end if
  end function make_dyn_char

  integer function check_opt_char(x)
    character(len=*), intent(in), optional :: x
    if (present(x)) then
      check_opt_char = 100 + len(x)
    else
      check_opt_char = -1
    end if
  end function check_opt_char

  integer function add_ten(x)
    integer, intent(in) :: x
    add_ten = x + 10
  end function add_ten
end module r26_mod

program r26_all
  use r26_mod
  implicit none
  integer, parameter :: c_ro(3) = [10, 20, 30]
  ! P2-5: const MAX/MIN with keywords and specific numeric conversions.
  integer, parameter :: p_max_kw = max(a2=9, a1=3, a3=7)
  real(8), parameter :: p_dmax = dmax1(1.0_8, 2.0_8)
  real(4), parameter :: p_amax0 = amax0(1, 5)
  integer, parameter :: p_max1 = max1(1.9, 3.7)

  type(r26_box), target :: boxes(2)
  integer, pointer :: ptr(:) => null()
  integer, target :: t_arr(-4:-2)
  type(r26_lb_cell) :: cells(2)
  type(r26_ptr_cell) :: pcells(1)
  character(len=:), allocatable :: ca(:)
  integer :: s, n, i

  ! 1. P2-5 constant MAX/MIN checks.
  if (p_max_kw /= 9 .or. abs(p_dmax - 2.0_8) > 1.0e-12_8) stop 1
  if (abs(p_amax0 - 5.0_4) > 1.0e-6_4 .or. p_max1 /= 3) stop 2

  ! 2. P3-1a: .rodata PARAMETER array -> INTENT(IN) assumed-shape -> INTENT(IN) explicit-shape.
  call outer_ro(c_ro, s)
  if (s /= 60) stop 3

  ! 3. P3-1b: TARGET derived array slice -> INTENT(IN) explicit-shape preserves ptr association/data.
  allocate(boxes(1)%v(-3:0))
  boxes(1)%v = [1, 2, 3, 4]
  allocate(boxes(2)%v(5:7))
  boxes(2)%v = [5, 6, 7]
  ptr => boxes(1)%v
  call inner_box_in(boxes(1:2), s)
  if (s /= 28) stop 4
  if (.not. associated(ptr, boxes(1)%v) .or. sum(ptr) /= 10) stop 5
  ptr(-3) = 99
  if (boxes(1)%v(-3) /= 99) stop 6

  ! 4. P3-2: FORALL defined assignment preserves non-1 LBOUND on ALLOCATABLE & POINTER array RHS.
  forall (i = 1:2)
    cells(i) = boxes(i)%v
  end forall
  if (cells(1)%lb /= -3 .or. cells(1)%ub /= 0 .or. cells(2)%lb /= 5 .or. cells(2)%ub /= 7) stop 7
  t_arr = [11, 22, 33]
  ptr => t_arr
  forall (i = 1:1)
    pcells(i) = ptr
  end forall
  if (pcells(1)%lb /= -4 .or. pcells(1)%ub /= -2) stop 8

  ! 5. P3-3: Unallocated/allocated deferred & dynamic CHARACTER returns passed to OPTIONAL.
  if (check_opt_char(make_def_char(0)) /= -1) stop 9
  if (check_opt_char(make_def_char(1)) /= 100) stop 10
  if (check_opt_char(make_def_char(2)) /= 102) stop 11
  if (check_opt_char(make_dyn_char(5, .false.)) /= -1) stop 12
  if (check_opt_char(make_dyn_char(5, .true.)) /= 105) stop 13

  ! 6. P2-3: [character(len=n) :: ...] dynamic length (non-empty and empty).
  n = 5
  ca = [character(len=n) :: 'ab', 'wxyz123']
  if (size(ca) /= 2 .or. len(ca) /= 5) stop 14
  if (ca(1) /= 'ab   ' .or. ca(2) /= 'wxyz1') stop 15
  ca = [character(len=n) ::]
  if (size(ca) /= 0 .or. len(ca) /= 5) stop 16

  ! 7. P2-9: Valid PROCEDURE pointer inside BLOCK.
  block
    procedure(r26_unary), pointer :: fp => null()
    if (associated(fp)) stop 17
    fp => add_ten
    if (.not. associated(fp) .or. fp(7) /= 17) stop 18
  end block

  stop 266
end program r26_all
"#;
    assert_eq!(run_all(exec_src), 266);
}
