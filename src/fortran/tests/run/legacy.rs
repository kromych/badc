//! Fixed form and FORTRAN 77 features.

use super::*;

#[test]
#[cfg(feature = "std")]
fn non_reserved_keywords_and_fixed_form_legacy() {
    let src = concat!(
        "      PROGRAM LEGACY\n",
        "      INTEGER DO, IF(3), REAL, S, I, J\n",
        "      DO = 5\n",
        "      IF(1) = 7\n",
        "      REAL = 3\n",
        "      S = DO + IF(1) + REAL\n",
        "C     Shared-label nested DO loop\n",
        "      DO 10 I = 1, 3\n",
        "      DO 10 J = 1, 2\n",
        "         S = S + I * J\n",
        "   10 CONTINUE\n",
        "C     Arithmetic IF and computed GOTO\n",
        "      IF (S - 33) 20, 30, 40\n",
        "   20 S = 0\n",
        "      GOTO 50\n",
        "   30 GOTO (40, 45, 50), 2\n",
        "   40 S = 99\n",
        "      GOTO 50\n",
        "   45 S = S + 9\n",
        "   50 STOP S\n",
        "      END\n"
    );
    assert_eq!(run_fixed(src), 42);
}

#[test]
#[cfg(feature = "std")]
fn fixed_form_statement_functions_and_common_block_data() {
    let src = concat!(
        "      BLOCK DATA INITBD\n",
        "      COMMON /BLK/ A, B(3)\n",
        "      INTEGER A, B\n",
        "      DATA A /10/, B /1, 2, 3/\n",
        "      END\n",
        "      SUBROUTINE BUMP(X)\n",
        "      COMMON /BLK/ A, B(3)\n",
        "      INTEGER A, B, X\n",
        "      A = A + X\n",
        "      END\n",
        "      PROGRAM TESTBD\n",
        "      COMMON /BLK/ A, B(3)\n",
        "      INTEGER A, B, SQ, R\n",
        "      SQ(K) = K * K\n",
        "      CALL BUMP(5)\n",
        "      R = A + B(1) + B(2) + B(3) + SQ(4)\n",
        "C     15 + 1 + 2 + 3 + 16 = 37\n",
        "      STOP R\n",
        "      END\n"
    );
    assert_eq!(run_fixed(src), 37);
}

#[test]
#[cfg(feature = "std")]
fn equivalence_save_and_data() {
    let src = r#"
        integer function counter(inc)
          implicit none
          integer, intent(in) :: inc
          integer, save :: n = 10
          n = n + inc
          counter = n
        end function counter

        program eq_test
          implicit none
          integer :: a(4), b(2), c1, c2
          integer, external :: counter
          equivalence (a(2), b(1))
          data a /1, 2, 3, 4/
          b(1) = 20
          b(2) = 30
          c1 = counter(5)
          c2 = counter(7)
          ! a(1)=1, a(2)=20, a(3)=30, a(4)=4 -> sum=55; c1=15, c2=22 -> 55+15+22=92
          stop a(1) + a(2) + a(3) + a(4) + c1 + c2
        end program eq_test
    "#;
    assert_eq!(run_all(src), 92);
}

