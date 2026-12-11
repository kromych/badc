//! Adversarial regression tests (Rounds 01-06) for the Fortran 90/77 frontend.

use super::*;
use crate::fortran::lexer::lex;
use crate::fortran::token::TokenKind;
use alloc::collections::BTreeMap;
use alloc::string::String;

#[test]
fn adversarial_preprocess_lexer_parser_and_modfile() {
    // Self-referential and mutually recursive CPP macros must terminate safely.
    let self_rec = "#define A A + 1\n#define X Y\n#define Y X\ninteger :: v = A\n";
    let pp = preprocess(
        self_rec,
        &PreprocessOptions {
            enable_cpp: true,
            ..PreprocessOptions::default()
        },
    )
    .expect("recursive macros must terminate without overflow");
    assert!(pp.contains("A + 1"));

    // Fixed-form col-1 comment is not macro-expanded.
    let fixed_cpp = "#define FOO 999\nC FOO comment\n      integer :: k\n      k = FOO\n";
    let pp_fixed = preprocess(
        fixed_cpp,
        &PreprocessOptions {
            enable_cpp: true,
            form: SourceForm::Fixed { line_length: 72 },
            ..PreprocessOptions::default()
        },
    )
    .expect("fixed-form preprocess");
    assert!(pp_fixed.contains("C FOO comment"));
    assert!(pp_fixed.contains("k = 999"));

    // Non-ASCII UTF-8 bytes in comments and literals must lex without panic or corruption.
    let utf8_src = "program u\n  ! caf\u{00E9} comment\n  character(len=5) :: s = 'caf\u{00E9}'\nend program u\n";
    let stmts = lex(utf8_src, SourceForm::Free).expect("utf-8 lex");
    assert!(stmts.iter().any(|s| {
        s.tokens
            .iter()
            .any(|t| matches!(t.kind, TokenKind::StringLit { .. }))
    }));

    // Huge Hollerith and stray `.` must return errors without hang or OOM.
    assert!(
        lex(
            "      x = 999999999999Habc\n",
            SourceForm::Fixed { line_length: 72 }
        )
        .is_err()
    );
    assert!(lex("x = .\n", SourceForm::Free).is_err());

    // Deeply nested expressions and unclosed program units must return errors.
    let mut deep = String::from("program p\n  integer :: x\n  x = ");
    for _ in 0..320 {
        deep.push('(');
    }
    deep.push('1');
    for _ in 0..320 {
        deep.push(')');
    }
    deep.push_str("\nend program p\n");
    assert!(parse(&deep, SourceForm::Free).is_err());
    assert!(parse("submodule (foo) bar\n", SourceForm::Free).is_err());
    assert!(
        parse(
            "program p\n  integer :: x\n  x = 1 + 2 extra\nend program p\n",
            SourceForm::Free
        )
        .is_err()
    );
    assert!(
        parse(
            "block data bd\n  integer :: x\n  x = 1\nend block data bd\n",
            SourceForm::Free
        )
        .is_err()
    );

    // Malformed `.mod` files must return None.
    assert!(deserialize_mod("!BADC_F90_MOD v1\nMODULE m\nTYPE 0 t 0 0\n").is_none());
    assert!(deserialize_mod("!BADC_F90_MOD v1\nMODULE m\nBOGUS foo\nEND\n").is_none());
    assert!(deserialize_mod("!BADC_F90_MOD v1\nMODULE \nEND\n").is_none());
    assert!(deserialize_mod("MODULE m2;\nBEGIN\nEND m2.\n").is_none());

    // Private derived types referenced by public procedures must serialize transitively,
    // along with parameter intents and field default initializers.
    let mod_src = r#"
        module priv_closure_mod
          implicit none
          private
          public :: use_box
          type :: inner_t
            integer :: tag = 7
          end type inner_t
          type :: box_t
            type(inner_t) :: inner
          end type box_t
        contains
          subroutine use_box(b, outv)
            type(box_t), intent(in) :: b
            integer, intent(out) :: outv
            outv = b%inner%tag
          end subroutine use_box
        end module priv_closure_mod
    "#;
    let file = parse(mod_src, SourceForm::Free).expect("parse priv_closure_mod");
    let unit = SourceUnit {
        file_name: String::from("priv_closure_mod.f90"),
        external_only: false,
        file,
    };
    let (_hir, emitted) = analyze_units(&[unit], SemaOptions::default()).expect("analyze");
    let text = serialize_mod(&emitted[0]);
    let back = deserialize_mod(&text).expect("roundtrip priv_closure_mod");
    assert!(back.derived_types.contains_key("inner_t"));
    assert!(back.derived_types.contains_key("box_t"));
    assert!(back.private_names.contains("inner_t"));
    assert!(
        back.derived_types["inner_t"].fields[0]
            .default_init
            .is_some()
    );
    assert_eq!(
        back.procs["use_box"].params[0].intent,
        Some(ast::IntentKind::In)
    );
    assert_eq!(
        back.procs["use_box"].params[1].intent,
        Some(ast::IntentKind::Out)
    );
}

#[cfg(feature = "std")]
#[test]
fn adversarial_const_eval_and_sema_regressions() {
    // Constant folding edge cases: CHAR(128..=255), i64::MIN MOD, REAL(COMPLEX(8)),
    // RESHAPE with PAD/ORDER, derived ctor keyword coercion, shadowing PARAMETERs,
    // multiple COMMON /blk/ accumulation, EQUIVALENCE with SAVE, IMPLICIT NONE, BLOCK inits.
    let src = r#"
        module sema_reg_mod
          implicit none
          integer, parameter :: k = 100
          integer, parameter :: hi_byte = ichar(char(200))
          integer, parameter :: hi_len = len(char(200))
          integer(8), parameter :: big_neg = -huge(0_8) - 1_8
          integer(8), parameter :: mod_edge = mod(big_neg, -1_8)
          real(8), parameter :: r8_from_c8 = real((3.5d0, 4.5d0))
          integer, parameter :: rk_c8 = kind(real((3.5d0, 4.5d0)))
          integer, parameter :: shaped(2, 2) = reshape([1, 2], [2, 2], pad=[9, 8], order=[2, 1])
          type :: pair_t
            integer :: a = 3
            real(8) :: b = 2.0d0
          end type pair_t
          type(pair_t), parameter :: p0 = pair_t(b=5, a=4)
          integer, save :: sv_a, sv_b
          equivalence (sv_a, sv_b)
        contains
          integer function shadow_param(k)
            integer, intent(in) :: k
            shadow_param = k + 1
          end function shadow_param

          integer function test_block_and_forall()
            integer :: i, s, arr(4)
            s = 0
            block
              integer :: x = 5
              s = s + x
            end block
            do , i = 1, 4
              arr(i) = i
            end do
            forall (k = 1:4)
              arr(k) = arr(k) * 2
            end forall
            test_block_and_forall = s + sum(arr)
          end function test_block_and_forall
        end module sema_reg_mod

        subroutine check_common_accum(outv)
          implicit none
          integer, intent(out) :: outv
          integer :: c1, c2
          common /accblk/ c1
          common /accblk/ c2
          c1 = 11
          c2 = 13
          outv = c1 + c2
        end subroutine check_common_accum

        program main
          use sema_reg_mod
          implicit none
          integer :: outv, block, a(3)
          integer, external :: ext_unused
          if (hi_byte /= 200) stop 1
          if (hi_len /= 1) stop 2
          if (mod_edge /= 0_8) stop 3
          if (rk_c8 /= 8) stop 4
          if (abs(r8_from_c8 - 3.5d0) > 1.0d-12) stop 5
          ! order=[2,1] fills row 1=[1,2], row 2=[9,8] => shaped(2,1)=9, shaped(1,2)=2
          if (shaped(1, 1) /= 1 .or. shaped(1, 2) /= 2) stop 6
          if (shaped(2, 1) /= 9 .or. shaped(2, 2) /= 8) stop 7
          if (p0%a /= 4 .or. abs(p0%b - 5.0d0) > 1.0d-12) stop 8
          if (shadow_param(9) /= 10) stop 9
          sv_a = 17
          if (sv_b /= 17) stop 10
          if (test_block_and_forall() /= 25) stop 11
          call check_common_accum(outv)
          if (outv /= 24) stop 12
          block = 6
          a = [1, -2, 3]
          if (block == 6) where (a < 0) a = 0
          if (sum(a) /= 4) stop 13
          stop 42
        end program main
    "#;
    assert_eq!(run_all(src), 42);

    // IMPLICIT NONE must reject undeclared variables and unevaluated PARAMETER initializers.
    let bad_implicit = "program p\n  implicit none\n  x = 1\nend program p\n";
    assert!(compile_source(bad_implicit).is_err());

    let bad_param = "program p\n  implicit none\n  integer :: n = 3\n  integer, parameter :: k = n + 1\nend program p\n";
    assert!(compile_source(bad_param).is_err());
}

#[cfg(feature = "std")]
#[test]
fn adversarial_irgen_abi_and_runtime_regressions() {
    let src = r#"
        module irgen_reg_mod
          implicit none
          type :: node_t
            integer :: val
            type(node_t), pointer :: next => null()
          end type node_t
        contains
          function make_greeting(n) result(res)
            integer, intent(in) :: n
            character(len=:), allocatable :: res
            if (n == 1) then
              res = 'hello'
            else
              res = 'world!'
            end if
          end function make_greeting

          elemental complex(8) function c_double(z)
            complex(8), intent(in) :: z
            c_double = z * (2.0d0, 0.0d0)
          end function c_double

          integer function opt_char_and_val(a, b, c)
            character(len=*), optional, intent(in) :: a
            real(8), value, optional :: b
            character(len=*), optional, intent(in) :: c
            integer :: s
            s = 0
            if (present(a)) s = s + len(a)
            if (present(c)) s = s + len(c) * 10
            opt_char_and_val = s
          end function opt_char_and_val
        end module irgen_reg_mod

        program irgen_reg
          use irgen_reg_mod
          implicit none
          integer(1) :: i1
          integer(2) :: i2
          integer(4) :: i4
          integer(8) :: i8
          integer, pointer :: p1 => null(), p2 => null()
          integer, target :: t1, t2
          integer, allocatable :: a(:), m_arr(:), s_arr(:)
          character(len=:), allocatable :: s, s2
          type(node_t), pointer :: n1 => null(), n2 => null()
          integer :: w(5), mat(3, 3), sub2(2, 2), idx(2), loc2(2), empty2(0, 0)
          integer :: k, acc
          real :: rx, rstep
          logical :: lm1(2, 2), lm2(2, 2), lm3(2, 2), lread
          logical(1) :: l1_ex, l1_op
          complex(8) :: cz(2), cz2(2), cread
          character(len=32) :: ibuf
          integer :: seed_arr(1), seed_get(1)
          integer(1) :: a1(3)

          ! 1. LEADZ / TRAILZ / POPCNT across INTEGER(1/2/4/8) including 0
          i1 = 0_1
          if (leadz(i1) /= 8 .or. trailz(i1) /= 8 .or. popcnt(i1) /= 0) stop 1
          i1 = 12_1
          if (leadz(i1) /= 4 .or. trailz(i1) /= 2 .or. popcnt(i1) /= 2) stop 2
          i2 = 0_2
          if (leadz(i2) /= 16 .or. trailz(i2) /= 16 .or. popcnt(i2) /= 0) stop 3
          i4 = 8_4
          if (leadz(i4) /= 28 .or. trailz(i4) /= 3 .or. popcnt(i4) /= 1) stop 4
          i8 = 0_8
          if (leadz(i8) /= 64 .or. trailz(i8) /= 64 .or. popcnt(i8) /= 0) stop 5

          ! 2. Shift boundary safety (shift >= bit_size, ishftc width=64 shift=0, ibits/mvbits)
          if (shiftl(1_4, 32) /= 0 .or. shiftr(-1_4, 32) /= 0) stop 6
          if (shifta(-5_4, 32) /= -1 .or. shifta(5_4, 32) /= 0) stop 7
          if (ishftc(42_8, 0, 64) /= 42_8) stop 8
          if (ibits(-1_8, 0, 64) /= -1_8) stop 9
          i4 = 0
          call mvbits(255, 0, 4, i4, 4)
          if (i4 /= 240) stop 10

          ! 3. Scalar pointers, linked lists, ALLOCATE(SOURCE=/MOLD=), MOVE_ALLOC
          t1 = 10; t2 = 20
          p1 => t1
          p2 => p1
          p2 = 33
          if (t1 /= 33 .or. .not. associated(p1, t1) .or. .not. associated(p2, p1)) stop 11
          allocate(n1); allocate(n2)
          n1%val = 5; n2%val = 9
          n1%next => n2
          n1%next%val = 12
          if (n2%val /= 12) stop 12
          deallocate(n1, n2)
          if (associated(n1) .or. associated(n2)) stop 13

          allocate(s_arr, source=[10, 20, 30])
          allocate(m_arr, mold=s_arr)
          if (size(s_arr) /= 3 .or. sum(s_arr) /= 60) stop 14
          if (size(m_arr) /= 3 .or. sum(m_arr) /= 0) stop 15
          deallocate(s_arr, m_arr)

          ! 4. Deferred CHARACTER & ALLOCATABLE self-aliasing (no UAF) + MOVE_ALLOC
          s = '  abc  '
          s = trim(s)
          if (len(s) /= 5 .or. s /= '  abc') stop 16
          s = s(3:5)
          if (len(s) /= 3 .or. s /= 'abc') stop 17
          call move_alloc(s, s2)
          if (allocated(s) .or. .not. allocated(s2) .or. s2 /= 'abc') stop 18
          s = make_greeting(1)
          if (s /= 'hello') stop 19

          a = [1, 2, 3, 4, 5]
          a = a(2:4)
          if (size(a) /= 3 .or. sum(a) /= 9) stop 20
          a = a + 10
          if (sum(a) /= 39) stop 21

          ! 5. WHERE / ELSEWHERE mutual exclusion, empty WHERE, nested WHERE
          w = [-2, -1, 0, 1, 2]
          where (w < -1)
            w = 100
            w = w + 1
          elsewhere (w < 0)
            w = 200
          elsewhere (w == 0)
          elsewhere
            where (w > 1)
              w = 400
            elsewhere
              w = 300
            end where
          end where
          if (w(1) /= 101 .or. w(2) /= 200 .or. w(3) /= 0 .or. w(4) /= 300 .or. w(5) /= 400) stop 22

          ! 6. Rank-2 vector subscripts
          do k = 1, 3
            mat(k, 1) = k
            mat(k, 2) = k + 10
            mat(k, 3) = k + 20
          end do
          idx = [3, 1]
          sub2 = mat(idx, 2:3)
          if (sub2(1, 1) /= 13 .or. sub2(2, 1) /= 11 .or. sub2(1, 2) /= 23 .or. sub2(2, 2) /= 21) stop 23

          ! 7. DIM+MASK reduction, INTEGER(1) MAXVAL/MINVAL, empty MAXLOC, LOGICAL MATMUL
          a1 = [-10_1, 5_1, 20_1]
          if (maxval(a1) /= 20_1 .or. minval(a1) /= -10_1) stop 24
          if (sum(sum(mat, dim=1, mask=(mat > 10))) /= (11+12+13+21+22+23)) stop 25
          loc2 = maxloc(empty2)
          if (loc2(1) /= 0 .or. loc2(2) /= 0) stop 26
          lm1 = reshape([.true., .false., .false., .true.], [2, 2])
          lm2 = reshape([.false., .true., .true., .false.], [2, 2])
          lm3 = matmul(lm1, lm2)
          if (lm3(1, 1) .or. .not. lm3(2, 1) .or. .not. lm3(1, 2) .or. lm3(2, 2)) stop 27

          ! 8. OPTIONAL CHARACTER & VALUE args, ELEMENTAL COMPLEX(8)
          if (opt_char_and_val(c='xyz') /= 30) stop 28
          cz = [(1.0d0, 2.0d0), (3.0d0, -4.0d0)]
          cz2 = c_double(cz)
          if (abs(real(cz2(2)) - 6.0d0) > 1.0d-12 .or. abs(aimag(cz2(2)) + 8.0d0) > 1.0d-12) stop 29

          ! 9. Labeled END DO target, REAL DO step=0, COMPLEX & LOGICAL READ, INQUIRE LOGICAL(1)
          acc = 0
          do k = 1, 5
            if (k == 3) goto 10
            acc = acc + k
10        end do
          if (acc /= 12) stop 30
          rx = 0.0
          rstep = 0.0
          do rx = 1.0, 5.0, rstep
            acc = acc + 999
          end do
          if (acc /= 12) stop 31

          ibuf = '(1.5, -2.5)'
          read(ibuf, *) cread
          if (abs(real(cread) - 1.5d0) > 1.0d-12 .or. abs(aimag(cread) + 2.5d0) > 1.0d-12) stop 32
          ibuf = '   .TRUE.'
          read(ibuf, *) lread
          if (.not. lread) stop 33
          inquire(unit=9999, opened=l1_op, exist=l1_ex)
          if (l1_op) stop 34
          seed_arr(1) = 12345
          call random_seed(put=seed_arr)
          call random_seed(get=seed_get)
          if (seed_get(1) /= 12345) stop 35

          stop 77
        end program irgen_reg
    "#;
    assert_eq!(run_all(src), 77);
}

