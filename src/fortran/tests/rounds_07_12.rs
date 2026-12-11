//! Adversarial regression tests (Rounds 07-12) for the Fortran 90/77 frontend.

use super::*;
use crate::fortran::lexer::lex;
use crate::fortran::token::TokenKind;
use alloc::collections::BTreeMap;
use alloc::string::String;

#[test]
fn adversarial_round7_frontend_and_sema() {
    // 1. Exponential macro blowup fails with Phase::Preprocess error (no OOM).
    let blowup = concat!(
        "#define D(x) x x x x\n",
        "#define E(x) D(D(D(D(x))))\n",
        "#define F(x) E(E(E(x)))\n",
        "integer :: F(a)\n",
    );
    let pp_err = preprocess(
        blowup,
        &PreprocessOptions {
            enable_cpp: true,
            ..Default::default()
        },
    )
    .expect_err("exponential macro expansion must fail with size limit error");
    assert!(
        pp_err.iter().any(|d| d.phase == Phase::Preprocess),
        "expected Phase::Preprocess diagnostic, got {pp_err:?}"
    );

    // 2. OOM/overflow bounds in const_eval, DATA, PARAMETER, and EQUIVALENCE never panic/OOM.
    let huge_cases = [
        "program p\n  character(len=1048576), parameter :: big(1000) = 'x'\nend program p\n",
        "program p\n  character(len=1048576) :: big(1000)\n  parameter (big = 'x')\nend program p\n",
        "module m\n  character(len=1048576), parameter :: big(1000) = 'x'\nend module m\n",
        "program p\n  character(len=9223372036854775807_8) :: s\n  data s / 'a' /\nend program p\n",
        "program p\n  integer, parameter :: a(1) = reshape([1], [integer :: ])\nend program p\n",
        "program p\n  integer, parameter :: a(1) = reshape([1], [1,1,1,1,1,1,1,1,1,1,1,1,1,1,1,1])\nend program p\n",
    ];
    for bad in huge_cases {
        if let Ok(file) = parse(bad, SourceForm::Free) {
            let res = analyze_units(
                &[SourceUnit {
                    file_name: String::from("huge.f90"),
                    external_only: false,
                    file,
                }],
                SemaOptions::default(),
            );
            assert!(res.is_err(), "expected sema error for:\n{bad}");
        }
    }

    // 3. Named multi-index DO CONCURRENT, host EXTERNAL/INTRINSIC shadowing, explicit USE
    // shadowing, BLOCK default-init + DATA, and proc-name -> PROCEDURE, POINTER, INTENT(IN).
    let src = r#"
module m_r7_defs
  implicit none
  type :: mk
    integer :: v
  end type mk
  type :: box_d
    integer :: v = 99
  end type box_d
  abstract interface
    integer function iop_r7(x)
      integer, intent(in) :: x
    end function iop_r7
  end interface
contains
  integer function fv(x)
    integer, intent(in) :: x
    fv = x * 10
  end function fv

  integer function add_ten(x)
    integer, intent(in) :: x
    add_ten = x + 10
  end function add_ten

  subroutine invoke_ptr(fp, x, out)
    procedure(iop_r7), pointer, intent(in) :: fp
    integer, intent(in) :: x
    integer, intent(out) :: out
    out = fp(x)
  end subroutine invoke_ptr

  subroutine bind_ptr_out(fp)
    procedure(iop_r7), pointer, intent(out) :: fp
    fp => add_ten
  end subroutine bind_ptr_out
end module m_r7_defs

module m_r7_var
  implicit none
  integer :: sz_p = 7
end module m_r7_var

module m_r7_param
  implicit none
  integer, parameter :: sz_p = 2
contains
  integer function read_var_shadow()
    use m_r7_var, only: sz_p
    read_var_shadow = sz_p
  end function read_var_shadow
end module m_r7_param

integer function ext_host_fn(x)
  integer, intent(in) :: x
  ext_host_fn = x + 1
end function ext_host_fn

program r7_sema
  use m_r7_defs, only: box_d, iop_r7, add_ten, invoke_ptr, bind_ptr_out
  use m_r7_param, only: read_var_shadow
  implicit none
  integer, parameter :: mk = 99
  integer :: fv, i, j, cnt, acc, r1, r2, r3, host_delta
  integer, external :: ext_host_fn
  intrinsic :: sin
  procedure(iop_r7), pointer :: p_out => null()

  ! Named multi-index DO CONCURRENT: CYCLE (direct and from nested DO) advances current (i, j) pair.
  cnt = 0
  outer_dc: do concurrent (i = 1:3, j = 1:3)
    if (j == 2) cycle outer_dc
    cnt = cnt + 1
  end do outer_dc
  if (cnt /= 6) stop 1

  cnt = 0
  outer_dc2: do concurrent (i = 1:3, j = 1:2)
    block
      integer :: k
      do k = 1, 3
        if (i == 2 .and. k == 2) cycle outer_dc2
        cnt = cnt + 1
      end do
    end block
  end do outer_dc2
  ! i=1,3: 2*3=6 each (=12); i=2: j=1,2 each runs k=1 then cycles outer_dc2 (+2) => 14.
  if (cnt /= 14) stop 2

  ! Host EXTERNAL/INTRINSIC shadowed by internal local, dummy param, and BLOCK local.
  if (ext_host_fn(4) /= 5) stop 3
  if (child_shadow_ext(3.0) /= 10) stop 4
  block
    integer :: ext_host_fn
    ext_host_fn = 21
    if (ext_host_fn /= 21) stop 5
  end block

  ! Explicit USE derived type shadows outer PARAMETER, and USE proc shadows host variable.
  fv = 42
  if (mk /= 99 .or. fv /= 42) stop 6
  if (child_use_shadow() /= 55) stop 7

  ! USE runtime variable shadows module PARAMETER inside subprogram.
  if (read_var_shadow() /= 7) stop 8

  ! BLOCK-local derived type with default init + DATA keeps DATA and implicit SAVE.
  acc = 0
  do i = 1, 3
    block
      type(box_d) :: bd
      data bd%v / 10 /
      bd%v = bd%v + 1
      acc = bd%v
    end block
  end do
  if (acc /= 13) stop 9

  ! Passing module proc and host-capturing internal proc to PROCEDURE, POINTER, INTENT(IN).
  call invoke_ptr(add_ten, 5, r1)
  host_delta = 30
  call invoke_ptr(add_host, 5, r2)
  call bind_ptr_out(p_out)
  r3 = p_out(6)
  if (r1 /= 15 .or. r2 /= 35 .or. r3 /= 16) stop 10

  stop 71
contains
  integer function child_shadow_ext(sin)
    real, intent(in) :: sin
    integer :: ext_host_fn
    ext_host_fn = 7
    child_shadow_ext = ext_host_fn + int(sin)
  end function child_shadow_ext

  integer function child_use_shadow()
    use m_r7_defs, only: mk, fv
    type(mk) :: t
    t = mk(5)
    child_use_shadow = t%v + fv(5)
  end function child_use_shadow

  integer function add_host(x)
    integer, intent(in) :: x
    add_host = x + host_delta
  end function add_host
end program r7_sema
"#;
    assert_eq!(run_all(src), 71);
}

#[test]
fn adversarial_round7_irgen_and_io() {
    let src = r#"
module m_r7_ir
  implicit none
  type :: pt_r7
    integer :: x
    integer :: y
    character(len=5) :: tag
  end type pt_r7

  type :: box_arr
    integer, allocatable :: v(:)
  end type box_arr

  type :: ptr_box
    integer, pointer :: p => null()
  end type ptr_box

  type :: aptr_box
    integer, pointer :: p(:) => null()
  end type aptr_box
contains
  subroutine upper_mid_assumed(s)
    character(len=*), intent(inout) :: s(:)
    integer :: k
    do k = 1, size(s)
      if (s(k) == 'bcd') s(k) = 'BCD'
    end do
  end subroutine upper_mid_assumed

  subroutine upper_mid_explicit(s)
    character(len=*), intent(inout) :: s(2)
    s(1) = '123'
    s(2) = '456'
  end subroutine upper_mid_explicit

  subroutine check_latched_dims(n, a, out_ok)
    integer, intent(inout) :: n
    integer, intent(inout) :: a(n, 2)
    integer, intent(out) :: out_ok
    integer :: b(n, 2)
    integer :: m_sz
    ! Mutate spec variable n after entry; a and b must keep latched entry bounds (3, 2).
    n = 1
    b = 0
    b(3, 2) = 77
    a(3, 2) = a(3, 2) + b(3, 2)
    out_ok = 0
    if (size(a, 1) == 3 .and. size(b, 1) == 3 .and. a(3, 2) == 83 .and. b(3, 2) == 77) then
      m_sz = 4
      block
        integer :: blk_arr(m_sz, 2)
        m_sz = 1
        blk_arr = 0
        blk_arr(4, 2) = 91
        if (size(blk_arr, 1) == 4 .and. blk_arr(4, 2) == 91) out_ok = 1
      end block
    end if
  end subroutine check_latched_dims
end module m_r7_ir

program r7_irgen
  use m_r7_ir
  implicit none
  character(len=5) :: sa(2)
  character(len=3) :: sc(2)
  character(len=4) :: zstr(2), vstr(3)
  character(len=5) :: dyn_cast(2)
  character(len=5), allocatable :: fix_c, unalloc_c
  character(len=:), allocatable :: def_c
  integer :: n, ok, mat(3, 2), fmat(2, 3), idx(2), i
  type(pt_r7) :: pts(3)
  type(box_arr) :: boxes(2)
  integer, target :: t1, t2, ta1(2), ta2(2)
  type(ptr_box) :: pbs(2)
  type(aptr_box) :: apbs(2)
  character(len=32) :: line

  ! 1. Character array-section substrings: RHS read, LHS write, overlap, component, and call copy-out.
  sa = ['abcde', 'fghij']
  sc = sa(:)(2:4)
  if (sc(1) /= 'bcd' .or. sc(2) /= 'ghi') stop 1
  sa(:)(2:4) = sa(:)(1:3)
  if (sa(1) /= 'aabce' .or. sa(2) /= 'ffghj') stop 2
  sa = ['abcde', 'fghij']
  call upper_mid_assumed(sa(:)(2:4))
  if (sa(1) /= 'aBCDe' .or. sa(2) /= 'fghij') stop 3
  call upper_mid_explicit(sa(:)(2:4))
  if (sa(1) /= 'a123e' .or. sa(2) /= 'f456j') stop 4
  pts = [pt_r7(1, -1, 'alpha'), pt_r7(2, 5, 'bravo'), pt_r7(3, 9, 'delta')]
  sc = pts(1:2)%tag(2:4)
  if (sc(1) /= 'lph' .or. sc(2) /= 'rav') stop 5

  ! 2. Latched dim_exprs on explicit-shape dummy, automatic local, and BLOCK local.
  n = 3
  mat = reshape([1, 2, 3, 4, 5, 6], [3, 2])
  call check_latched_dims(n, mat, ok)
  if (ok /= 1 .or. n /= 1 .or. mat(3, 2) /= 83) stop 6

  ! 3. MOVE_ALLOC between fixed and deferred scalar CHARACTER allocatables.
  allocate(fix_c)
  fix_c = 'hello'
  call move_alloc(fix_c, def_c)
  if (allocated(fix_c) .or. .not. allocated(def_c)) stop 7
  if (len(def_c) /= 5 .or. def_c /= 'hello') stop 8
  call move_alloc(def_c, fix_c)
  if (allocated(def_c) .or. .not. allocated(fix_c) .or. fix_c /= 'hello') stop 9
  call move_alloc(unalloc_c, def_c)
  if (allocated(def_c)) stop 10

  ! 4. Zero-length constant substring in FORALL must not overwrite bytes.
  zstr = ['abcd', 'efgh']
  forall (i = 1:2)
    zstr(i)(4:2) = 'Z'
  end forall
  if (zstr(1) /= 'abcd' .or. zstr(2) /= 'efgh') stop 11

  ! 5. FORALL with allocatable-array components, vector-subscripted LHS, and PointerAssign.
  boxes(1)%v = [10, 20, 30]
  boxes(2)%v = [40, 50]
  forall (i = 1:2)
    boxes(i)%v = boxes(3 - i)%v
  end forall
  if (size(boxes(1)%v) /= 2 .or. any(boxes(1)%v /= [40, 50])) stop 12
  if (size(boxes(2)%v) /= 3 .or. any(boxes(2)%v /= [10, 20, 30])) stop 13

  idx = [3, 1]
  fmat(1, :) = [1, 2, 3]
  fmat(2, :) = [4, 5, 6]
  forall (i = 1:2)
    fmat(i, idx) = fmat(3 - i, idx)
  end forall
  if (any(fmat(1, :) /= [4, 2, 6]) .or. any(fmat(2, :) /= [1, 5, 3])) stop 14

  t1 = 11
  t2 = 22
  pbs(1)%p => t1
  pbs(2)%p => t2
  ta1 = [1, 2]
  ta2 = [3, 4]
  apbs(1)%p => ta1
  apbs(2)%p => ta2
  forall (i = 1:2)
    pbs(i)%p => pbs(3 - i)%p
    apbs(i)%p => apbs(3 - i)%p
  end forall
  if (pbs(1)%p /= 22 .or. pbs(2)%p /= 11) stop 15
  if (any(apbs(1)%p /= [3, 4]) .or. any(apbs(2)%p /= [1, 2])) stop 16

  ! 6. Component and substring of vector-subscripted array on LHS, WHERE, and READ.
  pts = [pt_r7(1, -1, 'alpha'), pt_r7(2, 5, 'bravo'), pt_r7(3, 9, 'delta')]
  pts(idx)%x = [100, 200]
  if (pts(3)%x /= 100 .or. pts(1)%x /= 200 .or. pts(2)%x /= 2) stop 17
  if (pts(3)%y /= 9 .or. pts(1)%y /= -1) stop 18
  where (pts(idx)%y > 0)
    pts(idx)%x = pts(idx)%x + 7
  end where
  if (pts(3)%x /= 107 .or. pts(1)%x /= 200) stop 19
  line = '333 444'
  read(line, *) pts(idx)%x
  if (pts(3)%x /= 333 .or. pts(1)%x /= 444 .or. pts(2)%x /= 2) stop 20
  vstr = ['aaaa', 'bbbb', 'cccc']
  vstr(idx)(2:3) = ['XY', 'ZW']
  if (vstr(3) /= 'cXYc' .or. vstr(1) /= 'aZWa' .or. vstr(2) /= 'bbbb') stop 21
  pts(idx)%tag(2:4) = ['111', '222']
  if (pts(3)%tag /= 'd111a' .or. pts(1)%tag /= 'a222a' .or. pts(2)%tag /= 'bravo') stop 23

  ! 7. Cast on dynamic-length CHARACTER array preserves dynamic element lengths.
  n = 3
  dyn_cast = [repeat('x', n), repeat('y', n)]
  if (dyn_cast(1) /= 'xxx  ' .or. dyn_cast(2) /= 'yyy  ') stop 22

  stop 72
end program r7_irgen
"#;
    assert_eq!(run_all(src), 72);
}

