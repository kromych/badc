//! Unit and execution tests for the Fortran 90/77 frontend.

mod rounds_01_06;
mod rounds_07_12;
mod rounds_13_20;
mod rounds_21_26;
mod rounds_27_32;
mod rounds_33_40;
mod rounds_41_50;

use super::*;
use crate::fortran::lexer::lex;
use crate::fortran::token::TokenKind;
use alloc::collections::BTreeMap;
use alloc::string::String;
use alloc::vec::Vec;

#[cfg(all(feature = "std", feature = "optimizer"))]
fn run_all_opts(src: &str, opts: &CompileOptions) -> i64 {
    let prog = compile_source_with_options(src, opts).unwrap_or_else(|errs| {
        let map = LineMap::new(src);
        let msg: Vec<String> = errs
            .iter()
            .map(|e| e.render_rich("<test>", src, &map))
            .collect();
        panic!("Fortran compile failed:\n{}", msg.join("\n"));
    });
    let vm_res = crate::Vm::new(prog.clone())
        .run()
        .unwrap_or_else(|e| panic!("VM execution failed: {e}"));
    let mut ignore_diag = |_: &crate::diag::Diagnostic| {};
    let jit_o0 = crate::jit_run_with_options(
        &prog,
        &[String::from("test")],
        crate::NativeOptions::new().with_verify_ssa(),
        &mut ignore_diag,
    )
    .unwrap_or_else(|e| panic!("JIT -O0 failed: {e}"));
    let jit_opt = crate::jit_run_with_options(
        &prog,
        &[String::from("test")],
        crate::NativeOptions::new()
            .with_optimize()
            .with_verify_ssa(),
        &mut ignore_diag,
    )
    .unwrap_or_else(|e| panic!("JIT -O failed: {e}"));
    assert_eq!(vm_res as i32, jit_o0, "VM ({vm_res}) != JIT -O0 ({jit_o0})");
    assert_eq!(jit_o0, jit_opt, "JIT -O0 ({jit_o0}) != JIT -O ({jit_opt})");
    vm_res
}

#[cfg(all(feature = "std", not(feature = "optimizer")))]
fn run_all_opts(src: &str, opts: &CompileOptions) -> i64 {
    let prog = compile_source_with_options(src, opts).expect("compile ok");
    crate::Vm::new(prog).run().expect("vm ok")
}

#[cfg(feature = "std")]
fn run_all(src: &str) -> i64 {
    run_all_opts(src, &CompileOptions::default())
}

#[cfg(feature = "std")]
fn run_fixed(src: &str) -> i64 {
    let opts = CompileOptions::default().with_form(SourceForm::Fixed { line_length: 72 });
    run_all_opts(src, &opts)
}

#[test]
fn lex_free_and_fixed_forms() {
    let free = r#"
        ! comment
        x = 1.0_8 + &
            2.5d-1
        h = 5HHELLO
        b = Z'FF'
        l = 1.EQ.2 .AND. 1.0.LT.2.0
    "#;
    let stmts = lex(free, SourceForm::Free).expect("free lex ok");
    assert_eq!(stmts.len(), 4);
    assert!(
        stmts[1]
            .tokens
            .iter()
            .any(|t| matches!(&t.kind, TokenKind::StringLit { value, .. } if value == "HELLO"))
    );
    assert!(
        stmts[2]
            .tokens
            .iter()
            .any(|t| matches!(&t.kind, TokenKind::BozLit { radix: 16, digits } if digits.eq_ignore_ascii_case("FF")))
    );

    let fixed = concat!(
        "C     Fixed-form comment\n",
        "   10 X = 1.0 +\n",
        "     &    2.0\n",
        "      END\n"
    );
    let fstmts = lex(fixed, SourceForm::Fixed { line_length: 72 }).expect("fixed lex ok");
    assert_eq!(fstmts.len(), 2);
    assert_eq!(fstmts[0].label, Some(10));
}