#[cfg(feature = "std")]
#[test]
fn adversarial_round2_frontend_and_sema() {
    // 1. Preprocessor: Fortran `//` preserved, exponent not corrupted by macro,
    //    nested macro args, doubled quotes, `#if` bitwise/comments/fn-macros.
    let pp_src = r#"
#define E 999
#define SQR(x) ((x) * (x))
#define CAT(a, b) a // b /* block comment in macro */
#define PICK(a, b) a
#define ADD2(x, y) ((x) + (y))
#if (ADD2(1, 2) << 2) == 12 && (~0 & 3) == 3 && (5 ^ 3) == 6 /* comment */ // line
program pp_r2
  implicit none
  real(8) :: r
  character(len=5) :: s
  character(len=3) :: q
  integer :: n, a_1h, b
  r = 1.0E-5
  s = CAT('ab', 'cde')
  q = PICK('x''y', 'z')
  n = SQR(SQR(3))
  a_1h = 7; b = 8
  if (abs(r - 1.0d-5) > 1.0d-12) stop 1
  if (s /= 'abcde') stop 2
  if (q /= "x'y") stop 3
  if (n /= 81) stop 4
  if (a_1h + b /= 15) stop 5
  stop 55
end program pp_r2
#else
program pp_r2
  stop 99
end program pp_r2
#endif
"#;
    let pp_opts = CompileOptions {
        enable_cpp: true,
        ..CompileOptions::default()
    };
    assert_eq!(run_all_opts(pp_src, &pp_opts), 55);

    // 2. Modfile roundtrip for ConstVal::Struct and explicit interface flag.
    let mod_src = r#"
module r2_mod
  implicit none
  type :: empty_t
  end type empty_t
  type :: pair_t
    type(empty_t) :: tag
    integer :: a
    real(8) :: b
  end type pair_t
  type(pair_t), parameter :: P_VAL = pair_t(empty_t(), 13, 2.5d0)
  integer :: m_arr(4)
  data (m_arr(i), i=1,4) / 2, 4, 6, 8 /
  private
  public :: pair_t, P_VAL, m_arr, gen_fn
  interface gen_fn
    module procedure gen_scalar, gen_vec
  end interface gen_fn
contains
  integer function gen_scalar(x)
    integer, intent(in) :: x
    gen_scalar = x + 1
  end function gen_scalar
  integer function gen_vec(x)
    integer, intent(in) :: x(:)
    gen_vec = sum(x)
  end function gen_vec
end module r2_mod
"#;
    let mod_file = parse(mod_src, SourceForm::Free).expect("r2_mod parse");
    let mod_unit = SourceUnit {
        file_name: String::from("r2_mod.f90"),
        external_only: false,
        file: mod_file,
    };
    let (_, mods) = analyze_units(&[mod_unit], SemaOptions::default()).expect("r2_mod sema");
    let encoded = serialize_mod(&mods[0]);
    let decoded = deserialize_mod(&encoded).expect("r2_mod decode");
    assert!(decoded.constants.contains_key("p_val"));
    assert!(!decoded.procs.contains_key("gen_scalar"));
    assert_eq!(decoded.generics["gen_fn"].len(), 2);
    assert!(decoded.generics["gen_fn"][0].has_explicit_interface);

    // 3. Submodule symbol isolation, BLOCK DATA uniqueness, CONTAINS host char capture,
    //    BLOCK scope restoration, F77 PARAMETER logical/char, AINT(KIND=8), COMPLEX==INT,
    //    non-MODULE INTERFACE implicit typing, trailing-token parser rejection.
    let sema_src = r#"
module sub_parent
  implicit none
  interface
    module integer function f_one(x)
      integer, intent(in) :: x
    end function f_one
    module integer function f_two(x)
      integer, intent(in) :: x
    end function f_two
  end interface
end module sub_parent

submodule (sub_parent) sub_a
  implicit none
  integer :: hidden_v = 10
contains
  integer function helper(x)
    integer, intent(in) :: x
    helper = x + hidden_v
  end function helper
  module procedure f_one
    f_one = helper(x)
  end procedure f_one
end submodule sub_a

submodule (sub_parent) sub_b
  implicit none
  integer :: hidden_v = 20
contains
  integer function helper(x)
    integer, intent(in) :: x
    helper = x + hidden_v
  end function helper
  module procedure f_two
    f_two = helper(x)
  end procedure f_two
end submodule sub_b

block data bd1
  common /b1/ v1
  integer :: v1
  data v1 / 11 /
end block data bd1

block data bd2
  common /b2/ v2
  integer :: v2
  data v2 / 22 /
end block data bd2

subroutine check_host_char(s, out_len)
  implicit none
  character(len=*), intent(in) :: s
  integer, intent(out) :: out_len
  call inner_sub()
contains
  subroutine inner_sub()
    out_len = len(s) + ichar(s(1:1))
  end subroutine inner_sub
end subroutine check_host_char

function f77_param_check()
  parameter (i_flag = .true., k_str = 'AB')
  logical :: i_flag
  character(len=2) :: k_str
  integer :: f77_param_check
  if (i_flag .and. k_str == 'AB') then
    f77_param_check = 1
  else
    f77_param_check = 0
  end if
end function f77_param_check

program r2_sema
  use sub_parent
  implicit none
  integer :: v1, v2, out_len, x, f77_param_check
  common /b1/ v1
  common /b2/ v2
  real(4) :: r4
  real(8) :: r8
  logical, parameter :: ceq = ((3.0d0, 0.0d0) == 3) .and. ((3.0d0, 1.0d0) /= 3)
  interface
    integer function f77_param_check_iface(a)
      ! Non-module interface must not inherit IMPLICIT NONE.
      a = a
    end function f77_param_check_iface
  end interface

  if (.not. ceq) stop 1
  if (f_one(5) /= 15) stop 2
  if (f_two(5) /= 25) stop 3
  if (v1 + v2 /= 33) stop 4
  call check_host_char('Axyz', out_len)
  if (out_len /= 4 + ichar('A')) stop 5
  if (f77_param_check() /= 1) stop 6

  r4 = 3.75
  r8 = aint(r4, kind=8)
  if (kind(r8) /= 8 .or. abs(r8 - 3.0d0) > 1.0d-12) stop 7
  r8 = anint(r4, kind=8)
  if (abs(r8 - 4.0d0) > 1.0d-12) stop 8

  x = 100
  block
    integer :: x = 7
    character(len=4) :: tag = 'ok  '
    if (x /= 7 .or. trim(tag) /= 'ok') stop 9
  end block
  if (x /= 100) stop 10
  stop 66
end program r2_sema
"#;
    assert_eq!(run_all(sema_src), 66);

    // Trailing tokens on declaration / unit header must be rejected.
    assert!(compile_source("program p\n  integer :: x bogus\nend program p\n").is_err());
    assert!(compile_source("subroutine s(a) bogus\n  integer :: a\nend subroutine s\n").is_err());
}