#[test]
fn adversarial_round8_frontend_and_sema() {
    let pp_opts = PreprocessOptions {
        enable_cpp: true,
        ..Default::default()
    };
    let tok_overflow = concat!(
        "#define A0 1+1\n",
        "#define A1 A0+A0\n",
        "#define A2 A1+A1\n",
        "#define A3 A2+A2\n",
        "#define A4 A3+A3\n",
        "#define A5 A4+A4\n",
        "#define A6 A5+A5\n",
        "#define A7 A6+A6\n",
        "#define A8 A7+A7\n",
        "#define A9 A8+A8\n",
        "#define A10 A9+A9\n",
        "#define A11 A10+A10\n",
        "#define A12 A11+A11\n",
        "#define A13 A12+A12\n",
        "#define A14 A13+A13\n",
        "#if (A14) == 0\n",
        "integer :: x\n",
        "#endif\n",
    );
    let err = preprocess(tok_overflow, &pp_opts)
        .expect_err("#if token overflow must fail instead of evaluating to 0");
    assert!(err.iter().any(|d| d.phase == Phase::Preprocess));

    let zero_exp = concat!(
        "#define F0()\n",
        "#define F1() F0() F0()\n",
        "#define F2() F1() F1()\n",
        "#define F3() F2() F2()\n",
        "#define F4() F3() F3()\n",
        "#define F5() F4() F4()\n",
        "#define F6() F5() F5()\n",
        "#define F7() F6() F6()\n",
        "#define F8() F7() F7()\n",
        "#define F9() F8() F8()\n",
        "#define F10() F9() F9()\n",
        "#define F11() F10() F10()\n",
        "#define F12() F11() F11()\n",
        "#define F13() F12() F12()\n",
        "#define F14() F13() F13()\n",
        "#define F15() F14() F14()\n",
        "#define F16() F15() F15()\n",
        "#define F17() F16() F16()\n",
        "#define F18() F17() F17()\n",
        "F18()\n",
    );
    let err = preprocess(zero_exp, &pp_opts).expect_err("zero-output macro bomb must hit step cap");
    assert!(err.iter().any(|d| d.phase == Phase::Preprocess));

    let mut drop_src = String::from(concat!(
        "#define A0 xxxxxxxxxxxxxxxx\n",
        "#define A1 A0 A0 A0 A0\n",
        "#define A2 A1 A1 A1 A1\n",
        "#define A3 A2 A2 A2 A2\n",
        "#define A4 A3 A3 A3 A3\n",
        "#define A5 A4 A4 A4 A4\n",
        "#define DROP(a) 1\n",
        "integer :: v = DROP(",
    ));
    for i in 0..400 {
        if i > 0 {
            drop_src.push(',');
        }
        drop_src.push_str("A5");
    }
    drop_src.push_str(")\n");
    let dropped = preprocess(&drop_src, &pp_opts)
        .expect("unused excess macro args must not be expanded or OOM");
    assert_eq!(dropped.trim(), "integer :: v = 1");

    let mut drop_used = String::from(concat!(
        "#define B0 xxxxxxxxxxxxxxxx\n",
        "#define B1 B0 B0 B0 B0\n",
        "#define B2 B1 B1 B1 B1\n",
        "#define B3 B2 B2 B2 B2\n",
        "#define B4 B3 B3 B3 B3\n",
        "#define B5 B4 B4 B4 B4\n",
        "#define B6 B5 B5 B5 B5\n",
        "#define KEEP(",
    ));
    for i in 0..80 {
        if i > 0 {
            drop_used.push(',');
        }
        drop_used.push_str(&alloc::format!("p{i}"));
    }
    drop_used.push_str(") 1\ninteger :: v = KEEP(");
    for i in 0..80 {
        if i > 0 {
            drop_used.push(',');
        }
        drop_used.push_str("B6");
    }
    drop_used.push_str(")\n");
    let err = preprocess(&drop_used, &pp_opts)
        .expect_err("cumulative expanded macro args exceeding budget must fail");
    assert!(err.iter().any(|d| d.phase == Phase::Preprocess));

    for bad_exit in [
        "program p\n  integer :: i\n  do concurrent (i = 1:3)\n    if (i == 2) exit\n  end do\nend program p\n",
        "program p\n  integer :: i, j\n  dc: do concurrent (i = 1:3)\n    do j = 1, 2\n      exit dc\n    end do\n  end do dc\nend program p\n",
    ] {
        let pe = parse(bad_exit, SourceForm::Free)
            .expect_err("EXIT leaving DO CONCURRENT must fail parse");
        assert!(pe.iter().any(|d| d.phase == Phase::Parse));
    }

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

    let mut fixed_if = String::from("      program p\n      logical a\n      ");
    for _ in 0..300 {
        fixed_if.push_str("if(a)");
    }
    fixed_if.push_str("a=.false.\n      end\n");
    let _ = parse(&fixed_if, SourceForm::Fixed { line_length: 0 });

    assert!(
        modfile::deserialize_mod(
            "!BADC_F90_MOD v1\nMODULE m\nCONST a A I4 1:9223372036854775807 0\n"
        )
        .is_none()
    );
    assert!(
        modfile::deserialize_mod(
            "!BADC_F90_MOD v1\nMODULE m\nCONST a A I4 1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1 1 I 4 0\n"
        )
        .is_none()
    );

    let oom_cases = [
        concat!(
            "program p\n",
            "  character(len=524288), parameter :: s = repeat('a', 524288)\n",
            "  character(len=1), parameter :: a(65536) = 'b'\n",
            "  character(len=524289), parameter :: c(65536) = a // s\n",
            "end program p\n",
        ),
        concat!(
            "program p\n",
            "  type :: big\n",
            "    character(len=1048576) :: s(100)\n",
            "  end type big\n",
            "  type(big), parameter :: b = big('x')\n",
            "end program p\n",
        ),
        concat!(
            "module m\n",
            "  character(len=1048576) :: big(1000)\n",
            "  parameter (big = 'x')\n",
            "end module m\n",
        ),
        concat!(
            "program p\n",
            "  block\n",
            "    character(len=1048576), parameter :: big(1000) = 'x'\n",
            "  end block\n",
            "end program p\n",
        ),
        concat!(
            "program p\n",
            "  block\n",
            "    character(len=1048576) :: big(1000)\n",
            "    parameter (big = 'x')\n",
            "  end block\n",
            "end program p\n",
        ),
        concat!(
            "program p\n",
            "  type :: big\n",
            "    integer :: a(100000000)\n",
            "  end type big\n",
            "  type(big) :: b\n",
            "  b = big(1)\n",
            "end program p\n",
        ),
    ];
    for bad in oom_cases {
        if let Ok(file) = parse(bad, SourceForm::Free) {
            let res = analyze_units(
                &[SourceUnit {
                    file_name: String::from("oom_r8.f90"),
                    external_only: false,
                    file,
                }],
                SemaOptions::default(),
            );
            assert!(res.is_err(), "expected sema error for:\n{bad}");
        }
    }

    let src = r#"
integer function r8_add1(x)
  integer :: x
  r8_add1 = x + 1
end function r8_add1

integer function r8_ext_shadow(x)
  integer :: x
  r8_ext_shadow = x + 50
end function r8_ext_shadow

module m1_r8
  implicit none
  type :: t_dup
    integer :: a
  end type t_dup
  character(len=4), pointer :: mod_cp
  integer, pointer :: mod_ap(:)
  data mod_cp / null() /, mod_ap / null() /
  character(len=4) :: mod_ea(2)
  character(len=2) :: mod_eb
  equivalence (mod_ea(2)(3:4), mod_eb)
end module m1_r8

module m2_r8
  implicit none
  interface
    module integer function sub_get()
    end function sub_get
  end interface
end module m2_r8

submodule (m2_r8) m1_r8
  implicit none
  type :: t_dup
    integer :: x, y
  end type t_dup
contains
  module integer function sub_get()
    type(t_dup) :: d
    d = t_dup(10, 20)
    sub_get = d%x + d%y
  end function sub_get
end submodule m1_r8

module m_r8_shadow
  implicit none
  integer :: r8_ext_shadow = 7
  interface gen_r8
    module procedure gen_impl
  end interface
contains
  integer function gen_impl(x)
    integer, intent(in) :: x
    gen_impl = x * 3
  end function gen_impl

  real function sin(x)
    real, intent(in) :: x
    sin = x + 100.0
  end function sin
end module m_r8_shadow

module m_r8_bigdef
  implicit none
  type :: big_el
    integer :: tag = 17
    character(len=200) :: pad = 'ok'
  end type big_el
contains
  integer function check_auto_def(n)
    integer, intent(in) :: n
    type(big_el) :: arr(n)
    if (arr(1)%tag /= 17 .or. arr(n)%tag /= 17) then
      check_auto_def = 0
    else if (arr(n)%pad(1:2) /= 'ok') then
      check_auto_def = 0
    else
      check_auto_def = 1
    end if
  end function check_auto_def
end module m_r8_bigdef

program r8_sema
  use m1_r8
  use m2_r8
  use m_r8_shadow
  use m_r8_bigdef
  implicit none
  procedure(integer) :: r8_add1
  type(t_dup) :: d1
  type(big_el) :: big_arr(1000)
  character(len=4) :: loc_ea(2)
  character(len=2) :: loc_eb
  equivalence (loc_ea(2)(3:4), loc_eb)
  integer :: i, j, k, cnt

  cnt = 0
  do concurrent (i = 1:3, j = 1:3)
    if (j == 2) goto 10
    cnt = cnt + 1
10 end do
  if (cnt /= 6) stop 1

  cnt = 0
  do concurrent (i = 1:3)
    do k = 1, 5
      if (k == 3) exit
      cnt = cnt + 1
    end do
    blk: block
      if (i == 2) exit blk
      cnt = cnt + 10
    end block blk
  end do
  if (cnt /= 26) stop 2

  if (r8_add1(41) /= 42) stop 3

  if (associated(mod_cp) .or. associated(mod_ap)) stop 4
  if (check_local_null_data(1) /= 0 .or. check_local_null_data(2) /= 1) stop 5

  if (r8_ext_shadow /= 7) stop 6
  if (child_shadow_ext() /= 55) stop 7
  if (abs(sin(0.0) - 100.0) > 1.0e-5) stop 8
  if (abs(child_shadow_intr(0.0)) > 1.0e-5) stop 9
  if (child_shadow_pptr() /= 4) stop 10
  if (gen_r8(4) /= 12) stop 11
  if (child_shadow_gen_type() /= 88) stop 12

  if (big_arr(1)%tag /= 17 .or. big_arr(1000)%tag /= 17) stop 13
  if (big_arr(1000)%pad(1:2) /= 'ok') stop 14
  if (check_auto_def(5) /= 1) stop 15

  d1 = t_dup(77)
  if (d1%a /= 77 .or. sub_get() /= 30) stop 16

  mod_ea = ['abcd', 'efgh']
  if (mod_eb /= 'gh') stop 17
  mod_eb = 'XY'
  if (mod_ea(2) /= 'efXY') stop 18
  loc_ea = ['1234', '5678']
  if (loc_eb /= '78') stop 19
  loc_eb = 'ZQ'
  if (loc_ea(2) /= '56ZQ') stop 20

  stop 81
contains
  integer function check_local_null_data(pass)
    integer, intent(in) :: pass
    character(len=4), pointer :: lp
    integer, pointer :: lap(:)
    character(len=4), target, save :: tgt = 'test'
    integer, target, save :: atgt(2) = [1, 2]
    data lp / null() /, lap / null() /
    if (pass == 1) then
      if (associated(lp) .or. associated(lap)) then
        check_local_null_data = 9
      else
        lp => tgt
        lap => atgt
        check_local_null_data = 0
      end if
    else
      if (associated(lp) .and. associated(lap) .and. lp == 'test' .and. lap(2) == 2) then
        check_local_null_data = 1
      else
        check_local_null_data = 8
      end if
    end if
  end function check_local_null_data

  integer function child_shadow_ext()
    integer, external :: r8_ext_shadow
    child_shadow_ext = r8_ext_shadow(5)
  end function child_shadow_ext

  real function child_shadow_intr(x)
    real, intent(in) :: x
    intrinsic :: sin
    child_shadow_intr = sin(x)
  end function child_shadow_intr

  integer function child_shadow_pptr()
    procedure(inner_plus2), pointer :: r8_add1
    r8_add1 => inner_plus2
    child_shadow_pptr = r8_add1(2)
  end function child_shadow_pptr

  integer function inner_plus2(x)
    integer :: x
    inner_plus2 = x + 2
  end function inner_plus2

  integer function child_shadow_gen_type()
    type :: gen_r8
      integer :: v
    end type gen_r8
    type(gen_r8) :: x
    x = gen_r8(88)
    child_shadow_gen_type = x%v
  end function child_shadow_gen_type
end program r8_sema
"#;
    assert_eq!(run_all(src), 81);
}

#[test]
fn adversarial_round8_irgen_and_io() {
    let src = r#"
module m_r8_ir
  use iso_c_binding, only: c_loc, c_f_pointer, c_ptr
  implicit none
  type :: zrec
    integer :: a
    character(len=0) :: z(2)
    integer :: b
  end type zrec
  type :: pair_r8
    integer :: a, b
  end type pair_r8
  character(len=0) :: mod_z(3)
  integer :: mod_guard = 12345
  abstract interface
    integer function iop_r8(x)
      integer, intent(in) :: x
    end function iop_r8
  end interface
contains
  subroutine alloc_star_scalar(s, n_out)
    character(len=*), allocatable, intent(inout) :: s
    integer, intent(out) :: n_out
    n_out = len(s)
    if (.not. allocated(s)) allocate(s)
    s = 'abc'
  end subroutine alloc_star_scalar

  subroutine alloc_star_array(a, n_out)
    character(len=*), allocatable, intent(inout) :: a(:)
    integer, intent(out) :: n_out
    n_out = len(a)
    if (.not. allocated(a)) allocate(a(2))
    a(1) = 'hi'
    a(2) = 'yo'
  end subroutine alloc_star_array

  subroutine ptr_star_array(p, n_out)
    character(len=*), pointer, intent(in) :: p(:)
    integer, intent(out) :: n_out
    n_out = len(p)
  end subroutine ptr_star_array

  subroutine spec_order_params(dst, src, n, c_dst, c_src, ok)
    integer, intent(in) :: n
    integer, intent(in) :: src(n)
    integer, intent(out) :: dst(size(src)), ok
    character(len=*), intent(in) :: c_src
    character(len=len(c_src)), intent(out) :: c_dst
    integer :: b
    integer :: a(n)
    dimension :: b(size(a))
    a = src
    b = a + 1
    dst = b
    c_dst = c_src
    ok = 0
    block
      integer :: qb
      integer :: qa(n)
      dimension :: qb(size(qa))
      qa = src * 2
      qb = qa + 3
      if (size(dst) == n .and. len(c_dst) == len(c_src) .and. qb(n) == src(n) * 2 + 3) ok = 1
    end block
  end subroutine spec_order_params

  subroutine spec_order_assumed(dst, src, lb_out)
    integer, intent(in) :: src(0:)
    integer, intent(out) :: dst(lbound(src, 1):ubound(src, 1)), lb_out
    dst = src + 10
    lb_out = lbound(dst, 1)
  end subroutine spec_order_assumed

  subroutine host_dyn_capture(a, n, out_val)
    integer, intent(inout) :: n
    integer, intent(inout) :: a(n, 2)
    integer, intent(out) :: out_val
    n = 100
    call child_read()
  contains
    subroutine child_read()
      out_val = a(2, 2) + size(a, 1) * 100
    end subroutine child_read
  end subroutine host_dyn_capture

  integer function read_scalar_ptr_in(p)
    integer, pointer, intent(in) :: p
    if (associated(p)) then
      read_scalar_ptr_in = p
    else
      read_scalar_ptr_in = -999
    end if
  end function read_scalar_ptr_in

  integer function read_char_ptr_in(p)
    character(len=:), pointer, intent(in) :: p
    if (associated(p)) then
      read_char_ptr_in = len(p) * 10 + iachar(p(1:1))
    else
      read_char_ptr_in = -1
    end if
  end function read_char_ptr_in

  integer function opt_pptr_callee(fp)
    procedure(iop_r8), pointer, optional, intent(in) :: fp
    if (present(fp)) then
      opt_pptr_callee = fp(5)
    else
      opt_pptr_callee = -77
    end if
  end function opt_pptr_callee

  integer function opt_pptr_fwd(f)
    procedure(iop_r8), optional :: f
    opt_pptr_fwd = opt_pptr_callee(f)
  end function opt_pptr_fwd

  integer function plus3(x)
    integer, intent(in) :: x
    plus3 = x + 3
  end function plus3

  subroutine check_lbound_assumed_size(a, b, lb1, lb2)
    integer, intent(in) :: a(0:*), b(3, -5:*)
    integer, intent(out) :: lb1, lb2(2)
    lb1 = lbound(a, 1)
    lb2 = lbound(b)
  end subroutine check_lbound_assumed_size

  subroutine check_dyn_alloc_source(n, got_len, got_ok)
    integer, intent(in) :: n
    integer, intent(out) :: got_len, got_ok
    character(len=n), allocatable :: a(:)
    character(len=n), target :: raw(2)
    character(len=n), pointer :: fp(:)
    type(c_ptr) :: cp
    allocate(a(2), source='hi')
    got_len = len(a)
    got_ok = 0
    raw = ['alpha', 'bravo']
    cp = c_loc(raw(1))
    call c_f_pointer(cp, fp, [2])
    if (a(1) == 'hi   ' .and. a(2) == 'hi   ' .and. len(fp) == n .and. fp(2) == 'bravo') then
      got_ok = 1
    end if
  end subroutine check_dyn_alloc_source
end module m_r8_ir

program r8_irgen
  use m_r8_ir
  implicit none
  character(len=5), allocatable :: s5, a5(:)
  character(len=5), pointer :: p5(:)
  integer :: n_out, ok, lb_out, src_v(3), dst_v(3), as_dst(0:2)
  character(len=4) :: c_dst
  integer :: mat(3, 2), n, cap_out
  integer, target :: t_sc, t_arr(3)
  type(pair_r8), target :: t_pr
  character(len=4), target :: t_ch
  type(zrec) :: zr
  character(len=0), allocatable :: z_alloc(:)
  character(len=5) :: bcast_s(3), vb_s(3), wb_s(3)
  type(pair_r8) :: prs(3)
  character(len=:), allocatable :: def_a(:)
  integer :: wa(4), wb(4), widx(3), lb1, lb2(2), a_as(4), b_as(3, 2)
  integer :: d_len, d_ok

  call alloc_star_scalar(s5, n_out)
  if (n_out /= 5 .or. .not. allocated(s5) .or. s5 /= 'abc  ') stop 1
  call alloc_star_array(a5, n_out)
  if (n_out /= 5 .or. .not. allocated(a5) .or. a5(1) /= 'hi   ' .or. a5(2) /= 'yo   ') stop 2
  p5 => null()
  call ptr_star_array(p5, n_out)
  if (n_out /= 5) stop 3

  src_v = [4, 5, 6]
  call spec_order_params(dst_v, src_v, 3, c_dst, 'WXYZ', ok)
  if (ok /= 1 .or. any(dst_v /= [5, 6, 7]) .or. c_dst /= 'WXYZ') stop 4
  call spec_order_assumed(as_dst, src_v, lb_out)
  if (lb_out /= 0 .or. any(as_dst /= [14, 15, 16])) stop 5

  n = 3
  mat = reshape([1, 2, 3, 4, 5, 6], [3, 2])
  call host_dyn_capture(mat, n, cap_out)
  if (n /= 100 .or. cap_out /= 305) stop 6

  t_sc = 41
  t_arr = [10, 20, 30]
  t_pr = pair_r8(7, 8)
  t_ch = 'ABCD'
  if (read_scalar_ptr_in(t_sc) /= 41) stop 7
  if (read_scalar_ptr_in(t_arr(2)) /= 20) stop 8
  if (read_scalar_ptr_in(t_pr%b) /= 8) stop 9
  if (read_scalar_ptr_in(null()) /= -999) stop 10
  if (read_char_ptr_in(t_ch) /= 40 + iachar('A')) stop 11
  if (read_char_ptr_in(null()) /= -1) stop 12
  if (opt_pptr_fwd() /= -77 .or. opt_pptr_fwd(plus3) /= 8) stop 13

  mod_z = ''
  if (mod_guard /= 12345 .or. len(mod_z) /= 0) stop 14
  zr = zrec(11, ['', ''], 22)
  if (zr%a /= 11 .or. zr%b /= 22 .or. len(zr%z) /= 0) stop 15
  allocate(z_alloc(4))
  z_alloc = ''
  if (len(z_alloc) /= 0 .or. size(z_alloc) /= 4) stop 16

  bcast_s = ['abcde', 'fghij', 'klmno']
  bcast_s = bcast_s(2)(3:4)
  if (any(bcast_s /= 'hi   ')) stop 17
  vb_s = ['abcde', 'fghij', 'klmno']
  widx = [2, 1, 3]
  vb_s(widx) = vb_s(2)(2:4)
  if (any(vb_s /= 'ghi  ')) stop 18
  wb_s = ['abcde', 'fghij', 'klmno']
  where ([.true., .true., .false.])
    wb_s = wb_s(1)(2:4)
  end where
  if (wb_s(1) /= 'bcd  ' .or. wb_s(2) /= 'bcd  ' .or. wb_s(3) /= 'klmno') stop 19
  prs = [pair_r8(1, 2), pair_r8(3, 4), pair_r8(5, 6)]
  prs = prs(2)
  if (any(prs%a /= 3) .or. any(prs%b /= 4)) stop 20

  allocate(character(len=3) :: def_a(-2:-1))
  def_a = ['abc', 'def']
  def_a = ['xyz', 'uvw']
  if (lbound(def_a, 1) /= -2 .or. len(def_a) /= 3) stop 21
  def_a = ['hello', 'world']
  if (lbound(def_a, 1) /= 1 .or. len(def_a) /= 5 .or. def_a(2) /= 'world') stop 22

  wa = [1, 2, 3, 4]
  wb = [2, 0, 5, 0]
  widx = [4, 2, 1]
  where (wb(1:3) /= 0)
    wa(widx) = 10 / wb(1:3)
  end where
  if (wa(4) /= 5 .or. wa(2) /= 2 .or. wa(1) /= 2 .or. wa(3) /= 3) stop 23

  a_as = [1, 2, 3, 4]
  b_as = 0
  call check_lbound_assumed_size(a_as, b_as, lb1, lb2)
  if (lb1 /= 0 .or. lb2(1) /= 1 .or. lb2(2) /= -5) stop 24

  call check_dyn_alloc_source(5, d_len, d_ok)
  if (d_len /= 5 .or. d_ok /= 1) stop 25

  stop 82
end program r8_irgen
"#;
    assert_eq!(run_all(src), 82);
}