#[test]
fn preprocess_cpp_and_fortran_include() {
    let mut includes = BTreeMap::new();
    includes.insert(
        String::from("consts.inc"),
        String::from("integer, parameter :: K = 21\n"),
    );
    let mut defines = BTreeMap::new();
    defines.insert(String::from("DOUBLE_IT"), String::from("1"));
    let src = r#"
        program p
          include 'consts.inc'
#ifdef DOUBLE_IT
          integer :: ans = K * 2
#else
          integer :: ans = K
#endif
          stop ans
        end program p
    "#;
    let opts = PreprocessOptions {
        enable_cpp: true,
        defines,
        include_files: includes,
        form: SourceForm::Free,
    };
    let out = preprocess(src, &opts).expect("pp ok");
    assert!(out.contains("K = 21"));
    assert!(out.contains("K * 2"));
    assert!(!out.contains("ans = K\n"));
}

#[test]
fn modfile_roundtrip() {
    let src = r#"
        module math_mod
          implicit none
          integer, parameter :: ANSWER = 42
          real(8) :: scale_val = 2.5d0
          type :: vec2
            real(8) :: x, y
          end type vec2
        contains
          function add2(a, b) result(r)
            integer, intent(in) :: a, b
            integer :: r
            r = a + b
          end function add2
        end module math_mod
    "#;
    let file = parse(src, SourceForm::Free).expect("parse ok");
    let unit = SourceUnit {
        file_name: String::from("math_mod.f90"),
        external_only: false,
        file,
    };
    let (_, mods) = analyze_units(&[unit], SemaOptions::default()).expect("sema ok");
    assert_eq!(mods.len(), 1);
    let encoded = serialize_mod(&mods[0]);
    assert!(encoded.starts_with("!BADC_F90_MOD v1"));
    let decoded = deserialize_mod(&encoded).expect("decode ok");
    assert_eq!(decoded.name, "math_mod");
    assert!(decoded.constants.contains_key("answer"));
    assert!(decoded.vars.contains_key("scale_val"));
    assert!(decoded.procs.contains_key("add2"));
    assert!(decoded.derived_types.contains_key("vec2"));
}

#[test]
#[cfg(feature = "std")]
fn arithmetic_loops_and_select_case() {
    let src = r#"
        program test_ctrl
          implicit none
          integer :: i, s, acc
          s = 0
          do i = 1, 10
             if (i == 4) cycle
             if (i == 9) exit
             s = s + i
          end do
          ! 1+2+3+5+6+7+8 = 32
          acc = 0
          do i = 10, 1, -3
             acc = acc + i
          end do
          ! 10 + 7 + 4 + 1 = 22
          select case (s)
          case (1:30)
             acc = acc + 100
          case (32)
             acc = acc + 10
          case default
             acc = acc + 200
          end select
          ! 32 + 22 + 10 = 64
          stop s + acc
        end program test_ctrl
    "#;
    assert_eq!(run_all(src), 64);
}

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
        "   50 STOP 42\n",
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
fn arrays_sections_where_forall_and_allocatable() {
    let src = r#"
        program arr_test
          implicit none
          integer :: a(6), b(6), m(2, 3), i, j, res
          integer, allocatable :: dyn(:)
          a = (/ (i * 2, i = 1, 6) /)
          ! a = [2, 4, 6, 8, 10, 12]
          ! Aliasing-safe slice copy:
          a(2:5) = a(1:4)
          ! a = [2, 2, 4, 6, 8, 12]
          b = a(6:1:-1)
          ! b = [12, 8, 6, 4, 2, 2]
          where (b > 5)
             b = b + 1
          elsewhere
             b = 0
          end where
          ! b = [13, 9, 7, 0, 0, 0] -> sum = 29

          forall (i = 1:2, j = 1:3)
             m(i, j) = i + j
          end forall
          ! m sum = (2+3+4) + (3+4+5) = 21

          allocate(dyn(4))
          if (.not. allocated(dyn)) stop 99
          dyn = (/ 1, 2, 3, 4 /)
          res = sum(b) + sum(m) + sum(dyn)
          deallocate(dyn)
          if (allocated(dyn)) stop 98
          ! 29 + 21 + 10 = 60
          stop res
        end program arr_test
    "#;
    assert_eq!(run_all(src), 60);
}