#[cfg(feature = "std")]
#[test]
fn adversarial_round2_irgen_intrinsics_and_io() {
    let src = r#"
module r2_ir_mod
  implicit none
  type :: box_t
    integer, allocatable :: data(:)
  end type box_t
contains
  function repeat_head(s) result(res)
    character(len=*), intent(in) :: s
    character(len=len(s)) :: res
    res = s
  end function repeat_head

  function assumed_len_fn(s) result(res)
    character(len=*), intent(in) :: s
    character(len=*) :: res
    res = s
  end function assumed_len_fn

  function pick_char(a, b, flag) result(res)
    character(len=*), intent(in) :: a, b
    logical, intent(in) :: flag
    character(len=:), allocatable :: res
    res = merge(a, b, flag)
  end function pick_char
end module r2_ir_mod

program r2_irgen
  use r2_ir_mod
  use iso_c_binding
  implicit none
  integer :: a(5), b(5), idx(2), i, j, k, ios
  integer :: cube(2, 3, 2), s1(3, 2), s2(2, 2), s3(2, 3)
  integer :: ml1, ml2(2, 2), ml_back(1), p_res(4), r2(2, 3), r3(2, 2, 2)
  integer :: m2(2, 3), cs2(2, 3), eo2(2, 3)
  logical :: lcube(2, 2, 2), lres(2, 2)
  integer(8) :: cnt8(2, 2)
  integer, allocatable :: lb_arr(:)
  type(box_t) :: bx
  integer, target :: raw6(6)
  integer, pointer :: fp2(:, :)
  character(len=3) :: c_arr(3), c_eo(3)
  character(len=6) :: c_out
  character(len=:), allocatable :: dyn_s
  character(len=:), pointer :: cptr
  character(len=5), target :: ctgt
  character(len=40) :: fbuf
  integer(1) :: bytes4(4)
  integer(4) :: iv4, i_keep

  ! 1. Assumed-length & deferred CHARACTER functions, MERGE on dynamic char, CHAR pointer
  c_out = assumed_len_fn('hello!')
  if (c_out /= 'hello!') stop 1
  dyn_s = pick_char('alpha', 'omega', .false.)
  if (dyn_s /= 'omega' .or. len(dyn_s) /= 5) stop 2
  if (len(repeat('ab', 0)) /= 0 .or. len(repeat('', 4)) /= 0) stop 3
  ctgt = 'hello'
  cptr => ctgt
  if (len(cptr) /= 5 .or. cptr /= 'hello') stop 4

  ! 2. Auto-alloc on derived-type field & F2003 lower-bound preservation on same shape
  bx%data = [10, 20, 30]
  if (.not. allocated(bx%data) .or. sum(bx%data) /= 60) stop 5
  allocate(lb_arr(5:7))
  lb_arr = [1, 2, 3]
  if (lbound(lb_arr, 1) /= 5 .or. ubound(lb_arr, 1) /= 7) stop 6
  lb_arr = [4, 5, 6]
  if (lbound(lb_arr, 1) /= 5 .or. sum(lb_arr) /= 15) stop 7

  ! 3. Lazy WHERE avoiding divide-by-zero + vector-subscripted LHS scatter
  a = [2, 0, 5, 0, 10]
  b = -1
  where (a /= 0)
    b = 100 / a
  end where
  if (b(1) /= 50 .or. b(2) /= -1 .or. b(3) /= 20 .or. b(4) /= -1 .or. b(5) /= 10) stop 8
  idx = [4, 2]
  b(idx) = [77, 88]
  if (b(4) /= 77 .or. b(2) /= 88) stop 9

  ! 4. C_F_POINTER with SHAPE
  raw6 = [1, 2, 3, 4, 5, 6]
  call c_f_pointer(c_loc(raw6(1)), fp2, [2, 3])
  if (size(fp2, 1) /= 2 .or. size(fp2, 2) /= 3 .or. fp2(2, 3) /= 6) stop 10

  ! 5. Rank-3 SUM/ALL/ANY/COUNT/MAXLOC DIM= + scalar MASK=.FALSE. + BACK=.TRUE.
  do k = 1, 2
    do j = 1, 3
      do i = 1, 2
        cube(i, j, k) = i + 10 * j + 100 * k
      end do
    end do
  end do
  if (sum(a, mask=.false.) /= 0) stop 11
  s1 = sum(cube, dim=1)
  s2 = sum(cube, dim=2)
  s3 = sum(cube, dim=3)
  if (s1(1, 1) /= 111 + 112 .or. s2(2, 2) /= 212 + 222 + 232 .or. s3(1, 3) /= 131 + 231) stop 12

  lcube = .false.
  lcube(1, 1, 1) = .true.
  lcube(2, 1, 1) = .true.
  lcube(1, 2, 2) = .true.
  lres = all(lcube, dim=1)
  if (.not. lres(1, 1) .or. lres(2, 2)) stop 13
  lres = any(lcube, dim=1)
  if (.not. lres(1, 1) .or. .not. lres(2, 2) .or. lres(2, 1)) stop 14
  cnt8 = count(lcube, dim=1, kind=8)
  if (cnt8(1, 1) /= 2_8 .or. cnt8(2, 2) /= 1_8 .or. cnt8(1, 2) /= 0_8) stop 15

  ml1 = maxloc([3, 9, 9, 1], dim=1, back=.true.)
  if (ml1 /= 3) stop 16
  ml_back = maxloc([3, 9, 9, 1], mask=[.true., .false., .true., .true.])
  if (ml_back(1) /= 3) stop 17
  ml2 = maxloc(cube, dim=2)
  if (ml2(1, 1) /= 3 .or. ml2(2, 2) /= 3) stop 18

  ! 6. PACK with VECTOR=, RESHAPE with PAD= and ORDER=, SPREAD rank 2->3
  p_res = pack([1, 2, 3, 4], [.true., .false., .true., .false.], [9, 8, 7, 6])
  if (p_res(1) /= 1 .or. p_res(2) /= 3 .or. p_res(3) /= 7 .or. p_res(4) /= 6) stop 19
  r2 = reshape([1, 2, 3, 4], [2, 3], pad=[9, 8], order=[2, 1])
  if (r2(1, 1) /= 1 .or. r2(1, 2) /= 2 .or. r2(1, 3) /= 3) stop 20
  if (r2(2, 1) /= 4 .or. r2(2, 2) /= 9 .or. r2(2, 3) /= 8) stop 21
  r3 = spread(reshape([1, 2, 3, 4], [2, 2]), dim=2, ncopies=2)
  if (r3(2, 1, 2) /= 4 .or. r3(2, 2, 2) /= 4) stop 22

  ! 7. Rank-2 CSHIFT / EOSHIFT with DIM=2 & array SHIFT + CHARACTER default space boundary
  m2 = reshape([1, 2, 3, 4, 5, 6], [2, 3])
  cs2 = cshift(m2, shift=[1, -1], dim=2)
  if (cs2(1, 1) /= 3 .or. cs2(1, 3) /= 1 .or. cs2(2, 1) /= 6 .or. cs2(2, 2) /= 2) stop 23
  eo2 = eoshift(m2, shift=1, boundary=99, dim=2)
  if (eo2(1, 1) /= 3 .or. eo2(1, 3) /= 99 .or. eo2(2, 3) /= 99) stop 24
  c_arr = ['aaa', 'bbb', 'ccc']
  c_eo = eoshift(c_arr, 1)
  if (c_eo(1) /= 'bbb' .or. c_eo(2) /= 'ccc' .or. c_eo(3) /= '   ') stop 25

  ! 8. TRANSFER with array SOURCE and array MOLD/SIZE
  bytes4 = transfer('ABCD', [0_1], 4)
  if (bytes4(1) /= 65_1 .or. bytes4(4) /= 68_1) stop 26
  iv4 = transfer([1_1, 0_1, 0_1, 0_1], 0_4)
  if (iv4 /= 1) stop 27

  ! 9. Formatted array & implied-DO WRITE (1X separators, `:` colon, reversion) + vector READ
  write(fbuf, '(3(I0, 1X))') [10, 20, 30]
  if (trim(fbuf) /= '10 20 30') stop 28
  write(fbuf, '(3(I0, :, ", "))') [7, 8, 9]
  if (trim(fbuf) /= '7, 8, 9') stop 29
  write(fbuf, '(2(I0, ":", I0, :, " "))') (i, i * 10, i = 1, 2)
  if (trim(fbuf) /= '1:10 2:20') stop 30
  fbuf = '55 66'
  read(fbuf, *) b(idx)
  if (b(4) /= 55 .or. b(2) /= 66) stop 31

  ! 10. OPEN invalid unit iostat & unopened unformatted READ iostat + EOF preserves vars
  open(unit=999, status='scratch', iostat=ios)
  if (ios == 0) stop 32
  i_keep = 123
  read(unit=99, iostat=ios) i_keep
  if (ios == 0 .or. i_keep /= 123) stop 33

  stop 88
end program r2_irgen
"#;
    assert_eq!(run_all(src), 88);
}

#[test]
fn adversarial_round3_frontend_and_sema() {
    use crate::fortran::modfile::{deserialize_mod, serialize_mod};
    use crate::fortran::parser::parse;
    use crate::fortran::preprocess::{PreprocessOptions, preprocess};
    use crate::fortran::sema::{SemaOptions, SourceUnit, analyze_units};
    use crate::fortran::token::SourceForm;

    let pp_src = "\u{FEFF}#if 1L + 0x10 == 17ULL\ninteger, parameter :: ok = 1\n#else\ninteger, parameter :: ok = 0\n#endif\n";
    let pp = preprocess(pp_src, &PreprocessOptions::default()).expect("pp ok");
    assert!(pp.contains("ok = 1"), "unexpected pp:\n{pp}");
    assert!(!pp.starts_with('\u{FEFF}'));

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

    let fixed_ptr = "      PROGRAM FP\n\
                      \x20     TYPE :: BOX\n\
                      \x20       INTEGER, POINTER :: P\n\
                      \x20     END TYPE\n\
                      \x20     TYPE(BOX) :: CALLER(2)\n\
                      \x20     INTEGER, TARGET :: X\n\
                      \x20     X = 42\n\
                      \x20     CALLER(1)%P => X\n\
                      \x20     IF (CALLER(1)%P .NE. 42) STOP 1\n\
                      \x20     STOP 11\n\
                      \x20     END\n";
    assert_eq!(run_all_opts(fixed_ptr, &fixed_opts), 11);

    for bad in [
        "program b\n  if (.true.) then\n  else\n  else if (.false.) then\n  end if\nend program\n",
        "program b\n  if (.true.) then\n  else\n  else\n  end if\nend program\n",
        "program b\n  integer :: a(2)\n  where (a > 0)\n    a = 1\n  elsewhere\n    a = 2\n  elsewhere (a < 0)\n    a = 3\n  end where\nend program\n",
        "program b\n  do concurrent ()\n  end do\nend program\n",
    ] {
        assert!(parse(bad, SourceForm::Free).is_err(), "must reject:\n{bad}");
    }

    let mod_src = r#"
module r3_vis_mod
  implicit none
  private
  type, public :: pub_t
    integer :: x = 5
  end type pub_t
  type :: priv_t
    integer :: y = 9
  end type priv_t
  integer, target :: backing(3) = [10, 20, 30]
  public :: get_ptr, make_alloc
contains
  function get_ptr() result(p)
    integer, pointer :: p(:)
    p => backing
  end function get_ptr
  function make_alloc() result(a)
    integer, allocatable :: a(:)
    allocate(a(2))
    a = [7, 8]
  end function make_alloc
end module r3_vis_mod
"#;
    let sf = parse(mod_src, SourceForm::Free).unwrap();
    let unit = SourceUnit {
        file_name: String::from("r3_vis_mod.f90"),
        external_only: false,
        file: sf,
    };
    let (_, mods) = analyze_units(&[unit], SemaOptions::default()).unwrap();
    let raw = serialize_mod(&mods[0]);
    let decoded = deserialize_mod(&raw).unwrap();
    assert!(decoded.derived_types.contains_key("pub_t"));
    assert!(!decoded.derived_types.contains_key("priv_t"));
    assert!(decoded.procs["get_ptr"].ret_is_pointer);
    assert!(!decoded.procs["get_ptr"].ret_is_allocatable);
    assert!(decoded.procs["make_alloc"].ret_is_allocatable);

    let sema_src = r#"
module r3_shadow_mod
  implicit none
  integer, parameter :: shared_v = 77
  integer :: eq_a, eq_b
  equivalence (eq_a, eq_b)
  data eq_a /321/
end module r3_shadow_mod

module r3_gen_mod
  implicit none
  interface pick_val
    module procedure pick_elem, pick_vec
  end interface
  interface sm_gen
    module function sm_add(a) result(r)
      integer, intent(in) :: a
      integer :: r
    end function sm_add
  end interface
  integer, parameter :: sub_name = 100
  interface
    module function sm_shadow() result(r)
      integer :: r
    end function sm_shadow
    module function sm_ptr() result(p)
      integer, pointer :: p(:)
    end function sm_ptr
  end interface
  integer, target :: sm_store(2) = [15, 25]
contains
  elemental integer function pick_elem(x)
    integer, intent(in) :: x
    pick_elem = x + 1
  end function pick_elem
  function pick_vec(x) result(r)
    integer, intent(in) :: x(:)
    integer :: r(size(x))
    r = x + 100
  end function pick_vec
end module r3_gen_mod

submodule (r3_gen_mod) r3_gen_sub
  implicit none
  integer :: sub_name = 42
contains
  module procedure sm_add
    r = a + 5
  end procedure sm_add
  module procedure sm_shadow
    r = sub_name
  end procedure sm_shadow
  module procedure sm_ptr
    p => sm_store
  end procedure sm_ptr
end submodule r3_gen_sub

module r3_def_mod
  implicit none
  type :: with_def_t
    integer :: a = 11
    integer :: b = 22
    integer, allocatable :: opt(:)
  end type with_def_t
  type(with_def_t), parameter :: p_def = with_def_t(a=3, b=4)
contains
  function make_def() result(res)
    type(with_def_t) :: res
    res%b = 33
  end function make_def
  function use_shadows_host() result(r)
    integer :: shared_v, r
    shared_v = 5
    r = inner_use() + shared_v
  contains
    integer function inner_use()
      use r3_shadow_mod
      inner_use = shared_v
    end function inner_use
  end function use_shadows_host
end module r3_def_mod

program r3_sema_test
  use r3_shadow_mod
  use r3_gen_mod
  use r3_def_mod
  implicit none
  integer :: arr(2), out(2), loc_v, r_blk
  integer, pointer :: sp(:)
  integer :: t_arr
  target :: t_arr(4)
  type(with_def_t) :: d
  integer(4+4) :: k8
  complex(4), parameter :: c4 = (1.0_4, 0.0_4) + (1.0e-9_4, 0.0_4)

  if (eq_b /= 321) stop 1
  arr = [1, 2]
  out = pick_val(arr)
  if (out(1) /= 101 .or. out(2) /= 102) stop 2
  if (pick_val(5) /= 6) stop 3
  if (sm_gen(10) /= 15) stop 4
  if (sm_shadow() /= 42) stop 5
  sp => sm_ptr()
  if (sp(1) /= 15 .or. sp(2) /= 25) stop 6
  if (p_def%a /= 3 .or. p_def%b /= 4) stop 7
  d = make_def()
  if (d%a /= 11 .or. d%b /= 33) stop 8
  if (use_shadows_host() /= 82) stop 9

  loc_v = 9
  block
    integer, parameter :: loc_v = 55
    r_blk = loc_v
  end block
  if (r_blk /= 55 .or. loc_v /= 9) stop 10

  t_arr = [2, 4, 6, 8]
  if (size(t_arr) /= 4 .or. sum(t_arr) /= 20) stop 11
  if (kind(k8) /= 8) stop 12
  if (kind(size(t_arr, kind=8)) /= 8) stop 13
  if (kind(len_trim('ab ', kind=8)) /= 8) stop 14
  if (real(c4) /= 1.0_4) stop 15

  stop 63
end program r3_sema_test
"#;
    assert_eq!(run_all(sema_src), 63);
}