#[test]
#[cfg(feature = "std")]
fn fixed_form_recursive_prefix_entry_and_implicit_dummy_procedures() {
    // Fixed-form RECURSIVE prefixes, blank-separated PARAMETER identifiers, implicit dummy
    // procedures, ENTRY dummy arguments, and same-file implicit-interface F77 calls.
    let f77_src = concat!(
        "      recursive double precision function apply_fn(fn, x)\n",
        "      implicit none\n",
        "      double precision fn, x\n",
        "      parameter ( er 1 = 2.0d0 )\n",
        "      double precision er1\n",
        "      apply_fn = fn(x) + er1\n",
        "      end\n",
        "      recursive subroutine run_cb(cb, n, outv)\n",
        "      integer n, outv\n",
        "      call cb(n, outv)\n",
        "      end\n",
        "      subroutine entry_demo(a)\n",
        "      integer a(*), b(*)\n",
        "      a(1) = 7\n",
        "      return\n",
        "      entry entry_alt(b)\n",
        "      b(1) = 9\n",
        "      end\n",
        "      double precision function sq(v)\n",
        "      double precision v\n",
        "      sq = v * v\n",
        "      end\n",
        "      subroutine dbl_cb(n, r)\n",
        "      integer n, r\n",
        "      r = n * 2\n",
        "      end\n",
        "      program p\n",
        "      external sq, dbl_cb\n",
        "      double precision apply_fn, sq, y\n",
        "      integer outv, arr(2)\n",
        "      y = apply_fn(sq, 3.0d0)\n",
        "      if (abs(y - 11.0d0) .gt. 1.0d-9) stop 1\n",
        "      call run_cb(dbl_cb, 21, outv)\n",
        "      if (outv .ne. 42) stop 2\n",
        "      call entry_demo(arr)\n",
        "      if (arr(1) .ne. 7) stop 3\n",
        "      stop 61\n",
        "      end\n",
    );
    let f77_opts = CompileOptions {
        form: SourceForm::FIXED_72,
        ..CompileOptions::default()
    };
    assert_eq!(run_all_opts(f77_src, &f77_opts), 61);
}

#[test]
#[cfg(feature = "std")]
fn hollerith_constants_in_data_statements() {
    let holl_free = "program h\n  character(len=5) :: s\n  data s /5Ha!b'c/\n  if (s /= \"a!b'c\") stop 1\n  stop 7\nend program h\n";
    assert_eq!(run_all(holl_free), 7);

    let fixed_opts = CompileOptions {
        form: SourceForm::Fixed { line_length: 72 },
        ..CompileOptions::default()
    };
    let holl_fixed = "      PROGRAM HF\n\
                       \x20     CHARACTER*5 S\n\
                       \x20     DATA S /5Ha!b\"c/\n\
                       \x20     IF (S .NE. 'a!b\"c') STOP 1\n\
                       \x20     STOP 9\n\
                       \x20     END\n";
    assert_eq!(run_all_opts(holl_fixed, &fixed_opts), 9);
}

#[test]
#[cfg(feature = "std")]
fn fixed_form_blank_insensitive_do_goto_and_call() {
    // DO10, IF(...) GOTO10, IF(...) CALLFOO, and a variable named SUBMODULE.
    let fixed_src = concat!(
        "      SUBROUTINE ADDONE(V)\n",
        "      INTEGER V\n",
        "      V = V + 1\n",
        "      END\n",
        "      PROGRAM BLANKS\n",
        "      INTEGER I, S, SUBMODULE\n",
        "      S = 0\n",
        "      SUBMODULE = 5\n",
        "      DO10 I = 1, SUBMODULE\n",
        "        IF (I .EQ. 3) GOTO10\n",
        "        IF (I .GE. 1) CALLADDONE(S)\n",
        "10    CONTINUE\n",
        "      IF (S .NE. 4) STOP 1\n",
        "      STOP 51\n",
        "      END\n",
    );
    assert_eq!(run_fixed(fixed_src), 51);
}

#[test]
#[cfg(feature = "std")]
fn fixed_form_do_label_before_variable_h_and_hollerith_comparison() {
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
}

#[test]
#[cfg(feature = "std")]
fn implicit_kinds_in_data_sequence_types_and_statement_functions() {
    let src = r#"
module m_data
  implicit integer(8) (k)
  integer :: md(2), mk(8)
  data (md(k), k = 1, 2) / 11, 22 /
  data mk(kind(k)) / 77 /
end module m_data

module m_seq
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
end module m_seq

module m_definit
  type :: def_t
    integer :: a = 42
    integer :: b = 7
  end type def_t
  implicit type(def_t) (u)
  save :: u_mod
end module m_definit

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
  use m_seq, only: combine, operator(+), assignment(=)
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
  use m_definit, only: def_t, u_mod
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

program implicit_scopes
  use m_data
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
end program implicit_scopes
"#;
    assert_eq!(run_all(src), 121);
}