#[test]
#[cfg(feature = "std")]
fn array_transformational_intrinsics() {
    let src = r#"
        program intr_arr
          implicit none
          integer :: a(2, 3), b(3, 2), c(2, 2), t(3, 2), v(6), r(2, 3)
          integer :: p(3), s, ml(1)
          a = reshape((/ 1, 2, 3, 4, 5, 6 /), (/ 2, 3 /))
          b = reshape((/ 7, 8, 9, 10, 11, 12 /), (/ 3, 2 /))
          c = matmul(a, b)
          ! a = [[1,3,5],[2,4,6]], b = [[7,10],[8,11],[9,12]]
          ! c(1,1) = 1*7+3*8+5*9 = 76, c(2,1) = 2*7+4*8+6*9 = 100
          ! c(1,2) = 1*10+3*11+5*12 = 103, c(2,2) = 2*10+4*11+6*12 = 136
          t = transpose(a)
          if (t(3, 2) /= 6) stop 91
          if (c(1, 1) /= 76 .or. c(2, 2) /= 136) stop 92

          v = (/ 10, 50, 20, 40, 30, 5 /)
          ml = maxloc(v)
          if (ml(1) /= 2) stop 93
          if (minval(v) /= 5 .or. maxval(v) /= 50) stop 94
          if (count(v > 25) /= 3) stop 95
          if (.not. any(v == 40) .or. all(v > 10)) stop 96

          p = pack(v, v > 25)
          ! p = [50, 40, 30] -> sum = 120
          r = a
          s = sum(p) - 100 + dot_product((/ 1, 2, 3 /), (/ 4, 5, 6 /))
          ! 20 + 32 = 52
          stop s
        end program intr_arr
    "#;
    assert_eq!(run_all(src), 52);
}

#[test]
#[cfg(feature = "std")]
fn complex_arithmetic_and_math() {
    let src = r#"
        program cmplx_test
          implicit none
          complex(8) :: z1, z2, z3, z4
          real(8) :: m, err
          z1 = (3.0d0, 4.0d0)
          z2 = (1.0d0, -2.0d0)
          z3 = z1 * z2
          ! (3*1 - 4*(-2), 3*(-2) + 4*1) = (11, -2)
          z4 = z3 / z2
          ! back to (3, 4)
          m = abs(z1)
          err = abs(real(z4) - 3.0d0) + abs(aimag(z4) - 4.0d0) + abs(m - 5.0d0)
          if (err > 1.0d-12) stop 91
          if (abs(real(conjg(z1)) - 3.0d0) > 1.0d-12) stop 92
          if (abs(aimag(conjg(z1)) + 4.0d0) > 1.0d-12) stop 93
          ! Complex dot product conjugates first argument: conjg((1,i)) * (1,i) = 2
          z3 = dot_product((/ (1.0d0, 1.0d0) /), (/ (1.0d0, 1.0d0) /))
          if (abs(real(z3) - 2.0d0) > 1.0d-12 .or. abs(aimag(z3)) > 1.0d-12) stop 94
          stop 42
        end program cmplx_test
    "#;
    assert_eq!(run_all(src), 42);
}

#[test]
#[cfg(feature = "std")]
fn modules_generics_operators_and_derived_types() {
    let src = r#"
        module vec_mod
          implicit none
          type :: vec2
            integer :: x
            integer :: y
          end type vec2

          interface operator(+)
            module procedure vec_add
          end interface

          interface norm1
            module procedure norm1_int, norm1_vec
          end interface
        contains
          function vec_add(a, b) result(c)
            type(vec2), intent(in) :: a, b
            type(vec2) :: c
            c%x = a%x + b%x
            c%y = a%y + b%y
          end function vec_add

          integer function norm1_int(a)
            integer, intent(in) :: a
            norm1_int = abs(a)
          end function norm1_int

          integer function norm1_vec(v)
            type(vec2), intent(in) :: v
            norm1_vec = abs(v%x) + abs(v%y)
          end function norm1_vec
        end module vec_mod

        program use_vec
          use vec_mod, only: vec2, operator(+), norm1
          implicit none
          type(vec2) :: u, v, w
          u = vec2(10, 15)
          v = vec2(7, 10)
          w = u + v
          ! norm1(w) = 17 + 25 = 42, norm1(-5) = 5 -> 47
          stop norm1(w) + norm1(-5)
        end program use_vec
    "#;
    assert_eq!(run_all(src), 47);
}