#[test]
fn adversarial_round9_frontend_and_sema() {
    let mut inc_map = BTreeMap::new();
    inc_map.insert(
        String::from("a.inc"),
        String::from("include 'a.inc'\ninclude 'a.inc'\n"),
    );
    let inc_err = preprocess(
        "include 'a.inc'\n",
        &PreprocessOptions {
            enable_cpp: false,
            include_files: inc_map,
            ..Default::default()
        },
    )
    .expect_err("exponential INCLUDE bomb must fail fast");
    assert!(inc_err.iter().any(|d| d.phase == Phase::Preprocess));

    let mut multi_oom = String::from(concat!(
        "#define M0 xxxxxxxxxxxxxxxx\n",
        "#define M1 M0 M0 M0 M0\n",
        "#define M2 M1 M1 M1 M1\n",
        "#define M3 M2 M2 M2 M2\n",
        "#define M4 M3 M3 M3 M3\n",
        "#define M5 M4 M4 M4 M4\n",
        "#define M6 M5 M5 M5 M5\n",
        "#define M7 M6 M6 M6 M6\n",
    ));
    for _ in 0..120 {
        multi_oom.push_str("integer :: v = M7\n");
    }
    let oom_err = preprocess(
        &multi_oom,
        &PreprocessOptions {
            enable_cpp: true,
            ..Default::default()
        },
    )
    .expect_err("multi-line macro output exceeding TU cap must fail");
    assert!(oom_err.iter().any(|d| d.phase == Phase::Preprocess));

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

    let cpp_if_src = concat!(
        "#define PREFIX\n",
        "#define NOOP\n",
        "program p\n",
        "#if PREFIX (1 == 1) && (1 + NOOP 2 == 3) && (010 == 8) && (0xFFFFFFFFFFFFFFFFU != 0)\n",
        "  integer, parameter :: ok = 91\n",
        "#else\n",
        "  integer, parameter :: ok = 0\n",
        "#endif\n",
        "  stop ok\n",
        "end program p\n",
    );
    let cpp_opts = CompileOptions {
        enable_cpp: true,
        ..Default::default()
    };
    assert_eq!(run_all_opts(cpp_if_src, &cpp_opts), 91);

    for bad_dc in [
        "program p\n  integer :: i, j\n  outer: do j = 1, 3\n    do concurrent (i = 1:3)\n      if (i == 2) cycle outer\n    end do\n  end do outer\nend program p\n",
        "subroutine s()\n  integer :: i\n  do concurrent (i = 1:3)\n    if (i == 2) return\n  end do\nend subroutine s\n",
    ] {
        let pe = parse(bad_dc, SourceForm::Free)
            .expect_err("CYCLE outer and RETURN inside DO CONCURRENT must fail parse");
        assert!(pe.iter().any(|d| d.phase == Phase::Parse));
    }

    let fixed_hollerith = concat!(
        "      PROGRAM P\n",
        "      INTEGER H, S\n",
        "      CHARACTER*3 C\n",
        "      S = 0\n",
        "      DO 10H = 1, 5\n",
        "        S = S + H\n",
        "10    CONTINUE\n",
        "      C = '!ab'\n",
        "      IF (S .EQ. 15 .AND. C .EQ. 3H!ab) STOP 92\n",
        "      STOP 1\n",
        "      END\n",
    );
    let fixed_opts = CompileOptions {
        form: SourceForm::Fixed { line_length: 72 },
        ..Default::default()
    };
    assert_eq!(run_all_opts(fixed_hollerith, &fixed_opts), 92);

    let src = r#"
module m_r9_parent
  implicit none
  integer, parameter :: x = 10
  integer :: helper = 20
  real(8) :: a(10)
  interface
    module subroutine run_sub(o1, o2)
      integer, intent(out) :: o1, o2
    end subroutine run_sub
    module subroutine check_inh(a, out_sz, out_k)
      real(4), intent(in) :: a(3)
      integer, intent(out) :: out_sz, out_k
    end subroutine check_inh
    module subroutine call_dp(cpu_time, out_v)
      external :: cpu_time
      integer, intent(out) :: out_v
    end subroutine call_dp
  end interface
end module m_r9_parent

module m_r9_other
  implicit none
  integer :: x = 99
end module m_r9_other

submodule (m_r9_parent) m_r9_child
  use m_r9_other, only: x
  implicit none
contains
  module procedure run_sub
    o1 = x
    o2 = helper()
  end procedure run_sub

  integer function helper()
    helper = 77
  end function helper

  module procedure check_inh
    integer, parameter :: sz = size(a)
    integer, parameter :: k = kind(a)
    out_sz = sz
    out_k = k
  end procedure check_inh

  module procedure call_dp
    call cpu_time(out_v)
  end procedure call_dp
end submodule m_r9_child

module m_r9_box1
  implicit none
  type :: box_r9
    integer :: v
  end type box_r9
end module m_r9_box1

module m_r9_box2
  use m_r9_box1, only: box_r9
  implicit none
  interface box_r9
    module procedure make_box_r9
  end interface
contains
  type(box_r9) function make_box_r9(x)
    integer, intent(in) :: x
    make_box_r9%v = x * 10
  end function make_box_r9
end module m_r9_box2

module m_r9_rec
  implicit none
contains
  recursive integer function fact_host(n)
    integer, value :: n
    if (n <= 1) then
      fact_host = 1
    else
      fact_host = n * step()
    end if
  contains
    integer function step()
      step = fact_host(n - 1)
    end function step
  end function fact_host
end module m_r9_rec

subroutine r9_dp_impl(v)
  integer, intent(out) :: v
  v = 55
end subroutine r9_dp_impl

subroutine r9_outer_dim(a, out_sum)
  dimension a(4)
  real :: res(4)
  res = f()
  out_sum = res(1) + res(4)
contains
  function f() result(r)
    real :: r(size(a))
    r = a
  end function f
end subroutine r9_outer_dim

subroutine r9_outer_dbl(x, out_v)
  implicit double precision (a-h, o-z)
  out_v = inner(1.5d0)
contains
  function inner(y) result(r)
    real(kind(x)) :: y, r
    r = y + x
  end function inner
end subroutine r9_outer_dbl

character(len=5) function r9_outer_chr()
  r9_outer_chr = inner_c()
contains
  function inner_c() result(r)
    character(len=len(r9_outer_chr)) :: r
    r = 'hello'
  end function inner_c
end function r9_outer_chr

program r9_sema
  use ieee_exceptions
  use m_r9_parent
  use m_r9_box2, only: box_r9
  use m_r9_box1, only: box_r9
  use m_r9_rec
  implicit none
  external :: r9_dp_impl
  character(len=5), external :: r9_outer_chr
  type :: big_sib
    integer :: n = 5
    integer(1) :: buf(70000)
  end type big_sib
  type :: big_def
    integer(1) :: a(70000) = 7_1
    integer :: b
  end type big_def
  type :: in_def
    integer :: x = 5
  end type in_def
  type :: out_def
    type(in_def) :: in_v
    integer :: y
  end type out_def
  type(out_def), parameter :: od = out_def(y = 11)
  type(big_sib), save :: bs
  type(big_def) :: bd
  type(box_r9) :: bx
  integer :: kind
  double precision :: huge
  real :: arr4(4), s4, f4(3)
  double precision :: d_out
  integer :: o1, o2, sz, k, dpv
  integer, target :: tgt

  if (ieee_invalid == 0 .or. ieee_all == 0) stop 1

  arr4 = [1.0, 2.0, 3.0, 4.0]
  call r9_outer_dim(arr4, s4)
  if (abs(s4 - 5.0) > 1.0e-5) stop 2
  call r9_outer_dbl(2.5d0, d_out)
  if (abs(d_out - 4.0d0) > 1.0e-12) stop 3
  if (r9_outer_chr() /= 'hello') stop 4

  call run_sub(o1, o2)
  if (o1 /= 99 .or. o2 /= 77) stop 5

  bx = box_r9(5)
  if (bx%v /= 50) stop 6

  f4 = [1.0, 2.0, 3.0]
  call check_inh(f4, sz, k)
  if (sz /= 3 .or. k /= 4) stop 7
  call call_dp(r9_dp_impl, dpv)
  if (dpv /= 55) stop 8

  if (fact_host(5) /= 120) stop 9
  if (kind(1.0d0) /= 8 .or. huge(1.0d0) <= 1.0d300) stop 10

  if (bs%n /= 5) stop 11
  bd = big_def(b = 42)
  if (bd%a(1) /= 7 .or. bd%a(70000) /= 7 .or. bd%b /= 42) stop 12
  if (od%in_v%x /= 5 .or. od%y /= 11) stop 13

  tgt = 42
  block
    integer :: p
    pointer :: p
    p => tgt
    if (p /= 42) stop 14
  end block
  block
    integer :: ba(:)
    allocatable :: ba
    allocate(ba(3))
    ba = [10, 20, 30]
    if (sum(ba) /= 60) stop 15
  end block
  block
    type :: pt_blk
      integer :: x
    end type pt_blk
    type(pt_blk) :: pv
    pv = pt_blk(88)
    if (pv%x /= 88) stop 16
  end block

  stop 93
end program r9_sema
"#;
    assert_eq!(run_all(src), 93);
}