#[test]
#[cfg(feature = "std")]
fn statement_functions_bind_names_at_definition_with_constant_derived_parameters() {
    let src = r#"
module m_kind_type
  implicit none
  type :: kind
    integer :: x
  end type
contains
  subroutine set_i8(a)
    intrinsic :: kind
    integer(kind=kind(1_8)), intent(out) :: a
    a = 123456789012_8
  end subroutine
end module

module m_spec
  implicit none
contains
  integer function foo(x)
    integer, intent(in) :: x
    foo = x * 2
  end function
end module

module m_gen
  implicit none
  interface foo
    module procedure foo_real
  end interface
contains
  real function foo_real(x)
    real, intent(in) :: x
    foo_real = x * 3.0
  end function
end module

module m_rec_gen
  implicit none
  interface rec_f
    module procedure rec_f_real
  end interface
contains
  recursive integer function rec_f(n)
    integer, intent(in) :: n
    if (n <= 1) then
      rec_f = 1
    else
      rec_f = n * rec_f(n - 1)
    end if
  end function
  real function rec_f_real(x)
    real, intent(in) :: x
    rec_f_real = x * 2.0
  end function
end module

module m_null_src
  intrinsic :: null
end module

module m_null_init
  use m_null_src, only: my_null => null
  implicit none
  integer, pointer :: mod_p => my_null()
  type :: pbox_t
    integer, pointer :: q => my_null()
  end type
end module

subroutine sf_host_check(res)
  implicit none
  integer, intent(out) :: res
  integer :: hx, hy
  hx = 100
  hy = 7
  call inner()
  if (hx /= 100) stop 91
contains
  subroutine inner()
    integer :: sf, hx
    sf(hx) = hx + hy
    res = sf(5)
  end subroutine
end subroutine

program main
  use m_kind_type, only: set_i8
  use m_spec
  use m_gen
  use m_rec_gen
  use m_null_src, only: my_null => null
  use m_null_init
  implicit none

  type :: cfg_t
    integer :: ik
    integer :: arr(2)
    character(len=5) :: s
  end type
  type(cfg_t), parameter :: cfg = cfg_t(8, [10, 20], 'hello')
  type(cfg_t), parameter :: cfgs(2) = [cfg_t(4, [1, 2], 'abcde'), cfg_t(8, [3, 4], 'fghij')]
  integer, parameter :: m_ik = cfg%ik
  integer, parameter :: m_e2 = cfg%arr(2)
  integer, parameter :: m_iks(2) = cfgs%ik
  character(len=5), parameter :: ps = 'hello'
  character(len=2), parameter :: t1 = ps(2:3)
  character(len=2), parameter :: t2 = 'hello'(2:3)
  character(len=2), parameter :: t3 = cfg%s(2:3)
  character(len=0), parameter :: t_empty = ps(4:2)

  integer(kind=cfg%ik) :: x8
  integer(8) :: v8
  integer :: f, g, h, x, y, i, a(3), b(3), c(3), blk_res, host_sf_res
  character(len=5) :: cs
  character(len=3) :: cf
  type(pbox_t) :: pb

  f(x) = x + i
  g(x) = x * 2
  h(x) = g(x) + y
  cf(cs) = cs(1:2) // '!'

  ! INTRINSIC :: kind in a module procedure hides the module's TYPE :: kind in its declarations.
  call set_i8(v8)
  if (v8 /= 123456789012_8) stop 1

  ! Components, component array elements, and substrings of constants in constant expressions.
  if (kind(x8) /= 8 .or. m_ik /= 8 .or. m_e2 /= 20) stop 2
  if (any(m_iks /= [4, 8])) stop 3
  if (t1 /= 'el' .or. t2 /= 'el' .or. t3 /= 'el' .or. len(t_empty) /= 0) stop 4
  x8 = 987654321098_8
  if (x8 /= 987654321098_8) stop 5

  ! Statement functions use the entities visible at their definition, not the implied-DO, FORALL,
  ! DO CONCURRENT, or BLOCK entities visible at the reference.
  i = 100
  a = [(f(i), i = 1, 3)]
  if (any(a /= [101, 102, 103])) stop 6
  forall (i = 1:3) b(i) = f(i)
  if (any(b /= [101, 102, 103])) stop 7
  do concurrent (integer :: i = 1:3)
    c(i) = f(i)
  end do
  if (any(c /= [101, 102, 103])) stop 8
  y = 100
  block
    character(len=4) :: y
    integer :: g
    y = 'abcd'
    g = 999
    blk_res = h(5)
    if (y /= 'abcd' .or. g /= 999) stop 9
  end block
  if (blk_res /= 110) stop 10
  if (cf('hello') /= 'he!') stop 11
  call sf_host_check(host_sf_res)
  if (host_sf_res /= 12) stop 12

  ! A specific and a generic of the same name from two modules; a recursive specific named like its generic.
  if (foo(5) /= 10 .or. abs(foo(2.5) - 7.5) > 1.0e-5) stop 13
  if (rec_f(5) /= 120 .or. abs(rec_f(2.5) - 5.0) > 1.0e-5) stop 14

  ! USE-renamed NULL() initializing module, component, and BLOCK pointers.
  if (associated(mod_p) .or. associated(pb%q)) stop 15
  block
    integer, pointer :: bp => my_null()
    if (associated(bp)) stop 16
  end block

  stop 400
end program main
"#;
    assert_eq!(run_all(src), 400);
}