#[test]
#[cfg(feature = "std")]
fn recursion_contains_optional_and_alt_return() {
    let src = r#"
        module rec_mod
          implicit none
        contains
          recursive integer function fact(n) result(res)
            integer, intent(in) :: n
            if (n <= 1) then
               res = 1
            else
               res = n * fact(n - 1)
            end if
          end function fact

          integer function add_opt(a, b, scale)
            integer, intent(in) :: a
            integer, intent(in), optional :: b, scale
            integer :: bv, sv
            bv = 0
            sv = 1
            if (present(b)) bv = b
            if (present(scale)) sv = scale
            add_opt = (a + bv) * sv
          end function add_opt

          subroutine check_sign(x, *, *)
            integer, intent(in) :: x
            if (x < 0) return 1
            if (x > 0) return 2
          end subroutine check_sign
        end module rec_mod

        program proc_features
          use rec_mod
          implicit none
          integer :: host_k, out_v, alt_v
          host_k = 10
          call bump_host(5)
          out_v = fact(4) + add_opt(3, scale=4) + host_k
          ! 24 + 12 + 15 = 51
          alt_v = 0
          call check_sign(-7, *10, *20)
          alt_v = 99
          goto 30
       10 alt_v = 11
          goto 30
       20 alt_v = 22
       30 stop out_v + alt_v
        contains
          subroutine bump_host(delta)
            integer, intent(in) :: delta
            host_k = host_k + delta
          end subroutine bump_host
        end program proc_features
    "#;
    assert_eq!(run_all(src), 62);
}

#[test]
#[cfg(feature = "std")]
fn dummy_procedure_and_specific_intrinsic_arg() {
    let src = r#"
        double precision function eval_at(f, x)
          implicit none
          double precision, external :: f
          double precision, intent(in) :: x
          eval_at = f(x)
        end function eval_at

        double precision function sq_fn(x)
          implicit none
          double precision, intent(in) :: x
          sq_fn = x * x
        end function sq_fn

        program proc_arg_test
          implicit none
          double precision, external :: eval_at, sq_fn
          intrinsic dsin
          double precision :: r1, r2
          r1 = eval_at(sq_fn, 6.0d0)
          r2 = eval_at(dsin, 0.0d0)
          if (abs(r1 - 36.0d0) > 1.0d-12 .or. abs(r2) > 1.0d-12) stop 99
          stop 36
        end program proc_arg_test
    "#;
    assert_eq!(run_all(src), 36);
}

#[test]
#[cfg(feature = "std")]
fn character_ops_and_internal_file_io() {
    let src = r#"
        program char_io
          implicit none
          character(len=32) :: buf
          character(len=12) :: s
          integer :: a, b
          s = '  hello  '
          if (len(s) /= 12) stop 91
          if (len_trim(s) /= 7) stop 92
          if (trim(adjustl(s)) /= 'hello') stop 93
          if (index(s, 'ell') /= 4) stop 94
          write(buf, '(I4, 1X, I4)') 19, 23
          read(buf, *) a, b
          stop a + b
        end program char_io
    "#;
    assert_eq!(run_all(src), 42);
}

#[test]
#[cfg(feature = "std")]
fn bit_ops_and_iso_fortran_env() {
    let src = r#"
        program bits_env
          use iso_fortran_env, only: int32, int64, real64
          implicit none
          integer(int32) :: x, y
          integer(int64) :: big
          real(real64) :: d
          x = int(Z'0F', int32)
          y = ior(ishft(x, 4), int(Z'05', int32))
          ! y = 0xF5 = 245; ibits(y, 4, 4) = 15; ibits(y, 0, 4) = 5
          if (ibits(y, 4, 4) /= 15) stop 91
          if (.not. btest(y, 0) .or. btest(y, 1)) stop 92
          big = huge(1_int32)
          d = 1.0_real64
          if (big <= 0_int64 .or. kind(d) /= 8) stop 93
          stop ibits(y, 4, 4) + ibits(y, 0, 4)
        end program bits_env
    "#;
    assert_eq!(run_all(src), 20);
}