#[test]
fn adversarial_round9_irgen_and_io() {
    let src = r#"
module m_r9_ir
  implicit none
  integer :: gx(6) = [1, 2, 3, 4, 5, 6]
  integer, target :: g_arr(-3:0) = [10, 20, 30, 40]
contains
  subroutine check_null_ptr(a, b, ok)
    integer, pointer, intent(in) :: a(:), b(:, :)
    integer, intent(out) :: ok
    integer, pointer :: ca(:), cb(:, :)
    ca => a
    cb => b
    if (.not. associated(ca) .and. .not. associated(cb)) then
      ok = 1
    else
      ok = 0
    end if
  end subroutine check_null_ptr

  subroutine val_no_copyout(a)
    integer, value :: a(3)
    a(1) = 99
    gx(1) = 777
  end subroutine val_no_copyout

  subroutine opt_val_no_copyout(a)
    integer, value, optional :: a(3)
    if (present(a)) then
      a(1) = 88
      gx(3) = 888
    end if
  end subroutine opt_val_no_copyout

  function fn_static_bounds() result(r)
    integer :: r(0:3)
    r = [10, 20, 30, 40]
  end function fn_static_bounds

  function fn_alloc_bounds() result(r)
    integer, allocatable :: r(:)
    allocate(r(-2:2))
    r = [1, 2, 3, 4, 5]
  end function fn_alloc_bounds

  function fn_ptr_bounds() result(r)
    integer, pointer :: r(:)
    r => g_arr
  end function fn_ptr_bounds

  subroutine param_depends_on_auto(n, x, out_sz, out_sum)
    integer, intent(in) :: n
    integer :: work(n)
    integer, value :: x(size(work))
    integer, intent(out) :: out_sz, out_sum
    work = 0
    out_sz = size(x)
    out_sum = sum(x)
    x(1) = -999
  end subroutine param_depends_on_auto
end module m_r9_ir

program r9_irgen
  use m_r9_ir
  implicit none
  integer :: ok, sz, s_out, lbl, i, io_s
  integer :: a4(4), wa(3), wr(3), wr2(3)
  integer, allocatable :: aa(:), ab(:), ac(:)
  integer, pointer :: pq(:)
  character(len=4) :: cmax, cmin
  character(len=3) :: ca(3), cmat(2, 2), cdim(2), cemp(0), c_emx, c_emn
  character(len=3) :: ca_e(2)
  complex(8) :: z1, z2, z3
  character(len=12) :: tbuf, tbuf2
  integer :: fval

  call check_null_ptr(null(), null(), ok)
  if (ok /= 1) stop 1

  call val_no_copyout(gx(1:6:2))
  if (gx(1) /= 777) stop 2
  call opt_val_no_copyout(gx(1:6:2))
  if (gx(3) /= 888) stop 3

  cmax = max('cat', 'dog ', 'ant')
  cmin = min('cat', 'ant', 'dog')
  if (len(max('ab', 'xyz')) /= 3 .or. cmax /= 'dog ' .or. cmin /= 'ant ') stop 4
  ca_e = max(['aa', 'zz'], ['bbb', 'cc '])
  if (ca_e(1) /= 'bbb' .or. ca_e(2) /= 'zz ') stop 5
  ca = ['cat', 'ant', 'dog']
  if (maxval(ca) /= 'dog' .or. minval(ca) /= 'ant') stop 6
  if (maxloc(ca, 1) /= 3 .or. minloc(ca, 1) /= 2) stop 7
  ca = ['dog', 'ant', 'dog']
  if (maxloc(ca, 1) /= 1 .or. maxloc(ca, 1, back=.true.) /= 3) stop 8
  cmat = reshape(['cat', 'dog', 'ant', 'bee'], [2, 2])
  cdim = maxval(cmat, 1)
  if (cdim(1) /= 'dog' .or. cdim(2) /= 'bee') stop 9
  if (any(maxloc(cmat, 1) /= [2, 2])) stop 10
  c_emx = maxval(cemp)
  c_emn = minval(cemp)
  if (iachar(c_emx(1:1)) /= 0 .or. iachar(c_emn(1:1)) /= 255) stop 11

  z1 = (0.0d0, 0.0d0) ** 2.0d0
  z2 = (0.0d0, 0.0d0) ** (0.0d0, 0.0d0)
  z3 = (2.0d0, 0.0d0) ** (3.0d0, 0.0d0)
  if (abs(z1) > 1.0d-12 .or. abs(z2 - (1.0d0, 0.0d0)) > 1.0d-12 .or. abs(z3 - (8.0d0, 0.0d0)) > 1.0d-12) stop 12

  if (lbound(fn_static_bounds(), 1) /= 1 .or. ubound(fn_static_bounds(), 1) /= 4) stop 13
  if (lbound(fn_alloc_bounds(), 1) /= 1 .or. ubound(fn_alloc_bounds(), 1) /= 5) stop 14
  if (lbound(fn_ptr_bounds(), 1) /= 1 .or. ubound(fn_ptr_bounds(), 1) /= 4) stop 15
  pq => fn_ptr_bounds()
  if (lbound(pq, 1) /= -3 .or. ubound(pq, 1) /= 0) stop 16
  aa = fn_static_bounds()
  ab = fn_alloc_bounds()
  ac = fn_ptr_bounds()
  if (lbound(aa, 1) /= 1 .or. lbound(ab, 1) /= 1 .or. lbound(ac, 1) /= 1) stop 17

  a4 = [1, 2, 3, 4]
  call param_depends_on_auto(4, a4, sz, s_out)
  if (sz /= 4 .or. s_out /= 10 .or. a4(1) /= 1) stop 18

  wa = [0, 2, 5]
  wr = 0
  where (wa == 0)
    wr = -1
  elsewhere (10 / wa > 2)
    wr = 1
  end where
  if (any(wr /= [-1, 1, 0])) stop 19
  wr2 = 0
  where (wa /= 0)
    where (10 / wa > 2)
      wr2 = 9
    end where
  end where
  if (any(wr2 /= [0, 9, 0])) stop 20

  assign 20 to lbl
  i = 0
  go to lbl
  i = 99
20 if (i /= 0) stop 21

  write(tbuf, '(A, T6, A)') 'hi', 'x'
  if (tbuf /= 'hi   x      ') stop 22
  write(tbuf2, '(A, T2, A)') 'hello', 'Z'
  if (tbuf2 /= 'hZllo       ') stop 23

  open(unit=41, file='/tmp/badc_r9_open_test.txt', status='replace')
  write(41, '(A, T6, A, /, A, T2, A)') 'hi', 'x', 'hello', 'Z'
  close(41)
  open(unit=41, file='/tmp/badc_r9_open_test.txt')
  read(41, '(A)') tbuf
  read(41, '(A)') tbuf2
  close(41)
  if (tbuf /= 'hi   x      ' .or. tbuf2 /= 'hZllo       ') stop 24
  open(unit=42, file='/tmp/badc_r9_open_test.txt', status='new', iostat=io_s)
  if (io_s == 0) stop 25
  open(unit=42, file='/tmp/badc_r9_nonexistent_xyz.txt', status='old', action='write', iostat=io_s)
  if (io_s == 0) stop 26
  open(unit=41, file='/tmp/badc_r9_open_test.txt', status='old')
  close(41, status='delete')

  stop 94
end program r9_irgen
"#;
    assert_eq!(run_all(src), 94);
}

#[test]
fn adversarial_round10_frontend_and_sema() {
    let mut bomb_opts = PreprocessOptions {
        enable_cpp: true,
        ..Default::default()
    };
    let mut leaf = String::from("#if 0\n");
    for _ in 0..4096 {
        leaf.push_str("x\n");
    }
    leaf.push_str("#endif\n");
    bomb_opts.include_files.insert(String::from("b0.h"), leaf);
    for lv in 1..=9 {
        let prev = alloc::format!("b{}.h", lv - 1);
        let body = alloc::format!(
            "#include \"{prev}\"\n#include \"{prev}\"\n#include \"{prev}\"\n#include \"{prev}\"\n"
        );
        bomb_opts
            .include_files
            .insert(alloc::format!("b{lv}.h"), body);
    }
    let err = preprocess("#include \"b9.h\"\n", &bomb_opts)
        .expect_err("#if 0 include bomb must enforce byte cap");
    assert!(err.iter().any(|d| d.phase == Phase::Preprocess));

    let mut tab_inc_opts = PreprocessOptions {
        form: SourceForm::Fixed { line_length: 72 },
        ..Default::default()
    };
    tab_inc_opts.include_files.insert(
        String::from("inc_tab.fi"),
        String::from("      INTEGER :: KTAB\n      KTAB = 7\n"),
    );
    let tab_inc_out = preprocess("  \tINCLUDE 'inc_tab.fi'\n", &tab_inc_opts)
        .expect("fixed-form spaces+tab INCLUDE must expand");
    assert!(tab_inc_out.contains("KTAB = 7"));

    let fixed_src = concat!(
        "      PROGRAM R10FIX\n",
        "      REAL*8HEIGHT\n",
        "      INTEGER*4H\n",
        "      CHARACTER*4HELP\n",
        "      INTEGER S, X\n",
        "      HEIGHT = 2.5D0\n",
        "      H = 3\n",
        "      HELP = 'ABCD'\n",
        "      S = 0\n",
        "      OUTER: DO 10 H = 1, 2\n",
        "        S = S + H\n",
        "   10 CONTINUE\n",
        "      X = 1; DO 20 H = 1, 3\n",
        "        S = S + H\n",
        "   20 CONTINUE\n",
        "      IF (HEIGHT .NE. 2.5D0 .OR. HELP .NE. 'ABCD') STOP 1\n",
        "      IF (S .NE. 9) STOP 2\n",
        "      STOP 101\n",
        "      END\n",
    );
    let fixed_stmts = lex(fixed_src, SourceForm::Fixed { line_length: 72 })
        .expect("fixed-form type*k and labeled DO must not mis-lex Hollerith");
    assert!(
        fixed_stmts.iter().any(|st| st
            .tokens
            .iter()
            .any(|t| matches!(&t.kind, TokenKind::Ident(s) if s == "height"))),
        "REAL*8HEIGHT must lex HEIGHT as identifier"
    );
    assert!(
        fixed_stmts.iter().any(|st| st
            .tokens
            .iter()
            .any(|t| matches!(&t.kind, TokenKind::Ident(s) if s == "help"))),
        "CHARACTER*4HELP must lex HELP as identifier"
    );
    let fixed_no_hollerith = concat!(
        "      PROGRAM R10F2\n",
        "      INTEGER X, H\n",
        "      X = 0\n",
        "      OUTER: DO 10H = 1, 2\n",
        "        X = X + 1\n",
        "   10 CONTINUE\n",
        "      END\n",
    );
    let f2_stmts = lex(fixed_no_hollerith, SourceForm::Fixed { line_length: 72 })
        .expect("labeled DO 10H must not lex 10H as Hollerith");
    assert!(
        !f2_stmts.iter().any(|st| st
            .tokens
            .iter()
            .any(|t| matches!(t.kind, TokenKind::StringLit { .. }))),
        "labeled DO 10H must not produce StringLit Hollerith token"
    );
    let fixed_semi_do = "      X = 1; DO 10H = 1, 2\n";
    let f3_stmts = lex(fixed_semi_do, SourceForm::Fixed { line_length: 72 })
        .expect("semicolon-separated DO 10H must not lex 10H as Hollerith");
    assert!(
        !f3_stmts.iter().any(|st| st
            .tokens
            .iter()
            .any(|t| matches!(t.kind, TokenKind::StringLit { .. }))),
        "semicolon-separated DO 10H must not produce StringLit Hollerith token"
    );

    for bad_conc in [
        "program p\n  do concurrent (real :: i = 1:3)\n  end do\nend program p\n",
        "program p\n  integer :: a(3)\n  forall (real :: i = 1:3) a(i) = 1\nend program p\n",
    ] {
        let pe = parse(bad_conc, SourceForm::Free)
            .expect_err("non-INTEGER type-spec in DO CONCURRENT/FORALL must fail");
        assert!(pe.iter().any(|d| d.phase == Phase::Parse));
    }

    assert!(
        modfile::deserialize_mod(
            "!BADC_F90_MOD v1\nMODULE m\nVAR s __m_MOD_s 0 0 C8\nCONST a A I4 1:1 1 I 4 0\n"
        )
        .is_some()
    );
    for bad_mod in [
        "!BADC_F90_MOD v1\nMODULE m\nVAR s __m_MOD_s 0 0 C9223372036854775807\n",
        "!BADC_F90_MOD v1\nMODULE m\nVAR a __m_MOD_a 0 0 I4@E1:1000000000\n",
        "!BADC_F90_MOD v1\nMODULE m\nVAR a __m_MOD_a 0 0 I4@E1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1,1:1\n",
        "!BADC_F90_MOD v1\nMODULE m\nCONST a A I4 - 1 I 4 0\n",
    ] {
        assert!(
            modfile::deserialize_mod(bad_mod).is_none(),
            "corrupted mod must be rejected:\n{bad_mod}"
        );
    }

    let huge_dt_mod = concat!(
        "!BADC_F90_MOD v1\nMODULE m_big\n",
        "TYPE 0 big 0 0 m_big big\n",
        "FIELD f1 0 0 I4@E1:10000000\n",
        "FIELD f2 0 0 I4@E1:10000000\n",
        "FIELD f3 0 0 I4@E1:10000000\n",
        "FIELD f4 0 0 I4@E1:10000000\n",
        "FIELD f5 0 0 I4@E1:10000000\n",
        "FIELD f6 0 0 I4@E1:10000000\n",
        "FIELD f7 0 0 I4@E1:10000000\n",
        "FIELD f8 0 0 I4@E1:10000000\n",
        "ENDTYPE\n",
    );
    let parsed_big = modfile::deserialize_mod(huge_dt_mod).expect("deserialize huge dt mod");
    let use_big = parse(
        "program p\n  use m_big\n  type(big) :: b\nend program p\n",
        SourceForm::Free,
    )
    .expect("parse");
    let mut opts_big = SemaOptions::default();
    opts_big.external_modules.push(parsed_big);
    assert!(
        analyze_units(
            &[SourceUnit {
                file_name: String::from("big_dt.f90"),
                external_only: false,
                file: use_big,
            }],
            opts_big,
        )
        .is_err(),
        "oversized imported derived type must be rejected"
    );

    let src = r#"
module m_r10_parent
  implicit none
  interface pick_g
    module procedure pick_i4
    module procedure pick_r8
  end interface
  interface seq_g
    module procedure seq_i4
    module procedure seq_i8
  end interface
  interface null_g
    module procedure null_ip
    module procedure null_rp
  end interface
  interface
    module integer function sub_call_pick(x)
      real(8), intent(in) :: x
    end function sub_call_pick
  end interface
  integer :: mod_v = 77
contains
  integer function pick_i4(x)
    integer, intent(in) :: x
    pick_i4 = x + 10
  end function pick_i4

  integer function pick_r8(x)
    real(8), intent(in) :: x
    pick_r8 = int(x) + 20
  end function pick_r8

  integer function seq_i4(a, n)
    integer, intent(in) :: n
    integer(4), intent(in) :: a(n)
    seq_i4 = sum(a) + 100
  end function seq_i4

  integer function seq_i8(a, n)
    integer, intent(in) :: n
    integer(8), intent(in) :: a(n)
    seq_i8 = int(sum(a)) + 200
  end function seq_i8

  integer function null_ip(p)
    integer, pointer, intent(in) :: p
    null_ip = 11
  end function null_ip

  integer function null_rp(p)
    real(8), pointer, intent(in) :: p
    null_rp = 22
  end function null_rp
end module m_r10_parent

module m_r10_helper
  implicit none
  interface pick_g
    module procedure pick_l
  end interface
contains
  integer function pick_l(flag)
    logical, intent(in) :: flag
    if (flag) then
      pick_l = 30
    else
      pick_l = 31
    end if
  end function pick_l
end module m_r10_helper

submodule (m_r10_parent) sm_r10_child
  use m_r10_helper
contains
  module integer function sub_call_pick(x)
    real(8), intent(in) :: x
    sub_call_pick = pick_g(x) + pick_g(.true.)
  end function sub_call_pick
end submodule sm_r10_child

module m_r10_blk
  implicit none
  abstract interface
    subroutine sub_cb(x)
      integer, intent(inout) :: x
    end subroutine sub_cb
  end interface
contains
  subroutine my_cpu_target(x)
    integer, intent(inout) :: x
    x = x + 55
  end subroutine my_cpu_target

  integer function blk_override(x)
    integer, intent(in) :: x
    blk_override = x * 10
  end function blk_override
end module m_r10_blk

subroutine r10_f77_param_order(a, s)
  parameter (n = 3)
  integer :: a(n), s
  s = a(1) + a(2) + a(3)
end subroutine r10_f77_param_order

subroutine r10_implicit_dp(out_k1, out_k2, out_stf)
  implicit double precision (a-h, o-z)
  integer :: out_k1, out_k2, out_stf
  integer, parameter :: k1 = kind(alpha)
  integer :: k, outer_v
  stf(i) = sum([(i + k, k = 1, 3)])
  outer_v = 100
  k = 99
  out_k1 = k1
  out_k2 = inner_k()
  out_stf = int(stf(10)) + k
contains
  integer function inner_k()
    integer, parameter :: k2 = kind(beta)
    inner_k = k2
  end function inner_k
end subroutine r10_implicit_dp

integer function r10_ext_no_leak()
  implicit none
  integer :: r10_later_fn
  integer :: r10_later_stf, x
  r10_later_stf(x) = x * 3
  r10_later_fn = 40
  r10_ext_no_leak = r10_later_fn + r10_later_stf(4)
end function r10_ext_no_leak

integer function r10_later_fn(x)
  integer, intent(in) :: x
  r10_later_fn = x + 999
end function r10_later_fn

integer function r10_later_stf(x)
  integer, intent(in) :: x
  r10_later_stf = x + 888
end function r10_later_stf

program r10_sema
  use m_r10_parent
  use m_r10_blk
  implicit none
  type :: eq_box
    integer :: a = 12
    integer :: b = 34
  end type eq_box
  integer :: selectcase(2), i, acc, s_f77, a3(3), k1, k2, stf_v
  integer :: fa(4)
  integer(4) :: v4(3)
  integer(8) :: v8(3)
  integer, pointer :: ip => null()
  real(8), pointer :: rp => null()
  procedure(sub_cb), pointer :: cpu_time => null()
  integer, target :: t1 = 10, t2 = 20
  integer :: cb_v, b_res1, b_res2, ptr_hits, iter
  integer, parameter :: m_arr(3) = merge(10, [1, 2, 3], [.true., .false., .true.])
  integer, parameter :: k_null_rp = kind(null(rp))
  type(eq_box) :: eb1, eb2
  equivalence (eb1, eb2)
  integer :: r10_ext_no_leak

  ! 1. selectcase(1) = 42 parsed as assignment, not SELECT CASE.
  selectcase = 0
  selectcase(1) = 42
  if (selectcase(1) /= 42 .or. selectcase(2) /= 0) stop 1

  ! 2. Construct-local type-spec in DO CONCURRENT and FORALL.
  i = 99
  acc = 0
  do concurrent (integer(8) :: i = 1:4)
    if (kind(i) /= 8) stop 2
    acc = acc + int(i)
  end do
  if (i /= 99 .or. acc /= 10) stop 3
  fa = 0
  forall (integer(8) :: i = 1:4)
    fa(i) = int(i * i) + kind(i)
  end forall
  if (i /= 99 .or. any(fa /= [9, 12, 17, 24])) stop 4

  ! 3. F77 PARAMETER before TypeDecl + IMPLICIT DOUBLE PRECISION KIND() + ArrayCtor stf shadowing.
  a3 = [5, 6, 7]
  call r10_f77_param_order(a3, s_f77)
  if (s_f77 /= 18) stop 5
  call r10_implicit_dp(k1, k2, stf_v)
  if (k1 /= 8 .or. k2 /= 8 .or. stf_v /= 135) stop 6

  ! 4. MERGE const-eval scalar-to-array broadcast & array mask.
  if (any(m_arr /= [10, 2, 10])) stop 7

  ! 5. Exact-kind F77 sequence-association generic dispatch.
  v4 = [1, 2, 3]
  v8 = [10_8, 20_8, 30_8]
  if (seq_g(v4(1), 3) /= 106 .or. seq_g(v8(1), 3) /= 260) stop 8

  ! 6. defined_ext_procs does not leak to undeclared variable or statement function.
  if (r10_ext_no_leak() /= 52) stop 9

  ! 7. NULL(MOLD) generic dispatch and KIND(NULL(rp)).
  if (null_g(null(ip)) /= 11 .or. null_g(null(rp)) /= 22 .or. k_null_rp /= 8) stop 10

  ! 8. Submodule USE merges generics instead of wiping parent generics.
  if (sub_call_pick(5.0d0) /= 55) stop 11

  ! 9. Procedure pointer named cpu_time calls pointer target, not intrinsic.
  cpu_time => my_cpu_target
  cb_v = 7
  call cpu_time(cb_v)
  if (cb_v /= 62) stop 12

  ! 10. BLOCK shadowing INTERFACE, module var, attribute-only DIMENSION, and one-time SAVE pointer init.
  b_res1 = 0
  block
    interface pick_g
      procedure blk_override
    end interface
    integer :: mod_v
    integer :: local_dim
    dimension :: local_dim(2)
    mod_v = 5
    local_dim = [3, 4]
    b_res1 = pick_g(2) + mod_v + sum(local_dim)
  end block
  b_res2 = pick_g(2) + mod_v
  if (b_res1 /= 32 .or. b_res2 /= 89) stop 13

  ptr_hits = 0
  do iter = 1, 3
    block
      integer, pointer :: bp => t1
      if (iter == 1) then
        if (bp /= 10) stop 14
        bp => t2
      else
        if (bp /= 20) stop 15
        ptr_hits = ptr_hits + 1
      end if
    end block
  end do
  if (ptr_hits /= 2) stop 16

  ! 11. EQUIVALENCE preserves derived type default init in static promotion.
  if (eb1%a /= 12 .or. eb2%b /= 34) stop 17

  stop 102
end program r10_sema
"#;
    assert_eq!(run_all(src), 102);
}