#[test]
fn adversarial_round3_irgen_intrinsics_and_io() {
    let src = r#"
module r3_ir_mod
  implicit none
  type :: rec_t
    integer :: v(3)
    integer :: tail
  end type rec_t
  type :: box_r_t
    real, allocatable :: items(:)
  end type box_r_t
contains
  function make_str(n) result(r)
    integer, intent(in) :: n
    character(len=n) :: r
    integer :: i
    do i = 1, n
      r(i:i) = achar(65 + mod(i - 1, 26))
    end do
  end function make_str

  function make_def_arr() result(r)
    character(len=:), allocatable :: r(:)
    allocate(character(len=4) :: r(2))
    r(1) = 'abcd'
    r(2) = 'wxyz'
  end function make_def_arr

  function make_dyn_arr(n) result(r)
    integer, intent(in) :: n
    character(len=n) :: r(2)
    r(1) = make_str(n)
    r(2) = make_str(n)
  end function make_dyn_arr

  function neg_i4(x) result(r)
    integer(4), value :: x
    integer(4) :: r
    r = -x
  end function neg_i4

  function is_pos_l1(x) result(r)
    integer(1), value :: x
    logical(1) :: r
    r = (x > 0_1)
  end function is_pos_l1

  function is_pos_l4(x) result(r)
    integer(2), value :: x
    logical(4) :: r
    r = (x > 0_2)
  end function is_pos_l4

  function opt_host(a, b, c) result(r)
    character(len=*), optional, intent(in) :: a
    character(len=*), optional, intent(in) :: b(:)
    character(len=:), allocatable, optional, intent(in) :: c
    integer :: r
    r = inner_chk()
  contains
    integer function inner_chk()
      inner_chk = 0
      if (present(a)) inner_chk = inner_chk + len(a)
      if (present(b)) inner_chk = inner_chk + size(b) * len(b)
      if (present(c)) inner_chk = inner_chk + len(c)
    end function inner_chk
  end function opt_host
end module r3_ir_mod

subroutine sum_f77(n, a, out)
  implicit none
  integer, intent(in) :: n
  integer, intent(in) :: a(n)
  integer, intent(out) :: out
  integer :: i
  out = 0
  do i = 1, n
    out = out + a(i)
  end do
end subroutine sum_f77

program r3_irgen
  use r3_ir_mod
  implicit none
  integer, parameter :: p_arr(4) = [10, 20, 30, 40]
  integer :: v(4), idx(4), mat(2, 2), s_out, i, ios, x1, x2, keep_v
  integer, allocatable :: empty_a(:), empty_2d(:, :)
  character(len=:), allocatable :: s_dyn, arr_def(:)
  character(len=5), allocatable :: s_fixed
  character(len=6) :: src_s
  character(len=40) :: fbuf
  type(rec_t) :: rec
  type(box_r_t) :: br

  s_dyn = make_str(4)
  if (len(s_dyn) /= 4 .or. s_dyn /= 'ABCD') stop 1
  if (len(make_str(300)) /= 300) stop 2

  arr_def = make_def_arr()
  if (size(arr_def) /= 2 .or. len(arr_def) /= 4) stop 3
  if (arr_def(1) /= 'abcd' .or. arr_def(2) /= 'wxyz') stop 4

  if (len(make_dyn_arr(5)) /= 5) stop 5
  arr_def = make_dyn_arr(5)
  if (size(arr_def) /= 2 .or. arr_def(1) /= 'ABCDE') stop 6

  if (neg_i4(7) /= -7 .or. neg_i4(7) >= 0) stop 7
  if (.not. is_pos_l1(3_1) .or. is_pos_l1(-2_1)) stop 27
  if (.not. is_pos_l4(3_2) .or. is_pos_l4(-2_2)) stop 28

  mat = reshape([1, 2, 3, 4], [2, 2])
  idx = [4, 3, 2, 1]
  v = 0
  v(idx) = ([10, 20, 30, 40])(4:1:-1)
  if (v(1) /= 10 .or. v(4) /= 40) stop 8
  v = 0
  where ([.true., .false., .true., .true.])
    v(idx) = ([1, 2, 3, 4])(4:1:-1)
  end where
  if (v(4) /= 4 .or. v(3) /= 0 .or. v(2) /= 2 .or. v(1) /= 1) stop 9

  call sum_f77(4, transpose(mat + mat), s_out)
  if (s_out /= 20) stop 10
  call sum_f77(3, p_arr(1:3), s_out)
  if (s_out /= 60) stop 11

  br = box_r_t(([1, 2, 3, 4])(4:1:-1))
  if (size(br%items) /= 4 .or. nint(br%items(1)) /= 4 .or. nint(br%items(4)) /= 1) stop 12
  deallocate(br%items)

  s_fixed = 'hi'
  if (.not. allocated(s_fixed) .or. len(s_fixed) /= 5 .or. s_fixed /= 'hi   ') stop 13

  if (opt_host() /= 0) stop 14
  if (opt_host(a='xyz') /= 3) stop 15

  src_s = 'abcdef'
  i = 3
  arr_def = [ (src_s(1:i), s_out = 1, 2) ]
  if (size(arr_def) /= 2 .or. len(arr_def) /= 3 .or. arr_def(1) /= 'abc') stop 16
  if (len(['', '']) /= 0) stop 17

  allocate(empty_a(5:2))
  if (lbound(empty_a, 1) /= 1 .or. ubound(empty_a, 1) /= 0) stop 18
  allocate(empty_2d(3:1, 4:6))
  if (lbound(empty_2d, 1) /= 1 .or. ubound(empty_2d, 1) /= 0) stop 19
  if (lbound(empty_2d, 2) /= 4 .or. ubound(empty_2d, 2) /= 6) stop 20
  if (any(lbound(empty_2d) /= [1, 4]) .or. any(ubound(empty_2d) /= [0, 6])) stop 21

  fbuf = '12'
  keep_v = 99
  read(fbuf, *, iostat=ios) x1, keep_v
  if (x1 /= 12 .or. ios >= 0 .or. keep_v /= 99) stop 22

  fbuf = '77'
  keep_v = 88
  read(fbuf, '(I2 / I2)', iostat=ios) x1, keep_v
  if (x1 /= 77 .or. ios >= 0 .or. keep_v /= 88) stop 23

  open(unit=17, status='scratch')
  write(17, '(A)') '11'
  write(17, '(A)') ''
  write(17, '(A)') ''
  write(17, '(A)') '22'
  rewind(17)
  read(17, *) x1, x2
  close(17)
  if (x1 /= 11 .or. x2 /= 22) stop 24

  rec = rec_t([3, 4, 5], 6)
  write(fbuf, '(4(I0, :, ","))') rec
  if (trim(fbuf) /= '3,4,5,6') stop 25
  write(fbuf, *) rec
  if (trim(adjustl(fbuf)) /= '3 4 5 6') stop 26

  stop 91
end program r3_irgen
"#;
    assert_eq!(run_all(src), 91);
}

#[test]
#[cfg(feature = "std")]
fn adversarial_round4_frontend_and_sema() {
    // 1. Bare IMPLICIT type-spec without kind/star selector, bare F2003 derived type-spec
    //    in ALLOCATE & array constructors, `IF (c) then = v`, and named constructs (`type:`,
    //    `use:`, `interface:`).
    let src_fe = r#"
program r4_fe
  implicit integer (a-h)
  implicit real (o-z)
  implicit logical (l)
  implicit character (s)
  type :: pt
    integer :: x, y
  end type pt
  type(pt), allocatable :: p, arr(:)
  integer :: then, acc

  a = 10
  x = 2.5
  lflag = .true.
  s = 'Z'
  if (a /= 10 .or. nint(x * 2.0) /= 5 .or. .not. lflag .or. s /= 'Z') stop 1

  then = 0
  if (a > 5) then = 42
  if (then /= 42) stop 2

  acc = 0
  type: if (then == 42) then
    use: do i = 1, 3
      interface: block
        integer :: k
        k = i * 2
        acc = acc + k
      end block interface
    end do use
  end if type
  if (acc /= 12) stop 3

  allocate(pt :: p)
  p = pt(7, 8)
  if (p%x + p%y /= 15) stop 4
  deallocate(p)

  arr = [ pt :: pt(1, 2), pt(3, 4) ]
  if (size(arr) /= 2 .or. arr(2)%x + arr(2)%y /= 7) stop 5
  deallocate(arr)

  stop 81
end program r4_fe
"#;
    assert_eq!(run_all(src_fe), 81);

    // 2. Fixed-form preprocessor: col-6 `!` continuation line, multiline string literal
    //    preserving unexpanded macro names, and col 1-6 blank requirement on INCLUDE.
    let mut files = BTreeMap::new();
    files.insert(String::from("inc_val.fi"), String::from("      IV = 77\n"));
    let fixed_src = concat!(
        "#define FOO 99\n",
        "      PROGRAM R4PP\n",
        "      INTEGER IV, X\n",
        "      CHARACTER*80 S\n",
        "      INCLUDE 'inc_val.fi'\n",
        "      X = 1 +\n",
        "     !    FOO\n",
        "      S = 'A ' // 'FOO\n",
        "     & FOO'\n",
        "      IF (IV .NE. 77) STOP 1\n",
        "      IF (X .NE. 100) STOP 2\n",
        "      IF (S(1:5) .NE. 'A FOO' .OR. TRIM(ADJUSTL(S(6:))) .NE. 'FOO') STOP 3\n",
        "      STOP 82\n",
        "      END\n",
    );
    let pp_opts = PreprocessOptions {
        enable_cpp: true,
        defines: BTreeMap::new(),
        include_files: files,
        form: SourceForm::Fixed { line_length: 72 },
    };
    let pp = preprocess::preprocess(fixed_src, &pp_opts).expect("preprocess fixed-form");
    assert!(
        !pp.contains("99'"),
        "macro expanded inside continued string:\n{pp}"
    );
    assert_eq!(run_fixed(&pp), 82);

    let free_pp_src = concat!(
        "#define BAR 777\n",
        "program r4_free_pp\n",
        "  character(len=10) :: s\n",
        "  s = 'BAR&\n",
        "      & BAR'\n",
        "  if (s /= 'BAR BAR   ') stop 1\n",
        "  stop 85\n",
        "end program r4_free_pp\n",
    );
    let free_pp = preprocess::preprocess(
        free_pp_src,
        &PreprocessOptions {
            enable_cpp: true,
            defines: BTreeMap::new(),
            include_files: BTreeMap::new(),
            form: SourceForm::Free,
        },
    )
    .expect("preprocess free-form");
    assert_eq!(run_all(&free_pp), 85);

    // 3. Kind-width constant truncation, SELECTED_REAL_KIND error codes, PARAMETER after type
    //    decl, module COMMON, 2-pass INTERFACE, CONTAINS shadowing, defined unary & mixed-type
    //    binary operators, non-pointer PROCEDURE(iface), BLOCK pointer init & scoped allocs,
    //    ALLOCATE(CHARACTER :: s), and SUBMODULE inheriting parameter dim/charlen specs.
    let src_sema = r#"
module m_r4_base
  implicit none
  integer, parameter :: k1_wrap = int(256, 1)
  integer, parameter :: k1_300 = int(300, 1)
  integer, parameter :: k2_wrap = int(70000, 2)
  integer, parameter :: bad_p = selected_real_kind(p=100)
  integer, parameter :: bad_r = selected_real_kind(r=1000)
  integer, parameter :: bad_pr = selected_real_kind(p=100, r=1000)
  real :: half_p
  parameter (half_p = 1)
  integer :: m_shared
  common /r4_blk/ m_shared
  integer :: shadow_me = 123

  type :: vec2
    integer :: x, y
  end type vec2

  interface operator(.neg.)
    module procedure neg_vec
  end interface
  interface operator(*)
    module procedure scale_vec
  end interface

  interface
    module function sub_sum(n, a, tag) result(r)
      integer, intent(in) :: n
      integer, intent(in) :: a(n)
      character(len=n), intent(in) :: tag
      integer :: r
    end function sub_sum
  end interface
contains
  function neg_vec(v) result(r)
    type(vec2), intent(in) :: v
    type(vec2) :: r
    r = vec2(-v%x, -v%y)
  end function neg_vec

  function scale_vec(k, v) result(r)
    integer, intent(in) :: k
    type(vec2), intent(in) :: v
    type(vec2) :: r
    r = vec2(k * v%x, k * v%y)
  end function scale_vec
end module m_r4_base

submodule (m_r4_base) m_r4_sub
contains
  module procedure sub_sum
    r = sum(a) + len(tag)
  end procedure sub_sum
end submodule m_r4_sub

function ext_inc(v) result(r)
  implicit none
  integer, intent(in) :: v
  integer :: r
  r = v + 5
end function ext_inc

program r4_sema
  use m_r4_base
  implicit none
  abstract interface
    function int_fn(v) result(r)
      integer, intent(in) :: v
      integer :: r
    end function int_fn
  end interface
  procedure(int_fn) :: ext_inc
  procedure(int_fn), pointer :: fp => ext_inc
  integer, target :: tgt = 55
  integer, pointer :: lp => tgt
  character(len=:), allocatable :: ch1
  type(vec2) :: v1, v2
  integer :: k, acc

  if (k1_wrap /= 0 .or. k1_300 /= 44 .or. k2_wrap /= 4464) stop 1
  if (bad_p /= -1 .or. bad_r /= -2 .or. bad_pr /= -3) stop 2
  if (nint(half_p * 10.0) /= 10) stop 3

  m_shared = 33
  if (check_common() /= 33) stop 4
  if (shadow_me(7) /= 14) stop 5
  if (ext_inc(10) /= 15 .or. fp(20) /= 25) stop 6
  if (.not. associated(lp, tgt) .or. lp /= 55) stop 7

  v1 = vec2(3, 4)
  v2 = 2 * (.neg. v1)
  if (v2%x /= -6 .or. v2%y /= -8) stop 8

  allocate(character :: ch1)
  if (len(ch1) /= 1) stop 9
  deallocate(ch1)

  if (sub_sum(3, [10, 20, 30], 'abc') /= 63) stop 10

  ! BLOCK-scoped automatic array + pointer init inside a large loop (reclaims alloca stack).
  acc = 0
  do k = 1, 3000
    block
      integer :: tmp(128)
      integer, pointer :: bp => tgt
      tmp(1) = bp
      tmp(128) = k
      acc = acc + tmp(1) - 55 + mod(tmp(128), 2)
    end block
  end do
  if (acc /= 1500) stop 11

  stop 83
contains
  function shadow_me(x) result(r)
    integer, intent(in) :: x
    integer :: r
    r = x * 2
  end function shadow_me

  function check_common() result(r)
    integer :: c_val
    common /r4_blk/ c_val
    integer :: r
    r = c_val
  end function check_common
end program r4_sema
"#;
    assert_eq!(run_all(src_sema), 83);

    // 4. Explicit REAL(4) + integer complex literal under -fdefault-real-8 keeps kind 4.
    let src_r8 = r#"
program r4_cmplx_r8
  implicit none
  complex(4), parameter :: zc = (1.5_4, 2)
  complex(4) :: zv
  zv = (1.5_4, 2)
  if (kind(zc) /= 4 .or. kind(zv) /= 4) stop 1
  if (nint(real(zc) * 2.0) /= 3 .or. nint(aimag(zv)) /= 2) stop 2
  stop 84
end program r4_cmplx_r8
"#;
    let opts = CompileOptions {
        default_real_kind: 8,
        ..CompileOptions::default()
    };
    assert_eq!(run_all_opts(src_r8, &opts), 84);

    // 5. Malformed inputs must fail without panics or stack overflows:
    //    overflowing derived layout, recursive F77 statement function, 1-arg ASSIGNMENT(=),
    //    and corrupt .mod kind tags.
    let huge_dt = r#"
program bad_dt
  type :: giant
    integer(8) :: a(2000000000, 2000000000)
  end type giant
  type(giant) :: g
end program bad_dt
"#;
    let _ = compile_source_with_options(huge_dt, &CompileOptions::default());

    let rec_sf = r#"
      PROGRAM BADSF
      F(X) = F(X) + 1.0
      Y = F(1.0)
      END
"#;
    assert!(
        compile_source_with_options(
            rec_sf,
            &CompileOptions::default().with_form(SourceForm::Fixed { line_length: 72 }),
        )
        .is_err()
    );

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
    let _ = compile_source_with_options(bad_assign, &CompileOptions::default());

    assert!(
        deserialize_mod("!BADC_F90_MOD v1\nMODULE badk\nVAR x I255 S 0 0 0 badk_x\nEND\n")
            .is_none()
    );
    assert!(
        deserialize_mod("!BADC_F90_MOD v1\nMODULE badr\nVAR x R16 S 0 0 0 badr_x\nEND\n").is_none()
    );
}