#[test]
#[cfg(feature = "std")]
fn procedure_pointers_and_abstract_interface() {
    let src = r#"
        module pp_mod
          implicit none
          abstract interface
            integer function unary_fn(x)
              integer, intent(in) :: x
            end function unary_fn
          end interface
          procedure(unary_fn), pointer :: global_cb => null()
        contains
          integer function dbl(x)
            integer, intent(in) :: x
            dbl = x * 2
          end function dbl

          integer function inc(x)
            integer, intent(in) :: x
            inc = x + 3
          end function inc

          integer function apply(f, v)
            procedure(unary_fn) :: f
            integer, intent(in) :: v
            apply = f(v)
          end function apply

          subroutine get_cb(out_cb)
            procedure(unary_fn), pointer, intent(out) :: out_cb
            out_cb => global_cb
          end subroutine get_cb
        end module pp_mod

        program test_pp
          use pp_mod
          implicit none
          procedure(unary_fn), pointer :: local_cb => null()
          procedure(unary_fn), pointer :: fetched_cb => null()
          integer :: a, b
          if (associated(global_cb)) stop 91
          if (associated(local_cb)) stop 92
          global_cb => dbl
          local_cb => inc
          if (.not. associated(global_cb)) stop 93
          call get_cb(fetched_cb)
          a = fetched_cb(10)
          b = apply(local_cb, a)
          stop b
        end program test_pp
    "#;
    assert_eq!(run_all(src), 23);
}

#[test]
#[cfg(feature = "std")]
fn internal_proc_callback_and_dynamic_array_return() {
    let src = r#"
        module cb_mod
          implicit none
          abstract interface
            subroutine visitor(k)
              integer, intent(in) :: k
            end subroutine visitor
          end interface
        contains
          subroutine run_loop(cb, n)
            procedure(visitor) :: cb
            integer, intent(in) :: n
            integer :: i
            do i = 1, n
              call cb(i)
            end do
          end subroutine run_loop

          pure function make_seq(n) result(a)
            integer, intent(in) :: n
            integer, allocatable :: a(:)
            integer :: i
            a = [(i * 2, i = 1, n)]
          end function make_seq

          pure function scale_vec(v, s) result(out)
            integer, intent(in) :: v(:)
            integer, intent(in) :: s
            integer :: out(size(v))
            out = v * s
          end function scale_vec
        end module cb_mod

        program test_cb
          use cb_mod
          implicit none
          integer :: acc, factor
          integer, allocatable :: seq(:)
          integer :: scaled(3)
          acc = 0
          factor = 3
          call run_loop(accum, 4)
          ! acc = 3*(1+2+3+4) = 30
          seq = make_seq(3)
          ! seq = [2, 4, 6]
          scaled = scale_vec(seq, 2)
          ! sum(scaled) = 4 + 8 + 12 = 24
          stop acc + sum(scaled)
        contains
          subroutine accum(k)
            integer, intent(in) :: k
            acc = acc + k * factor
          end subroutine accum
        end program test_cb
    "#;
    assert_eq!(run_all(src), 54);
}

#[test]
#[cfg(feature = "std")]
fn block_do_concurrent_submodule_and_ieee() {
    let src = r#"
        module sm_parent
          implicit none
          integer, parameter :: wp = kind(1.0d0)
          interface
            module integer function sm_sum(a, n)
              integer, intent(in) :: n
              integer, intent(in) :: a(n)
            end function sm_sum
          end interface
        end module sm_parent

        submodule (sm_parent) sm_child
        contains
          module integer function sm_sum(a, n)
            integer, intent(in) :: n
            integer, intent(in) :: a(n)
            integer :: i, s
            s = 0
            do i = 1, n
              s = s + a(i)
            end do
            sm_sum = s
          end function sm_sum
        end submodule sm_child

        program test_f2008
          use sm_parent
          use, intrinsic :: ieee_arithmetic, only: ieee_support_inf, ieee_support_nan, &
                                                   ieee_is_nan, ieee_is_finite
          implicit none
          integer :: arr(5), i, total
          real(wp) :: x
          if (.not. ieee_support_inf(1.0_wp) .or. .not. ieee_support_nan(1.0_wp)) stop 91
          x = 2.5_wp
          if (ieee_is_nan(x) .or. .not. ieee_is_finite(x)) stop 92

          arr = 0
          do concurrent (i = 1:5, i /= 3)
            arr(i) = i * 2
          end do
          ! arr = [2, 4, 0, 8, 10] -> sum = 24

          total = sm_sum(arr, 5)
          outer: block
            integer :: tmp
            tmp = 10
            total = total + tmp
            if (total == 34) exit outer
            total = 99
          end block outer
          stop total
        end program test_f2008
    "#;
    assert_eq!(run_all(src), 34);
}