#[test]
fn adversarial_round10_irgen_and_io() {
    let src = r#"
module m_r10_ir
  implicit none
  type :: pt_r10
    integer :: x
    integer :: y
  end type pt_r10

  type :: leaf_box
    integer, allocatable :: v(:)
    character(len=:), allocatable :: tag
  end type leaf_box

  type :: wrap_box
    type(leaf_box) :: inner
    integer :: id
  end type wrap_box

  type :: box_int
    integer :: v
  end type box_int

  interface assignment(=)
    module procedure assign_box_int
  end interface

  integer, target :: g_neg(-3:0) = [10, 20, 30, 40]
  integer :: elem_eval_count = 0
contains
  elemental integer function safe_div(a, b)
    integer, intent(in) :: a, b
    safe_div = a / b
  end function safe_div

  elemental subroutine assign_box_int(lhs, rhs)
    type(box_int), intent(out) :: lhs
    integer, intent(in) :: rhs
    lhs%v = 100 / rhs
  end subroutine assign_box_int

  function fn_ptr_neg() result(r)
    integer, pointer :: r(:)
    r => g_neg
  end function fn_ptr_neg

  function make_wrap(id_in, a, b, s) result(w)
    integer, intent(in) :: id_in, a, b
    character(len=*), intent(in) :: s
    type(wrap_box) :: w
    w%id = id_in
    w%inner%v = [a, b]
    w%inner%tag = s
  end function make_wrap

  subroutine check_latched_char_ap(n, ok)
    integer, intent(inout) :: n
    integer, intent(out) :: ok
    character(len=n), allocatable :: ca
    character(len=n), pointer :: cp
    character(len=4), target :: tgt
    integer :: m_len
    n = 1
    allocate(ca)
    ca = 'abcd'
    tgt = 'wxyz'
    cp => tgt
    ok = 0
    if (len(ca) == 4 .and. ca == 'abcd' .and. len(cp) == 4 .and. cp == 'wxyz') then
      m_len = 5
      block
        character(len=m_len), allocatable :: ba
        m_len = 2
        allocate(ba)
        ba = 'hello'
        if (len(ba) == 5 .and. ba == 'hello') ok = 1
      end block
    end if
  end subroutine check_latched_char_ap

  subroutine alloc_and_drop(k)
    integer, intent(in) :: k
    type(wrap_box) :: local_w
    local_w = make_wrap(k, k, k + 1, 'tmp')
    if (local_w%inner%v(1) /= k) stop 91
  end subroutine alloc_and_drop

  subroutine read_g_assumed(buf, s)
    character(len=*), intent(in) :: buf
    character(len=*), intent(out) :: s
    read(buf, '(G6.0)') s
  end subroutine read_g_assumed
end module m_r10_ir

program r10_irgen
  use m_r10_ir
  implicit none
  integer :: n, ok, i, j, k, ios, sz1, sz2
  integer :: src_mv(3), dst_mv(3)
  integer, allocatable :: dst_al(:), aa(:), ab(:), ac(:)
  type(wrap_box) :: w1, w2, wa(2), wb(2)
  type(wrap_box), allocatable :: wp
  type(pt_r10) :: pts(-2:0)
  integer :: xw(4), yw(4), tri(3, 3), fm(2, 3)
  type(box_int) :: bw(4)
  integer, target :: tarr(5)
  integer, pointer :: pq(:)
  character(len=4), target :: cs
  character(len=:), pointer :: cp
  character(len=16) :: lines(3), grid(2, 2)
  character(len=12) :: tb1, tb2, tb3, tb4
  character(len=4) :: s4, s4b
  character(len=2) :: s2
  character(len=6) :: del_st
  integer :: r1, r2, r3, n1, n2, n3, n4
  logical :: ex1, ex2, op1
  character(len=8) :: dt_d
  character(len=10) :: dt_t
  character(len=5) :: dt_z
  integer :: dt_v(8)

  ! 1. Latched CHARACTER(LEN=n), ALLOCATABLE / POINTER after n mutates.
  n = 4
  call check_latched_char_ap(n, ok)
  if (ok /= 1 .or. n /= 1) stop 1

  ! 2. Elemental array MVBITS on explicit and allocatable arrays.
  src_mv = [15, 7, 3]
  dst_mv = [0, 0, 0]
  call mvbits(src_mv, 0, 2, dst_mv, 2)
  if (any(dst_mv /= [12, 12, 12])) stop 2
  allocate(dst_al(3))
  dst_al = 0
  call mvbits(src_mv, [0, 1, 0], [3, 2, 1], dst_al, [1, 2, 3])
  if (any(dst_al /= [14, 12, 8])) stop 3

  ! 3. Deep copy, self-assign, overwrite, array-of-derived, DEALLOCATE, and scope cleanup.
  w1 = make_wrap(1, 10, 20, 'alpha')
  w2 = w1
  w1%inner%v(1) = 999
  w1%inner%tag = 'mut'
  if (w2%inner%v(1) /= 10 .or. w2%inner%v(2) /= 20 .or. w2%inner%tag /= 'alpha') stop 4
  w2 = w2
  if (w2%inner%v(1) /= 10 .or. w2%inner%tag /= 'alpha') stop 5
  w2 = make_wrap(2, 30, 40, 'beta')
  if (w2%id /= 2 .or. w2%inner%v(2) /= 40 .or. w2%inner%tag /= 'beta') stop 6
  wa(1) = make_wrap(11, 1, 2, 'one')
  wa(2) = make_wrap(22, 3, 4, 'two')
  wb = wa
  wa(1)%inner%v(1) = -1
  if (wb(1)%inner%v(1) /= 1 .or. wb(2)%inner%tag /= 'two') stop 7
  allocate(wp)
  wp = make_wrap(3, 5, 6, 'heap')
  if (wp%inner%v(2) /= 6) stop 8
  deallocate(wp)
  do k = 1, 5
    call alloc_and_drop(k)
  end do

  ! 4. 1-based bounds on derived array component section and ALLOCATE SOURCE/MOLD=func().
  pts(-2) = pt_r10(1, 10)
  pts(-1) = pt_r10(2, 20)
  pts(0) = pt_r10(3, 30)
  if (lbound(pts%x, 1) /= 1 .or. ubound(pts%x, 1) /= 3) stop 9
  aa = pts%x
  if (lbound(aa, 1) /= 1 .or. any(aa /= [1, 2, 3])) stop 10
  allocate(ab, source=fn_ptr_neg())
  allocate(ac, mold=fn_ptr_neg())
  if (lbound(ab, 1) /= 1 .or. ubound(ab, 1) /= 4 .or. any(ab /= [10, 20, 30, 40])) stop 11
  if (lbound(ac, 1) /= 1 .or. ubound(ac, 1) /= 4) stop 12

  ! 5. WHERE with lazy elemental function and elemental defined assignment.
  xw = [0, 2, 0, 5]
  yw = -1
  where (xw /= 0)
    yw = safe_div(10, xw)
  end where
  if (any(yw /= [-1, 5, -1, 2])) stop 13
  bw = box_int(-1)
  where (xw > 0)
    bw = xw
  end where
  if (bw(1)%v /= -1 .or. bw(2)%v /= 50 .or. bw(3)%v /= -1 .or. bw(4)%v /= 20) stop 14

  ! 6. Nested rectangular & triangular FORALL and WHERE inside FORALL.
  tri = 0
  forall (i = 1:3)
    forall (j = 1:i)
      tri(i, j) = i * 10 + j
    end forall
  end forall
  if (tri(1, 1) /= 11 .or. tri(1, 2) /= 0 .or. tri(3, 2) /= 32 .or. tri(3, 3) /= 33) stop 15
  fm = reshape([1, -2, 3, -4, 5, 6], [2, 3])
  forall (i = 1:2)
    where (fm(i, :) > 0)
      fm(i, :) = fm(i, :) * 10
    end where
  end forall
  if (any(fm(1, :) /= [10, 30, 50]) .or. any(fm(2, :) /= [-2, -4, 60])) stop 16

  ! 7. ASSOCIATED(ptr, target) for array pointers and scalar CHARACTER pointers.
  tarr = [1, 2, 3, 4, 5]
  pq => tarr
  if (.not. associated(pq, tarr)) stop 17
  pq => tarr(1:2)
  if (associated(pq, tarr)) stop 18
  pq => tarr(1:5:2)
  if (associated(pq, tarr)) stop 19
  pq => tarr(1:0)
  if (associated(pq, tarr)) stop 20
  cs = 'ABCD'
  cp => cs
  if (.not. associated(cp, cs)) stop 21
  cp => cs(1:2)
  if (associated(cp, cs)) stop 21
  cp => cs(2:4)
  if (associated(cp, cs)) stop 21
  cp => cs(2:1)
  if (associated(cp, cs)) stop 22

  ! 8. Internal file CHARACTER arrays (1D, strided, 2D) WRITE & READ + EOF.
  lines = 'XXXXXXXXXXXXXXXX'
  write(lines, '(I2/I2)') 11, 22
  if (lines(1)(1:2) /= '11' .or. lines(2)(1:2) /= '22' .or. lines(3) /= 'XXXXXXXXXXXXXXXX') stop 23
  r1 = 0; r2 = 0; r3 = 99
  read(lines, '(I2)') r1, r2
  if (r1 /= 11 .or. r2 /= 22) stop 24
  r1 = 0; r2 = 0
  read(lines(1:2), *) r1, r2
  if (r1 /= 11 .or. r2 /= 22) stop 25
  read(lines(1:2), '(I2)', iostat=ios) r1, r2, r3
  if (ios >= 0 .or. r3 /= 99) stop 26
  grid = '----------------'
  write(grid, '(I2)') 1, 2, 3, 4
  read(grid, '(I2)') n1, n2, n3, n4
  if (n1 /= 1 .or. n2 /= 2 .or. n3 /= 3 .or. n4 /= 4) stop 27

  ! 9. TLn, TRn, nX non-overwriting positioning + Gw.d on CHARACTER WRITE & READ.
  write(tb1, '(A, TL2, A)') 'ABCD', 'XY'
  write(tb2, '(A, T2, 2X, A)') 'ABCDEF', 'Z'
  write(tb3, '(A, T2, TR2, A)') 'ABCDEF', 'W'
  write(tb4, '(G6.0)') 'AB'
  if (tb1 /= 'ABXY        ' .or. tb2 /= 'ABCZEF      ') stop 28
  if (tb3 /= 'ABCWEF      ' .or. tb4 /= '    AB      ') stop 29
  read('ABCD', '(A4, TL2, A2)') s4, s2
  if (s4 /= 'ABCD' .or. s2 /= 'CD') stop 30
  read('  PQRS', '(G6.0)') s4
  call read_g_assumed('  WXYZ', s4b)
  if (s4 /= 'PQRS' .or. s4b /= 'WXYZ') stop 31

  ! 10. List-directed READ null values.
  n1 = 10; n2 = 20; n3 = 30
  read('1, , 3', *) n1, n2, n3
  if (n1 /= 1 .or. n2 /= 20 .or. n3 /= 3) stop 32
  n1 = 10; n2 = 20; n3 = 30
  read(', 22, /', *) n1, n2, n3
  if (n1 /= 10 .or. n2 /= 22 .or. n3 /= 30) stop 33

  ! 11. BACKSPACE, INQUIRE(SIZE=), and CLOSE(STATUS='DELETE') (const & dynamic).
  open(unit=43, file='/tmp/badc_r10_io_test.txt', status='replace')
  write(43, '(A, TL2, A)') 'ABCD', 'XY'
  write(43, '(A, T2, 2X, A)') 'ABCDEF', 'Z'
  rewind(43)
  read(43, '(A)') tb1
  read(43, '(A)') tb2
  backspace(43)
  read(43, '(A)') tb3
  backspace(43)
  backspace(43)
  read(43, '(A)') tb4
  if (tb1 /= 'ABXY        ' .or. tb2 /= 'ABCZEF      ') stop 34
  if (tb3 /= 'ABCZEF      ' .or. tb4 /= 'ABXY        ') stop 35
  inquire(unit=43, opened=op1, size=sz1)
  inquire(file='/tmp/badc_r10_io_test.txt', exist=ex1, size=sz2)
  if (.not. op1 .or. .not. ex1 .or. sz1 /= 12 .or. sz2 /= 12) stop 36
  del_st = 'delete'
  close(43, status=del_st)
  inquire(file='/tmp/badc_r10_io_test.txt', exist=ex2)
  if (ex2) stop 37

  ! 12. DATE_AND_TIME intrinsic.
  call date_and_time(date=dt_d, time=dt_t, zone=dt_z, values=dt_v)
  if (len_trim(dt_d) /= 8 .or. len_trim(dt_t) /= 10 .or. len_trim(dt_z) /= 5) stop 38
  if (dt_v(1) < 1970 .or. dt_v(2) < 1 .or. dt_v(2) > 12 .or. dt_v(3) < 1 .or. dt_v(3) > 31) stop 39
  if (dt_v(5) < 0 .or. dt_v(5) > 23 .or. dt_v(6) < 0 .or. dt_v(6) > 59 .or. dt_v(7) < 0 .or. dt_v(7) > 59) stop 40

  stop 103
end program r10_irgen
"#;
    assert_eq!(run_all(src), 103);
}