#[test]
#[cfg(feature = "std")]
fn adversarial_round4_irgen_and_io() {
    let src = r#"
module m_r4_ir
  implicit none
  type :: holder
    integer :: tag = 7
    integer, allocatable :: nums(:)
    integer, allocatable :: one
    integer, pointer :: p => null()
  end type holder

  type :: node
    integer :: val
    type(node), pointer :: next => null()
  end type node

  type :: pair_t
    integer :: a
    real(8) :: b
    integer :: c(2)
  end type pair_t

  type :: box_pair
    type(pair_t), allocatable :: inner
  end type box_pair

  type :: cell_t
    integer :: v(4)
  end type cell_t
contains
  function get_elem_ptr(arr, idx) result(p)
    integer, target, intent(inout) :: arr(:)
    integer, intent(in) :: idx
    integer, pointer :: p
    if (idx <= 0) then
      p => null()
    else
      p => arr(idx)
    end if
  end function get_elem_ptr

  function get_char_ptr(s) result(p)
    character(len=4), target, intent(inout) :: s
    character(len=4), pointer :: p
    p => s
  end function get_char_ptr

  function get_dyn_char_ptr(n, s) result(p)
    integer, intent(in) :: n
    character(len=n), target, intent(inout) :: s
    character(len=n), pointer :: p
    p => s
  end function get_dyn_char_ptr

  integer function opt_val_leaf(x)
    integer, optional, value :: x
    if (present(x)) then
      opt_val_leaf = x + 1
    else
      opt_val_leaf = -1
    end if
  end function opt_val_leaf

  integer function opt_val_fwd(x)
    integer, optional, value :: x
    integer :: inner_res
    inner_res = check_host_val()
    opt_val_fwd = opt_val_leaf(x) * 10 + inner_res
  contains
    integer function check_host_val()
      if (present(x)) then
        check_host_val = x
      else
        check_host_val = -2
      end if
    end function check_host_val
  end function opt_val_fwd

  integer function opt_ptr_leaf(p)
    integer, pointer, optional :: p
    if (present(p)) then
      opt_ptr_leaf = p
    else
      opt_ptr_leaf = -3
    end if
  end function opt_ptr_leaf

  integer function opt_ptr_fwd(p)
    integer, pointer, optional :: p
    opt_ptr_fwd = opt_ptr_leaf(p)
  end function opt_ptr_fwd

  integer function opt_arr_assumed(a)
    integer, optional :: a(:)
    if (present(a)) then
      opt_arr_assumed = sum(a)
    else
      opt_arr_assumed = -4
    end if
  end function opt_arr_assumed

  integer function opt_arr_explicit_fwd(n, a)
    integer, intent(in) :: n
    integer, optional :: a(n)
    opt_arr_explicit_fwd = opt_arr_assumed(a)
  end function opt_arr_explicit_fwd

  integer function opt_arr_f77_leaf(n, a)
    integer, intent(in) :: n
    integer, optional :: a(n)
    if (present(a)) then
      opt_arr_f77_leaf = sum(a)
    else
      opt_arr_f77_leaf = -5
    end if
  end function opt_arr_f77_leaf

  integer function opt_arr_assumed_fwd(a)
    integer, optional :: a(:)
    opt_arr_assumed_fwd = opt_arr_f77_leaf(3, a)
  end function opt_arr_assumed_fwd

  elemental subroutine bump_elem(x, delta)
    integer, intent(inout) :: x
    integer, intent(in) :: delta
    x = x + delta
  end subroutine bump_elem

  elemental function wrap_char(s) result(r)
    character(len=*), intent(in) :: s
    character(len=len(s) + 2) :: r
    r = '[' // s // ']'
  end function wrap_char

  subroutine check_dirty_stack(step)
    integer, intent(in) :: step
    type(holder) :: h
    integer :: scratch(16)
    if (step == 1) then
      scratch = 1234567
      if (allocated(h%nums) .or. allocated(h%one) .or. associated(h%p)) stop 31
      if (h%tag /= 7) stop 32
      allocate(h%nums(3))
      h%nums = [1, 2, 3]
    else
      if (allocated(h%nums) .or. allocated(h%one) .or. associated(h%p)) stop 33
      if (h%tag /= 7) stop 34
    end if
  end subroutine check_dirty_stack

  subroutine dbl_f77(n, x)
    integer, intent(in) :: n
    integer, intent(inout) :: x(n)
    x = x * 2
  end subroutine dbl_f77
end module m_r4_ir

program r4_irgen
  use m_r4_ir
  implicit none
  integer, target :: a(5)
  integer, pointer :: qp
  integer :: i, k, x1, x2, x3, ios
  character(len=4), target :: cs4 = 'abcd'
  character(len=4), pointer :: cp4
  character(len=5), target :: cs5 = 'hello'
  character(len=5), pointer :: cp5
  character(len=3) :: w_in(2)
  character(len=5) :: w_out(2)
  character(len=:), allocatable :: s_def
  character(len=6), allocatable :: s_fix
  character(len=4), allocatable :: ca(:)
  type(holder) :: h1, h2
  type(holder), allocatable :: h_alloc
  integer, allocatable :: unalloc_a(:), unalloc_s, shifted(:)
  type(cell_t) :: cells(2)
  type(pair_t) :: pr
  type(box_pair) :: bp
  type(node) :: nd
  complex(8) :: z
  integer :: mat_in(5), idx_arr(3)
  character(len=4) :: carr(3)
  character(len=64) :: buf
  character(len=2) :: pfx = 'ab'
  character(len=4) :: s_loop
  real(4) :: n4, sp4_0, sp4_1
  real(8) :: sp8_0
  integer(1) :: sh1(1), lb1(1), ub1(1)
  integer :: sh0(0)

  ! 1. Scalar POINTER-returning functions (integer, NULL, char, dynamic char).
  a = [10, 20, 30, 40, 50]
  qp => get_elem_ptr(a, 3)
  if (.not. associated(qp, a(3)) .or. qp /= 30) stop 1
  if (.not. associated(get_elem_ptr(a, 2), a(2))) stop 2
  if (associated(get_elem_ptr(a, 0))) stop 3
  qp => get_elem_ptr(a, 0)
  if (associated(qp)) stop 4
  get_elem_ptr(a, 4) = 99
  if (a(4) /= 99 .or. get_elem_ptr(a, 4) + 1 /= 100) stop 5
  cp4 => get_char_ptr(cs4)
  if (.not. associated(cp4, cs4) .or. cp4 /= 'abcd') stop 6
  cp5 => get_dyn_char_ptr(5, cs5)
  if (.not. associated(cp5, cs5) .or. cp5 /= 'hello') stop 7

  ! 2. Forwarding absent OPTIONAL dummies across call boundaries.
  if (opt_val_fwd() /= -12) stop 8
  if (opt_val_fwd(5) /= 65) stop 9
  if (opt_ptr_fwd() /= -3) stop 10
  if (opt_arr_explicit_fwd(3) /= -4) stop 11
  if (opt_arr_explicit_fwd(3, [1, 2, 3]) /= 6) stop 12
  if (opt_arr_assumed_fwd() /= -5) stop 13
  if (opt_arr_assumed_fwd([2, 4, 6]) /= 12) stop 14

  ! 3. NEAREST(REAL(4)), SPACING(0.0 / TINY / 1.0), SHAPE(scalar), KIND=1 bounds.
  n4 = nearest(1.0_4, 1.0_4)
  if (n4 <= 1.0_4 .or. abs((n4 - 1.0_4) - 2.0_4**(-23)) > 1.0e-12_4) stop 15
  sp4_0 = spacing(0.0_4)
  sp4_1 = spacing(1.0_4)
  sp8_0 = spacing(0.0_8)
  if (sp4_0 /= tiny(0.0_4) .or. spacing(tiny(0.0_4)) /= tiny(0.0_4)) stop 16
  if (sp4_1 /= 2.0_4**(-23) .or. sp8_0 /= tiny(0.0_8)) stop 17
  sh0 = shape(42)
  if (size(sh0) /= 0 .or. size(shape(42)) /= 0) stop 18
  sh1 = shape(a, kind=1)
  lb1 = lbound(a, kind=1)
  ub1 = ubound(a, kind=1)
  if (sh1(1) /= 5_1 .or. lb1(1) /= 1_1 .or. ub1(1) /= 5_1) stop 19

  ! 4. ISO 2-pass FORALL (self-referential reverse and overlapping shift).
  a = [1, 2, 3, 4, 5]
  forall (i = 1:5) a(i) = a(6 - i)
  if (any(a /= [5, 4, 3, 2, 1])) stop 20
  forall (i = 2:5) a(i) = a(i - 1)
  if (any(a /= [5, 5, 4, 3, 2])) stop 21

  ! 5. ELEMENTAL subroutine & ELEMENTAL dynamic-length character function.
  a = [1, 2, 3, 4, 5]
  call bump_elem(a, 10)
  call bump_elem(a(1:5:2), 1)
  if (any(a /= [12, 12, 14, 14, 16])) stop 22
  w_in = ['foo', 'bar']
  w_out = wrap_char(w_in)
  if (w_out(1) /= '[foo]' .or. w_out(2) /= '[bar]') stop 23

  ! 6. StructCtor unallocated allocatable + LBOUND preservation + zero-init + ALLOCATE fixes.
  h1 = holder(9, unalloc_a, unalloc_s, null())
  if (h1%tag /= 9 .or. allocated(h1%nums) .or. allocated(h1%one) .or. associated(h1%p)) stop 24
  allocate(shifted(-2:0))
  shifted = [7, 8, 9]
  h2 = holder(3, shifted, 44, a(1))
  if (.not. allocated(h2%nums) .or. lbound(h2%nums, 1) /= -2 .or. ubound(h2%nums, 1) /= 0) stop 25
  if (h2%nums(-2) /= 7 .or. h2%one /= 44 .or. .not. associated(h2%p, a(1))) stop 26
  deallocate(h2%nums, h2%one, shifted)

  call check_dirty_stack(1)
  call check_dirty_stack(2)

  allocate(s_def, source='world')
  if (len(s_def) /= 5 .or. s_def /= 'world') stop 27
  allocate(s_fix)
  s_fix = 'hi'
  if (len(s_fix) /= 6 .or. s_fix /= 'hi    ') stop 28
  allocate(h_alloc)
  if (h_alloc%tag /= 7 .or. allocated(h_alloc%nums)) stop 29
  deallocate(s_def, s_fix, h_alloc)

  ca = ['xy', 'zw']
  if (len(ca) /= 4 .or. ca(1) /= 'xy  ' .or. ca(2) /= 'zw  ') stop 30
  deallocate(ca)

  ! 7. ArrayIndex inside is_writable_array_lvalue (copy-out on cells(2)%v(1:4:2)).
  cells(2)%v = [1, 2, 3, 4]
  call dbl_f77(2, cells(2)%v(1:4:2))
  if (any(cells(2)%v /= [2, 2, 6, 4])) stop 35

  ! 8. Formatted READ: arrays, implied-DO, multi-record reversion, derived, complex, char array.
  open(unit=18, status='scratch')
  write(18, '(A)') ' 10 20'
  write(18, '(A)') ' 30 40'
  write(18, '(A)') ' 50'
  rewind(18)
  mat_in = 0
  read(18, '(2I3)') mat_in
  close(18)
  if (any(mat_in /= [10, 20, 30, 40, 50])) stop 36

  buf = '123456'
  idx_arr = 0
  read(buf, '(3I2)') (idx_arr(i), i = 1, 3)
  if (any(idx_arr /= [12, 34, 56])) stop 37

  buf = 'aaaabbbbcccc'
  read(buf, '(3A4)') carr
  if (carr(1) /= 'aaaa' .or. carr(2) /= 'bbbb' .or. carr(3) /= 'cccc') stop 38

  open(unit=19, status='scratch')
  write(19, '(A)') '  3.5'
  write(19, '(A)') ' -2.5'
  rewind(19)
  read(19, '(F5.1)') z
  close(19)
  if (abs(real(z) - 3.5_8) > 1.0e-9_8 .or. abs(aimag(z) + 2.5_8) > 1.0e-9_8) stop 39

  ! 9. List-directed `/` terminator & derived-type READ + recursive/alloc derived WRITE.
  x1 = 1; x2 = 2; x3 = 99
  buf = '10, 20 /'
  read(buf, *, iostat=ios) x1, x2, x3
  if (ios /= 0 .or. x1 /= 10 .or. x2 /= 20 .or. x3 /= 99) stop 40

  x1 = 1; x2 = 88; x3 = 77
  buf = '42/ 999'
  read(buf, *, iostat=ios) x1, x2, x3
  if (ios /= 0 .or. x1 /= 42 .or. x2 /= 88 .or. x3 /= 77) stop 41

  buf = '7 2.25 11 22'
  read(buf, *) pr
  if (pr%a /= 7 .or. abs(pr%b - 2.25_8) > 1.0e-9_8 .or. pr%c(1) /= 11 .or. pr%c(2) /= 22) stop 42

  allocate(bp%inner)
  bp%inner = pr
  write(buf, '(I2, F5.2, 2I3)') bp
  if (trim(buf) /= ' 7 2.25 11 22') stop 43
  deallocate(bp%inner)

  nd = node(5, null())
  write(buf, '(I0)') nd
  if (trim(buf) /= '5') stop 44

  ! 10. Alloca stack reclamation in large loop with dynamic character expressions.
  do k = 1, 20000
    s_loop = trim(pfx) // trim(pfx)
  end do
  if (s_loop /= 'abab') stop 45

  stop 94
end program r4_irgen
"#;
    assert_eq!(run_all(src), 94);
}