#[test]
fn modfile_roundtrip_array_parameter_and_implied_shape() {
    use crate::fortran::types::ConstVal;
    let src = r#"
        module arr_param_mod
          implicit none
          integer, parameter :: wp = kind(1.0d0)
          real(wp), parameter :: vals(*) = real([2, 3, 5, 7], wp)
        end module arr_param_mod
    "#;
    let file = parse(src, SourceForm::Free).expect("parse module");
    let unit = SourceUnit {
        file_name: String::from("arr_param_mod.f90"),
        external_only: false,
        file,
    };
    let (_hir, emitted) = analyze_units(&[unit], SemaOptions::default()).expect("analyze module");
    let iface = emitted
        .iter()
        .find(|m| m.name == "arr_param_mod")
        .expect("emitted mod");
    let text = serialize_mod(iface);
    let back = deserialize_mod(&text).expect("deserialize mod");
    match back.constants.get("vals") {
        Some(ConstVal::Array { dims, elems, .. }) => {
            assert_eq!(dims, &[(1, 4)]);
            assert_eq!(elems.len(), 4);
            assert_eq!(elems[0].as_f64(), Some(2.0));
            assert_eq!(elems[3].as_f64(), Some(7.0));
        }
        other => panic!("expected ConstVal::Array, got {other:?}"),
    }
}