#[test]
fn adversarial_round11_sema_and_modfile() {
    // 1. Const-eval MERGE byte cap, F77 PARAMETER struct-array cap, and .mod CONST byte cap.
    for bad in [
        concat!(
            "program p\n",
            "  logical, parameter :: m(200) = .true.\n",
            "  character(len=200000), parameter :: a(200) = merge(repeat('x', 200000), repeat('y', 200000), m)\n",
            "end program p\n",
        ),
        concat!(
            "program p\n",
            "  type :: big_t\n",
            "    character(len=200000) :: s\n",
            "  end type big_t\n",
            "  integer :: i\n",
            "  parameter (pbig = [(big_t('a'), i = 1, 200)])\n",
            "end program p\n",
        ),
    ] {
        let file = parse(bad, SourceForm::Free).expect("parse");
        let res = analyze_units(
            &[SourceUnit {
                file_name: String::from("oom_r11.f90"),
                external_only: false,
                file,
            }],
            SemaOptions::default(),
        );
        assert!(res.is_err(), "oversized constant must be rejected:\n{bad}");
    }

    // Crafted .mod with a huge CONST string array (> MAX_CONST_BYTES = 16 MiB).
    let hex_chunk: String = core::iter::repeat_n("61", 100_000).collect();
    let mut big_const_mod =
        String::from("!BADC_F90_MOD v1\nMODULE m_cbig\nCONST big A S100000 1:200 200");
    for _ in 0..200 {
        big_const_mod.push_str(" S ");
        big_const_mod.push_str(&hex_chunk);
    }
    big_const_mod.push('\n');
    assert!(
        modfile::deserialize_mod(&big_const_mod).is_none(),
        "oversized .mod CONST array must be rejected"
    );

    // Crafted .mod with a CONST array of derived structs whose storage exceeds 256 MiB.
    let mut struct_const_mod = String::from(concat!(
        "!BADC_F90_MOD v1\nMODULE m_sbig\n",
        "TYPE 0 bigs 0 0 m_sbig bigs\n",
        "FIELD buf 0 0 I4@E1:10000000\n",
        "ENDTYPE\n",
        "CONST sc A T0 1:10 10",
    ));
    for _ in 0..10 {
        struct_const_mod.push_str(" U 0 1 I 4 0");
    }
    struct_const_mod.push('\n');
    let parsed_sbig =
        modfile::deserialize_mod(&struct_const_mod).expect("deserialize small payload");
    let use_sbig = parse(
        "program p\n  use m_sbig\n  integer :: x\n  x = 1\nend program p\n",
        SourceForm::Free,
    )
    .expect("parse");
    let mut opts_sbig = SemaOptions::default();
    opts_sbig.external_modules.push(parsed_sbig);
    assert!(
        analyze_units(
            &[SourceUnit {
                file_name: String::from("sbig.f90"),
                external_only: false,
                file: use_sbig,
            }],
            opts_sbig,
        )
        .is_err(),
        "oversized imported CONST struct array must be rejected"
    );

    let src = r#"
module m_r11_imp
  implicit double precision (a-h, o-z)
  integer, parameter :: mod_kp = kind(alpha)
  type :: imp_rec
    real(kind(alpha)) :: v
  end type imp_rec
  allocatable :: m_al
  pointer :: m_pt
  integer :: m_al, m_pt
  integer :: shared_dim = 777
end module m_r11_imp

module m_r11_gen
  implicit none
  type :: pt_r11
    integer(8) :: x
  end type pt_r11
  interface pt_r11
    module procedure make_pt_i4
  end interface
  interface abs
    module procedure abs_i1_custom
  end interface
contains
  type(pt_r11) function make_pt_i4(a)
    integer(4), intent(in) :: a
    make_pt_i4 = pt_r11(int(a, 8) + 100_8)
  end function make_pt_i4

  integer function abs_i1_custom(x)
    integer(1), intent(in) :: x
    abs_i1_custom = int(x) + 50
  end function abs_i1_custom
end module m_r11_gen

integer function r11_ext_i(x)
  integer, intent(in) :: x
  r11_ext_i = x * 3 + 1
end function r11_ext_i

real(8) function r11_ext_r8(x)
  real(8), intent(in) :: x
  r11_ext_r8 = x * 2.5d0
end function r11_ext_r8

real(8) function dabs(x)
  real(8), intent(in) :: x
  dabs = -999.0d0 + x * 0.0d0
end function dabs

real(kind(x)) function r11_hdr_imp(x)
  implicit double precision (a-h, o-z)
  r11_hdr_imp = x + 0.5d0
end function r11_hdr_imp

subroutine r11_host_dummy_ext(fi, fr, out_i, out_r)
  integer, external :: fi
  real(8), external :: fr
  integer, intent(out) :: out_i
  real(8), intent(out) :: out_r
  call inner()
contains
  subroutine inner()
    out_i = fi(6)
    out_r = fr(4.0d0)
  end subroutine inner
end subroutine r11_host_dummy_ext

subroutine r11_f77_param_coercion(out_x, out_d, out_s)
  parameter (px = 2, pd = 3.9d0, ps = 'hi')
  real(8) :: px, out_x
  double precision :: pd, out_d
  character(len=5) :: ps, out_s
  out_x = px
  out_d = pd
  out_s = ps
end subroutine r11_f77_param_coercion

subroutine r11_save_ptr_proc(first_time, out_v)
  logical, intent(in) :: first_time
  integer, intent(out) :: out_v
  integer, target, save :: t1 = 11, t2 = 22
  integer, pointer :: p => t1
  out_v = p
  if (first_time) p => t2
end subroutine r11_save_ptr_proc

subroutine r11_dim_shadow_host(out_v)
  use m_r11_imp, only: shared_dim
  integer :: out_v
  dimension :: shared_dim(2)
  shared_dim = [4, 9]
  call read_inner()
contains
  subroutine read_inner()
    out_v = shared_dim(1) + shared_dim(2)
  end subroutine read_inner
end subroutine r11_dim_shadow_host

real(8) function r11_apply_r8(f, v)
  interface
    real(8) function f(x)
      real(8), intent(in) :: x
    end function f
  end interface
  real(8), intent(in) :: v
  r11_apply_r8 = f(v)
end function r11_apply_r8

subroutine r11_implicit_i8_loops(out_fa, out_ac)
  implicit integer(8) (i-n)
  integer(8), intent(out) :: out_fa, out_ac
  integer(8) :: a(2), b(2)
  forall (i = 1_8:2_8)
    a(i) = int(kind(i), 8) * 100_8 + i
  end forall
  b = [(int(kind(j), 8) * 10_8 + j, j = 1_8, 2_8)]
  out_fa = a(1) + a(2)
  out_ac = b(1) + b(2)
end subroutine r11_implicit_i8_loops

program r11_sema
  use m_r11_imp
  use m_r11_gen
  implicit none
  integer, external :: r11_ext_i
  real(8), external :: r11_ext_r8, r11_hdr_imp, r11_apply_r8
  intrinsic :: dabs
  integer :: oi, v1, v2, n_len, b_sum, k, stf_x, stf
  real(8) :: or8, px, pd
  character(len=5) :: ps
  type(imp_rec) :: ir
  type(pt_r11) :: p1, p2
  integer(8) :: ofa, oac
  integer, target :: mtgt = 55, ltgt = 66
  allocatable :: loc_al
  pointer :: loc_pt
  integer :: loc_al, loc_pt

  ! Statement function in host scope, later shadowed inside BLOCK.
  stf(stf_x) = stf_x + 100

  ! 1. Host dummy EXTERNAL functions called from CONTAINS.
  call r11_host_dummy_ext(r11_ext_i, r11_ext_r8, oi, or8)
  if (oi /= 19 .or. abs(or8 - 10.0d0) > 1.0e-12_8) stop 1

  ! 2. BLOCK-scoped CHARACTER(LEN=n), POINTER and ALLOCATABLE with runtime n.
  n_len = 4
  block
    character(len=n_len), pointer :: bp
    character(len=n_len), allocatable :: ba
    character(len=6), target :: src6
    n_len = 1
    src6 = 'abcdef'
    bp => src6
    allocate(ba)
    ba = 'wxyz'
    if (len(bp) /= 4 .or. bp /= 'abcd') stop 2
    if (len(ba) /= 4 .or. ba /= 'wxyz') stop 3
  end block

  ! 3. F77 PARAMETER before TypeDecl (coerced to REAL(8), DOUBLE PRECISION, CHARACTER(5)).
  call r11_f77_param_coercion(px, pd, ps)
  if (abs(px - 2.0d0) > 1.0e-12_8 .or. abs(pd - 3.9d0) > 1.0e-12_8 .or. ps /= 'hi   ') stop 4

  ! 4. IMPLICIT DOUBLE PRECISION KIND(x) in function header, module PARAMETER, and TYPE field.
  if (mod_kp /= 8 .or. kind(ir%v) /= 8) stop 5
  if (abs(r11_hdr_imp(1.25d0) - 1.75d0) > 1.0e-12_8) stop 6

  ! 5. BLOCK shadowing statement function, EXTERNAL, two INTERFACEs, and TYPE+INTERFACE ctor.
  block
    integer :: stf(3), r11_ext_i, bi1, bi2
    type :: bpair
      integer :: v
    end type bpair
    interface bpair
      procedure make_bpair_r
    end interface
    interface bg
      procedure make_bpair_i
    end interface
    interface bg
      procedure make_bpair_r
    end interface
    type(bpair) :: bp1
    stf = [1, 2, 3]
    r11_ext_i = 9
    bp1 = bpair(5)
    bi1 = bpair(2.0)
    bi2 = bg(4) + bg(3.0)
    b_sum = sum(stf) + r11_ext_i + bp1%v + bi1 + bi2
  end block
  if (b_sum /= 6 + 9 + 5 + 22 + 14 + 23) stop 7
  if (stf(7) /= 107 .or. r11_ext_i(2) /= 7) stop 8

  ! 6. Forward target in BLOCK and procedure-scope SAVE pointer initialization.
  b_sum = 0
  do k = 1, 2
    block
      integer, pointer, save :: fptr => ftgt
      integer, target, save :: ftgt = 42
      b_sum = b_sum + fptr
      fptr => ltgt
    end block
  end do
  if (b_sum /= 42 + 66) stop 9
  call r11_save_ptr_proc(.true., v1)
  call r11_save_ptr_proc(.false., v2)
  if (v1 /= 11 .or. v2 /= 22) stop 10

  ! 7. Attribute-only scalar ALLOCATABLE/POINTER (module & local) + DIMENSION shadowing USE var.
  allocate(m_al, loc_al)
  m_al = 31
  loc_al = 32
  m_pt => mtgt
  loc_pt => ltgt
  if (m_al + loc_al + m_pt + loc_pt /= 31 + 32 + 55 + 66) stop 11
  deallocate(m_al, loc_al)
  call r11_dim_shadow_host(oi)
  if (oi /= 13 .or. shared_dim /= 777) stop 12

  ! 8. INTRINSIC :: dabs takes precedence over unrelated external function dabs.
  if (abs(r11_apply_r8(dabs, -7.5d0) - 7.5d0) > 1.0e-12_8) stop 13

  ! 9. Extended intrinsic ABS falls through to intrinsic ABS(i4); generic ctor no recursion.
  if (abs(-5_4) /= 5 .or. abs(4_1) /= 54) stop 14
  p1 = pt_r11(7_4)
  p2 = pt_r11(9_8)
  if (p1%x /= 107_8 .or. p2%x /= 9_8) stop 15

  ! 10. FORALL and ArrayCtor implied-DO honor IMPLICIT INTEGER(8) (i-n).
  call r11_implicit_i8_loops(ofa, oac)
  if (ofa /= 1603_8 .or. oac /= 163_8) stop 16

  stop 111
contains
  integer function make_bpair_i(a)
    integer, intent(in) :: a
    make_bpair_i = a + 10
  end function make_bpair_i

  integer function make_bpair_r(a)
    real, intent(in) :: a
    make_bpair_r = int(a) + 20
  end function make_bpair_r
end program r11_sema
"#;
    assert_eq!(run_all(src), 111);
}