#[test]
fn adversarial_round5_frontend_and_sema() {
    // 1. Preprocess diagnostics carry real byte spans, fixed-form col 73+ truncation
    //    precedes macro expansion, and backslash-continued #include lines are collected.
    let bad_pp = "integer :: a\n#ifdef FOO\ninteger :: x\n";
    let pp_errs = preprocess(
        bad_pp,
        &PreprocessOptions {
            enable_cpp: true,
            ..PreprocessOptions::default()
        },
    )
    .unwrap_err();
    assert!(
        pp_errs[0].span.start > 0 && pp_errs[0].span.end > pp_errs[0].span.start,
        "expected real source span on unterminated #ifdef, got {:?}",
        pp_errs[0].span
    );
    let fixed_macro_src = concat!(
        "#define VAL 42\n",
        "      PROGRAM P\n",
        "      INTEGER K\n",
        "      K = VAL                                                           VAL_IN_COL73\n",
        "      IF (K .NE. 42) STOP 1\n",
        "      STOP 15\n",
        "      END\n",
    );
    let pp_fixed = preprocess(
        fixed_macro_src,
        &PreprocessOptions {
            enable_cpp: true,
            form: SourceForm::Fixed { line_length: 72 },
            ..PreprocessOptions::default()
        },
    )
    .expect("fixed preprocess");
    assert!(!pp_fixed.contains("VAL_IN_COL73"));

    let cont_inc = "#include \\\n  \"hdr.inc\"\n";
    let incs = crate::fortran::preprocess::collect_include_names(cont_inc, SourceForm::Free, true);
    assert_eq!(incs, alloc::vec![alloc::string::String::from("hdr.inc")]);

    // 2. Fixed-form DO10, IF(...) GOTO10, IF(...) CALLFOO, and SUBMODULE variable name.
    let fixed_src = concat!(
        "      SUBROUTINE ADDONE(V)\n",
        "      INTEGER V\n",
        "      V = V + 1\n",
        "      END\n",
        "      PROGRAM F5\n",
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

    // 3. OPERATOR(/), OPERATOR(/=), OPERATOR(//), USE inside INTERFACE body, multi-rename,
    //    module COMMON + EQUIVALENCE, proc EQUIVALENCE init merge, DATA substrings,
    //    forward-ref derived type, BIND(C) inheritance, host proc ptr, specific intrinsic
    //    wrappers (CABS/DPROD/DSIGN/DMOD/DATAN2), BLOCK PARAMETER/SAVE/DataVals/allocatable,
    //    and KIND(host_var)/LEN(mod_str) in CONTAINS headers.
    let src = r#"
module m_iface_dep
  implicit none
  integer, parameter :: dep_k = 4
  character(len=5) :: mod_tag = 'hello'
end module m_iface_dep

module m_ops_and_eqv
  implicit none
  type :: outer_t
    type(inner_t) :: inner
    integer :: tail
  end type outer_t
  type :: inner_t
    integer(8) :: a
    integer(8) :: b
  end type inner_t

  type :: box
    integer :: v
  end type box

  interface operator(/)
    module procedure box_div
  end interface
  interface operator(/=)
    module procedure box_ne
  end interface
  interface operator(//)
    module procedure box_cat
  end interface

  interface
    subroutine ext_use_dep(x)
      use m_iface_dep
      integer(kind=dep_k), intent(inout) :: x
    end subroutine ext_use_dep
  end interface

  abstract interface
    function c_like_fn(x) bind(c) result(r)
      use iso_c_binding
      integer(c_int), value :: x
      integer(c_int) :: r
    end function c_like_fn
  end interface

  integer :: shared_x = 11
  integer :: alias_y
  common /r5_mod_blk/ shared_x
  equivalence (shared_x, alias_y)

  character(len=6) :: mstr
  data mstr(2:4) / 'ABC' /

  integer :: orig_val = 23
contains
  function box_div(a, b) result(r)
    type(box), intent(in) :: a, b
    type(box) :: r
    r%v = a%v / b%v
  end function box_div
  function box_ne(a, b) result(r)
    type(box), intent(in) :: a, b
    logical :: r
    r = (a%v /= b%v)
  end function box_ne
  function box_cat(a, b) result(r)
    type(box), intent(in) :: a, b
    type(box) :: r
    r%v = a%v * 100 + b%v
  end function box_cat
  function mirror_tag() result(s)
    use m_iface_dep
    character(len=len(mod_tag)) :: s
    s = mod_tag
  end function mirror_tag
end module m_ops_and_eqv

subroutine ext_use_dep(x)
  integer, intent(inout) :: x
  x = x + 3
end subroutine ext_use_dep

function c_impl(x) bind(c) result(r)
  use iso_c_binding
  integer(c_int), value :: x
  integer(c_int) :: r
  r = x + 100
end function c_impl

subroutine test_proc_eqv_once(call_no, out_c, out_s)
  implicit none
  integer, intent(in) :: call_no
  integer, intent(out) :: out_c, out_s
  integer :: ca, cb
  common /r5_proc_blk/ ca
  integer :: sa = 7, sb
  equivalence (ca, cb)
  equivalence (sa, sb)
  if (call_no == 1) then
    out_c = cb
    cb = 99
    out_s = sb
    sb = 55
  else
    out_c = ca
    out_s = sa
  end if
end subroutine test_proc_eqv_once

subroutine apply1_c(fn, z, res)
  complex, external :: dummy_unused
  real, external :: fn
  complex, intent(in) :: z
  real, intent(out) :: res
  res = fn(z)
end subroutine apply1_c

subroutine apply2_d(fn, a, b, res)
  double precision, external :: fn
  double precision, intent(in) :: a, b
  double precision, intent(out) :: res
  res = fn(a, b)
end subroutine apply2_d

subroutine apply2_r4(fn, a, b, res)
  double precision, external :: fn
  real, intent(in) :: a, b
  double precision, intent(out) :: res
  res = fn(a, b)
end subroutine apply2_r4

program r5_sema
  use m_ops_and_eqv, renamed_a => orig_val, renamed_b => orig_val
  implicit none
  type(outer_t) :: ot
  type(box) :: b1, b2, b3
  integer :: x, c1, c2, s1, s2, i, blk_sum, save_acc
  integer :: c_common_slot
  common /r5_proc_blk/ c_common_slot
  character(len=5) :: lstr
  character(len=4) :: larr(2)
  data lstr(2:4) / 'XYZ' /
  data larr(2)(2:3) / 'pq' /
  procedure(c_like_fn) :: c_impl
  procedure(c_like_fn), pointer :: hfp => null()
  real :: r_cabs
  double precision :: d_res
  intrinsic :: cabs, dsign, dmod, dprod, datan2
  integer(8) :: host_i8

  ! Forward-referenced derived type layout: inner_t has two i64s (16B) + tail (4B).
  ot%inner%a = 10000000000_8
  ot%inner%b = 20000000000_8
  ot%tail = 77
  if (ot%inner%a /= 10000000000_8 .or. ot%inner%b /= 20000000000_8 .or. ot%tail /= 77) stop 1

  ! OPERATOR(/), OPERATOR(/=), OPERATOR(//)
  b1 = box(20)
  b2 = box(4)
  b3 = b1 / b2
  if (b3%v /= 5) stop 2
  if (.not. (b1 /= b2)) stop 3
  b3 = b2 // b3
  if (b3%v /= 405) stop 4

  ! USE inside INTERFACE body
  x = 10
  call ext_use_dep(x)
  if (x /= 13) stop 5

  ! Multi-rename USE
  if (renamed_a /= 23 .or. renamed_b /= 23) stop 6
  renamed_a = 30
  if (renamed_b /= 30) stop 7

  ! Module COMMON + EQUIVALENCE
  if (alias_y /= 11) stop 8
  alias_y = 44
  if (shared_x /= 44) stop 9

  ! Module & local character substring DATA
  if (mstr /= ' ABC  ') stop 10
  if (lstr /= ' XYZ ') stop 11
  if (larr(2)(2:3) /= 'pq') stop 12

  ! Procedure EQUIVALENCE with COMMON and SAVE (no re-init clobber on 2nd call)
  c_common_slot = 19
  call test_proc_eqv_once(1, c1, s1)
  call test_proc_eqv_once(2, c2, s2)
  if (c1 /= 19 .or. s1 /= 7 .or. c2 /= 99 .or. s2 /= 55) stop 13

  ! PROCEDURE(c_like_fn) inherits BIND(C) from abstract interface
  if (c_impl(5) /= 105) stop 14

  ! Host-associated PROCEDURE, POINTER passed to internal proc
  hfp => c_impl
  if (call_host_fp() /= 108) stop 15

  ! Specific intrinsic wrappers: CABS, DSIGN, DMOD, DPROD, DATAN2
  call apply1_c(cabs, (3.0, 4.0), r_cabs)
  if (abs(r_cabs - 5.0) > 1.0e-5) stop 16
  call apply2_d(dsign, 3.5_8, -2.0_8, d_res)
  if (abs(d_res + 3.5_8) > 1.0e-12_8) stop 17
  call apply2_d(dmod, 7.5_8, 2.0_8, d_res)
  if (abs(d_res - 1.5_8) > 1.0e-12_8) stop 18
  call apply2_r4(dprod, 3.0, 4.5, d_res)
  if (abs(d_res - 13.5_8) > 1.0e-12_8) stop 19
  call apply2_d(datan2, 0.0_8, 1.0_8, d_res)
  if (abs(d_res) > 1.0e-12_8) stop 20

  ! KIND(host_var) and LEN(mod_str) in subprogram headers
  host_i8 = 0_8
  if (kind_of_host_copy(12_8) /= 8) stop 21
  if (mirror_tag() /= 'hello') stop 22

  ! BLOCK: F77 PARAMETER, SAVE across iterations, DataVals, and scoped allocatable cleanup on EXIT/CYCLE
  blk_sum = 0
  save_acc = 0
  outer: do i = 1, 5
    inner_blk: block
      integer :: p_f77
      parameter (p_f77 = 10)
      integer, save :: cnt = 0
      integer :: dv / 3 /
      integer, allocatable :: tmp(:)
      allocate(tmp(4))
      tmp = i + p_f77
      cnt = cnt + 1
      save_acc = cnt
      if (i == 2) cycle outer
      if (i == 4) exit outer
      blk_sum = blk_sum + tmp(1) + dv
    end block inner_blk
  end do outer
  ! Executed for i=1 (11+3=14), i=2 (cycle), i=3 (13+3=16), i=4 (exit) -> blk_sum=30, save_acc=4
  if (blk_sum /= 30 .or. save_acc /= 4) stop 23

  stop 95
contains
  function call_host_fp() result(r)
    integer :: r
    r = invoke_fp(hfp, 8)
  end function call_host_fp

  function invoke_fp(fp, v) result(r)
    procedure(c_like_fn), pointer, intent(in) :: fp
    integer, intent(in) :: v
    integer :: r
    r = fp(v)
  end function invoke_fp

  function kind_of_host_copy(v) result(k)
    integer(kind=kind(host_i8)), intent(in) :: v
    integer :: k
    k = kind(v)
  end function kind_of_host_copy
end program r5_sema
"#;
    assert_eq!(run_all(src), 95);
}

#[test]
fn adversarial_round5_irgen_and_io() {
    let src = r#"
module m_r5_ir
  implicit none
  type :: pt2
    integer :: x, y
  end type pt2
  type :: opt_fields
    integer :: head
    integer, allocatable :: a_int
    real, pointer :: p_real => null()
    character(len=:), allocatable :: a_str
    integer :: tail
  end type opt_fields
contains
  subroutine check_assumed_default(a, out_lb, out_first, out_last)
    integer, intent(inout) :: a(:)
    integer, intent(out) :: out_lb, out_first, out_last
    out_lb = lbound(a, 1)
    out_first = a(1)
    out_last = a(size(a))
    a(1) = a(1) + 100
  end subroutine check_assumed_default

  subroutine check_assumed_custom(a, lb, out_lb, out_first)
    integer, intent(in) :: lb
    integer, intent(in) :: a(lb:)
    integer, intent(out) :: out_lb, out_first
    out_lb = lbound(a, 1)
    out_first = a(lb)
  end subroutine check_assumed_custom

  subroutine check_alloc_preserves_lb(a, out_lb)
    integer, allocatable, intent(in) :: a(:)
    integer, intent(out) :: out_lb
    out_lb = lbound(a, 1)
  end subroutine check_alloc_preserves_lb

  subroutine mutate_value_dummies(cs, cstar, copt, l1, z, p, arr_e, arr_a, ok)
    character(len=5), value :: cs
    character(len=*), value :: cstar
    character(len=4), optional, value :: copt
    logical(1), value :: l1
    complex(8), value :: z
    type(pt2), value :: p
    integer, value :: arr_e(3)
    integer, value :: arr_a(:)
    integer, intent(out) :: ok
    ok = 0
    if (cs /= 'hi   ') return
    if (len(cstar) /= 3 .or. cstar /= 'abc') return
    if (present(copt)) then
      if (copt /= 'ok  ') return
      copt = 'XXXX'
    end if
    if (.not. l1) return
    if (abs(real(z) - 2.0_8) > 1.0e-12_8 .or. abs(aimag(z) - 3.0_8) > 1.0e-12_8) return
    if (p%x /= 7 .or. p%y /= 8) return
    if (arr_e(2) /= 20 .or. lbound(arr_a, 1) /= 1 .or. arr_a(1) /= 50) return
    ! Mutate all VALUE dummies locally; caller MUST NOT see these writes.
    cs = 'ZZZZZ'
    cstar = 'ZZZ'
    z = (99.0_8, 99.0_8)
    p%x = -1
    arr_e(2) = -2
    arr_a(1) = -3
    ok = 1
    if (present(copt)) ok = 2
  end subroutine mutate_value_dummies

  function dyn_tag(n) result(s)
    integer, intent(in) :: n
    character(len=n) :: s
    s = repeat('x', n)
  end function dyn_tag

  elemental function elem_dyn(n) result(s)
    integer, intent(in) :: n
    character(len=n) :: s
    s = repeat('k', n)
  end function elem_dyn
end module m_r5_ir

program r5_irgen
  use m_r5_ir
  implicit none
  integer, allocatable :: shifted(:)
  integer :: lb, f1, fl, ok, i, n, acc, r1, r2, r3
  character(len=2) :: s2
  character(len=3) :: s3
  character(len=4) :: s4
  character(len=64) :: buf
  character(len=3) :: eout(2)
  complex(8) :: z
  type(pt2) :: p
  type(opt_fields) :: of
  integer :: ae(3), fa(5)
  integer(1) :: i1
  integer(2) :: i2
  real(8) :: neg0, pos0
  character(len=4) :: pfx = 'ab  '

  ! 1. Assumed-shape lower-bound rebasing vs ALLOCATABLE preservation.
  allocate(shifted(-3:2))
  shifted = [10, 20, 30, 40, 50, 60]
  call check_assumed_default(shifted, lb, f1, fl)
  if (lb /= 1 .or. f1 /= 10 .or. fl /= 60 .or. shifted(-3) /= 110) stop 1
  call check_assumed_custom(shifted, 0, lb, f1)
  if (lb /= 0 .or. f1 /= 110) stop 2
  call check_alloc_preserves_lb(shifted, lb)
  if (lb /= -3) stop 3

  ! 2. Non-direct VALUE dummies (CHARACTER, OPTIONAL CHARACTER, LOGICAL(1), COMPLEX, Derived, arrays).
  s2 = 'hi'
  s3 = 'abc'
  s4 = 'ok  '
  z = (2.0_8, 3.0_8)
  p = pt2(7, 8)
  ae = [10, 20, 30]
  call mutate_value_dummies(s2, s3, s4, .true., z, p, ae, shifted(1:2), ok)
  if (ok /= 2) stop 4
  if (s2 /= 'hi' .or. s3 /= 'abc' .or. s4 /= 'ok  ') stop 5
  if (abs(real(z) - 2.0_8) > 1.0e-12_8 .or. p%x /= 7 .or. ae(2) /= 20 .or. shifted(1) /= 50) stop 6
  call mutate_value_dummies(s2, s3, l1=.true., z=z, p=p, arr_e=ae, arr_a=shifted(1:2), ok=ok)
  if (ok /= 1) stop 7
  deallocate(shifted)

  ! 3. FORALL single header evaluation when body mutates header variable.
  n = 4
  fa = [1, 2, 3, 4, 5]
  forall (i = 1:n)
    fa(i) = fa(i) * 2
    fa(i) = fa(i) + 1
  end forall
  if (any(fa /= [3, 5, 7, 9, 5])) stop 8

  ! 4. Inline IEEE-754 SIGN(real, real) including signed zero.
  neg0 = -0.0_8
  pos0 = 0.0_8
  if (sign(3.5_8, neg0) /= -3.5_8) stop 9
  if (sign(-3.5_8, pos0) /= 3.5_8) stop 10
  if (abs(sign(-2.25_4, 1.0_4) - 2.25_4) > 1.0e-6_4) stop 11

  ! 5. Dynamic char return + elemental dynamic char + SELECT CASE / DO WHILE / implied-DO Alloca cleanup.
  acc = 0
  do i = 1, 20000
    if (len(dyn_tag(4)) == 4) acc = acc + 1
  end do
  if (acc /= 20000) stop 12
  eout = elem_dyn([3, 3])
  if (eout(1) /= 'kkk' .or. eout(2) /= 'kkk') stop 13
  do i = 1, 2000
    select case (trim(pfx) // 'c')
      case ('abc')
        acc = acc + 1
      case default
        stop 14
    end select
  end do
  if (acc /= 22000) stop 15
  i = 0
  do while (i < 2000 .and. (trim(pfx) // 'z' == 'abz'))
    i = i + 1
  end do
  if (i /= 2000) stop 16

  ! 6. Derived-type WRITE with unallocated scalar allocatable/pointer fields (null-guarded).
  of%head = 11
  of%tail = 22
  write(buf, '(I0, ",", I0)') of
  if (trim(buf) /= '11,22') stop 17
  allocate(of%a_int)
  of%a_int = 77
  write(buf, '(I0, ",", I0, ",", I0)') of
  if (trim(buf) /= '11,77,22') stop 18
  deallocate(of%a_int)

  ! 7. Formatted READ trailing `/` skips records.
  open(unit=27, status='scratch')
  write(27, '(A)') '  10'
  write(27, '(A)') '  20'
  write(27, '(A)') '  30'
  write(27, '(A)') '  40'
  write(27, '(A)') '  50'
  write(27, '(A)') '  60'
  rewind(27)
  read(27, '(I4, /)') r1
  read(27, '(I4)') r2
  read(27, '(/)')
  read(27, '(I4)') r3
  close(27)
  if (r1 /= 10 .or. r2 /= 30 .or. r3 /= 60) stop 19

  ! 8. Complex -> Integer(1|2) truncation.
  i1 = int((300.0, 1.0), kind=1)
  i2 = int((70000.0, 1.0), kind=2)
  if (i1 /= 44_1 .or. i2 /= 4464_2) stop 20

  stop 96
end program r5_irgen
"#;
    assert_eq!(run_all(src), 96);
}

#[test]
fn adversarial_round6_frontend_and_sema() {
    // 1. Fixed-form preprocessor: indented `!` comment with unmatched quote, cols-73+ blank line,
    // and DEC tab continuation must not break `#define` expansion on subsequent lines.
    let fixed_src = concat!(
        "#define TAG 17\n",
        "      program r6_fix\n",
        "      integer :: x, s\n",
        "      s = 0\n",
        "      ! 'unclosed quote in indented comment\n",
        "                                                                        'col73\n",
        "      x = 1\n",
        "\t1 + TAG\n",
        "      do 10 concurrent (i = 1:4)\n",
        "        s = s + i\n",
        "   10 continue\n",
        "      if (x /= 18 .or. s /= 10) stop 1\n",
        "      stop 61\n",
        "      end program r6_fix\n",
    );
    let mut fixed_opts = CompileOptions::default().with_form(SourceForm::Fixed { line_length: 72 });
    fixed_opts.enable_cpp = true;
    assert_eq!(run_all_opts(fixed_src, &fixed_opts), 61);

    // 2. Overflowed constant array dimensions and invalid MATMUL/TRANSPOSE/RESHAPE ranks
    // must be rejected in semantic analysis without OOM or panic.
    for bad in [
        "program p\ninteger :: big(10000000, 10000000, 10000000)\nstop 0\nend\n",
        "program p\ninteger :: a(3), b(3), c(3)\nc = matmul(a, b)\nend\n",
        "program p\ninteger :: a(3), b(3, 3)\nb = transpose(a)\nend\n",
        "program p\ninteger :: a(2), sh(16)\nsh = 1\na(1) = size(reshape(a, sh))\nend\n",
    ] {
        let file = parse(bad, SourceForm::Free).unwrap();
        let res = analyze_units(
            &[SourceUnit {
                file_name: String::from("bad.f90"),
                external_only: false,
                file,
            }],
            SemaOptions::default(),
        );
        assert!(res.is_err(), "expected sema error for:\n{bad}");
    }

    // 3. `.mod` serialization preserves defined ops, `d` double exponents, and kind suffixes
    // in PDIM/PCLEN, and omits local non-parameter dims/char-lens from ModuleProcSig.
    let mod_src = r#"
module m_r6_mod
  implicit none
  interface operator(.bump.)
    module procedure bump_i
  end interface
contains
  pure integer function bump_i(x, y)
    integer, intent(in) :: x, y
    bump_i = x + y
  end function bump_i

  subroutine sub_meta(n, a, s)
    integer, intent(in) :: n
    real(8), intent(in) :: a(n .bump. int(1.0d0) + int(1.0_8) + merge(1, 0, .true._1))
    character(len=n .bump. 2), intent(in) :: s
    real(8) :: local_only(10)
    character(len=7) :: local_str
    local_only = a(1)
    local_str = s
  end subroutine sub_meta
end module m_r6_mod
"#;
    let file = parse(mod_src, SourceForm::Free).unwrap();
    let (_, mods) = analyze_units(
        &[SourceUnit {
            file_name: String::from("m_r6_mod.f90"),
            external_only: false,
            file,
        }],
        SemaOptions::default(),
    )
    .unwrap();
    assert_eq!(mods.len(), 1);
    let sig = &mods[0].procs["sub_meta"];
    assert!(sig.param_dim_specs.contains_key("a"));
    assert!(!sig.param_dim_specs.contains_key("local_only"));
    assert!(sig.param_char_lens.contains_key("s"));
    assert!(!sig.param_char_lens.contains_key("local_str"));
    let encoded = serialize_mod(&mods[0]);
    let decoded = deserialize_mod(&encoded).expect("round-trip .mod with defined op & kinds");
    let dsig = &decoded.procs["sub_meta"];
    assert!(dsig.param_dim_specs.contains_key("a"));
    assert!(dsig.param_char_lens.contains_key("s"));

    // 4. End-to-end sema fixes: CMPLX(scalar, array), MOD/DFLOAT wrappers, proc-ptr -> implicit
    // proc, proc-ptr function return, host EXTERNAL/INTRINSIC in CONTAINS, pointer-fn first stmt,
    // BLOCK DATA/assigned_vars isolation, USE proc shadowing module var.
    let src = r#"
module m_r6_var
  implicit none
  integer :: shared_sym = 123
end module m_r6_var

module m_r6_proc
  implicit none
  integer, target :: slots(4) = [10, 20, 30, 40]
  abstract interface
    integer function iop_iface(x)
      integer, intent(in) :: x
    end function iop_iface
  end interface
contains
  integer function shared_sym(x)
    integer, intent(in) :: x
    shared_sym = x + 5
  end function shared_sym

  integer function triple(x)
    integer, intent(in) :: x
    triple = x * 3
  end function triple

  integer function plus7(x)
    integer, intent(in) :: x
    plus7 = x + 7
  end function plus7

  function get_op(k) result(p)
    integer, intent(in) :: k
    procedure(iop_iface), pointer :: p
    if (k == 1) then
      p => triple
    else
      p => plus7
    end if
  end function get_op

  function pick_slot(i) result(p)
    integer, intent(in) :: i
    integer, pointer :: p
    p => slots(i)
  end function pick_slot

  subroutine set_first_stmt(i, v)
    integer, intent(in) :: i, v
    pick_slot(i) = v
  end subroutine set_first_stmt

  integer function apply_imod(f, a, b)
    interface
      integer function f(x, y)
        integer, intent(in) :: x, y
      end function f
    end interface
    integer, intent(in) :: a, b
    apply_imod = f(a, b)
  end function apply_imod

  real(8) function apply_dfloat(f, a)
    interface
      real(8) function f(x)
        integer, intent(in) :: x
      end function f
    end interface
    integer, intent(in) :: a
    apply_dfloat = f(a)
  end function apply_dfloat
end module m_r6_proc

integer function ext_double(x)
  integer, intent(in) :: x
  ext_double = x * 2
end function ext_double

subroutine invoke_imp(f, x, out_v)
  integer, external :: f
  integer, intent(in) :: x
  integer, intent(out) :: out_v
  out_v = f(x)
end subroutine invoke_imp

program r6_sema
  use m_r6_var
  use m_r6_proc, only: shared_sym, slots, iop_iface, get_op, set_first_stmt, apply_imod, apply_dfloat
  implicit none
  complex(8), parameter :: cz(2) = cmplx(2.0_8, [1.0_8, 3.0_8], kind=8)
  integer, external :: ext_double
  intrinsic :: mod, dfloat
  procedure(iop_iface), pointer :: fp
  integer :: r1, r2, r3, outer_v
  real(8) :: d1

  ! CMPLX(scalar, array) constant evaluation.
  if (abs(real(cz(1)) - 2.0_8) > 1.0e-12_8 .or. abs(aimag(cz(2)) - 3.0_8) > 1.0e-12_8) stop 1

  ! MOD & DFLOAT intrinsic wrapper signatures.
  if (apply_imod(mod, 17, 5) /= 2) stop 2
  d1 = apply_dfloat(dfloat, 9)
  if (abs(d1 - 9.0_8) > 1.0e-12_8) stop 3

  ! Function returning procedure pointer + passing proc-ptr to implicit-interface subroutine.
  fp => get_op(1)
  if (fp(6) /= 18) stop 4
  call invoke_imp(fp, 7, r1)
  if (r1 /= 21) stop 5
  fp => get_op(2)
  call invoke_imp(fp, 7, r2)
  if (r2 /= 14) stop 6

  ! Pointer-function assignment as first executable statement (not F77 stmt func).
  call set_first_stmt(2, 99)
  if (slots(2) /= 99) stop 7

  ! USE proc shadowing earlier module variable.
  if (shared_sym(10) /= 15) stop 8

  ! BLOCK local variable with same name as outer EXTERNAL must not poison outer EXTERNAL,
  ! and BLOCK DATA must not leak to outer variable.
  outer_v = 77
  block
    integer :: ext_double
    integer :: outer_v
    data outer_v / 55 /
    ext_double = 5
    if (ext_double /= 5 .or. outer_v /= 55) stop 9
  end block
  if (outer_v /= 77) stop 10
  if (ext_double(8) /= 16) stop 11

  ! Host EXTERNAL and INTRINSIC inherited by internal CONTAINS procedure.
  r3 = call_from_internal(9)
  if (r3 /= 21) stop 12

  stop 62
contains
  integer function call_from_internal(k)
    integer, intent(in) :: k
    call_from_internal = ext_double(k) + apply_imod(mod, k, 6)
  end function call_from_internal
end program r6_sema
"#;
    assert_eq!(run_all(src), 62);
}

#[test]
fn adversarial_round6_irgen_and_io() {
    let src = concat!(
        r#"
module m_r6_ir
  implicit none
  type :: box_alloc
    integer, allocatable :: val
  end type box_alloc
contains
  subroutine check_dyn_char_dummy(s, sv, n, out_len, out_val)
    integer, intent(inout) :: n
    character(len=n), intent(inout) :: s
    character(len=n), value :: sv
    integer, intent(out) :: out_len
    character(len=6), intent(out) :: out_val
    ! Mutating n inside callee must not change LEN(s) or LEN(sv) evaluated on entry.
    n = 99
    out_len = len(s) * 100 + len(sv)
    s = 'xy'
    out_val = sv
  end subroutine check_dyn_char_dummy

  subroutine check_local_scalar_arr_init(k, out_sum)
    integer, intent(in) :: k
    integer, intent(out) :: out_sum
    integer :: a(4) = k + 3
    out_sum = sum(a)
  end subroutine check_local_scalar_arr_init

  elemental integer function add_opt(a, b)
    integer, intent(in) :: a
    integer, intent(in), optional :: b
    if (present(b)) then
      add_opt = a + b
    else
      add_opt = a * 10
    end if
  end function add_opt

  elemental integer function add_opt_first(a, b)
    integer, intent(in), optional :: a
    integer, intent(in) :: b
    if (present(a)) then
      add_opt_first = a + b
    else
      add_opt_first = b * 100
    end if
  end function add_opt_first

  subroutine wrap_elem_opt_scalar(x, y, out)
    integer, intent(in) :: x(:)
    integer, intent(in), optional :: y
    integer, intent(out) :: out(:)
    out = add_opt(x, y)
  end subroutine wrap_elem_opt_scalar

  subroutine wrap_elem_opt_array(x, y, out1, out2)
    integer, intent(in) :: x(:)
    integer, intent(in), optional :: y(:)
    integer, intent(out) :: out1(:), out2(:)
    out1 = add_opt(x, y)
    out2 = add_opt_first(y, x)
  end subroutine wrap_elem_opt_array

  subroutine forall_dyn_char(n, arr)
    integer, intent(in) :: n
    character(len=n), intent(inout) :: arr(3)
    integer :: i
    forall (i = 1:3)
      arr(i) = arr(4 - i)
    end forall
  end subroutine forall_dyn_char
end module m_r6_ir

program r6_irgen
  use m_r6_ir
  implicit none
  integer :: n, out_len, s_sum, i, acc, val_read
  character(len=6) :: s6, sv6, out_val
  character(len=3) :: carr(3)
  integer :: m1(3), m2(3), a_in(3), b_in(3), mat(3, 2)
  logical :: mask(4), umask(2, 2)
  integer :: fa(4), fb(4)
  real(8) :: ufield(2, 2), ures(2, 2), ures2(2, 2)
  type(box_alloc) :: boxes(3)
  character(len=256) :: wide_buf
  character(len=4) :: short_a, short_b
  character(len=4) :: pfx = 'ab  '
  character(len=32) :: u8_buf

  ! 1. CHARACTER(LEN=n) dummy length (non-VALUE and VALUE) evaluated once on entry.
  n = 4
  s6 = 'abcdef'
  sv6 = '123456'
  call check_dyn_char_dummy(s6, sv6, n, out_len, out_val)
  if (n /= 99 .or. out_len /= 404) stop 1
  if (s6 /= 'xy  ef' .or. out_val /= '1234  ') stop 2

  ! 2. Non-constant scalar initializer broadcast for local array.
  call check_local_scalar_arr_init(5, s_sum)
  if (s_sum /= 32) stop 3

  ! 3. ArithmeticIf and ComputedGoto Alloca reclamation in tight loop.
  acc = 0
  do i = 1, 5000
    if (len_trim(trim(pfx) // 'x') - 3) 10, 20, 30
 10 stop 4
 20 acc = acc + 1
    go to (40, 50), len_trim(trim(pfx) // 'y') - 2
 30 stop 5
 40 acc = acc + 1
    cycle
 50 stop 6
  end do
  if (acc /= 10000) stop 7

  ! 4. Label jumps (GOTO, ComputedGoto, ArithmeticIf, READ END=) exiting BLOCK unwind resources.
  open(unit=31, status='scratch')
  write(31, '(I4)') 42
  acc = 0
  do i = 1, 200
    rewind(31)
    block
      integer, allocatable :: tmp(:)
      integer :: auto_arr(16)
      allocate(tmp(16))
      tmp = i
      auto_arr = i
      if (mod(i, 4) == 0) goto 100
      if (mod(i, 4) == 1) goto (100, 100), 1
      if (mod(i, 4) == 2) then
        if (0) 100, 100, 100
      end if
      read(31, '(I4)', end=100) val_read
      read(31, '(I4)', end=100) val_read
      stop 8
    end block
100 acc = acc + 1
  end do
  close(31)
  if (acc /= 200) stop 9

  ! 5. FORALL: single mask evaluation across multi-stmt body, dynamic char, allocatable LHS, array LHS.
  mask = [.true., .false., .true., .false.]
  fa = [1, 2, 3, 4]
  fb = [10, 20, 30, 40]
  forall (i = 1:4, mask(i))
    mask(i) = .false.
    fa(i) = fa(i) + 100
    fb(i) = fb(i) + fa(i)
  end forall
  if (any(fa /= [101, 2, 103, 4]) .or. any(fb /= [111, 20, 133, 40])) stop 10

  carr = ['aaa', 'bbb', 'ccc']
  call forall_dyn_char(3, carr)
  if (carr(1) /= 'ccc' .or. carr(2) /= 'bbb' .or. carr(3) /= 'aaa') stop 11

  forall (i = 1:3)
    boxes(i)%val = i * 10
  end forall
  if (boxes(1)%val /= 10 .or. boxes(2)%val /= 20 .or. boxes(3)%val /= 30) stop 12
  do i = 1, 3
    deallocate(boxes(i)%val)
  end do

  mat(1, :) = [1, 2]
  mat(2, :) = [3, 4]
  mat(3, :) = [5, 6]
  forall (i = 1:3)
    mat(i, :) = mat(4 - i, :)
  end forall
  if (any(mat(1, :) /= [5, 6]) .or. any(mat(2, :) /= [3, 4]) .or. any(mat(3, :) /= [1, 2])) stop 13

  ! 6. OPTIONAL scalar and array dummies forwarded to ELEMENTAL procedure (present & absent).
  a_in = [1, 2, 3]
  b_in = [4, 5, 6]
  call wrap_elem_opt_scalar(a_in, 7, m1)
  if (any(m1 /= [8, 9, 10])) stop 14
  call wrap_elem_opt_scalar(a_in, out=m1)
  if (any(m1 /= [10, 20, 30])) stop 15
  call wrap_elem_opt_array(a_in, b_in, m1, m2)
  if (any(m1 /= [5, 7, 9]) .or. any(m2 /= [5, 7, 9])) stop 16
  call wrap_elem_opt_array(a_in, out1=m1, out2=m2)
  if (any(m1 /= [10, 20, 30]) .or. any(m2 /= [100, 200, 300])) stop 17

  ! 7. UNPACK with array and scalar FIELD.
  umask = reshape([.true., .false., .false., .true.], [2, 2])
  ufield = reshape([11.0_8, 22.0_8, 33.0_8, 44.0_8], [2, 2])
  ures = unpack([1.5_8, 2.5_8], umask, ufield)
  if (abs(ures(1, 1) - 1.5_8) > 1.0e-12_8 .or. abs(ures(2, 1) - 22.0_8) > 1.0e-12_8) stop 18
  if (abs(ures(1, 2) - 33.0_8) > 1.0e-12_8 .or. abs(ures(2, 2) - 2.5_8) > 1.0e-12_8) stop 19
  ures2 = unpack([1.5_8, 2.5_8], umask, 7.0_8)
  if (abs(ures2(2, 1) - 7.0_8) > 1.0e-12_8 .or. abs(ures2(1, 2) - 7.0_8) > 1.0e-12_8) stop 20

  ! 8. Wide formatted WRITE (> 128 bytes) does not truncate.
  write(wide_buf, '(I200)') 42
  if (len_trim(wide_buf) /= 200 .or. wide_buf(199:200) /= '42') stop 21

  ! 9. Aw formatted READ when w > LEN(var) on short records (ISO F90 9.4.4.4.2 & 10.5.2).
  open(unit=32, status='scratch')
  write(32, '(A)') 'abc'
  write(32, '(A)') 'abcde'
  rewind(32)
  read(32, '(A6)') short_a
  read(32, '(A6)') short_b
  close(32)
  if (short_a /= 'c   ' .or. short_b /= 'cde ') stop 22

  ! 10. UTF-8 literal in FORMAT preserves multibyte UTF-8 sequence.
  write(u8_buf, "('caf"#,
        "\u{00e9}",
        r#"=', I0)") 7
  if (len_trim(u8_buf) /= 7 .or. u8_buf(1:3) /= 'caf' .or. u8_buf(6:7) /= '=7') stop 23
  if (iachar(u8_buf(4:4)) /= 195 .or. iachar(u8_buf(5:5)) /= 169) stop 24

  stop 63
end program r6_irgen
"#
    );
    assert_eq!(run_all(src), 63);
}