#[test]
fn test_f2003_f2018_extensions_and_namelist() {
    // 1. Fixed-form RECURSIVE prefixes, blank-separated PARAMETER identifiers, implicit dummy
    //    procedures, ENTRY dummy arguments, and same-file implicit-interface F77 calls.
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

    // 2. Assumed-rank A(..), RANK/SIZE/SHAPE/LBOUND/UBOUND, STORAGE_SIZE, NEW_LINE,
    //    constant TRANSFER, ASSOCIATE, IEEE_VALUE, FLUSH, IS_IOSTAT_END/EOR,
    //    COMPILER_VERSION/OPTIONS, STOP QUIET, and NAMELIST READ/WRITE.
    let f18_src = r#"
module m_ext_test
  use iso_fortran_env, only: int8, int16, int32, real64, output_unit, &
                             compiler_version, compiler_options
  use ieee_arithmetic, only: ieee_value, ieee_quiet_nan, ieee_positive_inf, &
                             ieee_is_nan, ieee_is_finite
  implicit none
  logical, parameter :: is_le = (1 == transfer([1_int8, 0_int8], 0_int16))
  character(len=1), parameter :: nl = new_line('a')
  integer, parameter :: ss_i32 = storage_size(0_int32)
  integer, parameter :: ss_r64 = storage_size(0.0_real64)
contains
  integer function total_elems(a)
    integer, intent(in) :: a(..)
    total_elems = size(a)
  end function total_elems

  integer function get_rank(a)
    integer, intent(in) :: a(..)
    get_rank = rank(a)
  end function get_rank
end module m_ext_test

program p_ext
  use m_ext_test
  implicit none
  integer :: s, v(4), m(2, 3), a, b, arr(3), ios
  real(real64) :: x, nanv, infv
  logical :: flag
  character(len=12) :: tag
  character(len=80) :: lines(6), ver
  namelist /cfg/ a, b, x, flag, tag, arr

  if (.not. is_le) stop 1
  if (iachar(nl) /= 10) stop 2
  if (ss_i32 /= 32 .or. ss_r64 /= 64) stop 3
  if (storage_size(tag) /= 96) stop 4

  s = 9
  v = [1, 2, 3, 4]
  m = 0
  if (get_rank(s) /= 0 .or. total_elems(s) /= 1) stop 5
  if (get_rank(v) /= 1 .or. total_elems(v) /= 4) stop 6
  if (get_rank(m) /= 2 .or. total_elems(m) /= 6) stop 7

  ! ASSOCIATE (both value expression and mutable designator)
  associate (n => size(v) - 1, elem => v(3))
    if (n /= 3) stop 8
    elem = 99
  end associate
  if (v(3) /= 99) stop 9

  ! IEEE_VALUE + IS_IOSTAT_END/EOR + COMPILER_VERSION/OPTIONS + FLUSH
  nanv = ieee_value(0.0_real64, ieee_quiet_nan)
  infv = ieee_value(0.0_real64, ieee_positive_inf)
  if (.not. ieee_is_nan(nanv)) stop 10
  if (ieee_is_finite(infv)) stop 11
  if (.not. is_iostat_end(-1) .or. is_iostat_end(0)) stop 12
  if (.not. is_iostat_eor(-2) .or. is_iostat_eor(-1)) stop 13
  ver = compiler_version()
  if (len_trim(ver) == 0) stop 14
  if (len(compiler_options()) < 0) stop 15
  flush(output_unit, iostat=ios)
  if (ios /= 0) stop 16

  ! NAMELIST READ from internal character array (mixed case, ! comments, strings, arrays)
  a = 0; b = 0; x = 0.0_real64; flag = .false.; tag = ''; arr = 0
  lines(1) = '! comment before group'
  lines(2) = ' &CFG'
  lines(3) = '   a = 17, b = 25 ! trailing comment'
  lines(4) = "   x = 2.5e-1, flag = .true., tag = 'hello'"
  lines(5) = '   arr = 10, 20, 30'
  lines(6) = ' /'
  read(lines, nml=cfg, iostat=ios)
  if (ios /= 0) stop 17
  if (a /= 17 .or. b /= 25) stop 18
  if (abs(x - 0.25_real64) > 1.0e-12_real64) stop 19
  if (.not. flag .or. trim(tag) /= 'hello') stop 20
  if (arr(1) /= 10 .or. arr(2) /= 20 .or. arr(3) /= 30) stop 21

  ! Positional NAMELIST READ without NML= keyword
  lines(2) = '&cfg a=42 /'
  lines(3:6) = ''
  read(lines, cfg, iostat=ios)
  if (ios /= 0 .or. a /= 42) stop 22

  stop 62, quiet=.true.
end program p_ext
"#;
    assert_eq!(run_all(f18_src), 62);

    // 3. C /* ... */ block comments in cpp-preprocessed Fortran (while keeping `//` intact).
    let cpp_src = "/* header\n   comment */\n#define VAL 40 /* inline */\nprogram p_cpp\n  character(len=2) :: s\n  s = 'a' // 'b'\n  if (s /= 'ab') stop 1\n  stop VAL + 23\nend program p_cpp\n";
    let pp_opts = super::preprocess::PreprocessOptions {
        enable_cpp: true,
        ..Default::default()
    };
    let expanded = super::preprocess::preprocess(cpp_src, &pp_opts).expect("cpp preprocess");
    assert_eq!(run_all(&expanded), 63);

    // 4. Separate-compilation submodule inheriting PRIVATE constants from parent `.mod`.
    let parent_src = r#"
module m_sep_priv_parent
  implicit none
  private
  integer, parameter :: wp = 8
  interface
    module function double_it(x) result(y)
      real(wp), intent(in) :: x
      real(wp) :: y
    end function double_it
  end interface
  public :: double_it
end module m_sep_priv_parent
"#;
    let parsed_parent = parse(parent_src, SourceForm::Free).unwrap();
    let (_, parent_mods) = analyze_units(
        &[SourceUnit {
            file_name: String::from("sep_parent.f90"),
            external_only: false,
            file: parsed_parent,
        }],
        SemaOptions::default(),
    )
    .expect("parent sema");
    let encoded = super::modfile::serialize_mod(&parent_mods[0]);
    let decoded = super::modfile::deserialize_mod(&encoded).expect("decode parent mod");
    let submod_src = r#"
submodule (m_sep_priv_parent) sm_child
  implicit none
contains
  module function double_it(x) result(y)
    real(wp), intent(in) :: x
    real(wp) :: y
    y = 2.0_wp * x
  end function double_it
end submodule sm_child
"#;
    let parsed_sub = parse(submod_src, SourceForm::Free).unwrap();
    let mut sub_opts = SemaOptions::default();
    sub_opts.external_modules.push(decoded);
    analyze_units(
        &[SourceUnit {
            file_name: String::from("sep_child.f90"),
            external_only: false,
            file: parsed_sub,
        }],
        sub_opts,
    )
    .expect("submodule must inherit PRIVATE parameter wp from .mod");
}