#[test]
#[cfg(feature = "std")]
fn statement_function_dummies_results_and_host_references() {
    assert_eq!(
        run_all(
            r#"
integer function bump(k)
  integer :: k
  k = k + 100
  bump = k
end function

real function dummy_fn(x)
  real, intent(in) :: x
  dummy_fn = x * 10.0
end function

module m_seq1
  implicit none
  type :: seq_t
    sequence
    integer :: v
  end type
end module

module m_seq2
  implicit none
  type :: seq_t
    sequence
    integer :: v
  end type
end module

module m_save_kind
  save :: x_sv
  integer, parameter :: k_sv = kind(x_sv)
end module

subroutine sf_shadow_ext(p, out_v)
  external :: p
  real :: f, out_v
  f(p) = p + 1.5
  out_v = f(2.5)
end subroutine

subroutine assumed_char_sf(s, out_len, out_s)
  implicit none
  character(len=*), intent(in) :: s
  integer, intent(out) :: out_len
  character(len=4), intent(out) :: out_s
  character(len=4) :: kf
  kf(s) = adjustl(s(2:))
  out_len = len(kf(s))
  out_s = kf(s)
end subroutine

program stmt_functions
  use m_seq1, only: seq_a => seq_t
  use m_seq2, only: seq_b => seq_t
  use m_save_kind
  implicit none
  integer, external :: bump
  real, external :: dummy_fn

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
  f_mut(x) = bump(x)
  f0() = x + 1
  f_seq(sa) = sa%v + 10
  f_c6(s2) = s2(2:)
  g_c3(s2) = s2
  h_c5(x) = 'hi'
  hf(x) = x + hk
  hf_ido(x) = sum([(x + i, i = 1, 3)])

  ! A statement function dummy named like a dummy EXTERNAL procedure is a scalar.
  call sf_shadow_ext(dummy_fn, sh_v)
  if (abs(sh_v - 4.0) > 1.0e-5) stop 1

  ! Nested implied-DO inside a statement function.
  if (f_ido(f_ido(1)) /= 33) stop 2

  ! A statement function copies its dummy before a function that modifies it.
  y = 10
  r_mut = f_mut(y)
  if (r_mut /= 110 .or. y /= 10) stop 3

  ! CHARACTER dummy and result lengths, assumed-length dummy, SEQUENCE argument.
  if (len(f_c6('abcdef')) /= 6 .or. f_c6('abcdef') /= 'b     ') stop 4
  if (len(g_c3('abcdef')) /= 3 .or. g_c3('abcdef') /= 'ab ') stop 5
  if (len(h_c5(1)) /= 5 .or. h_c5(1) /= 'hi   ') stop 6
  call assumed_char_sf('  ab', c_len, c_out)
  if (c_len /= 4 .or. c_out /= 'ab  ') stop 7
  call assumed_char_sf('abcdef', c_len, c_out)
  if (c_len /= 4 .or. c_out /= 'bcde') stop 8
  sb = seq_b(32)
  if (f_seq(sb) /= 42) stop 9

  ! arr%s(2:3) and arr(:)%s(2:3) LEN and SIZE, and a substring of a PARAMETER component.
  if (n1 /= 2 .or. m1 /= 3 .or. n2 /= 2 .or. m2 /= 3) stop 10
  if (psub(1) /= 'bc' .or. psub(2) /= '23' .or. psub(3) /= 'wx') stop 11

  ! Statement function without arguments.
  x = 41
  if (f0() /= 42) stop 12
  x = 99
  if (f0() /= 100) stop 13

  ! Host statement functions in a contained procedure, with implied-DO and a BLOCK local.
  hk = 10
  call check_host_sf(r1, r2, r3)
  if (r1 /= 42 .or. r2 /= 33 .or. r3 /= 11) stop 14

  ! A module variable with only the SAVE attribute in KIND(...).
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
end program stmt_functions
"#
        ),
        410
    );
}