#[test]
fn adversarial_round11_irgen() {
    let src = r#"
module m_r11_ir
  implicit none
  type :: box
    integer, allocatable :: v(:)
    character(len=3), allocatable :: tag
  end type box

  type :: node
    integer :: id = 0
    type(node), allocatable :: next
  end type node

  type :: ebox
    integer :: v
    character(len=4) :: s
  end type ebox

  interface assignment(=)
    module procedure assign_ebox
    module procedure assign_ebox_char
  end interface

  integer, target :: g_arr(4) = [10, 20, 30, 40]
  integer :: g_ptr_calls = 0
contains
  function mk_box(a, b, t) result(r)
    integer, intent(in) :: a, b
    character(len=3), intent(in) :: t
    type(box) :: r
    r%v = [a, b]
    allocate(r%tag)
    r%tag = t
  end function mk_box

  function mk_box_arr(n) result(res)
    integer, intent(in) :: n
    type(box) :: res(n)
    integer :: i
    do i = 1, n
      res(i) = mk_box(i, i * 10, 'arr')
    end do
  end function mk_box_arr

  subroutine mutate_value_scalar(b, out_v)
    type(box), value :: b
    integer, intent(out) :: out_v
    b%v(1) = 999
    b%tag = 'ZZZ'
    out_v = b%v(1) + b%v(2)
  end subroutine mutate_value_scalar

  subroutine mutate_value_explicit(b, n, out_v)
    integer, intent(in) :: n
    type(box), value :: b(n)
    integer, intent(out) :: out_v
    b(1)%v(1) = 888
    deallocate(b(2)%v)
    out_v = b(1)%v(1)
  end subroutine mutate_value_explicit

  subroutine mutate_value_assumed(b, out_v)
    type(box), value :: b(:)
    integer, intent(out) :: out_v
    b(1)%v(2) = 777
    out_v = b(1)%v(2)
  end subroutine mutate_value_assumed

  subroutine opt_value_box(b, out_v)
    type(box), value, optional :: b
    integer, intent(out) :: out_v
    if (present(b)) then
      b%v(1) = 555
      out_v = b%v(1)
    else
      out_v = -1
    end if
  end subroutine opt_value_box

  function block_early_return(do_ret, n) result(r)
    logical, intent(in) :: do_ret
    integer, intent(in) :: n
    integer :: r
    r = 0
    if (.false.) then
      block
        type(box) :: never_arr(n)
        type(box) :: never_s
        never_s = mk_box(1, 2, 'bad')
        never_arr(1) = never_s
        r = -99
      end block
    end if
    block
      type(box) :: live_arr(n)
      type(box) :: live_s
      live_s = mk_box(5, 6, 'ok ')
      live_arr(1) = mk_box(7, 8, 'yes')
      r = live_s%v(1) + live_arr(1)%v(2)
      if (do_ret) return
      r = r + 100
    end block
  end function block_early_return

  function get_p(want_full) result(p)
    logical, intent(in) :: want_full
    integer, pointer :: p(:)
    g_ptr_calls = g_ptr_calls + 1
    if (want_full) then
      p => g_arr
    else
      p => g_arr(1:2)
    end if
  end function get_p

  elemental integer function add_opt_e(a, b)
    integer, intent(in) :: a
    integer, intent(in), optional :: b
    if (present(b)) then
      add_opt_e = a + b
    else
      add_opt_e = a * 10
    end if
  end function add_opt_e

  elemental logical function gt_opt_e(a, b)
    integer, intent(in) :: a
    integer, intent(in), optional :: b
    if (present(b)) then
      gt_opt_e = a > b
    else
      gt_opt_e = a > 2
    end if
  end function gt_opt_e

  subroutine where_opt_elem(a, m, out1, b)
    integer, intent(in) :: a(:)
    logical, intent(in) :: m(:)
    integer, intent(inout) :: out1(:)
    integer, intent(in), optional :: b(:)
    where (m)
      out1 = add_opt_e(a, b)
    elsewhere (gt_opt_e(a, b))
      out1 = -add_opt_e(a, b)
    end where
  end subroutine where_opt_elem

  elemental subroutine assign_ebox(lhs, rhs)
    type(ebox), intent(out) :: lhs
    type(ebox), intent(in) :: rhs
    lhs%v = rhs%v + 1
    lhs%s = rhs%s
  end subroutine assign_ebox

  elemental subroutine assign_ebox_char(lhs, rhs)
    type(ebox), intent(out) :: lhs
    character(len=*), intent(in) :: rhs
    lhs%v = len_trim(rhs)
    lhs%s = rhs
  end subroutine assign_ebox_char
end module m_r11_ir

program r11_irgen
  use m_r11_ir
  implicit none
  type(box) :: b1, b2, ba(4), bb(2), bpack(2), bunp(2), bsp(2, 2), bsh(3)
  type(box) :: bmat(2, 2), brsh(2, 2)
  type(box), allocatable :: bfrom(:), bto(:), bauto(:)
  type(node) :: root
  type(ebox) :: eb(4)
  integer :: idx(2), ov, i, j, k, a_mv(4), lim(3), tri(3, 3), m2(3, 3)
  integer :: wm(2, 3), wv(4), wout(4), widx(2)
  logical :: lmask(2), wmask(4)
  character(len=4) :: ctmp

  ! 1. Derived type with CHARACTER(LEN=3), ALLOCATABLE + intrinsics (MERGE/PACK/UNPACK/SPREAD/RESHAPE/SHIFT).
  b1 = mk_box(1, 2, 'abc')
  b2 = mk_box(3, 4, 'xyz')
  ba = [b1, b2, b1, b2]
  if (ba(1)%tag /= 'abc' .or. ba(2)%tag /= 'xyz' .or. ba(4)%v(2) /= 4) stop 1
  b1%tag = 'mut'
  b1%v(1) = -1
  if (ba(1)%tag /= 'abc' .or. ba(1)%v(1) /= 1) stop 2

  b1 = merge(ba(1), ba(2), .true.)
  b2 = merge(ba(1), ba(2), .false.)
  if (b1%v(1) /= 1 .or. b2%v(1) /= 3 .or. b2%tag /= 'xyz') stop 3

  bpack = pack(ba, [.true., .false., .false., .true.])
  if (bpack(1)%v(1) /= 1 .or. bpack(2)%v(1) /= 3) stop 4
  lmask = [.false., .true.]
  bunp = unpack([mk_box(9, 10, 'up ')], lmask, mk_box(7, 8, 'fld'))
  if (bunp(1)%v(1) /= 7 .or. bunp(2)%v(1) /= 9 .or. bunp(2)%tag /= 'up ') stop 5
  bsp = spread(ba(1:2), 2, 2)
  if (bsp(1, 2)%v(2) /= 2 .or. bsp(2, 2)%tag /= 'xyz') stop 6
  bmat = reshape(ba, [2, 2])
  brsh = reshape(ba, [2, 2], order=[2, 1])
  if (bmat(2, 1)%v(1) /= 3 .or. brsh(1, 2)%v(1) /= 3) stop 7
  bsh = cshift(ba(1:3), 1)
  if (bsh(1)%v(1) /= 3 .or. bsh(3)%v(1) /= 1) stop 8
  bsh = eoshift(ba(1:3), 1, boundary=mk_box(5, 6, 'bnd'))
  if (bsh(1)%v(1) /= 3 .or. bsh(3)%v(1) /= 5 .or. bsh(3)%tag /= 'bnd') stop 9

  ! 2. Scalar broadcast a = a(1) on derived array with allocatables (no UAF).
  ba(1) = mk_box(41, 42, 'one')
  ba = ba(1)
  if (any([ba(1)%v(1), ba(2)%v(1), ba(3)%v(1), ba(4)%v(1)] /= 41)) stop 10
  ba(2)%v(1) = 99
  if (ba(1)%v(1) /= 41 .or. ba(3)%v(1) /= 41) stop 11
  idx = [3, 1]
  ba(idx) = ba(3)
  if (ba(1)%v(2) /= 42 .or. ba(3)%tag /= 'one') stop 12

  ! 3. Recursive derived type self-subcomponent assignment a = a%next (no UAF).
  root%id = 1
  allocate(root%next)
  root%next%id = 2
  allocate(root%next%next)
  root%next%next%id = 3
  root = root%next
  if (root%id /= 2 .or. .not. allocated(root%next) .or. root%next%id /= 3) stop 13
  root = root%next
  if (root%id /= 3 .or. allocated(root%next)) stop 14

  ! 4. BLOCK-scoped derived locals (skipped branch, loop, early RETURN).
  if (block_early_return(.true., 3) /= 13) stop 15
  if (block_early_return(.false., 3) /= 113) stop 16
  do k = 1, 4
    block
      type(box) :: loop_b(2)
      loop_b(1) = mk_box(k, k + 1, 'lp ')
      loop_b(2) = loop_b(1)
      if (loop_b(2)%v(1) /= k) stop 17
    end block
  end do

  ! 5. VALUE derived dummy params (scalar, explicit, assumed, optional) deep-clone & cleanup.
  b1 = mk_box(11, 12, 'val')
  call mutate_value_scalar(b1, ov)
  if (ov /= 1011 .or. b1%v(1) /= 11 .or. b1%tag /= 'val') stop 18
  bb(1) = mk_box(21, 22, 'ex1')
  bb(2) = mk_box(23, 24, 'ex2')
  call mutate_value_explicit(bb, 2, ov)
  if (ov /= 888 .or. bb(1)%v(1) /= 21 .or. .not. allocated(bb(2)%v)) stop 19
  call mutate_value_assumed(bb, ov)
  if (ov /= 777 .or. bb(1)%v(2) /= 22) stop 20
  call opt_value_box(out_v=ov)
  if (ov /= -1) stop 21
  call opt_value_box(b1, ov)
  if (ov /= 555 .or. b1%v(1) /= 11) stop 22

  ! 6. ASSOCIATED(get_p(), target) evaluates pointer-function exactly ONCE.
  g_ptr_calls = 0
  if (.not. associated(get_p(.true.), g_arr)) stop 23
  if (g_ptr_calls /= 1) stop 24
  if (associated(get_p(.false.), g_arr)) stop 25
  if (g_ptr_calls /= 2) stop 26

  ! 7. WHERE / ELSEWHERE with absent & present OPTIONAL dummy array in elemental call.
  wmask = [.true., .false., .true., .false.]
  wout = 0
  call where_opt_elem([1, 2, 3, 4], wmask, wout)
  if (any(wout /= [10, 0, 30, -40])) stop 27
  wout = 0
  call where_opt_elem([1, 2, 3, 4], wmask, wout, [5, 1, 5, 5])
  if (any(wout /= [6, -3, 8, 0])) stop 28

  ! 8. Elemental defined assignment: overlapping slices, scalar char broadcast, vector LHS, WHERE vector LHS.
  do i = 1, 4
    eb(i)%v = i * 10
    eb(i)%s = 'aaaa'
  end do
  eb(2:4) = eb(1:3)
  if (eb(1)%v /= 10 .or. eb(2)%v /= 11 .or. eb(3)%v /= 21 .or. eb(4)%v /= 31) stop 29
  ctmp = 'hi  '
  eb = ctmp
  if (any([eb(1)%v, eb(2)%v, eb(3)%v, eb(4)%v] /= 2) .or. eb(3)%s /= 'hi  ') stop 30
  eb(1)%s = 'wxyz'
  eb = eb(1)%s
  if (eb(2)%s /= 'wxyz' .or. eb(4)%v /= 4) stop 31
  do i = 1, 4
    eb(i)%v = i
    eb(i)%s = 'init'
  end do
  idx = [4, 2]
  eb(idx) = [ebox(10, 'x   '), ebox(20, 'y   ')]
  if (eb(4)%v /= 11 .or. eb(2)%v /= 21 .or. eb(1)%v /= 1) stop 32
  where ([.true., .false.])
    eb(idx) = [ebox(50, 'p   '), ebox(60, 'q   ')]
  end where
  if (eb(4)%v /= 51 .or. eb(2)%v /= 21) stop 33

  ! 9. Triangular nested FORALL: snapshotted bounds & inner mask + derived/allocatable LHS.
  lim = [2, 3, 1]
  tri = 0
  m2 = reshape([1, 1, 1, 0, 1, 0, 0, 1, 0], [3, 3])
  forall (i = 1:3)
    forall (j = 1:lim(i), m2(i, j) == 1)
      m2(i, j) = 0
      tri(i, j) = i * 10 + j
    end forall
  end forall
  if (tri(1, 1) /= 11 .or. tri(1, 2) /= 0 .or. tri(2, 1) /= 21 .or. tri(2, 2) /= 22 .or. tri(2, 3) /= 23 .or. tri(3, 1) /= 31) stop 34

  ! Mutating lim(i) in stmt 1 must not change stmt 2 bounds.
  lim = [1, 2, 1]
  tri = 0
  forall (i = 1:3)
    forall (j = 1:lim(i))
      lim(i) = 100
      tri(i, j) = i + j
    end forall
  end forall
  if (tri(1, 1) /= 2 .or. tri(1, 2) /= 0 .or. tri(2, 2) /= 4 .or. tri(2, 3) /= 0 .or. tri(3, 1) /= 4) stop 35

  ! 10. WHERE + ELSEWHERE inside FORALL and vector-subscripted LHS inside FORALL WHERE.
  wm = reshape([1, -2, 0, 3, -4, 0], [2, 3])
  forall (i = 1:2)
    where (wm(i, :) > 0)
      wm(i, :) = wm(i, :) * 10
    elsewhere (wm(i, :) < 0)
      wm(i, :) = -wm(i, :)
    elsewhere
      wm(i, :) = 99
    end where
  end forall
  if (any(wm(1, :) /= [10, 99, 4]) .or. any(wm(2, :) /= [2, 30, 99])) stop 36

  wv = [1, 2, 3, 4]
  widx = [4, 2]
  forall (i = 1:1)
    where ([.true., .false.])
      wv(widx) = [77, 88]
    elsewhere
      wv(widx) = [55, 66]
    end where
  end forall
  if (any(wv /= [1, 66, 3, 77])) stop 37

  ! 11. Elemental array MVBITS with overlapping slices & vector-subscripted TO.
  a_mv = [1, 2, 4, 8]
  call mvbits(a_mv(1:3), 0, 8, a_mv(2:4), 0)
  if (any(a_mv /= [1, 1, 2, 4])) stop 38
  a_mv = [0, 0, 0, 0]
  call mvbits([9, 8], 0, 8, a_mv([4, 2]), 0)
  if (any(a_mv /= [0, 8, 0, 9])) stop 39

  ! 12. MOVE_ALLOC, ALLOCATE(SOURCE=[...]), and automatic derived array return (no leaks).
  allocate(bfrom(2), bto(2))
  bfrom = [mk_box(1, 2, 'f1 '), mk_box(3, 4, 'f2 ')]
  bto = [mk_box(5, 6, 't1 '), mk_box(7, 8, 't2 ')]
  call move_alloc(bfrom, bto)
  if (allocated(bfrom) .or. .not. allocated(bto) .or. bto(2)%v(1) /= 3) stop 40
  deallocate(bto)
  allocate(bto, source=[mk_box(9, 10, 's1 '), mk_box(11, 12, 's2 ')])
  if (bto(1)%tag /= 's1 ' .or. bto(2)%v(2) /= 12) stop 41
  bauto = mk_box_arr(3)
  if (size(bauto) /= 3 .or. bauto(3)%v(2) /= 30) stop 42

  stop 112
end program r11_irgen
"#;
    assert_eq!(run_all(src), 112);
}

#[test]
fn adversarial_round12_sema_and_const_eval() {
    let src = r#"
module m_r12_data
  implicit integer(8) (k)
  integer :: md(2), mk(8)
  data (md(k), k = 1, 2) / 11, 22 /
  data mk(kind(k)) / 77 /
end module m_r12_data

module m_r12_seq_a
  implicit none
  type :: seq_t
    sequence
    integer :: a
    integer :: b
  end type seq_t
  type, bind(c) :: c_t
    integer :: x
    integer :: y
  end type c_t
  interface combine
    module procedure combine_seq
    module procedure combine_c
  end interface combine
  interface operator(+)
    module procedure add_seq
  end interface operator(+)
  interface assignment(=)
    module procedure assign_seq_from_int
  end interface assignment(=)
contains
  integer function combine_seq(p)
    type(seq_t), intent(in) :: p
    combine_seq = p%a * 10 + p%b
  end function combine_seq
  integer function combine_c(p)
    type(c_t), intent(in) :: p
    combine_c = p%x * 100 + p%y
  end function combine_c
  type(seq_t) function add_seq(p, q)
    type(seq_t), intent(in) :: p, q
    add_seq%a = p%a + q%a
    add_seq%b = p%b + q%b
  end function add_seq
  subroutine assign_seq_from_int(lhs, rhs)
    type(seq_t), intent(out) :: lhs
    integer, intent(in) :: rhs
    lhs%a = rhs / 10
    lhs%b = mod(rhs, 10)
  end subroutine assign_seq_from_int
end module m_r12_seq_a

module m_r12_definit
  type :: def_t
    integer :: a = 42
    integer :: b = 7
  end type def_t
  implicit type(def_t) (u)
  save :: u_mod
end module m_r12_definit

integer function ext_ifun(n)
  integer, intent(in) :: n
  ext_ifun = n * 3 + 1
end function ext_ifun

double precision function ext_dfun(x)
  double precision, intent(in) :: x
  ext_dfun = x * 2.5d0
end function ext_dfun

subroutine check_implicit_ext(res_i, res_d)
  implicit double precision (e)
  external :: ext_ifun, ext_dfun
  integer, intent(out) :: res_i
  double precision, intent(out) :: res_d
  call inner_call()
contains
  subroutine inner_call()
    implicit none
    res_i = ext_ifun(5)
    res_d = ext_dfun(4.0d0)
  end subroutine inner_call
end subroutine check_implicit_ext

subroutine check_stmt_fn_interleaved(out_v)
  implicit none
  integer, intent(out) :: out_v
  integer :: sf1, sf2, x, off
  sf1(x) = x + 2
  data off / 10 /
100 format(I0)
  sf2(x) = sf1(x) + off
  out_v = sf2(5)
end subroutine check_stmt_fn_interleaved

subroutine check_seq_bindc(out_s, out_c, out_a, out_eq)
  use m_r12_seq_a, only: combine, operator(+), assignment(=)
  implicit none
  type :: seq_t
    sequence
    integer :: a
    integer :: b
  end type seq_t
  type, bind(c) :: c_t
    integer :: x
    integer :: y
  end type c_t
  integer, intent(out) :: out_s, out_c, out_a, out_eq
  type(seq_t) :: s1, s2, s3
  type(c_t) :: c1
  s1 = seq_t(3, 4)
  s2 = seq_t(1, 2)
  c1 = c_t(5, 6)
  out_s = combine(s1)
  out_c = combine(c1)
  s3 = s1 + s2
  out_a = s3%a * 10 + s3%b
  s3 = 89
  out_eq = s3%a * 10 + s3%b
end subroutine check_seq_bindc

subroutine check_definit_scopes(o1, o2, o3, o4)
  use m_r12_definit, only: def_t, u_mod
  implicit type(def_t) (u)
  integer, intent(out) :: o1, o2, o3, o4
  o1 = u_mod%a + u_mod%b
  o2 = u_imp%a * 10 + u_imp%b
  block
    save :: u_bs
    target :: u_bt
    o3 = u_bs%a + u_bs%b
    o4 = u_bt%a * 10 + u_bt%b
  end block
end subroutine check_definit_scopes

subroutine check_block_data_isolation(r1, r2)
  integer, intent(out) :: r1, r2
  block
    data m / 7 /
    r1 = m
  end block
  block
    data m / 9 /
    r2 = m
  end block
end subroutine check_block_data_isolation

subroutine check_host_shadowing(out_rf, out_ok)
  integer(8) :: x
  integer :: tx, ta_host, tp_host
  real, intent(out) :: out_rf
  integer, intent(out) :: out_ok
  external :: ext_ifun
  integer :: ext_ifun
  x = 999_8
  out_rf = shadow_dummy(2.5)
  tx = 123
  ta_host = 456
  tp_host = 789
  call shadow_attrs()
  out_ok = 0
  if (x == 999_8 .and. tx == 123 .and. ta_host == 456 .and. tp_host == 789 .and. ext_ifun(4) == 13) then
    out_ok = 1
  end if
contains
  function shadow_dummy(x) result(res)
    integer, parameter :: kx = kind(x)
    real(kx) :: res
    res = x * 2.0
  end function shadow_dummy

  subroutine shadow_attrs()
    target :: tx
    allocatable :: ta_host(:)
    pointer :: tp_host
    allocatable :: ext_ifun(:)
    tx = 1
    allocate(ta_host(2))
    ta_host = [7, 8]
    tp_host => tx
    if (tp_host /= 1 .or. ta_host(2) /= 8) stop 15
    allocate(ext_ifun(1))
    ext_ifun(1) = 55
    if (ext_ifun(1) /= 55) stop 16
  end subroutine shadow_attrs
end subroutine check_host_shadowing

subroutine check_proc_data_kind(o1, o2)
  implicit integer(8) (k)
  integer, intent(out) :: o1, o2
  integer :: pd(2), pk(8)
  data (pd(k), k = 1, 2) / 31, 42 /
  data pk(kind(k)) / 88 /
  o1 = pd(1) + pd(2)
  o2 = pk(8)
end subroutine check_proc_data_kind

subroutine check_const_ido_kinds(o_k1, o_k2, o_big)
  implicit integer(8) (j)
  integer(8) :: i
  integer(8), parameter :: big(2) = [(i, i = 3000000000_8, 3000000001_8)]
  integer, parameter :: k1 = kind([(i, i = 1, 2)])
  integer, parameter :: k2 = kind([(j, j = 1, 2)])
  integer, intent(out) :: o_k1, o_k2
  integer(8), intent(out) :: o_big
  o_k1 = k1
  o_k2 = k2
  o_big = big(2) - big(1) + (big(1) - 3000000000_8)
end subroutine check_const_ido_kinds

program r12_sema
  use m_r12_data
  implicit none
  type :: blk_box
    integer :: tag
    integer, allocatable :: arr(:)
  end type blk_box
  integer :: ri, os, oc, oa, oeq, o1, o2, o3, o4, sh_ok
  integer :: br1, br2, pk1, pk2, iter, sf_v
  integer(8) :: pbig
  double precision :: rd
  real :: rf

  ! 1. Const-eval implied-DO kind resolution.
  call check_const_ido_kinds(pk1, pk2, pbig)
  if (pk1 /= 8 .or. pk2 /= 8 .or. pbig /= 1_8) stop 1

  ! 2. DATA implied-DO and designator kind under IMPLICIT INTEGER(8).
  if (md(1) /= 11 .or. md(2) /= 22 .or. mk(8) /= 77) stop 2
  call check_proc_data_kind(o1, o2)
  if (o1 /= 73 .or. o2 /= 88) stop 3

  ! 3 & 4. Internal function dummy + standalone TARGET/ALLOCATABLE/POINTER shadowing host entities.
  call check_host_shadowing(rf, sh_ok)
  if (abs(rf - 5.0) > 1.0e-5 .or. sh_ok /= 1) stop 4

  ! 5. BLOCK local derived var promoted to static SAVE by DATA keeps allocatable across iterations.
  do iter = 1, 2
    block
      type(blk_box) :: bv
      data bv%tag / 5 /
      if (iter == 1) then
        if (bv%tag /= 5 .or. allocated(bv%arr)) stop 7
        allocate(bv%arr(2))
        bv%arr = [10, 20]
        bv%tag = 6
      else
        if (bv%tag /= 6 .or. .not. allocated(bv%arr)) stop 8
        if (bv%arr(1) /= 10 .or. bv%arr(2) /= 20) stop 9
        deallocate(bv%arr)
      end if
    end block
  end do

  ! 6. Implicit DATA vars inside separate BLOCKs are isolated.
  call check_block_data_isolation(br1, br2)
  if (br1 /= 7 .or. br2 /= 9) stop 10

  ! 7. Inherited implicitly-typed host EXTERNAL called under IMPLICIT NONE.
  call check_implicit_ext(ri, rd)
  if (ri /= 16 .or. abs(rd - 10.0d0) > 1.0d-9) stop 11

  ! 8. SEQUENCE and BIND(C) derived compatibility across scopes.
  call check_seq_bindc(os, oc, oa, oeq)
  if (os /= 34 .or. oc /= 506 .or. oa /= 46 .or. oeq /= 89) stop 12

  ! 9. Interleaved DATA and FORMAT between statement functions.
  call check_stmt_fn_interleaved(sf_v)
  if (sf_v /= 17) stop 13

  ! 10. IMPLICIT TYPE(t) default init on attribute-only module/BLOCK/implicit vars.
  call check_definit_scopes(o1, o2, o3, o4)
  if (o1 /= 49 .or. o2 /= 427 .or. o3 /= 49 .or. o4 /= 427) stop 14

  stop 121
end program r12_sema
"#;
    assert_eq!(run_all(src), 121);
}