#[test]
#[cfg(feature = "std")]
fn function_result_kinds_and_data_equivalence_substrings() {
    assert_eq!(
        run_all(
            r#"
module m_hdr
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

program result_kinds
  use m_hdr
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
end program result_kinds
"#
        ),
        440
    );
}

/// A COMMON block several files define is one object: the strong definition
/// of a C file or a BLOCK DATA unit, else the first weak one.
#[test]
#[cfg(all(feature = "std", feature = "linker"))]
fn a_common_block_of_several_files_is_one_object() {
    use crate::OnDemandSources;
    let main = "program p\n  integer :: n, k, f\n  common /blk/ n, k\n  n = n + 1\n\
        \x20 stop f() + n\nend program\n";
    let f90 = "integer function f()\n  integer :: n, k\n  common /blk/ n, k\n  k = 5\n\
        \x20 f = 10 * n + k\nend function\n";
    let data = "block data\n  integer :: n, k\n  common /blk/ n, k\n  data n /6/\nend block data\n";
    let c = "extern struct { int n, k; } blk_;\n\
        int f_(void) { blk_.k = 5; return 10 * blk_.n + blk_.k; }\n";
    let strong = c.replace(
        "extern struct { int n, k; } blk_;",
        "struct { int n, k; } blk_ = {6, 0};",
    );
    let weak = c.replace("extern struct", "__attribute__((weak)) struct");
    // `stop` gives n + 10 n + 5, n one more than its initial value.
    let cases: [(&[&str], i64); 6] = [
        (&[f90], 16),
        (&[c], 16),
        (&[&weak], 16),
        (&[&strong], 82),
        (&[f90, data], 82),
        (&[data, f90], 82),
    ];
    let host = Target::host();
    let unit = |src: &&str| match src.contains("blk_") {
        true => {
            let opts = crate::CompileOptions::default().with_no_entry_point(true);
            crate::Compiler::with_options(String::from(*src), host, opts)
                .compile()
                .expect("C")
        }
        false => compile_source(src).expect("Fortran"),
    };
    for (files, want) in cases {
        for ahead in [0, files.len()] {
            let sources = || {
                let units = files.iter().map(unit).collect();
                OnDemandSources::new(host, crate::CompileOptions::default())
                    .with_programs(units, ahead)
            };
            let vm =
                crate::Vm::with_sources(unit(&main), crate::StdHost::default(), &sources()).run();
            assert_eq!(vm.expect("the interpreter"), want, "{files:?} {ahead}");
            #[cfg(feature = "optimizer")]
            for opts in [
                crate::NativeOptions::new(),
                crate::NativeOptions::new().with_optimize(),
            ] {
                let (program, sources) = (unit(&main), sources());
                let rc = crate::jit_run_with_sources(&program, &[], opts, &sources, &mut |_| {});
                assert_eq!(rc.expect("the JIT"), want as i32, "{files:?} {ahead}");
            }
        }
    }
}