#[test]
fn adversarial_round12_irgen() {
    let src = r#"
module m_r12_irgen
  implicit none
  type :: box
    integer :: id = 0
    integer, allocatable :: v(:)
  end type box
contains
  type(box) function mk_box(k)
    integer, intent(in) :: k
    mk_box%id = k
    allocate(mk_box%v(2))
    mk_box%v = [k, k * 10]
  end function mk_box

  function mk_pair() result(r)
    type(box) :: r(2)
    r(1) = mk_box(1)
    r(2) = mk_box(2)
  end function mk_pair

  function mk_boxes() result(r)
    type(box), allocatable :: r(:)
    allocate(r(4))
    r(1) = mk_box(1)
    r(2) = mk_box(2)
    r(3) = mk_box(3)
    r(4) = mk_box(4)
  end function mk_boxes

  elemental type(box) function elem_mk_box(k)
    integer, intent(in) :: k
    elem_mk_box%id = k
    allocate(elem_mk_box%v(1))
    elem_mk_box%v(1) = k * 3
  end function elem_mk_box

  elemental integer function elem_get_id(b)
    type(box), intent(in) :: b
    elem_get_id = b%id + b%v(1)
  end function elem_get_id

  subroutine take_box(b, out_v)
    type(box), intent(in) :: b
    integer, intent(out) :: out_v
    out_v = b%id + b%v(2)
  end subroutine take_box

  elemental subroutine double_into(a, b)
    integer, intent(in) :: a
    integer, intent(out) :: b
    b = a * 2 + 1
  end subroutine double_into

  elemental subroutine swap_elem(x, y)
    integer, intent(inout) :: x, y
    integer :: t
    t = x
    x = y
    y = t
  end subroutine swap_elem

  elemental function make_dyn_str(k, tmpl, bias) result(s)
    integer, intent(in) :: k
    character(len=*), intent(in) :: tmpl
    integer, intent(in), optional :: bias
    character(len=len(tmpl)) :: s
    integer :: b
    b = 0
    if (present(bias)) b = bias
    if (k + b == 2) then
      s = 'TW'
    else if (k + b == 4) then
      s = 'FR'
    else
      s = 'XX'
    end if
  end function make_dyn_str

  elemental integer function elem_add(a, opt)
    integer, intent(in) :: a
    integer, intent(in), optional :: opt
    if (present(opt)) then
      elem_add = a + opt
    else
      elem_add = a * 10
    end if
  end function elem_add

  elemental integer function safe_div(a, opt_bias)
    integer, intent(in) :: a
    integer, intent(in), optional :: opt_bias
    integer :: b
    b = 0
    if (present(opt_bias)) b = opt_bias
    safe_div = 100 / a + b
  end function safe_div

  subroutine host_opt_where(a, out_r, opt)
    integer, intent(in) :: a(:)
    integer, intent(out) :: out_r(:)
    integer, intent(in), optional :: opt(:)
    call inner_w()
  contains
    subroutine inner_w()
      where (a > 0)
        out_r = elem_add(a, opt)
      elsewhere
        out_r = -1
      end where
    end subroutine inner_w
  end subroutine host_opt_where
end module m_r12_irgen

program r12_irgen
  use m_r12_irgen
  implicit none
  integer :: a(4), b(4), x(4), y(4), idx(2), idx2(2), r(4)
  integer :: cube(4, 4, 2), mat(4, 3), den(4, 3), i, j, k, iter, tv
  logical :: fm1(4, 3), fm2(4, 3)
  character(len=2) :: sout(4)
  character(len=4), target :: cs
  character(len=:), pointer :: cp
  character(len=32) :: iobuf
  type(box) :: b_var, b_m, b_arr2(2), b_sh(2), b_mat(2, 2), b_sp(2, 2), b_ac(2)
  type(box), allocatable :: b_alloc, b_pk(:), b_unp(:), b_s1(:)
  integer :: sh1(1), lb1(1), ub1(1), iv_out(2)
  integer(8) :: tr_a(2), tr_s

  ! 1. ELEMENTAL SUBROUTINE with INTENT(OUT)/(INOUT) at arg_idx >= 1, overlap, and vector subscripts.
  a = [1, 2, 3, 4]
  b = 0
  call double_into(a, b)
  if (any(b /= [3, 5, 7, 9])) stop 1
  a = [1, 2, 3, 4]
  call double_into(a(1:3), a(2:4))
  if (any(a /= [1, 3, 5, 7])) stop 2
  x = [10, 20, 30, 40]
  y = [1, 2, 3, 4]
  call swap_elem(x, y)
  if (any(x /= [1, 2, 3, 4]) .or. any(y /= [10, 20, 30, 40])) stop 3
  b = [0, 0, 0, 0]
  idx = [4, 2]
  call double_into([5, 6], b(idx))
  if (any(b /= [0, 13, 0, 11])) stop 4
  x = [1, 2, 3, 4]
  y = [10, 20, 30, 40]
  idx2 = [3, 1]
  call swap_elem(x(idx), y(idx2))
  if (x(4) /= 30 .or. x(2) /= 10 .or. y(3) /= 4 .or. y(1) /= 2) stop 5

  ! 2. WHERE with dynamic-length ELEMENTAL function (leading/middle false & all-false masks).
  a = [0, 2, -1, 4]
  sout = '--'
  where (a > 0) sout = make_dyn_str(a, 'ab')
  if (sout(1) /= '--' .or. sout(2) /= 'TW' .or. sout(3) /= '--' .or. sout(4) /= 'FR') stop 6
  a = [0, -1, -2, -3]
  sout = 'OK'
  where (a > 0) sout = make_dyn_str(a, 'ab')
  if (any(sout /= 'OK')) stop 7

  ! 3. Host-captured OPTIONAL dummy array inside CONTAINS WHERE elemental call.
  a = [1, 0, 3, -2]
  r = 0
  call host_opt_where(a, r)
  if (any(r /= [10, -1, 30, -1])) stop 8
  r = 0
  call host_opt_where(a, r, [5, 6, 7, 8])
  if (any(r /= [6, -1, 10, -1])) stop 9

  ! 4. Non-lazy elemental leaf inside lazy WHERE RHS (must not evaluate at mask==.false.).
  a = [0, 2, 0, 5]
  r = -9
  where (a > 0) r = 1 + safe_div(a)
  if (any(r /= [-9, 51, -9, 21])) stop 10

  ! 5. Triangular nested FORALL array assignment + nested WHERE inside WHERE inside FORALL.
  cube = 0
  cube(1, 1, :) = [10, 20]
  cube(2, 2, :) = [30, 40]
  cube(3, 3, :) = [50, 60]
  forall (i = 2:4)
    forall (j = 1:i)
      cube(i, j, :) = cube(i - 1, j, :) + 1
    end forall
  end forall
  if (any(cube(2, 1, :) /= [11, 21]) .or. any(cube(3, 1, :) /= [1, 1])) stop 11
  if (any(cube(3, 2, :) /= [31, 41]) .or. any(cube(4, 3, :) /= [51, 61])) stop 12

  mat = 0
  mat(1, :) = [10, 20, 30]
  mat(2, :) = [40, 50, 60]
  mat(3, :) = [70, 80, 90]
  fm1 = .false.
  fm2 = .false.
  den = 0
  fm1(2, :) = [.true., .true., .false.]
  fm2(2, :) = [.true., .false., .true.]
  den(2, :) = [2, 0, 0]
  fm1(3, :) = [.true., .false., .true.]
  fm2(3, :) = [.false., .true., .true.]
  den(3, :) = [0, 0, 5]
  forall (i = 2:3)
    where (fm1(i, :))
      where (fm2(i, :))
        mat(i, :) = mat(i - 1, :) + 100
      elsewhere
        mat(i, :) = mat(i - 1, :) + 5
      end where
    end where
  end forall
  if (any(mat(2, :) /= [110, 25, 60]) .or. any(mat(3, :) /= [115, 80, 160])) stop 13
  ! Also verify same-branch gather/scatter inside nested WHERE inside FORALL.
  mat = 0
  mat(1, :) = [1, 2, 3]
  mat(2, :) = [10, 20, 30]
  mat(3, :) = [100, 200, 300]
  fm1(2, :) = [.true., .true., .false.]
  fm2(2, :) = [.true., .false., .true.]
  fm1(3, :) = [.true., .true., .false.]
  fm2(3, :) = [.true., .false., .true.]
  forall (i = 2:3)
    where (fm1(i, :))
      where (fm2(i, :))
        mat(i, :) = mat(i - 1, :) + 1
      end where
    end where
  end forall
  if (mat(2, 1) /= 2 .or. mat(3, 1) /= 11 .or. mat(2, 2) /= 20 .or. mat(3, 2) /= 200) stop 13

  forall (i = 2:3)
    where (den(i, :) /= 0)
      where (10 / den(i, :) >= 5)
        mat(i, :) = 999
      elsewhere
        mat(i, :) = 888
      end where
    end where
  end forall
  if (mat(2, 1) /= 999 .or. mat(2, 2) /= 20 .or. mat(3, 3) /= 888) stop 14

  ! 6. Scalar CHARACTER ASSOCIATED checks length equality (ISO F2003 13.7.12).
  cs = 'ABCD'
  cp => cs
  if (.not. associated(cp, cs)) stop 15
  cp => cs(1:3)
  if (associated(cp, cs)) stop 16
  cp => cs(2:4)
  if (associated(cp, cs)) stop 17
  cp => cs(2:1)
  if (associated(cp, cs)) stop 18

  ! 7. Stress-loop derived ALLOCATABLE temporary cleanup across all expression & intrinsic paths.
  b_var = mk_box(50)
  do iter = 1, 80
    b_mat = reshape(mk_boxes(), [2, 2], order=[2, 1], pad=mk_pair())
    b_m = merge(mk_box(1), mk_box(2), mod(iter, 2) == 0)
    b_m = merge(mk_box(3), b_var, mod(iter, 2) == 0)
    b_m = merge(b_var, mk_box(4), mod(iter, 2) == 0)
    b_pk = merge(mk_boxes(), mk_box(9), [.true., .false., .true., .false.])
    b_pk = pack(mk_boxes(), [.true., .false., .false., .false.], vector=mk_pair())
    b_unp = unpack(mk_pair(), [.true., .false.], mk_box(7))
    b_s1 = spread(mk_box(3), 1, 2)
    b_sp = spread(mk_pair(), 2, 2)
    b_sh = eoshift(mk_pair(), 1, boundary=mk_box(8))
    if (size(mk_boxes()) /= 4) stop 19
    sh1 = shape(mk_boxes())
    lb1 = lbound(mk_boxes())
    ub1 = ubound(mk_boxes())
    if (sh1(1) /= 4 .or. lb1(1) /= 1 .or. ub1(1) /= 4) stop 20
    if (size(shape(mk_box(1))) /= 0) stop 21
    tr_a = transfer(mk_pair(), [0_8, 0_8])
    tr_s = transfer(mk_box(4), 0_8)
    b_ac = [(pack(mk_boxes(), [.true., .false., .false., .false.]), k = 1, 2)]
    write(iobuf, *) mk_box(5)%id
    write(iobuf, '(I4,I4)') mk_pair()(1)%id, mk_pair()(2)%id
    if (mk_boxes()(2)%id /= 2 .or. mk_box(6)%v(1) /= 6 .or. mk_box(6)%id /= 6) stop 22
    b_arr2 = mk_boxes()(2:3)
    b_arr2 = mk_pair()
    call take_box(mk_box(11), tv)
    if (tv /= 121) stop 23
    allocate(b_alloc, source=mk_box(12))
    if (b_alloc%v(2) /= 120) stop 24
    deallocate(b_alloc)
    where ([.true., .false.]) b_arr2 = elem_mk_box([10, 20])
    iv_out = 0
    where ([.true., .false.]) iv_out = elem_get_id(elem_mk_box([10, 20]))
    if (b_arr2(1)%v(1) /= 30 .or. iv_out(1) /= 40 .or. iv_out(2) /= 0) stop 25
  end do
  if (b_mat(1, 2)%v(2) /= 20 .or. b_pk(2)%v(1) /= 2 .or. b_unp(2)%v(1) /= 7) stop 26
  if (b_s1(2)%v(2) /= 30 .or. b_sp(2, 2)%v(2) /= 20 .or. b_sh(2)%v(1) /= 8) stop 27
  if (b_ac(2)%v(1) /= 1 .or. b_var%v(1) /= 50) stop 28

  stop 122
end program r12_irgen
"#;
    assert_eq!(run_all(src), 122);
}
