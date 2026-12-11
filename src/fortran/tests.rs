//! Unit and execution tests for the Fortran 90/77 frontend.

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

#[test]
fn adversarial_round13_sema_and_types() {
    let src = r#"
module m_r13_rec
  implicit none
  type :: rnode
    sequence
    integer :: val
    type(rnode), pointer :: next => null()
  end type rnode
  interface show_node
    module procedure show_node_impl
  end interface show_node
contains
  integer function show_node_impl(n)
    type(rnode), intent(in) :: n
    if (associated(n%next)) then
      show_node_impl = n%val + n%next%val
    else
      show_node_impl = n%val
    end if
  end function show_node_impl
end module m_r13_rec

real function r13_ext_f(x)
  real, intent(in) :: x
  r13_ext_f = x * 3.0 + 0.5
end function r13_ext_f

integer function r13_proc_fn(n)
  integer, intent(in) :: n
  r13_proc_fn = n * 4 + 3
end function r13_proc_fn

module m_r13_ext_shadow
  integer(8) :: r13_ext_f = 42_8
contains
  subroutine caller_ext(res)
    real, intent(out) :: res
    external :: r13_ext_f
    res = r13_ext_f(2.0)
  end subroutine caller_ext
end module m_r13_ext_shadow

module m_r13_gen_proc
  implicit none
  abstract interface
    integer function int_unary(n)
      integer, intent(in) :: n
    end function int_unary
  end interface
  procedure(int_unary) :: r13_proc_fn
  interface generic_r13
    procedure :: r13_proc_fn
  end interface generic_r13
end module m_r13_gen_proc

module m_r13_imp_mod
  integer :: eq_a
  equivalence (eq_a, eq_b)
  data k_imp / 42 /
  save :: s_imp
end module m_r13_imp_mod

module m_r13_attr_shadow
  type :: a
    integer :: x
  end type a
contains
  subroutine test_dim_shadow(out_r)
    real(8), intent(out) :: out_r
    dimension a(8)
    a = 1.0
    out_r = get_a_sz()
  contains
    function get_a_sz() result(r)
      real(size(a)) :: r
      r = 3.25d0
    end function get_a_sz
  end subroutine test_dim_shadow
end module m_r13_attr_shadow

subroutine check_blk_dim_data(a, out_v)
  real, intent(in) :: a(:)
  real, intent(out) :: out_v
  block
    data a / 42.5 /
    out_v = a
  end block
end subroutine check_blk_dim_data

subroutine check_res_and_sf(out_f, out_sf)
  real(8) :: res
  integer :: sf
  real, intent(out) :: out_f, out_sf
  res = 1.0d0
  sf = 10
  out_f = f_res(2.5)
  call inner_sf()
  if (abs(res - 1.0d0) > 1.0d-9 .or. sf /= 10) stop 30
contains
  function f_res(x) result(res)
    real(kind(res)), intent(in) :: x
    res = x * 2.0
  end function f_res

  subroutine inner_sf()
    real :: x
    sf(x) = x + 0.5
    out_sf = sf(2.0)
  end subroutine inner_sf
end subroutine check_res_and_sf

subroutine check_target_host_abi(out_r)
  implicit double precision (t)
  target :: t
  real(8), intent(out) :: out_r
  real(8), pointer :: tp
  tp => t
  tp = 9.0d0
  out_r = get_t_kind()
contains
  function get_t_kind() result(r)
    implicit real(4) (t)
    real(kind(t)) :: r
    r = 3.25d0
  end function get_t_kind
end subroutine check_target_host_abi

subroutine check_save_shadow(out_outer, out_p1, out_p2, out_b1, out_b2)
  integer :: sx
  integer, intent(out) :: out_outer
  real, intent(out) :: out_p1, out_p2, out_b1, out_b2
  integer :: it
  sx = 10
  call inner_save(out_p1)
  call inner_save(out_p2)
  do it = 1, 2
    block
      save :: sx
      if (it == 1) sx = 5.5
      sx = sx + 1.0
      if (it == 1) out_b1 = sx
      if (it == 2) out_b2 = sx
    end block
  end do
  out_outer = sx
contains
  subroutine inner_save(v)
    real, intent(out) :: v
    save :: sx
    integer, save :: first = 1
    if (first == 1) then
      sx = 20.5
      first = 0
    end if
    sx = sx + 2.0
    v = sx
  end subroutine inner_save
end subroutine check_save_shadow

subroutine check_proc_level_gen_proc(out_v)
  implicit none
  abstract interface
    integer function int_u(n)
      integer, intent(in) :: n
    end function int_u
  end interface
  procedure(int_u) :: r13_proc_fn
  interface loc_gen
    procedure :: r13_proc_fn
  end interface loc_gen
  integer, intent(out) :: out_v
  out_v = loc_gen(6)
end subroutine check_proc_level_gen_proc

program r13_sema
  use m_r13_rec, only: show_node
  use m_r13_ext_shadow, only: caller_ext
  use m_r13_gen_proc, only: generic_r13
  use m_r13_imp_mod
  use m_r13_attr_shadow, only: test_dim_shadow
  implicit none
  type :: rnode
    sequence
    integer :: val
    type(rnode), pointer :: next => null()
  end type rnode
  type(rnode), target :: n1, n2
  real :: rv, bv, fv, sfv, p1, p2, b1, b2, arr(3)
  real(8) :: r8a, r8t
  integer :: out_sx, pv

  ! 1. Recursive SEQUENCE derived type across scopes in generic INTERFACE.
  n1%val = 10
  n2%val = 32
  n1%next => n2
  if (show_node(n1) /= 42) stop 1

  ! 2. EXTERNAL shadowing module var clears stale var_types.
  call caller_ext(rv)
  if (abs(rv - 6.5) > 1.0e-5) stop 2

  ! 3. BLOCK implicit DATA does not inherit outer dim_specs_map.
  arr = [1.0, 2.0, 3.0]
  call check_blk_dim_data(arr, bv)
  if (abs(bv - 42.5) > 1.0e-5) stop 3

  ! 4 & 7. Function RESULT(res) and statement function shadow host var_types.
  call check_res_and_sf(fv, sfv)
  if (abs(fv - 5.0) > 1.0e-5 .or. abs(sfv - 2.5) > 1.0e-5) stop 4

  ! 5. Standalone TARGET and DIMENSION host-shadowing ABI agreement for CONTAINS procs.
  call check_target_host_abi(r8t)
  call test_dim_shadow(r8a)
  if (abs(r8t - 3.25d0) > 1.0d-9 .or. abs(r8a - 3.25d0) > 1.0d-9) stop 5

  ! 6. Generic INTERFACE `PROCEDURE :: p` sees `PROCEDURE(iface) :: p` (module & proc).
  if (generic_r13(5) /= 23) stop 6
  call check_proc_level_gen_proc(pv)
  if (pv /= 27) stop 7

  ! 8. Module-level implicit DATA, EQUIVALENCE, and SAVE variables.
  if (k_imp /= 42) stop 8
  eq_b = 3.5
  if (eq_a /= transfer(3.5, 0)) stop 9
  s_imp = 7.25
  if (abs(s_imp - 7.25) > 1.0e-5) stop 10

  ! 9. Standalone SAVE :: sx shadows outer variable in CONTAINS and BLOCK.
  call check_save_shadow(out_sx, p1, p2, b1, b2)
  if (out_sx /= 10 .or. abs(p1 - 22.5) > 1.0e-5 .or. abs(p2 - 24.5) > 1.0e-5) stop 11
  if (abs(b1 - 6.5) > 1.0e-5 .or. abs(b2 - 7.5) > 1.0e-5) stop 12

  stop 131
end program r13_sema
"#;
    assert_eq!(run_all(src), 131);
}

#[test]
fn adversarial_round13_irgen() {
    let src = r#"
module m_r13_irgen
  implicit none
  type :: inner_t
    integer :: x = 0
    integer, allocatable :: v(:)
  end type inner_t
  type :: outer_t
    integer :: x = 0
    integer :: fixed4(4) = 0
    integer, allocatable :: w(:)
    type(inner_t) :: in
  end type outer_t
  type :: ebox
    integer :: v = 0
  end type ebox
  type :: wrap_t
    integer, allocatable :: x
  end type wrap_t
  type :: cwrap_t
    character(len=:), allocatable :: s
  end type cwrap_t
  type :: bitem_t
    integer :: id = 0
    integer, allocatable :: a(:)
  end type bitem_t
  interface assignment(=)
    module procedure assign_ebox_int
  end interface assignment(=)
  integer :: g_idx_calls = 0
contains
  type(outer_t) function make_outer(k)
    integer, intent(in) :: k
    make_outer%x = k
    make_outer%fixed4 = [k, k + 1, k + 2, k + 3]
    allocate(make_outer%w(2))
    make_outer%w = [k * 10, k * 20]
    make_outer%in%x = k * 7
    allocate(make_outer%in%v(2))
    make_outer%in%v = [k + 100, k + 200]
  end function make_outer

  type(wrap_t) function make_wrap(k)
    integer, intent(in) :: k
    if (k > 0) then
      allocate(make_wrap%x)
      make_wrap%x = k
    end if
  end function make_wrap

  type(bitem_t) function make_bitem(k)
    integer, intent(in) :: k
    make_bitem%id = k
    allocate(make_bitem%a(2))
    make_bitem%a = [k, k * 10]
  end function make_bitem

  integer function next_idx(val)
    integer, intent(in) :: val
    g_idx_calls = g_idx_calls + 1
    next_idx = val
  end function next_idx

  subroutine take_int(v, out_v)
    integer, intent(in) :: v
    integer, intent(out) :: out_v
    out_v = v + 1
  end subroutine take_int

  subroutine sum_fixed4(a, out_s)
    integer :: a(4), out_s
    out_s = a(1) + a(2) + a(3) + a(4)
  end subroutine sum_fixed4

  subroutine take_def_str(s, out_len)
    character(len=:), allocatable, intent(in) :: s
    integer, intent(out) :: out_len
    if (allocated(s)) then
      out_len = len(s)
    else
      out_len = -1
    end if
  end subroutine take_def_str

  elemental integer function add_k(a, k)
    integer, intent(in) :: a, k
    add_k = a + k
  end function add_k

  elemental integer function add_opt(a, opt_k)
    integer, intent(in) :: a
    integer, intent(in), optional :: opt_k
    if (present(opt_k)) then
      add_opt = a + opt_k
    else
      add_opt = a + 100
    end if
  end function add_opt

  elemental subroutine assign_ebox_int(lhs, rhs)
    type(ebox), intent(out) :: lhs
    integer, intent(in) :: rhs
    lhs%v = rhs + 1
  end subroutine assign_ebox_int

  elemental subroutine shift_add(dst, src)
    integer, intent(inout) :: dst
    integer, intent(in), optional :: src
    dst = 0
    if (present(src)) then
      dst = src + 10
    else
      dst = -5
    end if
  end subroutine shift_add

  elemental subroutine copy_box_opt(dst, src)
    type(bitem_t), intent(inout) :: dst
    type(bitem_t), intent(in), optional :: src
    dst%id = 0
    if (allocated(dst%a)) deallocate(dst%a)
    if (present(src)) then
      dst%id = src%id + 1
      allocate(dst%a(2))
      dst%a = src%a + 1
    end if
  end subroutine copy_box_opt

  elemental subroutine copy_str_opt(dst, src)
    character(len=3), intent(inout) :: dst
    character(len=3), intent(in), optional :: src
    dst = '---'
    if (present(src)) dst = src
  end subroutine copy_str_opt

  subroutine test_where_all(a, out1, out2, out3, out4, opt_k)
    integer, intent(in) :: a(:)
    integer, intent(out) :: out1(:), out2(:), out3(:), out4(:)
    integer, intent(in), optional :: opt_k
    integer :: host_k
    type(ebox) :: eb(size(a))
    host_k = 7
    out1 = -1; out2 = -1; out3 = -1; out4 = -1
    eb%v = -1
    call inner_where()
    where (a /= 0) out2 = add_opt(10 / a)
    where (a /= 0) eb = 10 / a
    out3 = eb%v
    where (a /= 0) out4 = add_opt(10 / a, opt_k)
  contains
    subroutine inner_where()
      where (a /= 0) out1 = add_k(10 / a, host_k)
    end subroutine inner_where
  end subroutine test_where_all

  subroutine test_opt_aliasing(opt_a, opt_s, opt_ba, opt_b, opt_sa, opt_c)
    integer, intent(inout), optional :: opt_a(:)
    integer, intent(in), optional :: opt_s
    type(bitem_t), intent(inout), optional :: opt_ba(:)
    type(bitem_t), intent(in), optional :: opt_b
    character(len=3), intent(inout), optional :: opt_sa(:)
    character(len=3), intent(in), optional :: opt_c
    if (present(opt_a) .and. .not. present(opt_s)) then
      call shift_add(opt_a, opt_a)
    else if (present(opt_a) .and. present(opt_s)) then
      call shift_add(opt_a, opt_s)
    end if
    if (present(opt_ba)) call copy_box_opt(opt_ba, opt_b)
    if (present(opt_sa)) call copy_str_opt(opt_sa, opt_c)
  end subroutine test_opt_aliasing

  pure integer function bound_fn(i)
    integer, intent(in) :: i
    bound_fn = i
  end function bound_fn
end module m_r13_irgen

program r13_irgen
  use m_r13_irgen
  implicit none
  integer :: iter, tv, sv, trv, u, rd_v, i, j, k, slen
  integer :: a(4), o1(4), o2(4), o3(4), o4(4), oa(4), tri1(3, 3), tri2(3, 3)
  type(wrap_t) :: warr(2), w1, w2, w3
  type(cwrap_t) :: carr(2), cw1
  type(bitem_t) :: ba(3)
  character(len=3) :: sa(3)
  procedure(bound_fn), pointer :: fp

  ! 1. Rvalue derived temp nested field, call arg, TRANSFER, unformatted IO, fixed array field.
  open(newunit=u, status='scratch', form='unformatted')
  do iter = 1, 60
    if (make_outer(iter)%in%x /= iter * 7) stop 1
    call take_int(make_outer(iter)%x, tv)
    if (tv /= iter + 1) stop 2
    trv = transfer(make_outer(iter)%x, 0)
    if (trv /= iter) stop 3
    call sum_fixed4(make_outer(iter)%fixed4, sv)
    if (sv /= 4 * iter + 6) stop 4
  end do
  write(u) make_outer(33)%x
  rewind(u)
  read(u) rd_v
  close(u)
  if (rd_v /= 33) stop 5

  ! 2. WHERE masked evaluation: host var, absent opt, elemental defined assign, present/absent opt.
  a = [0, 2, 0, 5]
  call test_where_all(a, o1, o2, o3, o4)
  if (any(o1 /= [-1, 12, -1, 9])) stop 6
  if (any(o2 /= [-1, 105, -1, 102])) stop 7
  if (any(o3 /= [-1, 6, -1, 3])) stop 8
  if (any(o4 /= [-1, 105, -1, 102])) stop 9
  call test_where_all(a, o1, o2, o3, o4, 20)
  if (any(o4 /= [-1, 25, -1, 22])) stop 10

  ! 3. Anti-aliasing snapshots for OptArray and OptScalar (numeric, derived+alloc, char, absent).
  oa = [1, 2, 3, 4]
  call test_opt_aliasing(opt_a=oa)
  if (any(oa /= [11, 12, 13, 14])) stop 11
  oa = [5, 6, 7, 8]
  call test_opt_aliasing(opt_a=oa, opt_s=oa(1))
  if (any(oa /= [15, 15, 15, 15])) stop 12
  ba(1) = make_bitem(7); ba(2) = make_bitem(8); ba(3) = make_bitem(9)
  call test_opt_aliasing(opt_ba=ba, opt_b=ba(1))
  if (ba(1)%id /= 8 .or. ba(3)%id /= 8 .or. ba(3)%a(2) /= 71) stop 13
  call test_opt_aliasing(opt_ba=ba)
  if (ba(1)%id /= 0 .or. allocated(ba(2)%a)) stop 14
  sa = ['abc', 'def', 'ghi']
  call test_opt_aliasing(opt_sa=sa, opt_c=sa(1))
  if (sa(1) /= 'abc' .or. sa(2) /= 'abc' .or. sa(3) /= 'abc') stop 15
  call test_opt_aliasing(opt_sa=sa)
  if (sa(1) /= '---' .or. sa(3) /= '---') stop 16

  ! 4. Single evaluation of Field with ALLOCATABLE in StructCtor and descriptor char call arg.
  allocate(warr(1)%x); warr(1)%x = 77
  g_idx_calls = 0
  w1 = wrap_t(warr(next_idx(1))%x)
  if (g_idx_calls /= 1 .or. .not. allocated(w1%x) .or. w1%x /= 77) stop 17
  w2 = wrap_t(warr(next_idx(2))%x)
  if (g_idx_calls /= 2 .or. allocated(w2%x)) stop 18
  w3 = wrap_t(make_wrap(91)%x)
  if (.not. allocated(w3%x) .or. w3%x /= 91) stop 19
  carr(1)%s = 'hello'
  g_idx_calls = 0
  cw1 = cwrap_t(carr(next_idx(1))%s)
  if (g_idx_calls /= 1 .or. .not. allocated(cw1%s) .or. cw1%s /= 'hello') stop 20
  g_idx_calls = 0
  call take_def_str(carr(next_idx(1))%s, slen)
  if (g_idx_calls /= 1 .or. slen /= 5) stop 21

  ! 5. Nested triangular FORALL with implied-DO item and proc-ptr dependency on outer index.
  tri1 = 0
  forall (i = 1:3)
    forall (j = 1:sum([(i + k - 1, k = 1, 1)]))
      tri1(i, j) = i * 10 + j
    end forall
  end forall
  if (tri1(1, 1) /= 11 .or. tri1(1, 2) /= 0 .or. tri1(2, 2) /= 22 .or. tri1(3, 3) /= 33) stop 22
  fp => bound_fn
  tri2 = 0
  forall (i = 1:3)
    forall (j = 1:fp(i))
      tri2(i, j) = i * 10 + j
    end forall
  end forall
  if (any(tri1 /= tri2)) stop 23

  stop 132
end program r13_irgen
"#;
    assert_eq!(run_all(src), 132);
}

#[test]
fn adversarial_round14_sema_and_submodules() {
    let src = r#"
module m_r14_const
  integer(8), parameter :: k_outer = 100_8
  integer(4) :: k_mod
  integer, parameter :: m_mod_k = kind(k_mod)
  parameter (k_mod = 2)
  real :: mod_c
  common /r14_mc/ mod_c(4)
  integer, parameter :: n_mod_c = size(mod_c)
  dimension :: mod_d(5)
  integer, parameter :: n_mod_d = size(mod_d)
end module m_r14_const

module m_r14_parent
  implicit none
  abstract interface
    integer function i_op(x)
      integer, intent(in) :: x
    end function i_op
  end interface
  integer :: sx = 10
  integer :: sy = 20
  integer :: ss = 30
  integer :: sa(2) = [1, 2]
  procedure(i_op), pointer :: sfp => null()
  interface
    module subroutine r14_sub_check(r_out)
      integer, intent(out) :: r_out
    end subroutine r14_sub_check
  end interface
contains
  integer function p_fn(x)
    integer, intent(in) :: x
    p_fn = x + 100
  end function p_fn
end module m_r14_parent

submodule (m_r14_parent) m_r14_child
  implicit none
  integer :: sx, sy, sz, ss
  common /r14_sm_blk/ sx
  equivalence (sy, sz)
  save :: ss
  integer :: sa
  dimension :: sa(4)
  procedure(i_op), pointer :: sfp => null()
contains
  integer function c_fn(x)
    integer, intent(in) :: x
    c_fn = x + 500
  end function c_fn

  module subroutine r14_sub_check(r_out)
    integer, intent(out) :: r_out
    sx = 777
    sy = 888
    ss = 999
    sa = [11, 22, 33, 44]
    sfp => c_fn
    if (sz /= 888 .or. size(sa) /= 4 .or. sfp(5) /= 505) stop 51
    r_out = sx + sz + ss + sum(sa) + sfp(1)
  end subroutine r14_sub_check
end submodule m_r14_child

integer function r14_ext_f(n)
  integer, intent(in) :: n
  r14_ext_f = n * 7
end function r14_ext_f

subroutine r14_block_no_leak(out_ext, out_kind)
  implicit real(8) (b)
  integer, intent(out) :: out_ext, out_kind
  integer :: r14_ext_f
  block
    save :: r14_ext_f
    r14_ext_f = 5.0
    if (int(r14_ext_f) /= 5) stop 61
  end block
  block
    save :: bx
    bx = 1.0d0
    if (bx /= 1.0d0) stop 62
  end block
  out_ext = r14_ext_f(6)
  call check_child_kind(out_kind)
contains
  subroutine check_child_kind(k_out)
    implicit integer(4) (b)
    integer, intent(out) :: k_out
    k_out = kind(bx)
  end subroutine check_child_kind
end subroutine r14_block_no_leak

subroutine r14_host_shadow_tests(ok)
  implicit integer(4) (a-z)
  integer, intent(out) :: ok
  integer(4) :: x, ea
  integer :: d(2), cx(2)
  integer(8), parameter :: k = 100_8
  integer :: r1(8), r2(4), r3(5), r4(8), r5(4)
  integer :: c_sz, c_k, e_k, m_blk, k_blk
  x = 1; ea = 2; d = [1, 2]; cx = [3, 4]

  r1 = make_arr_save()
  r2 = make_arr_dim()
  r3 = make_arr_comm()
  r4 = make_arr_equiv()
  r5 = make_arr_param()
  if (any(r1 /= 7) .or. any(r2 /= 8) .or. any(r3 /= 9) .or. any(r4 /= 10) .or. any(r5 /= 11)) stop 1

  call check_pass2_shadow(c_sz, c_k, e_k)
  if (c_sz /= 4 .or. c_k /= 4 .or. e_k /= 4) stop 2

  block
    integer(4) :: k
    integer, parameter :: m = kind(k)
    parameter (k = 2)
    m_blk = m
    k_blk = k
  end block
  if (m_blk /= 4 .or. k_blk /= 2 .or. k /= 100_8) stop 3
  ok = 1
contains
  function make_arr_save()
    implicit real(8) (x)
    save :: x
    integer :: make_arr_save(kind(x))
    x = 1.0d0
    make_arr_save = 7
  end function make_arr_save

  function make_arr_dim()
    dimension :: d(4)
    integer :: make_arr_dim(size(d))
    d = 1
    make_arr_dim = 8
  end function make_arr_dim

  function make_arr_comm()
    common /r14_c1/ cx(5)
    integer :: make_arr_comm(size(cx))
    cx = 1
    make_arr_comm = 9
  end function make_arr_comm

  function make_arr_equiv()
    implicit real(8) (e)
    equivalence (ea, eb)
    integer :: make_arr_equiv(kind(ea))
    ea = 2.0d0
    make_arr_equiv = 10
  end function make_arr_equiv

  function make_arr_param()
    integer(4) :: k
    integer :: make_arr_param(kind(k))
    parameter (k = 2)
    make_arr_param = 9 + k
  end function make_arr_param

  subroutine check_pass2_shadow(out_sz, out_ck, out_ek)
    implicit real(4) (c), integer(4) (e)
    integer, intent(out) :: out_sz, out_ck, out_ek
    common /r14_c2/ cx(4)
    equivalence (ea, eb)
    real :: ly
    common /r14_c3/ ly(4)
    integer, parameter :: n_ly = size(ly)
    dimension :: dz(6)
    integer, parameter :: n_dz = size(dz)
    if (n_ly /= 4 .or. n_dz /= 6) stop 4
    out_sz = size(cx)
    out_ck = kind(cx)
    out_ek = kind(ea)
  end subroutine check_pass2_shadow
end subroutine r14_host_shadow_tests

program r14_sema
  use m_r14_const
  use m_r14_parent
  implicit none
  integer :: ok, sub_r, out_ext, out_kind

  if (m_mod_k /= 4 .or. k_mod /= 2 .or. n_mod_c /= 4 .or. n_mod_d /= 5) stop 10

  call r14_host_shadow_tests(ok)
  if (ok /= 1) stop 11

  sfp => p_fn
  call r14_sub_check(sub_r)
  if (sub_r /= 3275) stop 12
  if (sx /= 10 .or. sy /= 20 .or. ss /= 30 .or. size(sa) /= 2) stop 13
  if (any(sa /= [1, 2]) .or. sfp(5) /= 105) stop 14

  call r14_block_no_leak(out_ext, out_kind)
  if (out_ext /= 42 .or. out_kind /= 4) stop 15

  stop 141
end program r14_sema
"#;
    assert_eq!(run_all(src), 141);
}

#[test]
fn adversarial_round14_irgen() {
    let src = r#"
module m_r14_ir
  implicit none
  type :: sub_t
    integer :: val
  end type sub_t

  type :: box_t
    character(len=:), allocatable :: tag
    integer, pointer :: p => null()
    type(sub_t), pointer :: p_sub => null()
    integer, pointer :: p_arr(:) => null()
    character(len=:), pointer :: cs => null()
    integer :: arr(3)
    integer :: val
  end type box_t

  type :: awrap_t
    character(len=:), allocatable :: tag
    integer, allocatable :: a(:)
  end type awrap_t

  type :: wrap_t
    character(len=:), allocatable :: tag
    integer, allocatable :: x
  end type wrap_t

  type :: cwrap_t
    character(len=:), allocatable :: tag
    character(len=:), allocatable :: s
  end type cwrap_t

  integer, target :: g_x = 10
  type(sub_t), target :: g_sub = sub_t(20)
  integer, target :: g_arr(3) = [1, 2, 3]
  character(len=5), target :: g_str = 'hello'
  type(box_t), target :: g_box
  type(box_t), target :: g_boxes(3)
contains
  function make_box(assoc_flag) result(b)
    logical, intent(in) :: assoc_flag
    type(box_t) :: b
    b%tag = 'temp-tag-alloc'
    b%arr = [7, 8, 9]
    b%val = 42
    if (assoc_flag) then
      b%p => g_x
      b%p_sub => g_sub
      b%p_arr => g_arr
      b%cs => g_str
    else
      b%p => null()
      b%p_sub => null()
      b%p_arr => null()
      b%cs => null()
    end if
  end function make_box

  function make_awrap(do_alloc) result(w)
    logical, intent(in) :: do_alloc
    type(awrap_t) :: w
    w%tag = 'awrap-sibling'
    if (do_alloc) then
      allocate(w%a(-2:0))
      w%a = [10, 20, 30]
    end if
  end function make_awrap

  function make_wrap(do_alloc) result(w)
    logical, intent(in) :: do_alloc
    type(wrap_t) :: w
    w%tag = 'wrap-sibling'
    if (do_alloc) then
      allocate(w%x)
      w%x = 88
    end if
  end function make_wrap

  function make_cwrap() result(w)
    type(cwrap_t) :: w
    w%tag = 'cwrap-sibling'
    w%s = 'world'
  end function make_cwrap

  function f_box_ptr() result(bp)
    type(box_t), pointer :: bp
    bp => g_box
  end function f_box_ptr

  function f_arr_ptr() result(ap)
    integer, pointer :: ap(:)
    ap => g_arr
  end function f_arr_ptr

  function f_box_arr_ptr() result(bap)
    type(box_t), pointer :: bap(:)
    bap => g_boxes
  end function f_box_arr_ptr

  subroutine inc_i(v)
    integer, intent(inout) :: v
    v = v + 1
  end subroutine inc_i

  subroutine take_def_str(s, n_out)
    character(len=:), allocatable, intent(in) :: s
    integer, intent(out) :: n_out
    if (allocated(s)) then
      n_out = len(s)
    else
      n_out = -1
    end if
  end subroutine take_def_str

  elemental subroutine add_opt_i1(dst, opt_v)
    integer(1), intent(inout) :: dst
    integer(1), intent(in), optional :: opt_v
    if (present(opt_v)) then
      dst = dst + opt_v
    else
      dst = dst + 1_1
    end if
  end subroutine add_opt_i1

  elemental subroutine add_opt_i2(dst, opt_v)
    integer(2), intent(inout) :: dst
    integer(2), intent(in), optional :: opt_v
    if (present(opt_v)) then
      dst = dst + opt_v
    else
      dst = dst + 1_2
    end if
  end subroutine add_opt_i2

  elemental subroutine add_opt_i4(dst, opt_v)
    integer(4), intent(inout) :: dst
    integer(4), intent(in), optional :: opt_v
    if (present(opt_v)) then
      dst = dst + opt_v
    else
      dst = dst + 1_4
    end if
  end subroutine add_opt_i4

  elemental subroutine add_opt_r4(dst, opt_v)
    real(4), intent(inout) :: dst
    real(4), intent(in), optional :: opt_v
    if (present(opt_v)) then
      dst = dst + opt_v
    else
      dst = dst + 1.0_4
    end if
  end subroutine add_opt_r4

  elemental subroutine set_opt_l1(dst, opt_v)
    logical(1), intent(inout) :: dst
    logical(1), intent(in), optional :: opt_v
    if (present(opt_v)) then
      dst = opt_v
    else
      dst = .false._1
    end if
  end subroutine set_opt_l1
end module m_r14_ir

subroutine inc_f77(a, n)
  integer :: n, a(n), i
  do i = 1, n
    a(i) = a(i) + 10
  end do
end subroutine inc_f77

program r14_irgen
  use m_r14_ir
  implicit none
  integer, pointer :: q, pa(:)
  type(sub_t), pointer :: ps
  character(len=:), pointer :: cp
  type(box_t) :: bx
  type(wrap_t) :: wr
  type(cwrap_t) :: cw
  type(awrap_t) :: aw1, aw2
  integer, allocatable :: a_var(:)
  integer(1), allocatable :: a1(:)
  integer(2), allocatable :: a2(:)
  integer(4), allocatable :: a4(:)
  real(4), allocatable :: r4(:)
  logical(1), allocatable :: l1(:)
  integer :: i, slen

  ! 1. POINTER component of derived box & pointer-returning function (associated and null).
  g_x = 10
  bx = make_box(.true.)
  q => bx%p
  if (.not. associated(q, g_x)) stop 1
  q = 99
  if (g_x /= 99) stop 2
  bx%p = 77
  if (g_x /= 77) stop 3
  call inc_i(bx%p)
  if (g_x /= 78) stop 4
  if (make_box(.true.)%p /= 78) stop 4
  g_sub%val = 20
  bx%p_sub%val = 55
  if (g_sub%val /= 55) stop 5
  if (make_box(.true.)%p_sub%val /= 55) stop 5
  bx = make_box(.false.)
  q => bx%p
  if (associated(q)) stop 6

  ! 2. POINTER array/char/derived components with allocatable sibling + ALLOCATABLE array ownership transfer.
  g_arr = [1, 2, 3]
  bx = make_box(.true.)
  pa => bx%p_arr
  if (.not. associated(pa, g_arr)) stop 7
  pa(2) = 88
  if (g_arr(2) /= 88) stop 8
  if (any(make_box(.true.)%p_arr /= [1, 88, 3])) stop 8
  cp => bx%cs
  if (.not. associated(cp, g_str) .or. cp /= 'hello') stop 9
  if (make_box(.true.)%cs /= 'hello') stop 9
  ps => bx%p_sub
  if (.not. associated(ps, g_sub) .or. ps%val /= 55) stop 10
  bx = make_box(.false.)
  ps => bx%p_sub
  if (associated(ps)) stop 11
  cp => bx%cs
  if (associated(cp)) stop 12
  pa => bx%p_arr
  if (associated(pa)) stop 13

  do i = 1, 200
    bx = make_box(.true.)
    if (.not. associated(bx%cs, g_str)) stop 14
    bx = make_box(.false.)
    if (associated(bx%cs)) stop 15
    if (associated(bx%p_sub)) stop 16
  end do

  aw1 = awrap_t('w1', make_awrap(.false.)%a)
  if (allocated(aw1%a)) stop 17
  aw2 = awrap_t('w2', make_awrap(.true.)%a)
  if (.not. allocated(aw2%a)) stop 18
  if (lbound(aw2%a, 1) /= -2 .or. ubound(aw2%a, 1) /= 0) stop 19
  if (any(aw2%a /= [10, 20, 30])) stop 20
  a_var = make_awrap(.true.)%a
  if (lbound(a_var, 1) /= -2 .or. any(a_var /= [10, 20, 30])) stop 21

  ! 3. Narrow OptScalar snapshot aliasing last element of heap array (no 8-byte OOB read).
  allocate(a1(4)); a1 = [1_1, 2_1, 3_1, 4_1]
  call add_opt_i1(a1, a1(4))
  if (any(a1 /= [5_1, 6_1, 7_1, 8_1])) stop 22
  allocate(a2(4)); a2 = [1_2, 2_2, 3_2, 4_2]
  call add_opt_i2(a2, a2(4))
  if (any(a2 /= [5_2, 6_2, 7_2, 8_2])) stop 23
  allocate(a4(4)); a4 = [1_4, 2_4, 3_4, 4_4]
  call add_opt_i4(a4, a4(4))
  if (any(a4 /= [5_4, 6_4, 7_4, 8_4])) stop 24
  allocate(r4(4)); r4 = [1.0_4, 2.0_4, 3.0_4, 4.0_4]
  call add_opt_r4(r4, r4(4))
  if (any(abs(r4 - [5.0_4, 6.0_4, 7.0_4, 8.0_4]) > 1.0e-5_4)) stop 25
  allocate(l1(4)); l1 = [.false._1, .true._1, .false._1, .true._1]
  call set_opt_l1(l1, l1(4))
  if (.not. all(l1)) stop 26

  ! 4. eval_slot_addr_owned cleanup in call args and ASSOCIATED/ALLOCATED inquiries.
  do i = 1, 200
    cw = make_cwrap()
    call take_def_str(cw%s, slen)
    if (slen /= 5) stop 27
    bx = make_box(.true.)
    if (.not. associated(bx%p)) stop 28
    if (.not. associated(bx%p, g_x)) stop 29
    if (.not. associated(bx%p_arr, g_arr)) stop 30
    bx = make_box(.false.)
    if (associated(bx%p)) stop 31
    wr = make_wrap(.true.)
    if (.not. allocated(wr%x)) stop 32
    wr = make_wrap(.false.)
    if (allocated(wr%x)) stop 33
    aw1 = make_awrap(.true.)
    if (.not. allocated(aw1%a)) stop 34
    aw1 = make_awrap(.false.)
    if (allocated(aw1%a)) stop 35
  end do

  ! 5. is_writable_array_lvalue for pointer-returning functions and pointer fields.
  g_box%tag = 'gbox'
  g_box%arr = [1, 2, 3]
  call inc_f77(f_box_ptr()%arr, 3)
  if (any(g_box%arr /= [11, 12, 13])) stop 36
  g_arr = [4, 5, 6]
  call inc_f77(f_arr_ptr(), 3)
  if (any(g_arr /= [14, 15, 16])) stop 37
  bx = make_box(.true.)
  call inc_f77(bx%p_arr, 3)
  if (any(g_arr /= [24, 25, 26])) stop 38
  g_box%p => g_x
  q => f_box_ptr()%p
  if (.not. associated(q, g_x)) stop 38
  f_box_ptr()%p = 123
  if (g_x /= 123) stop 38
  do i = 1, 3
    g_boxes(i)%tag = 'item'
    g_boxes(i)%arr = [i, i + 1, i + 2]
    g_boxes(i)%val = i * 10
  end do
  f_box_arr_ptr()(2)%val = 99
  f_box_arr_ptr()(2)%arr(1) = 123
  if (g_boxes(2)%val /= 99 .or. g_boxes(2)%arr(1) /= 123) stop 39

  stop 142
end program r14_irgen
"#;
    assert_eq!(run_all(src), 142);
}

#[test]
fn adversarial_round15_sema_and_submodules() {
    // 1. Colliding TYPE and local declarations must emit Phase::Sema error (never panic).
    // 2. SUBMODULE under IMPLICIT NONE must reject undeclared DATA/EQUIVALENCE (never mutate parent).
    for bad in [
        "program p\n  integer :: t\n  type :: t\n    integer :: x\n  end type\nend program p\n",
        "module m\n  integer :: t\n  type :: t\n    integer :: x\n  end type\nend module m\n",
        "program p\n  type :: t\n    integer :: x\n  end type\n  external :: t\nend program p\n",
        concat!(
            "module m_p8\n  implicit none\n  integer :: x = 10\nend module m_p8\n",
            "submodule (m_p8) m_c8\n  data x / 42 /\nend submodule m_c8\n",
        ),
        concat!(
            "module m_p8b\n  implicit none\n  integer :: x = 10\nend module m_p8b\n",
            "submodule (m_p8b) m_c8b\n  integer :: z\n  equivalence (x, z)\nend submodule m_c8b\n",
        ),
    ] {
        let file = parse(bad, SourceForm::Free).expect("parse");
        let err = analyze_units(
            &[SourceUnit {
                file_name: String::from("r15_bad.f90"),
                external_only: false,
                file,
            }],
            SemaOptions::default(),
        )
        .expect_err("invalid duplicate TYPE or IMPLICIT NONE submodule DATA/EQUIVALENCE must fail");
        assert!(
            err.iter().any(|d| d.phase == Phase::Sema),
            "expected Phase::Sema on:\n{bad}"
        );
    }

    let src = r#"
module m_r15_dim_param
  integer :: ma = 7
  integer, parameter :: mn = 5
  dimension :: ma(mn)
  integer :: mb = 123
  integer :: md
  dimension :: md(mn)
  data md / 10, 20, 30, 40, 50 /
  dimension :: a_f77(3)
  parameter (a_f77 = (/ 11, 22, 33 /))
  integer :: a_f77
  dimension :: d_save(5)
  save :: d_save
  integer, parameter :: n_dsave = size(d_save)
  dimension :: k_imp(0:2)
  parameter (k_imp = (/ 10, 20, 30 /))
  dimension :: r_imp(3)
  parameter (r_imp = 5)
  dimension :: q_imp(3)
  parameter (q_imp = (/ 1, 2, 3 /))
end module m_r15_dim_param

module m_r15_parent
  real :: p = 1.0
  real :: n = 1.0
  integer, parameter :: g_over = 999
  integer, parameter :: e_over = 888
  integer, parameter :: pr_over = 777
  interface t_shadow
    module procedure t_shadow_fn
  end interface
  interface
    module subroutine r15_sub_check(r1, r2, r3, r4, r5, r6, r7, r8)
      integer, intent(out) :: r1, r2, r3, r4, r5, r6, r7, r8
    end subroutine r15_sub_check
  end interface
contains
  integer function t_shadow_fn(x)
    integer, intent(in) :: x
    t_shadow_fn = x + 500
  end function t_shadow_fn
end module m_r15_parent

integer function r15_ext_iface(x)
  integer, intent(in) :: x
  r15_ext_iface = x + 70
end function r15_ext_iface

integer function pr_over(x)
  integer, intent(in) :: x
  pr_over = x + 80
end function pr_over

submodule (m_r15_parent) m_r15_child
  parameter (p = 42)
  integer :: p
  parameter (n = 5)
  type :: t_shadow
    integer :: v
  end type t_shadow
  interface g_over
    module procedure g_impl
  end interface
  interface
    integer function r15_ext_iface(x)
      integer, intent(in) :: x
    end function r15_ext_iface
    integer function e_over(x) bind(c, name="r15_c_eover")
      integer, intent(in) :: x
    end function e_over
  end interface
  procedure(r15_ext_iface) :: pr_over
contains
  integer function g_impl(x)
    integer, intent(in) :: x
    g_impl = x + 30
  end function g_impl

  module subroutine r15_sub_check(r1, r2, r3, r4, r5, r6, r7, r8)
    integer, intent(out) :: r1, r2, r3, r4, r5, r6, r7, r8
    type(t_shadow) :: ts
    ts = t_shadow(17)
    r1 = p
    r2 = n
    r3 = kind(n)
    r4 = ts%v
    r5 = g_over(5)
    r6 = r15_ext_iface(2)
    r7 = e_over(3)
    r8 = pr_over(4)
  end subroutine r15_sub_check
end submodule m_r15_child

integer function r15_c_eover(x) bind(c, name="r15_c_eover")
  integer, intent(in) :: x
  r15_c_eover = x + 90
end function r15_c_eover

subroutine r15_proc_checks(ok)
  integer, intent(out) :: ok
  integer(8) :: dx
  integer :: pa
  integer, parameter :: pn = 5
  dimension :: pa(pn)
  integer, parameter :: pm = size(pa)
  data pa / 10, 20, 30, 40, 50 /

  integer :: ca, cb
  integer, parameter :: cn = 5
  common /r15_cb/ ca(cn), cb

  integer, parameter :: f90p = 7
  dimension :: f90p(3)

  dimension :: ds2(5)
  save :: ds2
  integer, parameter :: n_ds2 = size(ds2)

  dimension :: lk(0:2)
  parameter (lk = (/ 100, 200, 300 /))

  integer :: outer_a(10), iter, b_sum, sig1(5), sig2(6), dk
  dx = 1_8
  outer_a = 0
  if (pm /= 5 .or. any(pa /= [10, 20, 30, 40, 50])) stop 1
  ca = [1, 2, 3, 4, 5]
  cb = 99
  if (ca(3) /= 3 .or. cb /= 99) stop 2
  if (size(f90p) /= 3 .or. any(f90p /= 7)) stop 3
  if (n_ds2 /= 5) stop 4
  if (lbound(lk, 1) /= 0 .or. lk(0) /= 100 .or. lk(2) /= 300) stop 5

  b_sum = 0
  do iter = 1, 2
    block
      integer :: ba = 7
      integer, parameter :: bn = 5
      dimension :: ba(bn)
      integer, parameter :: n_ba = size(ba)
      integer, parameter :: bp = 9
      dimension :: bp(3)
      dimension :: outer_a(5)
      integer, parameter :: n_oa = size(outer_a)
      dimension :: bds(5)
      save :: bds
      integer, parameter :: n_bds = size(bds)
      data dx / 42.0 /
      integer, parameter :: b_dk = kind(dx)
      if (n_ba /= 5 .or. size(bp) /= 3 .or. any(bp /= 9)) stop 6
      if (n_oa /= 5 .or. n_bds /= 5 .or. b_dk /= 4) stop 7
      if (iter == 1) then
        if (any(ba /= 7)) stop 8
        ba(1) = 70
      else
        if (ba(1) /= 70 .or. ba(5) /= 7) stop 9
      end if
      b_sum = b_sum + ba(1)
    end block
  end do
  if (b_sum /= 140 .or. size(outer_a) /= 10) stop 10

  sig1 = make_ds_sig()
  sig2 = make_dv_sig()
  if (any(sig1 /= 4) .or. any(sig2 /= 6)) stop 11
  call check_data_shadow(dk)
  if (dk /= 4) stop 12
  ok = 1
contains
  function make_ds_sig()
    dimension :: d_loc(5)
    save :: d_loc
    integer :: make_ds_sig(size(d_loc))
    d_loc = 1.0
    make_ds_sig = 4
  end function make_ds_sig

  function make_dv_sig()
    integer, parameter :: p_dv / 6 /
    integer :: make_dv_sig(p_dv)
    make_dv_sig = p_dv
  end function make_dv_sig

  subroutine check_data_shadow(k_out)
    integer, intent(out) :: k_out
    data dx / 42.0 /
    integer, parameter :: k_loc = kind(dx)
    k_out = k_loc
  end subroutine check_data_shadow
end subroutine r15_proc_checks

program r15_sema
  use m_r15_dim_param
  use m_r15_parent
  implicit none
  integer :: ok, r1, r2, r3, r4, r5, r6, r7, r8

  if (size(ma) /= 5 .or. any(ma /= 7) .or. mb /= 123) stop 20
  ma(5) = 99
  if (mb /= 123 .or. ma(5) /= 99) stop 21
  if (any(md /= [10, 20, 30, 40, 50])) stop 22
  if (any(a_f77 /= [11, 22, 33])) stop 23
  if (n_dsave /= 5) stop 24
  if (lbound(k_imp, 1) /= 0 .or. k_imp(0) /= 10 .or. k_imp(2) /= 30) stop 25
  if (size(r_imp) /= 3 .or. any(r_imp /= 5.0)) stop 26
  if (kind(q_imp) /= 4 .or. any(q_imp /= [1.0, 2.0, 3.0])) stop 27

  call r15_sub_check(r1, r2, r3, r4, r5, r6, r7, r8)
  if (r1 /= 42 .or. r2 /= 5 .or. r3 /= 4 .or. r4 /= 17 .or. r5 /= 35) stop 28
  if (r6 /= 72 .or. r7 /= 93 .or. r8 /= 84) stop 28
  if (p /= 1.0 .or. n /= 1.0 .or. g_over /= 999 .or. e_over /= 888 .or. pr_over /= 777) stop 29
  if (t_shadow(1) /= 501) stop 29

  call r15_proc_checks(ok)
  if (ok /= 1) stop 30

  stop 151
end program r15_sema
"#;
    assert_eq!(run_all(src), 151);
}

#[test]
fn adversarial_round15_irgen_and_io() {
    let src = r#"
module m_r15_ir
  implicit none
  type :: alloc_item
    integer :: id
    integer, allocatable :: v(:)
  end type alloc_item

  integer :: g_bump = 1
  integer :: g_bump_calls = 0
  integer :: g_grow_k = 0
  integer :: g_grow_calls = 0
  integer :: g_str_calls = 0
  integer :: g_log(8) = 0
  integer :: g_log_n = 0
contains
  integer function bump()
    g_bump_calls = g_bump_calls + 1
    bump = g_bump
    g_bump = g_bump + 100
  end function bump

  function grow() result(r)
    integer, allocatable :: r(:)
    g_grow_calls = g_grow_calls + 1
    g_grow_k = g_grow_k + 1
    allocate(r(g_grow_k))
    r = g_grow_k
  end function grow

  integer function record_call(v)
    integer, intent(in) :: v
    g_log_n = g_log_n + 1
    g_log(g_log_n) = v
    record_call = v * 10
  end function record_call

  function make_str(idx, n) result(s)
    integer, intent(in) :: idx, n
    character(len=n) :: s
    g_str_calls = g_str_calls + 1
    write(s, '(A1,I3.3)') 's', idx
  end function make_str

  function make_item(idx) result(it)
    integer, intent(in) :: idx
    type(alloc_item) :: it
    it%id = idx
    it%v = [idx, idx * 2]
  end function make_item
end module m_r15_ir

program r15_irgen
  use m_r15_ir
  implicit none
  integer, allocatable :: a(:), emp(:)
  character(len=:), allocatable :: sa(:)
  character(len=0) :: zstr
  character(len=0), allocatable :: za(:)
  type(alloc_item), allocatable :: da(:)
  integer :: i, u1, u2, u3, x, y, ios
  logical :: op_u2, op_f, ex_after, op_after, op_u15
  character(len=1) :: v1
  character(len=256) :: v256
  integer :: n0, n0b, st0, st0b, ne, ne2, ste, ste2
  character(len=16) :: line

  ! 1. Single-pass growable array constructors: bounds, dynamic arrays, left-to-right order,
  !    dynamic CHARACTERs, derived types with allocatables, empty & zero-length constructors.
  g_bump = 1
  g_bump_calls = 0
  a = [(i, i = 1, bump())]
  if (g_bump_calls /= 1 .or. size(a) /= 1 .or. a(1) /= 1) stop 1

  g_grow_k = 0
  g_grow_calls = 0
  a = [(grow(), i = 1, 5)]
  if (g_grow_calls /= 5 .or. size(a) /= 15) stop 2
  if (any(a /= [1, 2, 2, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 5])) stop 3

  g_log = 0
  g_log_n = 0
  a = [(record_call(i), i = 1, 3), record_call(99)]
  if (g_log_n /= 4 .or. any(g_log(1:4) /= [1, 2, 3, 99])) stop 4
  if (any(a /= [10, 20, 30, 990])) stop 5

  g_str_calls = 0
  sa = [(make_str(i, 4), i = 1, 10)]
  if (g_str_calls /= 10 .or. size(sa) /= 10 .or. len(sa) /= 4) stop 6
  if (sa(1) /= 's001' .or. sa(10) /= 's010') stop 7

  da = [(make_item(i), i = 1, 12)]
  if (size(da) /= 12 .or. da(1)%id /= 1 .or. da(1)%v(2) /= 2) stop 8
  if (da(12)%id /= 12 .or. da(12)%v(1) /= 12 .or. da(12)%v(2) /= 24) stop 9

  emp = [(i, i = 1, 0)]
  if (size(emp) /= 0) stop 10
  zstr = ''
  za = [(zstr, i = 1, 4)]
  if (size(za) /= 4 .or. len(za) /= 0) stop 11

  ! 2. NEWUNIT assigns negative unit <= -2, disjoint from user unit 100, and rejects negative UNIT=.
  open(newunit=u1, status='scratch')
  if (u1 > -2) stop 12
  write(u1, *) 42
  open(unit=100, status='scratch')
  write(100, *) 99
  rewind(u1)
  read(u1, *) x
  rewind(100)
  read(100, *) y
  if (x /= 42 .or. y /= 99) stop 13
  open(unit=-10, status='scratch', iostat=ios)
  if (ios == 0) stop 14

  ! 3. INQUIRE(FILE=..., OPENED=...) across user units and NEWUNIT, plus CLOSE(STATUS='DELETE').
  open(newunit=u2, file='/tmp/badc_r15_nu.txt', status='replace')
  if (u2 > -2 .or. u2 == u1) stop 15
  write(u2, '(A)') 'hello-r15'
  rewind(u2)
  read(u2, '(A)') line
  if (trim(line) /= 'hello-r15') stop 16
  inquire(unit=u2, opened=op_u2)
  inquire(file='/tmp/badc_r15_nu.txt', opened=op_f)
  if (.not. op_u2 .or. .not. op_f) stop 17
  close(u2, status='delete')
  inquire(file='/tmp/badc_r15_nu.txt', exist=ex_after, opened=op_after)
  if (ex_after .or. op_after) stop 18

  open(unit=15, file='/tmp/badc_r15_u15.txt', status='replace')
  inquire(file='/tmp/badc_r15_u15.txt', opened=op_u15)
  if (.not. op_u15) stop 19
  close(15, status='delete')
  inquire(file='/tmp/badc_r15_u15.txt', opened=op_u15)
  if (op_u15) stop 20

  close(u1)
  close(100)
  open(newunit=u3, status='scratch')
  if (u3 /= u1) stop 21
  close(u3)

  ! 4. GET_COMMAND_ARGUMENT & GET_ENVIRONMENT_VARIABLE truncation STATUS = -1.
  call get_command_argument(0, value=v1, length=n0, status=st0)
  call get_command_argument(0, value=v256, length=n0b, status=st0b)
  if (n0 > 1 .and. st0 /= -1) stop 22
  if (n0 > 0 .and. n0 <= 256 .and. (st0b /= 0 .or. n0b /= n0)) stop 23

  call get_environment_variable('PATH', value=v1, length=ne, status=ste)
  if (ne > 1 .and. ste /= -1) stop 24
  call get_environment_variable('PATH', length=ne2, status=ste2)
  if (ne > 0 .and. (ste2 /= 0 .or. ne2 /= ne)) stop 25

  stop 152
end program r15_irgen
"#;
    assert_eq!(run_all(src), 152);
}

#[test]
fn adversarial_round16_sema_and_windows_pe() {
    // 1. BLOCK duplicate TYPE, SUBMODULE IMPLICIT NONE COMMON, and CYCLE <block_name> must fail.
    for bad in [
        "program p\n  block\n    integer :: t\n    type :: t\n      integer :: x\n    end type\n  end block\nend program p\n",
        concat!(
            "module m_r16_imp\n  implicit none\n  integer :: x = 10\nend module m_r16_imp\n",
            "submodule (m_r16_imp) m_r16_imp_c\n  common /r16_blk/ x\nend submodule m_r16_imp_c\n",
        ),
        "program p\n  blk: block\n    cycle blk\n  end block blk\nend program p\n",
    ] {
        let file = parse(bad, SourceForm::Free).expect("parse");
        let err = analyze_units(
            &[SourceUnit {
                file_name: String::from("r16_bad.f90"),
                external_only: false,
                file,
            }],
            SemaOptions::default(),
        )
        .expect_err("invalid BLOCK dup TYPE, IMPLICIT NONE COMMON, or CYCLE <block> must fail");
        assert!(
            err.iter().any(|d| d.phase == Phase::Sema),
            "expected Phase::Sema on:\n{bad}"
        );
    }

    // 2. Windows PE lowering for BACKSPACE + INQUIRE(SIZE=) must import msvcrt.dll::ftell (never _ftelli64).
    let win_io_src = concat!(
        "program win_ftell\n",
        "  integer :: u, sz1, sz2\n",
        "  open(newunit=u, file='t.tmp', status='replace')\n",
        "  write(u, '(A)') 'abc'\n",
        "  backspace(u)\n",
        "  inquire(unit=u, size=sz1)\n",
        "  inquire(file='t.tmp', size=sz2)\n",
        "  close(u, status='delete')\n",
        "  if (sz1 /= sz2) stop 1\n",
        "end program win_ftell\n",
    );
    let win_file = parse(win_io_src, SourceForm::Free).expect("parse win_ftell");
    let (win_hir, _) = analyze_units(
        &[SourceUnit {
            file_name: String::from("win_ftell.f90"),
            external_only: false,
            file: win_file,
        }],
        SemaOptions::default(),
    )
    .expect("sema win_ftell");
    for tgt in [Target::WindowsX64, Target::WindowsAarch64] {
        let prog = lower_to_program(&win_hir, tgt, LowerOptions::default());
        let mut saw_ftell = false;
        for d in &prog.dylibs {
            for b in &d.bindings {
                assert_ne!(
                    b.real_symbol, "_ftelli64",
                    "Windows target {tgt:?} must never import missing msvcrt.dll::_ftelli64"
                );
                if b.local_name == "ftell" {
                    assert_eq!(d.path, "msvcrt.dll");
                    assert_eq!(b.real_symbol, "ftell");
                    assert_eq!(b.return_type_tag, Some(crate::c5::token::Ty::Int as i64));
                    saw_ftell = true;
                }
            }
        }
        assert!(saw_ftell, "expected ftell binding for {tgt:?}");
    }

    let src = r#"
module m_r16_p1
  implicit none
  integer :: a
  integer, parameter :: n = 4
  dimension :: a(0:n-1)
  parameter (a = 7)
  integer, parameter :: sz = size(a)
end module m_r16_p1

module m_r16_gparent
  implicit none
  interface foo
    module procedure foo_impl
  end interface
  interface
    module function r16_run_foo(x) result(r)
      integer, intent(in) :: x
      integer :: r
    end function r16_run_foo
  end interface
contains
  integer function foo_impl(x)
    integer, intent(in) :: x
    foo_impl = x + 100
  end function foo_impl
end module m_r16_gparent

submodule (m_r16_gparent) m_r16_gchild
contains
  module function r16_run_foo(x) result(r)
    integer, intent(in) :: x
    integer :: r
    r = foo(x)
  end function r16_run_foo

  integer function foo(x)
    integer, intent(in) :: x
    foo = x + 1
  end function foo
end submodule m_r16_gchild

module m_r16_c1
  integer :: cx = 42
end module m_r16_c1

module m_r16_c2
  use m_r16_c1
  common /r16_noclobber/ cx
end module m_r16_c2

subroutine r16_imp_param(out_len, out_k, out_ok)
  implicit character*5 (c), logical(1) (l)
  integer, intent(out) :: out_len, out_k, out_ok
  parameter (c = 'hi', l = .true.)
  out_len = len(c)
  out_k = kind(l)
  if (c == 'hi   ' .and. l) then
    out_ok = 1
  else
    out_ok = 0
  end if
end subroutine r16_imp_param

program r16_sema
  use m_r16_p1
  use m_r16_gparent
  use m_r16_c1
  implicit none
  type :: box
    integer :: x
  end type box

  integer :: pa
  integer, parameter :: pn = 4
  dimension :: pa(0:pn-1)
  parameter (pa = 9)
  integer, parameter :: psz = size(pa)

  real :: rc = (3.5, 4.5)
  real(8) :: dc
  data dc / (2.25d0, 9.0d0) /

  integer :: iter, b_hits(2), sig_r(4), imp_len, imp_k, imp_ok
  integer :: loop_acc, blk_v

  ! 1. TypeDecl -> PARAMETER -> DIMENSION -> F77 PARAMETER across MODULE, PROGRAM, CONTAINS sig, BLOCK.
  if (sz /= 4 .or. lbound(a, 1) /= 0 .or. a(0) /= 7 .or. a(3) /= 7) stop 1
  if (psz /= 4 .or. lbound(pa, 1) /= 0 .or. pa(0) /= 9 .or. pa(3) /= 9) stop 2
  sig_r = make_p1_arr()
  if (any(sig_r /= 5)) stop 3

  ! 2. BLOCK DataVals (/4*10/) + Dynamic->Const promotion preserves SAVE persistence,
  !    plus BLOCK TypeDecl->PARAMETER->DIMENSION->F77 PARAMETER.
  b_hits = 0
  do iter = 1, 2
    block
      integer :: ba /4*10/
      integer, parameter :: bn = 4
      dimension :: ba(bn)
      integer :: bp
      integer, parameter :: bpn = 4
      dimension :: bp(0:bpn-1)
      parameter (bp = 3)
      integer, parameter :: bpsz = size(bp)
      if (bpsz /= 4 .or. lbound(bp, 1) /= 0 .or. bp(3) /= 3) stop 4
      ba(1) = ba(1) + 1
      b_hits(iter) = ba(1)
    end block
  end do
  if (b_hits(1) /= 11 .or. b_hits(2) /= 12) stop 5

  ! 3. SUBMODULE private CONTAINS shadows parent generic INTERFACE.
  if (r16_run_foo(10) /= 11 .or. foo(10) /= 110) stop 6

  ! 4. Module COMMON cannot hijack USE-imported HirGlobal when local CONTAINS shadows it.
  if (cx /= 42) stop 7

  ! 5. BLOCK F2003 generic constructor overloads outer TYPE(box) without breaking TYPE(box) or outer generics.
  block
    interface box
      procedure :: make_box
    end interface
    interface foo
      procedure :: foo_r8
    end interface
    type(box) :: b1, b2
    b1 = box(1, 2)
    b2 = box(9)
    if (b1%x /= 3 .or. b2%x /= 9) stop 8
    if (foo(2.5d0) /= 25 .or. foo(10) /= 110) stop 9
  end block

  ! 6. Static Complex -> Real(4)/Real(8) initialization extracts real part.
  if (abs(rc - 3.5) > 1.0e-6 .or. abs(dc - 2.25d0) > 1.0d-12) stop 10

  ! 7. Implicit CHARACTER*5 and LOGICAL(1) F77 PARAMETER coercion.
  call r16_imp_param(imp_len, imp_k, imp_ok)
  if (imp_len /= 5 .or. imp_k /= 1 .or. imp_ok /= 1) stop 11

  ! 8. Named EXIT <block> and CYCLE <outer_do> from inside BLOCK still work.
  loop_acc = 0
  outer: do iter = 1, 4
    blk: block
      blk_v = iter
      if (iter == 2) cycle outer
      if (iter == 4) exit blk
      loop_acc = loop_acc + blk_v
    end block blk
  end do outer
  if (loop_acc /= 4) stop 12

  stop 161
contains
  function make_p1_arr()
    integer :: ca
    integer, parameter :: cn = 4
    dimension :: ca(0:cn-1)
    parameter (ca = 5)
    integer :: make_p1_arr(size(ca))
    make_p1_arr = ca(0)
  end function make_p1_arr

  type(box) function make_box(x1, x2)
    integer, intent(in) :: x1, x2
    make_box = box(x1 + x2)
  end function make_box

  integer function foo_r8(x)
    real(8), intent(in) :: x
    foo_r8 = int(x * 10.0d0)
  end function foo_r8
end program r16_sema
"#;
    assert_eq!(run_all(src), 161);
}

#[test]
fn adversarial_round17_sema_and_irgen() {
    // 1. Oversized implicit CHARACTER F77 PARAMETER must fail with Phase::Sema (no silent clamp).
    let huge_imp = "program p\n  implicit character(len=300000000) (c)\n  parameter (c = 'a')\n  print *, len(c)\nend program p\n";
    let huge_file = parse(huge_imp, SourceForm::Free).expect("parse huge_imp");
    let err = analyze_units(
        &[SourceUnit {
            file_name: String::from("r17_huge.f90"),
            external_only: false,
            file: huge_file,
        }],
        SemaOptions::default(),
    )
    .expect_err("oversized implicit CHARACTER PARAMETER must be rejected");
    assert!(err.iter().any(|d| d.phase == Phase::Sema));

    // 2. Windows formatted OPEN must use binary mode ("w+b") so CRLF does not break BACKSPACE/INQUIRE.
    let open_src = "program p\n  integer :: u\n  open(newunit=u, file='t.tmp', status='replace')\n  close(u, status='delete')\nend program p\n";
    let open_file = parse(open_src, SourceForm::Free).expect("parse open_src");
    let (open_hir, _) = analyze_units(
        &[SourceUnit {
            file_name: String::from("r17_open.f90"),
            external_only: false,
            file: open_file,
        }],
        SemaOptions::default(),
    )
    .expect("sema open_src");
    let wprog = lower_to_program(&open_hir, Target::WindowsX64, LowerOptions::default());
    assert!(
        wprog.data.windows(4).any(|w| w == b"w+b\0"),
        "expected binary mode w+b in Windows OPEN"
    );
    assert!(
        !wprog.data.windows(3).any(|w| w == b"w+\0"),
        "formatted OPEN must not emit text mode w+ on Windows"
    );

    let src = r#"
module m_r17
  implicit none
  type :: cbox_t
    character(len=:), allocatable :: arr(:)
  end type cbox_t
end module m_r17

subroutine r17_block_datavals(ok)
  integer, intent(out) :: ok
  integer, parameter :: n = 3, k = 4
  ok = 0
  block
    integer :: a(n) /3*42/
    integer :: b(n) /10, 20, 30/
    character(len=k) :: c(2) /'ab', 'cd'/
    character(len=k) :: d /'aa', 'bb', 'cc', 'dd'/
    integer, parameter :: m = 2
    dimension :: d(m, m)
    if (any(a /= 42)) stop 11
    if (any(b /= [10, 20, 30])) stop 12
    if (c(1) /= 'ab  ' .or. c(2) /= 'cd  ') stop 13
    if (d(1, 1) /= 'aa  ' .or. d(2, 1) /= 'bb  ') stop 14
    if (d(1, 2) /= 'cc  ' .or. d(2, 2) /= 'dd  ') stop 15
    ok = 1
  end block
end subroutine r17_block_datavals

program r17_all
  use m_r17
  implicit none
  integer, save :: p = 99
  integer :: ps, ok, i, u, sz
  integer, parameter :: ea(0) = (/ integer :: /)
  complex(8), parameter :: ez(0) = (/ complex(8) :: /)
  character(len=3), parameter :: ec(0) = (/ character(len=3) :: /)
  integer, parameter :: k_add = kind(ea + 1.0d0)
  integer, parameter :: k_dble = kind(dble(ea))
  integer, parameter :: k_i8 = kind(int(ea, 8))
  integer, parameter :: k_eq = kind(ea == 0)
  integer, parameter :: k_absz = kind(abs(ez))
  integer, parameter :: k_imz = kind(aimag(ez))
  integer, parameter :: l_cat = len(ec // 'xy')
  real(8), parameter :: h_dble = huge(dble(ea))
  character(len=:), allocatable :: ca(:), cz(:)
  type(cbox_t) :: cb(2)
  character(len=16) :: line

  ! 1. BLOCK F77 PARAMETER (TypeDecl -> PARAMETER -> DIMENSION -> PARAMETER) does not corrupt outer var.
  ps = 77
  block
    integer :: p
    integer, parameter :: n = 3
    dimension :: p(n)
    parameter (p = 7)
    if (any(p /= [7, 7, 7])) stop 1
  end block
  if (p /= 99) stop 2
  block
    save
    integer :: ps
    integer, parameter :: m = 3
    dimension :: ps(m)
    parameter (ps = 8)
    if (any(ps /= [8, 8, 8])) stop 3
  end block
  if (ps /= 77) stop 4

  ! 2. BLOCK DataVals on constant-size numeric & CHARACTER arrays (incl. late 2D).
  call r17_block_datavals(ok)
  if (ok /= 1) stop 5

  ! 3. Empty PARAMETER array elemental ops preserve exact result elem_base.
  if (k_add /= 8 .or. k_dble /= 8 .or. k_i8 /= 8 .or. k_eq /= 4) stop 6
  if (k_absz /= 8 .or. k_imz /= 8 .or. l_cat /= 5 .or. h_dble < 1.0d300) stop 7

  ! 4. Binary-mode formatted OPEN + BACKSPACE + INQUIRE(SIZE=).
  open(newunit=u, file='/tmp/badc_r17_bs.txt', status='replace')
  write(u, '(A)') 'ABXY'
  write(u, '(A)') 'ABCZEF'
  backspace(u)
  read(u, '(A)') line
  inquire(unit=u, size=sz)
  close(u, status='delete')
  if (trim(line) /= 'ABCZEF' .or. sz /= 12) stop 8

  ! 5. Scalar CHARACTER assignment to allocated CHARACTER(LEN=:), ALLOCATABLE array reallocates length
  !    while preserving bounds (direct, self-aliasing, zero-len, zero-size, and FORALL).
  allocate(character(len=2) :: ca(-1:1))
  ca = 'hello'
  if (len(ca) /= 5 .or. lbound(ca, 1) /= -1 .or. ubound(ca, 1) /= 1) stop 20
  if (ca(-1) /= 'hello' .or. ca(0) /= 'hello' .or. ca(1) /= 'hello') stop 21
  ca = trim(ca(0)(1:3))
  if (len(ca) /= 3 .or. lbound(ca, 1) /= -1 .or. ca(-1) /= 'hel' .or. ca(1) /= 'hel') stop 22
  ca = ''
  if (.not. allocated(ca) .or. len(ca) /= 0 .or. lbound(ca, 1) /= -1) stop 23
  ca = 'world!'
  if (len(ca) /= 6 .or. lbound(ca, 1) /= -1 .or. ca(0) /= 'world!') stop 24

  allocate(character(len=2) :: cz(1:0))
  cz = 'abcdef'
  if (.not. allocated(cz) .or. size(cz) /= 0 .or. len(cz) /= 6) stop 25

  allocate(character(len=2) :: cb(1)%arr(-2:-1))
  cb(1)%arr = 'ab'
  allocate(character(len=5) :: cb(2)%arr(0:1))
  cb(2)%arr = 'vwxyz'
  forall (i = 1:2)
    cb(i)%arr = cb(3 - i)%arr(lbound(cb(3 - i)%arr, 1))
  end forall
  if (len(cb(1)%arr) /= 5 .or. lbound(cb(1)%arr, 1) /= -2 .or. cb(1)%arr(-2) /= 'vwxyz') stop 26
  if (len(cb(2)%arr) /= 2 .or. lbound(cb(2)%arr, 1) /= 0 .or. cb(2)%arr(1) /= 'ab') stop 27

  stop 171
end program r17_all
"#;
    assert_eq!(run_all(src), 171);
}

#[test]
fn adversarial_round18_sema_modfile_and_io() {
    // 1. Negative Phase::Sema checks: illegal empty-array relational, oversized CHARACTER
    //    PARAMETER/array-ctor (no silent clamp), non-NULL allocatable component in PARAMETER
    //    struct ctor, and non-conforming shapes in constant binary/MERGE/CMPLX.
    let bad_cases = [
        (
            "r18_cmplx_lt.f90",
            "program p\n  complex, parameter :: z(0) = (/ complex :: /)\n  logical, parameter :: bad(0) = (z < z)\n  print *, size(bad)\nend program p\n",
        ),
        (
            "r18_big_char.f90",
            "program p\n  character(len=2000000), parameter :: s = 'a'\n  print *, len(s)\nend program p\n",
        ),
        (
            "r18_big_char_arr.f90",
            "program p\n  character(len=2000000), parameter :: a(2) = ['x', 'y']\n  print *, len(a)\nend program p\n",
        ),
        (
            "r18_big_imp_arr.f90",
            "program p\n  implicit character(len=2000000) (c)\n  parameter (c = ['x', 'y'])\n  print *, len(c)\nend program p\n",
        ),
        (
            "r18_big_ctor.f90",
            "program p\n  character(len=2000000), parameter :: a(0) = (/ character(len=2000000) :: /)\n  print *, len(a)\nend program p\n",
        ),
        (
            "r18_alloc_ctor.f90",
            "program p\n  type :: box\n    integer, allocatable :: x(:)\n  end type box\n  type(box), parameter :: c = box([1, 2, 3])\n  print *, allocated(c%x)\nend program p\n",
        ),
        (
            "r18_bad_merge.f90",
            "program p\n  integer, parameter :: bad(2) = merge([1, 2], [3, 4, 5], [.true., .false.])\n  print *, bad\nend program p\n",
        ),
        (
            "r18_bad_cmplx.f90",
            "program p\n  complex, parameter :: bad(3) = cmplx((/ real :: /), [1.0, 2.0, 3.0])\n  print *, size(bad)\nend program p\n",
        ),
        (
            "r18_bad_bin.f90",
            "program p\n  integer, parameter :: bad(2) = [1, 2] + [1, 2, 3]\n  print *, bad\nend program p\n",
        ),
        (
            "r18_dup_type.f90",
            "program p\n  type :: t\n    integer :: x\n  end type t\n  type :: t\n    real :: y\n  end type t\nend program p\n",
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

    // 2. modfile.rs: zero-sized multi-dim array round-trips; dynamic-char ConstVal::Array is rejected.
    let zero_mod_src = "module m_r18_z\n  integer :: a(100000, 100000, 0)\nend module m_r18_z\n";
    let zf = parse(zero_mod_src, SourceForm::Free).expect("parse zero_mod_src");
    let (_, mods) = analyze_units(
        &[SourceUnit {
            file_name: String::from("r18_z.f90"),
            external_only: false,
            file: zf,
        }],
        SemaOptions::default(),
    )
    .expect("sema zero_mod_src");
    let encoded = crate::fortran::modfile::serialize_mod(&mods[0]);
    assert!(
        crate::fortran::modfile::deserialize_mod(&encoded).is_some(),
        "zero-sized multi-dim array in .mod must deserialize"
    );
    assert!(
        crate::fortran::modfile::deserialize_mod(
            "!BADC_F90_MOD v1\nMODULE m_bad_ca\nCONST bad A SD 1:1 1 S 61\n"
        )
        .is_none(),
        "ConstVal::Array with non-Const Character elem_base must be rejected"
    );

    let src = r#"
module m_r18_ops
  implicit none
  type :: vec_t
    integer :: x
  end type vec_t
  type :: abox_t
    integer, allocatable :: v(:)
    character(len=:), allocatable :: s
  end type abox_t
  interface operator(+)
    module procedure pos_vec
  end interface operator(+)
  interface operator(==)
    module procedure eq_vec_arr
  end interface operator(==)
contains
  type(vec_t) function pos_vec(a)
    type(vec_t), intent(in) :: a
    pos_vec%x = a%x + 100
  end function pos_vec

  logical function eq_vec_arr(a, b)
    type(vec_t), intent(in) :: a(:), b(:)
    eq_vec_arr = (size(a) == size(b) .and. size(a) > 0)
  end function eq_vec_arr
end module m_r18_ops

module m_r18_k
  implicit none
  type :: k
    integer :: a
    integer :: b
  end type k
end module m_r18_k

subroutine r18_imp_arr_param(ka, lc, c1, c2, s)
  implicit double precision (a-h)
  implicit character(len=5) (c)
  dimension a(3), c(2)
  parameter (a = [1, 2, 3])
  parameter (c = ['ab', 'cd'])
  integer, intent(out) :: ka, lc
  character(len=5), intent(out) :: c1, c2
  double precision, intent(out) :: s
  ka = kind(a)
  lc = len(c)
  c1 = c(1)
  c2 = c(2)
  s = sum(a)
end subroutine r18_imp_arr_param

subroutine r18_host_use_shadow(res_a, res_b)
  implicit none
  integer, parameter :: k(2) = [10, 20]
  integer, intent(out) :: res_a, res_b
  call run_inner()
contains
  function mk_k() result(r)
    use m_r18_k, only: k
    type(k) :: r
    r%a = 31
    r%b = 42
  end function mk_k

  subroutine run_inner()
    use m_r18_k, only: k
    type(k) :: v
    v = mk_k()
    res_a = v%a
    res_b = v%b
  end subroutine run_inner
end subroutine r18_host_use_shadow

program r18_all
  use m_r18_ops
  use ieee_arithmetic
  implicit none
  complex(4), parameter :: ez4(0) = (/ complex(4) :: /)
  complex(8), parameter :: ez8(0) = (/ complex(8) :: /)
  integer, parameter :: a0(0:2) = [10, 20, 30]
  integer, parameter :: b0(3) = a0 + 1
  integer, parameter :: c0(3) = -a0
  complex, parameter :: z0(3) = cmplx(a0, a0 + 1)
  integer, parameter :: m0(3) = merge(a0, a0 * 2, [.true., .false., .true.])
  character(len=4), parameter :: rp(2) = reshape(['abcd'], [2], pad=['x'])
  integer(1), parameter :: i1_min = -127_1 - 1_1
  integer(1), parameter :: i1_abs = abs(i1_min)
  real(4), parameter :: ca4 = abs((1.0_4, 2.0_4))
  type(vec_t), parameter :: v0 = vec_t(1)
  type(vec_t), parameter :: ev(0) = reshape([vec_t(1)], [0])
  type(vec_t) :: v1
  integer :: ka, lc, ra, rb, u, ios, v1i, v2i, v3i
  double precision :: ssum
  character(len=5) :: ic1, ic2
  character(len=16) :: l1, l2, l3
  character(len=3) :: aw1, aw2
  character(len=4) :: ib4
  character(len=1) :: ib1
  real(4) :: cs4
  real(8) :: cs8
  logical :: ex

  ! 1. Empty COMPLEX(4)/(8) array math preserves Complex kind.
  if (kind(sqrt(ez4)) /= 4 .or. kind(aimag(sqrt(ez4))) /= 4 .or. kind(exp(ez4)) /= 4) stop 1
  if (kind(log(ez4)) /= 4 .or. kind(sin(ez4)) /= 4 .or. kind(cos(ez4)) /= 4) stop 2
  if (kind(sqrt(ez8)) /= 8 .or. kind(aimag(sqrt(ez8))) /= 8) stop 3

  ! 2. UnaryOp::Plus and empty-array OPERATOR(==) respect user interfaces on PARAMETER derived types.
  v1 = +v0
  if (v1%x /= 101) stop 4
  if (ev == ev) stop 5

  ! 3. BLOCK local derived var with ALLOCATABLE components initialized via StructCtor.
  block
    type(abox_t) :: bx = abox_t([10, 20, 30], 'hello')
    if (.not. allocated(bx%v) .or. size(bx%v) /= 3 .or. bx%v(2) /= 20) stop 6
    if (.not. allocated(bx%s) .or. len(bx%s) /= 5 .or. bx%s /= 'hello') stop 7
  end block

  ! 4. Implicit F77 PARAMETER arrays preserve implicit element type and CHAR len.
  call r18_imp_arr_param(ka, lc, ic1, ic2, ssum)
  if (ka /= 8 .or. lc /= 5 .or. ic1 /= 'ab   ' .or. ic2 /= 'cd   ' .or. abs(ssum - 6.0d0) > 1.0d-12) stop 8

  ! 5. 1-based bounds on constant array ops, RESHAPE PAD coercion, narrow ABS, f32 complex ABS.
  if (lbound(a0 + 1, 1) /= 1 .or. lbound(-a0, 1) /= 1) stop 9
  if (lbound(cmplx(a0, a0 + 1), 1) /= 1 .or. lbound(merge(a0, a0, [.true., .false., .true.]), 1) /= 1) stop 10
  if (b0(1) /= 11 .or. c0(3) /= -30 .or. abs(aimag(z0(2)) - 21.0) > 1.0e-5 .or. m0(2) /= 40) stop 11
  if (len(rp(2)) /= 4 .or. rp(2) /= 'x   ') stop 12
  if (kind(i1_abs) /= 1 .or. i1_abs /= -128_1) stop 13
  if (abs(ca4 - abs(cmplx(1.0_4, 2.0_4, 4))) > 1.0e-6_4) stop 14

  ! 6. IEEE_COPY_SIGN result kind matches X (first argument), not Y.
  cs4 = ieee_copy_sign(2.0_4, -3.0_8)
  cs8 = ieee_copy_sign(2.0_8, -3.0_4)
  if (kind(ieee_copy_sign(2.0_4, -3.0_8)) /= 4 .or. abs(cs4 + 2.0_4) > 1.0e-6_4) stop 15
  if (kind(ieee_copy_sign(2.0_8, -3.0_4)) /= 8 .or. abs(cs8 + 2.0_8) > 1.0e-12_8) stop 16

  ! 7. Internal function USE shadowing host PARAMETER with derived TYPE agrees on return ABI.
  call r18_host_use_shadow(ra, rb)
  if (ra /= 31 .or. rb /= 42) stop 17

  ! 8. OPEN(..., POSITION='APPEND'): BACKSPACE, REWIND+WRITE overwrite, ACTION='READ' missing & EOF.
  open(newunit=u, file='/tmp/badc_r18_app.txt', status='replace')
  write(u, '(A)') 'first'
  write(u, '(A)') 'second'
  close(u)

  open(newunit=u, file='/tmp/badc_r18_app.txt', status='old', position='append', iostat=ios)
  if (ios /= 0) stop 18
  backspace(u)
  read(u, '(A)') l1
  if (trim(l1) /= 'second') stop 19
  write(u, '(A)') 'third'
  rewind(u)
  write(u, '(A)') 'HEAD!'
  rewind(u)
  read(u, '(A)') l1
  read(u, '(A)') l2
  read(u, '(A)') l3
  close(u)
  if (trim(l1) /= 'HEAD!' .or. trim(l2) /= 'second' .or. trim(l3) /= 'third') stop 20

  open(newunit=u, file='/tmp/badc_r18_noexist.txt', action='read', position='append', iostat=ios)
  if (ios == 0) stop 21
  inquire(file='/tmp/badc_r18_noexist.txt', exist=ex)
  if (ex) stop 22

  open(newunit=u, file='/tmp/badc_r18_app.txt', status='old', action='read', position='append', iostat=ios)
  if (ios /= 0) stop 23
  read(u, '(A)', iostat=ios) l1
  if (ios >= 0) stop 24
  backspace(u)
  read(u, '(A)', iostat=ios) l1
  close(u, status='delete')
  if (ios /= 0 .or. trim(l1) /= 'third') stop 25

  ! 9. Direct READ <-> WRITE switching on update streams (formatted and unformatted).
  open(newunit=u, status='scratch')
  write(u, '(A)') 'line1'
  write(u, '(A)') 'line2'
  write(u, '(A)') 'line3'
  rewind(u)
  read(u, '(A)') l1
  if (trim(l1) /= 'line1') stop 26
  write(u, '(A)') 'MOD2!'
  read(u, '(A)') l3
  if (trim(l3) /= 'line3') stop 27
  rewind(u)
  read(u, '(A)') l1
  read(u, '(A)') l2
  read(u, '(A)') l3
  close(u)
  if (trim(l1) /= 'line1' .or. trim(l2) /= 'MOD2!' .or. trim(l3) /= 'line3') stop 28

  open(newunit=u, status='scratch', form='unformatted')
  write(u) 11, 22, 33
  rewind(u)
  read(u) v1i
  if (v1i /= 11) stop 29
  write(u) 99
  read(u) v3i
  if (v3i /= 33) stop 30
  rewind(u)
  read(u) v1i, v2i, v3i
  close(u)
  if (v1i /= 11 .or. v2i /= 99 .or. v3i /= 33) stop 31

  ! 10. Formatted Aw short-record padding before rightmost-len slice (external and internal).
  open(newunit=u, status='scratch')
  write(u, '(A)') 'ABCD'
  write(u, '(A)') 'A'
  rewind(u)
  read(u, '(A5)') aw1
  read(u, '(A5)') aw2
  close(u)
  if (aw1 /= 'CD ' .or. aw2 /= '   ') stop 32
  ib4 = 'ABCD'
  ib1 = 'A'
  read(ib4, '(A5)') aw1
  read(ib1, '(A5)') aw2
  if (aw1 /= 'CD ' .or. aw2 /= '   ') stop 33

  stop 181
end program r18_all
"#;
    assert_eq!(run_all(src), 181);
}

#[test]
fn adversarial_round19_sema_modfile_and_irgen() {
    // 1. Negative Phase::Sema checks covering all Round 19 diagnostic and type-safety fixes.
    let bad_cases = [
        (
            "r19_bitsize_real_p.f90",
            "program p\n  integer, parameter :: n = bit_size(1.0_8)\n  print *, n\nend program p\n",
        ),
        (
            "r19_bitsize_real_e.f90",
            "program p\n  real(8) :: x = 1.0_8\n  print *, bit_size(x)\nend program p\n",
        ),
        (
            "r19_unk_comp.f90",
            "program p\n  type :: t\n    type(no_such_type) :: x\n  end type t\n  type(t) :: v\n  print *, v%x\nend program p\n",
        ),
        (
            "r19_cyclic_self.f90",
            "program p\n  type :: a\n    type(a) :: self_val\n    integer :: n\n  end type a\n  type(a) :: v\n  print *, v%n\nend program p\n",
        ),
        (
            "r19_cyclic_mutual.f90",
            "program p\n  type :: a\n    type(b) :: xb\n  end type a\n  type :: b\n    type(a) :: xa\n  end type b\n  type(a) :: v\nend program p\n",
        ),
        (
            "r19_dup_comp.f90",
            "program p\n  type :: t\n    integer :: x\n    real :: x\n  end type t\n  type(t) :: v\nend program p\n",
        ),
        (
            "r19_alloc_definit.f90",
            "program p\n  type :: t\n    integer, allocatable :: x(:) = 1\n  end type t\n  type(t) :: v\nend program p\n",
        ),
        (
            "r19_huge_derived.f90",
            "module m\n  type :: big\n    integer :: a(100000000)\n  end type big\nend module m\n",
        ),
        (
            "r19_param_str_int.f90",
            "program p\n  integer, parameter :: x = 'abcd'\n  print *, x\nend program p\n",
        ),
        (
            "r19_param_null_int.f90",
            "program p\n  integer, parameter :: x = null()\n  print *, x\nend program p\n",
        ),
        (
            "r19_param_pad_mismatch.f90",
            "program p\n  integer, parameter :: a(2) = reshape([1], [2], pad=['abcd'])\n  print *, a\nend program p\n",
        ),
        (
            "r19_param_ac_mismatch.f90",
            "program p\n  character(len=4), parameter :: c(2) = (/ character(len=4) :: 1, 2 /)\n  print *, c\nend program p\n",
        ),
        (
            "r19_param_merge_len.f90",
            "program p\n  character(len=4), parameter :: m(2) = merge(['ab', 'cd'], ['wxyz', '1234'], [.true., .false.])\n  print *, m\nend program p\n",
        ),
        (
            "r19_param_neg_reshape.f90",
            "program p\n  integer, parameter :: a(0) = reshape([1, 2], [-1])\n  print *, size(a)\nend program p\n",
        ),
        (
            "r19_dup_mod_var.f90",
            "module m\n  integer :: x\n  real :: x\nend module m\n",
        ),
        (
            "r19_dup_mod_param.f90",
            "module m\n  integer, parameter :: x = 1\n  real :: x\nend module m\n",
        ),
        (
            "r19_iface_dup_type.f90",
            "program p\n  interface\n    subroutine foo(x)\n      type :: t\n        integer :: a\n      end type t\n      type :: t\n        real :: b\n      end type t\n      type(t) :: x\n    end subroutine foo\n  end interface\nend program p\n",
        ),
        (
            "r19_iface_unk_type.f90",
            "program p\n  interface\n    subroutine foo(x)\n      type(no_such_iface_t) :: x\n    end subroutine foo\n  end interface\nend program p\n",
        ),
        (
            "r19_undef_bin_op.f90",
            "program p\n  implicit none\n  integer :: a = 1, b = 2\n  print *, a .nosuchop. b\nend program p\n",
        ),
        (
            "r19_undef_un_op.f90",
            "program p\n  implicit none\n  integer :: a = 1\n  print *, .nosuchop. a\nend program p\n",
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

    // 2. modfile.rs: zero-sized huge-dim array round-trips; private op/assign omitted;
    //    malformed ConstVal::Array/Char/Struct payloads rejected.
    let zero_mod_src = "module m_r19_z\n  integer :: a(300000000, 0)\nend module m_r19_z\n";
    let zf = parse(zero_mod_src, SourceForm::Free).expect("parse zero_mod_src");
    let (_, zmods) = analyze_units(
        &[SourceUnit {
            file_name: String::from("r19_z.f90"),
            external_only: false,
            file: zf,
        }],
        SemaOptions::default(),
    )
    .expect("sema zero_mod_src");
    let zenc = crate::fortran::modfile::serialize_mod(&zmods[0]);
    assert!(
        crate::fortran::modfile::deserialize_mod(&zenc).is_some(),
        "zero-sized array with >256M first dim must round-trip in .mod"
    );

    let priv_op_src = r#"
module m_r19_po
  implicit none
  type :: pt
    integer :: x
  end type pt
  private :: operator(+), assignment(=)
  interface operator(+)
    module procedure add_pt
  end interface
  interface assignment(=)
    module procedure set_pt
  end interface
contains
  type(pt) function add_pt(a, b)
    type(pt), intent(in) :: a, b
    add_pt%x = a%x + b%x
  end function add_pt
  subroutine set_pt(a, n)
    type(pt), intent(out) :: a
    integer, intent(in) :: n
    a%x = n
  end subroutine set_pt
end module m_r19_po
"#;
    let pf = parse(priv_op_src, SourceForm::Free).expect("parse priv_op_src");
    let (_, pmods) = analyze_units(
        &[SourceUnit {
            file_name: String::from("r19_po.f90"),
            external_only: false,
            file: pf,
        }],
        SemaOptions::default(),
    )
    .expect("sema priv_op_src");
    let penc = crate::fortran::modfile::serialize_mod(&pmods[0]);
    assert!(
        !penc.contains("\nOP + "),
        "private operator(+) leaked into .mod:\n{penc}"
    );
    assert!(
        !penc.contains("\nASSIGN = "),
        "private assignment(=) leaked into .mod:\n{penc}"
    );

    assert!(
        crate::fortran::modfile::deserialize_mod(
            "!BADC_F90_MOD v1\nMODULE m\nCONST bad A S2000000 1:0 0\n"
        )
        .is_none()
    );
    assert!(
        crate::fortran::modfile::deserialize_mod(
            "!BADC_F90_MOD v1\nMODULE m\nCONST bad A V 1:0 0\n"
        )
        .is_none()
    );
    assert!(
        crate::fortran::modfile::deserialize_mod(
            "!BADC_F90_MOD v1\nMODULE m\nCONST bad A P 1:0 0\n"
        )
        .is_none()
    );

    let src = r#"
module m_r19_fn
  implicit none
contains
  integer(8) function abs(x)
    real(4), intent(in) :: x
    abs = int(x, 8) + 10_8
  end function abs
end module m_r19_fn

module m_r19_bigdef
  implicit none
  type :: bigdef_t
    integer :: a1(65000)=7, a2(65000)=7, a3(65000)=7, a4(65000)=7
    integer :: a5(65000)=7, a6(65000)=7, a7(65000)=7, a8(65000)=7
    integer :: a9(65000)=7, a10(65000)=7, a11(65000)=7, a12(65000)=7
    integer :: a13(65000)=7, a14(65000)=7, a15(65000)=7, a16(65000)=7
    integer :: a17(65000)=7
    character(len=200000) :: tag = 'ok'
    integer :: magic = 42
  end type bigdef_t
  type(bigdef_t) :: g_big
end module m_r19_bigdef

module m_r19_op1
  implicit none
  type :: box_t
    integer :: x
  end type box_t
  private :: operator(+), assignment(=)
  interface operator(+)
    module procedure add_bad
  end interface
  interface assignment(=)
    module procedure set_bad
  end interface
contains
  type(box_t) function add_bad(a, b)
    type(box_t), intent(in) :: a, b
    add_bad%x = -999
  end function add_bad
  subroutine set_bad(a, n)
    type(box_t), intent(out) :: a
    integer, intent(in) :: n
    a%x = -888
  end subroutine set_bad
  integer function use_priv_in_m1(a, b)
    type(box_t), intent(in) :: a, b
    type(box_t) :: t, u
    t = a + b
    u = 5
    use_priv_in_m1 = t%x + u%x
  end function use_priv_in_m1
end module m_r19_op1

module m_r19_op2
  use m_r19_op1, only: box_t
  implicit none
  interface operator(+)
    module procedure add_good
  end interface
  interface assignment(=)
    module procedure set_good
  end interface
contains
  type(box_t) function add_good(a, b)
    type(box_t), intent(in) :: a, b
    add_good%x = a%x + b%x
  end function add_good
  subroutine set_good(a, n)
    type(box_t), intent(out) :: a
    integer, intent(in) :: n
    a%x = n + 10
  end subroutine set_good
end module m_r19_op2

subroutine r19_spec_shadow(sin, ok)
  integer(2), intent(in) :: sin(3)
  integer(kind=kind(sin(1))) :: y
  integer, intent(out) :: ok
  y = sin(1)
  ok = kind(y)
end subroutine r19_spec_shadow

subroutine r19_local_shadow(ok)
  implicit none
  integer, intent(out) :: ok
  integer(2) :: abs(3) = [1_2, 2_2, 3_2]
  if (kind(abs(1)) /= 2) stop 31
  if (bit_size(abs(1)) /= 16) stop 32
  if (huge(abs(1)) /= huge(1_2)) stop 33
  ok = 1
end subroutine r19_local_shadow

subroutine r19_mod_shadow(ok)
  use m_r19_fn
  implicit none
  integer, intent(out) :: ok
  if (kind(abs(1.0_4)) /= 8) stop 34
  ok = 1
end subroutine r19_mod_shadow

program r19_all
  use m_r19_bigdef
  use m_r19_op1
  use m_r19_op2
  implicit none
  character(len=1) :: c1
  character(len=200) :: s200
  character(len=:), allocatable :: ds
  integer, allocatable :: aa(:)
  integer, pointer :: qp(:)
  integer :: u, st, ok, b22(2, 2)
  integer :: a4(4) = [1, 2, 3, 4]
  integer :: sh4(4) = [2, 2, 99, 99]
  integer :: za(100000, 100000, 100000, 100000, 0)
  integer, parameter :: zn = size(za)
  integer(1), parameter :: i1m = -127_1 - 1_1
  logical, parameter :: c_sign = (sign(i1m, 1_1) > 0_1)
  logical, parameter :: c_ich = (ichar(char(200), kind=1) > 0_1)
  real(8), parameter :: c_at2 = atan2(1.0_4, 2.0_4)
  logical, parameter :: c_eq = (16777216.0_4 == 16777217)
  real(4), parameter :: c_add = 16777217 + 1.0_4
  real(8), parameter :: c_clit = real((16777217, 0), 8)
  integer, parameter :: badk = selected_real_kind(100)
  integer, parameter :: c_kc = kind(real(1.0, kind=badk))
  integer(1) :: v1, vi1
  real(4) :: x4, y4, f4
  integer :: i4v
  real(8) :: r_at2
  character(len=16) :: l1, l2
  type(box_t) :: bx1, bx2

  ! 1. Narrow-integer KIND=1 sign-extension across 7 intrinsics + eval_const_rval.
  c1 = char(200)
  s200 = repeat('a', 199) // 'x'
  ds = s200
  allocate(aa(200))
  if (ichar(c1, kind=1) /= -56_1) stop 1
  if (ichar(char(200), kind=1) /= -56_1) stop 2
  if (len(ds, kind=1) /= -56_1) stop 3
  if (len_trim(s200, kind=1) /= -56_1) stop 4
  if (index(s200, 'x', kind=1) /= -56_1) stop 5
  if (scan(s200, 'x', kind=1) /= -56_1) stop 6
  if (verify(s200, 'a', kind=1) /= -56_1) stop 7
  if (size(aa, kind=1) /= -56_1) stop 8
  if (ubound(aa, 1, kind=1) /= -56_1) stop 9
  if (ubound(aa, 1, kind=1) /= ubound(aa, kind=1)(1)) stop 10
  deallocate(aa)

  ! 2. OPEN(..., ACTION='WRITE') + BACKSPACE works without rewinding to byte 0.
  open(newunit=u, file='/tmp/badc_r19_bsw.txt', status='replace', action='write')
  write(u, '(A)') 'first'
  write(u, '(A)') 'second'
  backspace(u)
  write(u, '(A)') 'SECOND'
  close(u)
  open(newunit=u, file='/tmp/badc_r19_bsw.txt', status='old', action='read')
  read(u, '(A)') l1
  read(u, '(A)') l2
  close(u, status='delete')
  if (trim(l1) /= 'first' .or. trim(l2) /= 'SECOND') stop 11

  ! 3. ALLOCATE/DEALLOCATE STAT= checks (already allocated, unallocated, disassociated pointer).
  allocate(aa(3), stat=st)
  if (st /= 0) stop 12
  aa = [10, 20, 30]
  allocate(aa(5), stat=st)
  if (st == 0 .or. size(aa) /= 3 .or. aa(2) /= 20) stop 13
  deallocate(aa, stat=st)
  if (st /= 0 .or. allocated(aa)) stop 14
  deallocate(aa, stat=st)
  if (st == 0) stop 15
  nullify(qp)
  deallocate(qp, stat=st)
  if (st == 0) stop 16
  allocate(qp(2), stat=st)
  if (st /= 0) stop 17
  allocate(qp(4), stat=st)
  if (st /= 0 .or. size(qp) /= 4) stop 18
  deallocate(qp, stat=st)
  if (st /= 0) stop 19

  ! 4. Type-inquiry intrinsics respect local arrays, module functions, and spec-expr dummies.
  call r19_local_shadow(ok)
  if (ok /= 1) stop 20
  call r19_mod_shadow(ok)
  if (ok /= 1) stop 21
  call r19_spec_shadow([1_2, 2_2, 3_2], ok)
  if (ok /= 2) stop 22

  ! 5. Constant-extent array section triplet preserves rank in RESHAPE(..., sh4(1:2)).
  if (size(shape(reshape(a4, sh4(1:2)))) /= 2) stop 23
  b22 = reshape(a4, sh4(1:2))
  if (b22(1, 2) /= 3 .or. b22(2, 2) /= 4) stop 24

  ! 6. Compact derived defaults preserve ALL default initializers on multi-MB derived types.
  if (g_big%a1(1) /= 7 .or. g_big%a17(65000) /= 7 .or. g_big%tag(1:4) /= 'ok  ' .or. g_big%magic /= 42) stop 25

  ! 7. Const-eval parity: narrow SIGN/ICHAR, REAL(4) ATAN2/cmp/add, ComplexLit, negative KIND.
  v1 = i1m
  vi1 = ichar(char(200), kind=1)
  x4 = 1.0_4
  y4 = 2.0_4
  f4 = 16777216.0_4
  i4v = 16777217
  r_at2 = atan2(x4, y4)
  if (c_sign .neqv. (sign(v1, 1_1) > 0_1)) stop 26
  if (c_ich .neqv. (vi1 > 0_1)) stop 27
  if (c_at2 /= r_at2) stop 28
  if (c_eq .neqv. (f4 == i4v)) stop 29
  if (c_add /= (i4v + 1.0_4)) stop 30
  if (c_clit /= real((16777217, 0), 8)) stop 35
  if (c_kc /= kind(real(x4, kind=badk))) stop 36

  ! 8. Zero-sized multi-dim array with huge earlier dims computes SIZE == 0 without overflow.
  if (zn /= 0) stop 37

  ! 9. PRIVATE :: OPERATOR(+) and ASSIGNMENT(=) stay private outside m_r19_op1.
  bx1 = box_t(3) + box_t(4)
  bx2 = 5
  if (bx1%x /= 7 .or. bx2%x /= 15) stop 38
  if (use_priv_in_m1(box_t(1), box_t(2)) /= -1887) stop 39

  stop 191
end program r19_all
"#;
    assert_eq!(run_all(src), 191);
}

#[test]
fn adversarial_round20_sema_modfile_and_irgen() {
    // 1. Negative Phase::Sema checks for Round 20 diagnostics.
    let bad_cases = [
        (
            "r20_param_len_mismatch.f90",
            "program p\n  integer, parameter :: a(3) = [1, 2]\n  print *, size(a)\nend program p\n",
        ),
        (
            "r20_param_shape_mismatch.f90",
            "program p\n  integer, parameter :: b(2, 3) = reshape([1, 2, 3, 4, 5, 6], [3, 2])\n  print *, size(b)\nend program p\n",
        ),
        (
            "r20_param_rank_mismatch.f90",
            "program p\n  integer, parameter :: c(2, 2) = [1, 2, 3, 4]\n  print *, size(c)\nend program p\n",
        ),
        (
            "r20_param_nonconst_dim.f90",
            "subroutine s(n)\n  integer, intent(in) :: n\n  integer, parameter :: a(n) = [1, 2]\n  print *, size(a)\nend subroutine s\n",
        ),
        (
            "r20_struct_ctor_arr_mismatch.f90",
            "program p\n  type :: t\n    integer :: a(3)\n  end type t\n  type(t), parameter :: x = t([1, 2])\n  print *, x%a(1)\nend program p\n",
        ),
        (
            "r20_priv_plus.f90",
            "module m\n  type :: box\n    integer :: x\n  end type box\n  private :: operator(+)\n  interface operator(+)\n    module procedure add_box\n  end interface\ncontains\n  type(box) function add_box(a, b)\n    type(box), intent(in) :: a, b\n    add_box%x = a%x + b%x\n  end function add_box\nend module m\nprogram p\n  use m\n  type(box) :: a, b, c\n  a = box(1); b = box(2)\n  c = a + b\nend program p\n",
        ),
        (
            "r20_priv_assign.f90",
            "module m\n  type :: box\n    integer :: x\n  end type box\n  private :: assignment(=)\n  interface assignment(=)\n    module procedure set_box\n  end interface\ncontains\n  subroutine set_box(a, n)\n    type(box), intent(out) :: a\n    integer, intent(in) :: n\n    a%x = n\n  end subroutine set_box\nend module m\nprogram p\n  use m\n  type(box) :: c\n  c = 5\nend program p\n",
        ),
        (
            "r20_cmplx_lt.f90",
            "program p\n  complex :: z1 = (1.0, 2.0), z2 = (3.0, 4.0)\n  print *, z1 < z2\nend program p\n",
        ),
        (
            "r20_char_add.f90",
            "program p\n  print *, 'a' + 'b'\nend program p\n",
        ),
        (
            "r20_bad_unary.f90",
            "program p\n  print *, -'abc'\nend program p\n",
        ),
        (
            "r20_bad_assign_char_int.f90",
            "program p\n  integer :: n\n  n = 'hello'\nend program p\n",
        ),
        (
            "r20_mutate_param.f90",
            "program p\n  integer, parameter :: k = 5\n  k = 10\nend program p\n",
        ),
        (
            "r20_do_param.f90",
            "program p\n  integer, parameter :: k = 5\n  do k = 1, 3\n    print *, k\n  end do\nend program p\n",
        ),
        (
            "r20_mutate_param_arr.f90",
            "program p\n  integer, parameter :: a(2) = [1, 2]\n  a(1) = 9\nend program p\n",
        ),
        (
            "r20_mutate_block_param_modvar.f90",
            "module m\n  integer :: g = 1\nend module m\nprogram p\n  use m\n  block\n    integer, parameter :: g = 5\n    g = 10\n  end block\nend program p\n",
        ),
        (
            "r20_alloc_val_init.f90",
            "program p\n  integer, allocatable :: a(:) = [1, 2]\n  print *, allocated(a)\nend program p\n",
        ),
        (
            "r20_ptr_val_init.f90",
            "program p\n  integer, pointer :: q = 5\n  print *, associated(q)\nend program p\n",
        ),
        (
            "r20_mod_alloc_init.f90",
            "module m\n  integer, allocatable :: a(:) = [1, 2]\nend module m\n",
        ),
        (
            "r20_block_ptr_init.f90",
            "program p\n  block\n    integer, pointer :: q = 5\n    print *, associated(q)\n  end block\nend program p\n",
        ),
        (
            "r20_nonptr_arrow_init.f90",
            "program p\n  integer :: x => null()\n  print *, x\nend program p\n",
        ),
        (
            "r20_bad_fn_ret.f90",
            "program p\n  print *, f()\ncontains\n  type(no_such_r20_t) function f()\n    f = 1\n  end function f\nend program p\n",
        ),
        (
            "r20_bad_ac_type.f90",
            "program p\n  print *, [type(no_such_r20_t) :: 1, 2]\nend program p\n",
        ),
        (
            "r20_bad_implicit_type.f90",
            "program p\n  implicit type(no_such_r20_t) (a-z)\n  integer :: x\n  x = 1\nend program p\n",
        ),
        (
            "r20_bad_iface_use.f90",
            "program p\n  interface\n    subroutine s()\n      use no_such_mod_r20\n    end subroutine s\n  end interface\nend program p\n",
        ),
        (
            "r20_bad_iface_f77_param.f90",
            "program p\n  interface\n    subroutine s(x)\n      integer :: n\n      parameter (p = n)\n      integer :: x(p)\n    end subroutine s\n  end interface\nend program p\n",
        ),
        (
            "r20_bad_iface_ret.f90",
            "program p\n  interface\n    type(no_such_r20_t) function g()\n    end function g\n  end interface\nend program p\n",
        ),
        (
            "r20_bad_proc_ret_type.f90",
            "program p\n  procedure(type(no_such_r20_t)) :: g\nend program p\n",
        ),
        (
            "r20_bad_mod_proc_ret_type.f90",
            "module m\n  procedure(type(no_such_r20_t)) :: g\nend module m\n",
        ),
        (
            "r20_dup_mod_f77_param.f90",
            "module m\n  parameter (p = 1)\n  parameter (p = 2)\nend module m\n",
        ),
        (
            "r20_dup_mod_f77_param_ty.f90",
            "module m\n  integer :: p\n  real :: p\n  parameter (p = 1)\nend module m\n",
        ),
        (
            "r20_mod_f77_param_init.f90",
            "module m\n  integer :: p = 1\n  parameter (p = 2)\nend module m\n",
        ),
        (
            "r20_mod_type_var_collide.f90",
            "module m\n  type :: t\n    integer :: x\n  end type t\n  integer :: t\nend module m\n",
        ),
        (
            "r20_member_non_derived.f90",
            "program p\n  integer :: x = 5\n  print *, x%bogus\nend program p\n",
        ),
        (
            "r20_substr_non_char.f90",
            "program p\n  print *, f()(1:1)\ncontains\n  integer function f()\n    f = 42\n  end function f\nend program p\n",
        ),
        (
            "r20_block_type_shadow_var_types.f90",
            "program p\n  character(len=5) :: box(3)\n  block\n    type :: box\n      integer :: v\n    end type box\n    integer, parameter :: n = len(box(1))\n    print *, n\n  end block\nend program p\n",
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

    // 2. Derived-type error inside a subprogram must be reported once (not duplicated by sig pass).
    let single_err_src = "subroutine s()\n  type :: t\n    integer :: a\n    real :: a\n  end type t\nend subroutine s\n";
    let sf = parse(single_err_src, SourceForm::Free).expect("parse single_err_src");
    let serr = analyze_units(
        &[SourceUnit {
            file_name: String::from("r20_single_err.f90"),
            external_only: false,
            file: sf,
        }],
        SemaOptions::default(),
    )
    .expect_err("duplicate field must fail sema");
    assert_eq!(serr.len(), 1, "expected 1 error, got {serr:?}");

    // 3. Crafted .mod files with cyclic-by-value derived types must be rejected by deserialize_mod
    //    and by import_external_module.
    let self_cycle_mod =
        "!BADC_F90_MOD v1\nMODULE evil\nTYPE 0 a 0 0 evil a\nFIELD self_f 0 0 T0\nENDTYPE\n";
    assert!(
        crate::fortran::modfile::deserialize_mod(self_cycle_mod).is_none(),
        "self-cyclic .mod type must be rejected"
    );
    let mut_cycle_mod = "!BADC_F90_MOD v1\nMODULE evil2\nTYPE 0 a 0 0 evil2 a\nFIELD fb 0 0 T1\nENDTYPE\nTYPE 1 b 0 0 evil2 b\nFIELD fa 0 0 T0\nENDTYPE\n";
    assert!(
        crate::fortran::modfile::deserialize_mod(mut_cycle_mod).is_none(),
        "mutually-cyclic .mod types must be rejected"
    );
    // Also verify import_external_module rejects an in-memory cyclic ModuleInterface.
    let mut bad_iface = crate::fortran::sema::ModuleInterface {
        name: String::from("evil_mem"),
        ..Default::default()
    };
    bad_iface.derived_types.insert(
        String::from("cyc"),
        crate::fortran::types::DerivedType {
            id: crate::fortran::types::DerivedId(0),
            name: String::from("cyc"),
            module: Some(String::from("evil_mem")),
            fields: alloc::vec![crate::fortran::types::DerivedField {
                name: String::from("me"),
                ty: crate::fortran::types::FType::scalar(crate::fortran::types::BaseType::Derived(
                    crate::fortran::types::DerivedId(0),
                )),
                is_allocatable: false,
                is_pointer: false,
                offset: 0,
                size: 0,
                default_init: None,
            }],
            size: 0,
            align: 1,
            is_sequence: false,
            bind_c: false,
        },
    );
    let use_bad = parse(
        "program p\n  use evil_mem\nend program p\n",
        SourceForm::Free,
    )
    .unwrap();
    let mut opts = SemaOptions::default();
    opts.external_modules.push(bad_iface);
    let ierr = analyze_units(
        &[SourceUnit {
            file_name: String::from("r20_imp_cyc.f90"),
            external_only: false,
            file: use_bad,
        }],
        opts,
    )
    .expect_err("importing cyclic derived type must fail sema");
    assert!(ierr.iter().any(|d| d.phase == Phase::Sema));

    // 4. Runtime execution across native -O --verify-ssa, JIT, and --interp.
    let src = r#"
subroutine r20_spec_sec(k, out_n)
  implicit none
  integer, intent(in) :: k
  integer, intent(out) :: out_n
  integer :: a(10)
  integer :: b(size(a(1:k)))
  out_n = size(b)
end subroutine r20_spec_sec

function r20_mk_arr() result(r)
  implicit none
  integer, allocatable :: r(:)
  allocate(r(4))
  r = [10, 20, 30, 40]
end function r20_mk_arr

program r20_all
  implicit none
  interface
    function r20_mk_arr() result(r)
      integer, allocatable :: r(:)
    end function r20_mk_arr
  end interface
  integer :: a(4) = [10, 20, 30, 40]
  integer :: a10(10), m(3, 4), idx(0:1)
  integer :: b1(1), b2(2), out_n
  integer, parameter :: n1 = size(a10(1:5))
  integer, parameter :: n2 = size(m(:, 1))
  integer, parameter :: n3 = size(m(1, :), 1)
  integer, parameter :: n4 = size(a([1, 3]))
  integer, parameter :: n5 = size(a(::-1))
  integer, parameter :: n6 = size(a(4::-1))
  integer, parameter :: n7 = size(a(:1:-1))
  integer, parameter :: n8 = size(a(2::-1))
  integer, parameter :: z_ord(10000000000_8, 10000000000_8, 0) = &
      reshape([1], [10000000000_8, 10000000000_8, 0_8], order=[1, 2, 3])
  character(len=5) :: box(3)

  ! 1. Constant section sizing (infer_expr_type + vector subscript + runtime spec section).
  if (n1 /= 5 .or. n2 /= 3 .or. n3 /= 4 .or. n4 /= 2) stop 1
  if (n5 /= 0 .or. n6 /= 1 .or. n7 /= 1 .or. n8 /= 0) stop 2
  call r20_spec_sec(4, out_n)
  if (out_n /= 4) stop 3

  ! 2. RESHAPE with ORDER= and zero extent does not overflow.
  if (size(z_ord) /= 0) stop 4

  ! 3. ISO Fortran omitted triplet bounds on negative stride + vector-subscript lbound == 1.
  if (size(a(::-1)) /= 0) stop 5
  if (size(a(4::-1)) /= 1) stop 6
  b1 = a(4::-1)
  if (b1(1) /= 40) stop 7
  if (size(a(:1:-1)) /= 1) stop 8
  b1 = a(:1:-1)
  if (b1(1) /= 10) stop 9
  if (size(a(2::-1)) /= 0) stop 10
  idx(0) = 4
  idx(1) = 2
  if (lbound(a(idx), 1) /= 1 .or. ubound(a(idx), 1) /= 2) stop 11
  b2 = a(idx)
  if (b2(1) /= 40 .or. b2(2) /= 20) stop 12

  ! 4. Non-CHARACTER array function slice `f()(2:3)` routes to ArraySection.
  b2 = r20_mk_arr()(2:3)
  if (b2(1) /= 20 .or. b2(2) /= 30) stop 13

  ! 5. BLOCK TypeDef shadowing outer array does not leak outer var_types.
  box = 'hello'
  block
    type :: box
      integer :: v
    end type box
    type(box) :: bx
    bx = box(77)
    if (bx%v /= 77) stop 14
  end block
  if (len(box(1)) /= 5) stop 15

  stop 201
end program r20_all
"#;
    assert_eq!(run_all(src), 201);
}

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
    use super::modfile::deserialize_mod;
    use super::parser::parse;
    use super::sema::{SemaOptions, SourceUnit, analyze_units};
    use super::token::SourceForm;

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

#[test]
fn adversarial_round27_sema_modfile_and_irgen() {
    let invalid_cases = [
        // P2-2: BIND(C) on internal subprogram, local/block TypeDecl, multi-entity NAME=.
        "program p\n  call inner()\ncontains\n  subroutine inner() bind(c)\n  end subroutine\nend program\n",
        "program p\n  integer, bind(c, name='bad label!') :: x\nend program\n",
        "program p\n  block\n    integer, bind(c) :: x\n  end block\nend program\n",
        "module m\n  use iso_c_binding\n  integer(c_int), bind(c, name='dup') :: a, b\nend module\n",
        "module m\n  procedure(), pointer, bind(c, name='dup') :: f, g\nend module\n",
        // P2-3: forbidden inline attrs on BLOCK TypeDecl.
        "program p\n  block\n    integer, intent(in) :: a\n  end block\nend program\n",
        "program p\n  block\n    integer, optional :: b\n  end block\nend program\n",
        "program p\n  block\n    integer, value :: c\n  end block\nend program\n",
        // P2-4: MODULE EXTERNAL attr conflicts and EXTERNAL+POINTER on dummy/result.
        "module m\n  integer, external, dimension(3) :: f\nend module\n",
        "module m\n  integer, external, allocatable :: f\nend module\n",
        "module m\n  integer, external, pointer :: f\nend module\n",
        "module m\n  integer, dimension(4) :: f\n  external :: f\nend module\n",
        "subroutine s(f)\n  external :: f\n  pointer :: f\nend subroutine\n",
        "function g() result(r)\n  external :: r\n  pointer :: r\nend function\n",
        // P2-5: statement function called with wrong arity.
        "program p\n  integer :: f, x\n  f(x) = x + 1\n  print *, f(1, 2)\nend program\n",
        // P2-7: DIGITS/MINEXPONENT/MAXEXPONENT on COMPLEX and inquiry arity/keywords.
        "program p\n  integer, parameter :: d = digits((1.0, 2.0))\nend program\n",
        "program p\n  integer, parameter :: d = minexponent((1.0, 2.0))\nend program\n",
        "program p\n  integer, parameter :: d = maxexponent((1.0, 2.0))\nend program\n",
        "program p\n  integer, parameter :: h = huge(1, 2)\nend program\n",
        "program p\n  integer, parameter :: h = huge(bogus=1)\nend program\n",
        "program p\n  print *, selected_int_kind(9, 1)\nend program\n",
        "program p\n  print *, selected_real_kind(bogus=9)\nend program\n",
        "program p\n  print *, ieee_support_nan(1, 2)\nend program\n",
        "program p\n  print *, ieee_support_nan('bad')\nend program\n",
        // P2-8: WRITE/READ/PRINT UNIT, REC, FMT, and vector-subscripted internal file.
        "program p\n  write(unit=.true., *) 1\nend program\n",
        "program p\n  write(unit=1.5, *) 1\nend program\n",
        "program p\n  integer :: a(2) = [1, 2]\n  write(unit=a, *) 1\nend program\n",
        "program p\n  write(10, rec='abc') 1\nend program\n",
        "program p\n  print 1.5, 42\nend program\n",
        "program p\n  write(*, .true.) 42\nend program\n",
        "program p\n  character(len=8) :: c(3)\n  integer :: idx(2) = [3, 1]\n  write(c(idx), *) 42\nend program\n",
        "program p\n  character(len=8) :: c(3) = '1'\n  integer :: idx(2) = [3, 1], x\n  read(c(idx), *) x\nend program\n",
        // P2-9: EntityInit::DataVals validation in MODULE, procedure, and BLOCK.
        "program p\n  integer :: n = 3\n  integer :: a / n /\nend program\n",
        "program p\n  integer :: b / 'hello' /\nend program\n",
        "program p\n  integer :: c / 1, 2, 3 /\nend program\n",
        "program p\n  integer :: a(3) / 1, 2 /\nend program\n",
        "module m\n  integer :: a / 'bad' /\nend module\n",
        "program p\n  block\n    integer :: c / 1, 2 /\n  end block\nend program\n",
        // P2-10: intrinsic arg presence and type checks.
        "program p\n  print *, sqrt(4)\nend program\n",
        "program p\n  print *, sin(1)\nend program\n",
        "program p\n  print *, mod('a', 'b')\nend program\n",
        "program p\n  print *, adjustl(42)\nend program\n",
        "program p\n  print *, conjg(1.0)\nend program\n",
        "program p\n  print *, cmplx((1.0, 2.0), 3.0)\nend program\n",
        "program p\n  complex, parameter :: z = cmplx((1.0, 2.0), 3.0)\nend program\n",
        "program p\n  print *, sin()\nend program\n",
        "program p\n  print *, mod(5)\nend program\n",
        "program p\n  print *, len()\nend program\n",
        "program p\n  print *, iand()\nend program\n",
        "program p\n  print *, atan2(1.0)\nend program\n",
        // P2-11: const_eval 0**(-1), const array index kw, RESHAPE PAD/SHAPE/ORDER.
        "program p\n  integer, parameter :: x = 0 ** (-1)\nend program\n",
        "program p\n  integer, parameter :: a(2) = [10, 20], x = a(bogus=1)\nend program\n",
        "program p\n  integer, parameter :: r(2, 2) = reshape([1, 2], [2, 2], pad=9)\nend program\n",
        "program p\n  integer, parameter :: r(2) = reshape([1, 2], [2], pad=['bad'])\nend program\n",
        "program p\n  integer, parameter :: s(1, 1) = reshape([2], [1, 1])\n  integer, parameter :: r(2) = reshape([1, 2], s)\nend program\n",
        // P2-12: assumed-size arrays in forbidden whole-array/shape/size/ubound contexts.
        "subroutine s(a)\n  integer :: a(*)\n  print *, shape(a)\nend subroutine\n",
        "subroutine s(a)\n  integer :: a(*)\n  print *, size(a)\nend subroutine\n",
        "subroutine s(a)\n  integer :: a(3, *)\n  print *, size(a, 2)\nend subroutine\n",
        "subroutine s(a)\n  integer :: a(*)\n  print *, ubound(a)\nend subroutine\n",
        "subroutine s(a)\n  integer :: a(3, *)\n  print *, ubound(a, 2)\nend subroutine\n",
        "subroutine s(a)\n  integer :: a(*)\n  print *, sum(a)\nend subroutine\n",
        "subroutine s(a)\n  integer :: a(*)\n  a = 1\nend subroutine\n",
        "subroutine s(a)\n  integer :: a(*)\n  print *, a\nend subroutine\n",
        "subroutine s(a)\n  integer :: a(*)\n  print *, a(1:)\nend subroutine\n",
        "module m\ncontains\n  subroutine take_as(x)\n    integer :: x(:)\n  end subroutine\n  subroutine s(a)\n    integer :: a(*)\n    call take_as(a)\n  end subroutine\nend module\n",
        // P2-13: subscripts on scalar variables in DATA and EQUIVALENCE.
        "program p\n  integer :: a\n  data a(1, 2) / 5 /\nend program\n",
        "program p\n  integer :: a, b\n  equivalence (a(99), b)\nend program\n",
        // P2-14a & 14b: INTENT/OPTIONAL/VALUE on non-dummies; (p) in defined operator.
        "module m\n  integer, intent(in) :: x\nend module\n",
        "module m\n  integer :: y\n  optional :: y\nend module\n",
        "module m\n  integer, value :: z\nend module\n",
        "program p\n  integer, intent(in) :: x\nend program\n",
        "function f() result(r)\n  integer, optional :: r\n  r = 1\nend function\n",
        "module m\n  type :: box\n    integer :: v\n  end type\n  interface operator(.peek.)\n    module procedure peek_p\n  end interface\ncontains\n  integer function peek_p(p)\n    type(box), pointer, intent(in) :: p\n    peek_p = p%v\n  end function\nend module\nprogram p\n  use m\n  type(box), target :: b = box(5)\n  type(box), pointer :: bp\n  bp => b\n  print *, .peek. (bp)\nend program\n",
    ];
    for (idx, src) in invalid_cases.iter().enumerate() {
        assert!(
            compile_source(src).is_err(),
            "round 27 invalid case #{idx} unexpectedly compiled:\n{src}"
        );
    }

    // P2-6: crafted .mod validation rejections.
    let bad_mods = [
        // Duplicate dummy param names.
        "!BADC_F90_MOD v1\nMODULE m_dup\nIMPLICIT NONE\nPROC f f __m_dup_MOD_f F 0 0 1 0 0 r I4\nPARAM x 0 0 0 0 0 - I4\nPARAM x 0 0 0 0 0 - I4\nENDPROC\n",
        // Function RESULT collides with dummy param.
        "!BADC_F90_MOD v1\nMODULE m_res\nIMPLICIT NONE\nPROC f f __m_res_MOD_f F 0 0 1 0 0 x I4\nPARAM x 0 0 0 0 0 - I4\nENDPROC\n",
        // Unknown param_char_lens key.
        "!BADC_F90_MOD v1\nMODULE m_cl\nIMPLICIT NONE\nPROC f f __m_cl_MOD_f S 0 0 1 0 0 - V\nPARAM x 0 0 0 0 0 - I4\nPCHAR ghost C 5\nENDPROC\n",
        // Non-allocatable non-pointer dummy with ArrayKind::Deferred.
        "!BADC_F90_MOD v1\nMODULE m_def\nIMPLICIT NONE\nPROC f f __m_def_MOD_f S 0 0 1 0 0 - V\nPARAM x 0 0 0 0 0 - I4 D(:)\nENDPROC\n",
        // ArrayKind::Deferred with explicit lower bound.
        "!BADC_F90_MOD v1\nMODULE m_lb\nIMPLICIT NONE\nVAR v __m_lb_MOD_v 1 0 I4 D(:2)\n",
        // ConstVal::Array of Character(Const(4)) with 2-byte Char element.
        "!BADC_F90_MOD v1\nMODULE m_ch\nIMPLICIT NONE\nCONST c A C4 1 1:1 1 C 2 4142\n",
    ];
    for (idx, text) in bad_mods.iter().enumerate() {
        assert!(
            modfile::deserialize_mod(text).is_none(),
            "round 27 crafted .mod #{idx} should be rejected"
        );
    }

    // Runtime execution verifying P3-1..P3-6 and P2-1/P2-3/P2-10/P2-11/P2-12/P2-14c.
    let exec_src = r#"
module r27_u1
  implicit none
  integer, parameter :: shared_x = 10
end module r27_u1

module r27_u2
  implicit none
  integer :: shared_x = 20
end module r27_u2

module r27_mod
  implicit none

  type :: r27_box
    integer, allocatable :: v(:)
  end type r27_box

  type :: r27_cell
    integer :: flag = -1
    integer :: val = 0
  end type r27_cell

  interface assignment(=)
    module procedure assign_cell_char, assign_cell_int
  end interface assignment(=)

contains
  pure subroutine assign_cell_char(lhs, rhs)
    type(r27_cell), intent(out) :: lhs
    character(len=*), optional, intent(in) :: rhs
    if (present(rhs)) then
      lhs%flag = 1
      lhs%val = len(rhs)
    else
      lhs%flag = 0
      lhs%val = -5
    end if
  end subroutine assign_cell_char

  pure subroutine assign_cell_int(lhs, rhs)
    type(r27_cell), intent(out) :: lhs
    integer, optional, intent(in) :: rhs
    if (present(rhs)) then
      lhs%flag = 2
      lhs%val = rhs
    else
      lhs%flag = 0
      lhs%val = -9
    end if
  end subroutine assign_cell_int

  ! P3-1: unspecified-INTENT readers and parenthesized (a) actual.
  subroutine inner_unspec(x, s)
    integer :: x(3)
    integer, intent(out) :: s
    s = sum(x)
  end subroutine inner_unspec

  subroutine outer_ro_unspec(a, s)
    integer, intent(in) :: a(:)
    integer, intent(out) :: s
    call inner_unspec(a, s)
  end subroutine outer_ro_unspec

  subroutine add_to_unspec(dst, src)
    integer :: dst(3), src(3)
    dst = dst + src
  end subroutine add_to_unspec

  subroutine inner_box_unspec(b, s)
    type(r27_box) :: b(2)
    integer, intent(out) :: s
    s = sum(b(1)%v) + sum(b(2)%v)
  end subroutine inner_box_unspec

  subroutine outer_box_unspec(b, s)
    type(r27_box), intent(in) :: b(:)
    integer, intent(out) :: s
    call inner_box_unspec(b, s)
  end subroutine outer_box_unspec

  ! P3-3a/b/c: ALLOCATABLE-returning functions (deferred char, const char, scalar, complex, derived, array).
  pure function make_def_char(k) result(r)
    integer, intent(in) :: k
    character(len=:), allocatable :: r
    if (k > 0) r = 'hi!'
  end function make_def_char

  pure function make_c5(ok) result(r)
    logical, intent(in) :: ok
    character(len=5), allocatable :: r
    if (ok) r = 'hello'
  end function make_c5

  pure function make_int(ok, v) result(r)
    logical, intent(in) :: ok
    integer, intent(in) :: v
    integer, allocatable :: r
    if (ok) r = v
  end function make_int

  function make_cmplx8(ok) result(r)
    logical, intent(in) :: ok
    complex(8), allocatable :: r
    if (ok) r = (3.0_8, 4.0_8)
  end function make_cmplx8

  function make_box_alloc(ok) result(r)
    logical, intent(in) :: ok
    type(r27_box), allocatable :: r
    if (ok) then
      allocate(r)
      allocate(r%v(2))
      r%v = [7, 8]
    end if
  end function make_box_alloc

  function make_alloc_arr(ok) result(r)
    logical, intent(in) :: ok
    integer, allocatable :: r(:)
    if (ok) r = [10, 20, 30]
  end function make_alloc_arr

  elemental subroutine set_opt_char(y, s)
    integer, intent(out) :: y
    character(len=*), intent(in), optional :: s
    if (present(s)) then
      y = 10 + len(s)
    else
      y = -1
    end if
  end subroutine set_opt_char

  elemental integer function get_opt_char(x, s)
    integer, intent(in) :: x
    character(len=*), intent(in), optional :: s
    if (present(s)) then
      get_opt_char = x + len(s)
    else
      get_opt_char = -x
    end if
  end function get_opt_char

  elemental integer function add_opt_int(opt_a, b)
    integer, intent(in), optional :: opt_a
    integer, intent(in) :: b
    if (present(opt_a)) then
      add_opt_int = opt_a + b
    else
      add_opt_int = -b
    end if
  end function add_opt_int

  integer function check_opt_c5(s)
    character(len=*), intent(in), optional :: s
    if (present(s)) then
      check_opt_c5 = len(s) * 10 + ichar(s(1:1))
    else
      check_opt_c5 = -2
    end if
  end function check_opt_c5

  integer function check_opt_int(x)
    integer, intent(in), optional :: x
    if (present(x)) then
      check_opt_int = x
    else
      check_opt_int = -3
    end if
  end function check_opt_int

  integer function check_alloc_in_int(x)
    integer, allocatable, intent(in) :: x
    if (allocated(x)) then
      check_alloc_in_int = x + 1
    else
      check_alloc_in_int = -4
    end if
  end function check_alloc_in_int

  integer function check_opt_cmplx8(z)
    complex(8), intent(in), optional :: z
    if (present(z)) then
      check_opt_cmplx8 = int(real(z)) * 10 + int(aimag(z))
    else
      check_opt_cmplx8 = -5
    end if
  end function check_opt_cmplx8

  integer function check_opt_box(b)
    type(r27_box), intent(in), optional :: b
    if (present(b)) then
      check_opt_box = sum(b%v)
    else
      check_opt_box = -6
    end if
  end function check_opt_box

  integer function check_opt_arr_as(a)
    integer, intent(in), optional :: a(:)
    if (present(a)) then
      check_opt_arr_as = sum(a)
    else
      check_opt_arr_as = -7
    end if
  end function check_opt_arr_as

  integer function check_opt_arr_exp(a)
    integer, intent(in), optional :: a(3)
    if (present(a)) then
      check_opt_arr_exp = sum(a)
    else
      check_opt_arr_exp = -8
    end if
  end function check_opt_arr_exp

  ! P3-4: TRANSFER zero-length dynamic character mold.
  integer function transfer_zero_dyn(n)
    integer, intent(in) :: n
    character(len=n) :: mold(1)
    transfer_zero_dyn = size(transfer(123, mold))
  end function transfer_zero_dyn

  ! P2-12: valid assumed-size operations (LBOUND, SIZE/UBOUND for dim < rank, explicit section).
  integer function check_assumed_size_valid(a)
    integer, intent(in) :: a(3, *)
    check_assumed_size_valid = lbound(a, 1) + size(a, 1) + ubound(a, 1) + sum(a(1:3, 1:2))
  end function check_assumed_size_valid
end module r27_mod

program r27_all
  use r27_u1
  use r27_u2
  use r27_mod
  implicit none

  ! P2-11: specific F77 intrinsic const-eval kinds and f64 precision.
  integer, parameter :: k_dsqrt = kind(dsqrt(2.0)), k_dabs = kind(dabs(-1.5))
  integer, parameter :: k_dconjg = kind(dconjg((1.0, 2.0))), k_alog = kind(alog(2.0_8))
  integer, parameter :: k_datan2 = kind(datan2(1.0, 2.0)), k_dmod = kind(dmod(5.0, 2.0))
  integer, parameter :: k_dsign = kind(dsign(1.0, -2.0))
  real(8), parameter :: p_sq2 = dsqrt(2.0_8)
  integer, parameter :: ro_c(3) = [10, 20, 30]

  integer, allocatable, target :: a_t(:), b_arr(:)
  integer, allocatable :: v_alloc
  integer, pointer :: pa(:) => null()
  character(len=:), allocatable, target :: s_t
  character(len=:), pointer :: ps => null()
  type(r27_box), target :: boxes(2)
  type(r27_box), allocatable, target :: bx_a(:)
  type(r27_box), pointer :: pbx(:) => null()
  integer, pointer :: pv(:) => null()
  type(r27_cell) :: cells(2)
  integer :: out2(2), a2(2), s, i, u, ios, rv, mat(3, 2), err_hit
  logical :: mask2(2)
  logical(1) :: l1_mask(2)
  character(len=0) :: mold0(1)
  character(len=16) :: st_v, pos_v, act_v, line_buf
  character(len=64) :: tmp_path
  procedure() :: fp_late => null()
  pointer :: fp_late

  ! 1. P2-1: multi-USE variable overrides earlier PARAMETER of same name.
  if (shared_x /= 20) stop 1
  shared_x = 35
  if (shared_x /= 35) stop 2

  ! 2. P2-11: specific F77 intrinsic const-eval kinds and f64 precision.
  if (k_dsqrt /= 8 .or. k_dabs /= 8 .or. k_dconjg /= 8 .or. k_alog /= 4) stop 3
  if (k_datan2 /= 8 .or. k_dmod /= 8 .or. k_dsign /= 8) stop 4
  if (abs(p_sq2 * p_sq2 - 2.0_8) > 1.0e-14_8) stop 5

  ! 3. P2-10: ALL/ANY preserve logical kind; IAND promotes mixed integer kinds.
  l1_mask = [.true._1, .true._1]
  if (kind(all(l1_mask)) /= 1 .or. kind(any(l1_mask)) /= 1) stop 6
  if (kind(iand(1_4, 3_8)) /= 8 .or. iand(5_4, 3_8) /= 1_8) stop 7

  ! 4. P2-12 & P2-14c & P2-3: valid assumed-size, late POINTER on PROCEDURE, BLOCK PROCEDURE+SAVE.
  mat = reshape([1, 2, 3, 4, 5, 6], [3, 2])
  if (check_assumed_size_valid(mat) /= 1 + 3 + 3 + 21) stop 8
  if (associated(fp_late)) stop 9
  block
    save
    procedure(real) :: ext_r
    procedure(real), pointer :: fp_blk
    save :: fp_blk
  end block

  ! 5. P3-1: .rodata PARAMETER -> INTENT(IN) assumed-shape -> unspecified-INTENT explicit-shape,
  !    parenthesized (a) actual, and TARGET derived array via unspecified-INTENT.
  call outer_ro_unspec(ro_c, s)
  if (s /= 60) stop 10
  b_arr = [1, 2, 3]
  call add_to_unspec(b_arr, (b_arr))
  if (any(b_arr /= [2, 4, 6])) stop 11
  allocate(boxes(1)%v(2), boxes(2)%v(2))
  boxes(1)%v = [3, 4]
  boxes(2)%v = [5, 6]
  pv => boxes(1)%v
  call outer_box_unspec(boxes, s)
  if (s /= 18 .or. .not. associated(pv, boxes(1)%v)) stop 12
  pv(1) = 44
  if (boxes(1)%v(1) /= 44) stop 13

  ! 6. P3-2: same-shape ALLOCATABLE, TARGET array & same-length deferred-char preserve pointers.
  a_t = [1, 2, 3]
  pa => a_t
  a_t = [10, 20, 30]
  if (.not. associated(pa, a_t) .or. any(pa /= [10, 20, 30])) stop 14
  a_t = a_t(3:1:-1)
  if (.not. associated(pa, a_t) .or. any(pa /= [30, 20, 10])) stop 15
  s_t = 'abc'
  ps => s_t
  s_t = 'xyz'
  if (.not. associated(ps, s_t) .or. ps /= 'xyz') stop 16
  s_t = s_t(2:3) // '!'
  if (.not. associated(ps, s_t) .or. ps /= 'yz!') stop 17
  allocate(bx_a(2))
  bx_a(1)%v = [1, 2]
  bx_a(2)%v = [3, 4]
  pbx => bx_a
  bx_a = [boxes(1), boxes(2)]
  if (.not. associated(pbx, bx_a) .or. pbx(1)%v(1) /= 44 .or. pbx(2)%v(2) /= 6) stop 18

  ! 7. P3-3a: unallocated deferred-char return through elemental, WHERE lazy, FORALL defined assign.
  a2 = [5, 9]
  mask2 = [.true., .false.]
  out2 = 0
  call set_opt_char(out2, make_def_char(0))
  if (any(out2 /= [-1, -1])) stop 19
  call set_opt_char(out2, make_def_char(1))
  if (any(out2 /= [13, 13])) stop 20
  out2 = 77
  where (mask2) out2 = get_opt_char(a2, make_def_char(0)) + 0
  if (out2(1) /= -5 .or. out2(2) /= 77) stop 21
  where (mask2) out2 = get_opt_char(a2, make_def_char(1)) + 0
  if (out2(1) /= 8 .or. out2(2) /= 77) stop 22
  forall (i = 0:1)
    cells(i + 1) = make_def_char(i)
  end forall
  if (cells(1)%flag /= 0 .or. cells(1)%val /= -5) stop 23
  if (cells(2)%flag /= 1 .or. cells(2)%val /= 3) stop 24

  ! 8. P3-3b: unallocated/allocated array ALLOCATABLE return to OPTIONAL & elemental.
  if (check_opt_arr_as(make_alloc_arr(.false.)) /= -7) stop 25
  if (check_opt_arr_as(make_alloc_arr(.true.)) /= 60) stop 26
  if (check_opt_arr_exp(make_alloc_arr(.false.)) /= -8) stop 27
  if (check_opt_arr_exp(make_alloc_arr(.true.)) /= 60) stop 28
  b_arr = add_opt_int(make_alloc_arr(.false.), [1, 2, 3])
  if (size(b_arr) /= 3 .or. any(b_arr /= [-1, -2, -3])) stop 29
  b_arr = add_opt_int(make_alloc_arr(.true.), [1, 2, 3])
  if (size(b_arr) /= 3 .or. any(b_arr /= [11, 22, 33])) stop 30

  ! 9. P3-3c: unallocated/allocated scalar ALLOCATABLE returns (char(5), int, complex(8), derived).
  if (check_opt_c5(make_c5(.false.)) /= -2) stop 31
  if (check_opt_c5(make_c5(.true.)) /= 50 + ichar('h')) stop 32
  if (make_c5(.true.) /= 'hello') stop 33
  if (check_opt_int(make_int(.false., 42)) /= -3) stop 34
  if (check_opt_int(make_int(.true., 42)) /= 42) stop 35
  if (check_alloc_in_int(v_alloc) /= -4) stop 36
  v_alloc = make_int(.true., 42)
  if (check_alloc_in_int(v_alloc) /= 43) stop 37
  if (make_int(.true., 19) + 1 /= 20) stop 38
  forall (i = 0:1)
    cells(i + 1) = make_int(i > 0, 55)
  end forall
  if (cells(1)%flag /= 0 .or. cells(1)%val /= -9) stop 39
  if (cells(2)%flag /= 2 .or. cells(2)%val /= 55) stop 40
  if (check_opt_cmplx8(make_cmplx8(.false.)) /= -5) stop 41
  if (check_opt_cmplx8(make_cmplx8(.true.)) /= 34) stop 42
  if (check_opt_box(make_box_alloc(.false.)) /= -6) stop 43
  if (check_opt_box(make_box_alloc(.true.)) /= 15) stop 44

  ! 10. P3-4: TRANSFER zero-length character mold with omitted SIZE.
  if (size(transfer(123, mold0)) /= 0) stop 45
  if (transfer_zero_dyn(0) /= 0) stop 46

  ! 11. P3-5: OPEN with runtime STATUS, ACTION, POSITION variables.
  tmp_path = '/tmp/badc_r27_runtime_open.txt'
  st_v = 'REPLACE'
  open(newunit=u, file=tmp_path, status=st_v, iostat=ios)
  if (ios /= 0) stop 47
  close(u, status='DELETE')
  st_v = 'OLD'
  open(newunit=u, file=tmp_path, status=st_v, iostat=ios)
  if (ios == 0) stop 48
  st_v = 'NEW'
  open(newunit=u, file=tmp_path, status=st_v, iostat=ios)
  if (ios /= 0) stop 49
  write(u, '(A)') 'first'
  close(u)
  st_v = 'NEW'
  open(newunit=u, file=tmp_path, status=st_v, iostat=ios)
  if (ios == 0) stop 50
  st_v = 'OLD'
  pos_v = 'APPEND'
  open(newunit=u, file=tmp_path, status=st_v, position=pos_v, iostat=ios)
  if (ios /= 0) stop 51
  write(u, '(A)') 'second'
  close(u)
  st_v = 'OLD'
  act_v = 'READ'
  open(newunit=u, file=tmp_path, status=st_v, action=act_v, iostat=ios)
  if (ios /= 0) stop 52
  read(u, '(A)') line_buf
  if (trim(line_buf) /= 'first') stop 53
  read(u, '(A)') line_buf
  if (trim(line_buf) /= 'second') stop 54
  close(u, status='DELETE')
  st_v = 'BOGUS'
  open(newunit=u, file=tmp_path, status=st_v, iostat=ios)
  if (ios == 0) stop 55

  ! 12. P3-6: READ ERR=label for unformatted unopened unit, formatted unopened unit, and parse error.
  err_hit = 0
  read(87, err=901) rv
  stop 56
901 err_hit = err_hit + 1
  read(87, *, err=902) rv
  stop 57
902 err_hit = err_hit + 1
  line_buf = 'not_an_int'
  read(line_buf, *, iostat=ios, err=903) rv
  stop 58
903 err_hit = err_hit + 1
  if (err_hit /= 3 .or. ios <= 0) stop 59

  stop 277
end program r27_all
"#;
    assert_eq!(run_all(exec_src), 277);
}

#[test]
fn adversarial_round28_sema_modfile_and_irgen() {
    let invalid_cases: &[(&str, &str)] = &[
        // P2-2: array-of-derived component preserves ArrayKind::AssumedSize.
        (
            "p2_2_member_assumed_size_shape",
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
            "p2_2_member_assumed_size_assign",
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
        // P2-3: assumed-size missed sites (pointer target, ALLOCATE SOURCE/MOLD, intrinsic sub, StructCtor, const_eval).
        (
            "p2_3_ptr_target_assumed_size",
            r#"
subroutine s(a)
  integer, target :: a(3, *)
  integer, pointer :: p(:, :)
  p => a
end subroutine
"#,
        ),
        (
            "p2_3_associated_assumed_size",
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
            "p2_3_allocate_source_assumed_size",
            r#"
subroutine s(a)
  integer :: a(3, *)
  integer, allocatable :: b(:, :)
  allocate(b, source=a)
end subroutine
"#,
        ),
        (
            "p2_3_allocate_mold_assumed_size",
            r#"
subroutine s(a)
  integer :: a(3, *)
  integer, allocatable :: b(:, :)
  allocate(b, mold=a)
end subroutine
"#,
        ),
        (
            "p2_3_intrinsic_sub_assumed_size",
            r#"
subroutine s(r)
  real :: r(*)
  call random_number(r)
end subroutine
"#,
        ),
        (
            "p2_3_struct_ctor_assumed_size",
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
            "p2_3_const_eval_assumed_size_section",
            r#"
subroutine s(a)
  integer :: a(3, *)
  integer, parameter :: n = size(a(1:2, :), 1)
end subroutine
"#,
        ),
        (
            "p2_3_const_eval_assumed_size_1d_slice",
            r#"
subroutine s(a)
  integer :: a(*)
  integer, parameter :: n = size(a(:))
end subroutine
"#,
        ),
        // P2-5: coerce_data_vals_init rejects oversized padded character array without OOM.
        (
            "p2_5_char_datavals_oom_guard",
            r#"
module m_r28_oom
  character(len=1000000) :: a(50000) /50000*'x'/
end module
"#,
        ),
        // P2-6: const_eval arg validation, types, F77 specific signatures, scalar PARAMETER collision.
        (
            "p2_6_len_bogus_kw",
            "program p\ninteger, parameter :: a = len('abc', bogus=1)\nend program",
        ),
        (
            "p2_6_size_bogus_kw",
            "program p\ninteger, parameter :: a = size([1, 2], bogus=9)\nend program",
        ),
        (
            "p2_6_iand_extra_arg",
            "program p\ninteger, parameter :: a = iand(1, 2, 3)\nend program",
        ),
        (
            "p2_6_merge_extra_arg",
            "program p\ninteger, parameter :: a = merge(1, 2, .true., 99)\nend program",
        ),
        (
            "p2_6_char_bad_kind",
            "program p\ncharacter, parameter :: c = char(65, kind=99)\nend program",
        ),
        (
            "p2_6_selected_real_kind_empty",
            "program p\ninteger, parameter :: k = selected_real_kind()\nend program",
        ),
        (
            "p2_6_nint_int_arg",
            "program p\ninteger, parameter :: n = nint(5)\nend program",
        ),
        (
            "p2_6_floor_int_arg",
            "program p\ninteger, parameter :: n = floor(5)\nend program",
        ),
        (
            "p2_6_ceiling_int_arg",
            "program p\ninteger, parameter :: n = ceiling(5)\nend program",
        ),
        (
            "p2_6_int_logical_arg",
            "program p\ninteger, parameter :: n = int(.true.)\nend program",
        ),
        (
            "p2_6_ifix_two_args",
            "program p\ninteger, parameter :: n = ifix(1.5, 8)\nend program",
        ),
        (
            "p2_6_ifix_int_arg",
            "program p\ninteger, parameter :: n = ifix(1)\nend program",
        ),
        (
            "p2_6_float_two_args",
            "program p\nreal, parameter :: r = float(1, 8)\nend program",
        ),
        (
            "p2_6_float_real_arg",
            "program p\nreal, parameter :: r = float(1.5)\nend program",
        ),
        (
            "p2_6_idnint_two_args",
            "program p\ninteger, parameter :: n = idnint(1.5_8, 8)\nend program",
        ),
        (
            "p2_6_scalar_param_intrinsic_collision",
            r#"
program p
  real, parameter :: abs = 42.0
  real, parameter :: x = abs(-1.0)
end program
"#,
        ),
        // P2-8: ALLOCATE deferred-length CHARACTER without type-spec, SOURCE=, or MOLD=.
        (
            "p2_8_alloc_def_char_scalar_bare",
            r#"
program p
  character(len=:), allocatable :: s
  allocate(s)
end program
"#,
        ),
        (
            "p2_8_alloc_def_char_array_bare",
            r#"
program p
  character(len=:), allocatable :: a(:)
  allocate(a(5))
end program
"#,
        ),
        // P2-9: PROCEDURE with VALUE attribute rejected in procedures & signatures.
        (
            "p2_9_proc_value_dummy",
            r#"
subroutine s(f)
  procedure(), value :: f
end subroutine
"#,
        ),
        (
            "p2_9_proc_value_local",
            r#"
program p
  procedure(), value :: f
end program
"#,
        ),
        // P2-10: BIND(C) on MODULE PARAMETER and invalid local/BLOCK EXTERNAL BIND(C).
        (
            "p2_10_mod_param_bind_c",
            r#"
module m_r28_pb
  integer, parameter, bind(c, name="k") :: k = 1
end module
"#,
        ),
        (
            "p2_10_local_ext_bad_bind_c_name",
            r#"
program p
  integer, external, bind(c, name="123!") :: f
end program
"#,
        ),
        (
            "p2_10_local_ext_multi_bind_c_name",
            r#"
program p
  integer, external, bind(c, name="f") :: f, g
end program
"#,
        ),
        (
            "p2_10_block_ext_multi_bind_c_name",
            r#"
program p
  block
    integer, external, bind(c, name="f") :: f, g
  end block
end program
"#,
        ),
        // P2-12: StructCtor missing required component (plain & non-defaulted pointer).
        (
            "p2_12_struct_ctor_missing_plain",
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
            "p2_12_struct_ctor_missing_ptr",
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
        // P2-13: Module PROCEDURE, POINTER + EXTERNAL conflict (both orders).
        (
            "p2_13_mod_proc_ptr_then_ext",
            r#"
module m_r28_pe1
  procedure(), pointer :: p
  external :: p
end module
"#,
        ),
        (
            "p2_13_mod_ext_then_proc_ptr",
            r#"
module m_r28_pe2
  external :: p
  procedure(), pointer :: p
end module
"#,
        ),
        // P2-14: Duplicate CONTAINS & CONTAINS colliding with local entity.
        (
            "p2_14_mod_dup_contains",
            r#"
module m_r28_dc
contains
  subroutine f()
  end subroutine
  subroutine f()
  end subroutine
end module
"#,
        ),
        (
            "p2_14_mod_contains_var_collision",
            r#"
module m_r28_cv
  integer :: x
contains
  subroutine x()
  end subroutine
end module
"#,
        ),
        (
            "p2_14_int_dup_contains",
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
            "p2_14_int_contains_local_collision",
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
            "p2_14_int_contains_dummy_collision",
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
    ];

    for (name, src) in invalid_cases {
        assert!(
            compile_source(src).is_err(),
            "Round 28 invalid case `{name}` should have failed semantic analysis"
        );
    }

    let exec_src = r#"
module r28_c_exports
  use iso_c_binding
  implicit none
  integer, save :: c_sub_hits = 0
contains
  integer(c_int) function r28_c_add_impl(a, b) bind(c, name="r28_c_add")
    integer(c_int) :: a, b
    r28_c_add_impl = a + b + 10
  end function r28_c_add_impl

  subroutine r28_c_sub_impl(x) bind(c, name="r28_c_sub")
    integer(c_int) :: x
    c_sub_hits = c_sub_hits + x
  end subroutine r28_c_sub_impl
end module r28_c_exports

integer function r28_ext_f(x)
  implicit none
  integer, intent(in) :: x
  r28_ext_f = x * 3 + 1
end function r28_ext_f

integer function r28_ext_g(x)
  implicit none
  integer, intent(in) :: x
  r28_ext_g = x * 5 + 2
end function r28_ext_g

module r28_mod
  implicit none

  type :: r28_pt
    integer :: x, y
  end type r28_pt

  type :: r28_def_pt
    integer :: x = 77
    integer, allocatable :: v(:)
  end type r28_def_pt

  type :: r28_box_i
    integer, allocatable :: v
  end type r28_box_i

  type :: r28_box_c5
    character(len=5), allocatable :: s
  end type r28_box_c5

  type :: r28_box_def
    character(len=:), allocatable :: s
  end type r28_box_def

  type :: r28_box_d
    type(r28_def_pt), allocatable :: d
  end type r28_box_d

  type :: r28_cell
    integer :: v = -1
  end type r28_cell

  type :: r28_holder
    integer :: v = -1
  end type r28_holder

  type :: r28_aholder
    integer :: v = -1
  end type r28_aholder

  interface assignment(=)
    module procedure assign_cell_elem, assign_holder_arr, assign_aholder_alloc
  end interface assignment(=)

contains
  ! P2-1: LEN on assumed-size CHARACTER array.
  integer function char_assumed_len(s)
    character(len=*), intent(in) :: s(*)
    char_assumed_len = len(s)
  end function char_assumed_len

  ! P3-1: scalar ALLOCATABLE plain derived return (no allocatable components).
  function make_pt(ok) result(r)
    logical, intent(in) :: ok
    type(r28_pt), allocatable :: r
    if (ok) then
      allocate(r)
      r = r28_pt(10, 20)
    end if
  end function make_pt

  subroutine read_pt(p, out)
    type(r28_pt), intent(in) :: p
    integer, intent(out) :: out
    out = p%x + p%y
  end subroutine read_pt

  integer function check_opt_pt(p)
    type(r28_pt), optional, intent(in) :: p
    if (present(p)) then
      check_opt_pt = p%x * 100 + p%y
    else
      check_opt_pt = -11
    end if
  end function check_opt_pt

  ! P3-2 & P3-3: FORALL elemental & non-elemental defined assignments.
  elemental subroutine assign_cell_elem(lhs, rhs)
    type(r28_cell), intent(out) :: lhs
    integer, optional, intent(in) :: rhs
    if (present(rhs)) then
      lhs%v = rhs + 1
    else
      lhs%v = 99
    end if
  end subroutine assign_cell_elem

  pure subroutine assign_holder_arr(lhs, rhs)
    type(r28_holder), intent(out) :: lhs
    integer, optional, intent(in) :: rhs(:)
    if (present(rhs)) then
      lhs%v = sum(rhs)
    else
      lhs%v = 77
    end if
  end subroutine assign_holder_arr

  pure subroutine assign_aholder_alloc(lhs, rhs)
    type(r28_aholder), intent(out) :: lhs
    integer, pointer, intent(in) :: rhs(:)
    if (associated(rhs)) then
      lhs%v = 100
    else
      lhs%v = 55
    end if
  end subroutine assign_aholder_alloc

  ! P3-4 & P3-5: scalar ALLOCATABLE components & returns.
  function make_box_i(ok) result(b)
    logical, intent(in) :: ok
    type(r28_box_i) :: b
    if (ok) b%v = 42
  end function make_box_i

  function make_int_a(ok, val) result(r)
    logical, intent(in) :: ok
    integer, intent(in) :: val
    integer, allocatable :: r
    if (ok) r = val
  end function make_int_a

  function make_c5_a(ok) result(r)
    logical, intent(in) :: ok
    character(len=5), allocatable :: r
    if (ok) r = 'hello'
  end function make_c5_a

  function make_def_a(ok) result(r)
    logical, intent(in) :: ok
    character(len=:), allocatable :: r
    if (ok) r = 'world'
  end function make_def_a

  function make_def_pt_a(ok) result(r)
    logical, intent(in) :: ok
    type(r28_def_pt), allocatable :: r
    if (ok) then
      allocate(r)
      r%x = 88
      r%v = [4, 5]
    end if
  end function make_def_pt_a

  integer function check_opt_int(x)
    integer, optional, intent(in) :: x
    if (present(x)) then
      check_opt_int = x
    else
      check_opt_int = -7
    end if
  end function check_opt_int

  ! P3-7: TRANSPOSE non-aliasing copy into assumed-shape INTENT(INOUT).
  subroutine copy_mat(dst, src)
    integer, intent(inout) :: dst(:, :)
    integer, intent(in) :: src(:, :)
    integer :: i, j
    do j = 1, size(dst, 2)
      do i = 1, size(dst, 1)
        dst(i, j) = src(i, j)
      end do
    end do
  end subroutine copy_mat

  ! P3-9: INTENT(OUT) entry deallocation & default init.
  subroutine reset_alloc_arr(a, st)
    integer, allocatable, intent(out) :: a(:)
    integer, intent(out) :: st
    if (allocated(a)) then
      st = -99
      return
    end if
    allocate(a(3), stat=st)
    if (st == 0) a = [1, 2, 3]
  end subroutine reset_alloc_arr

  subroutine reset_alloc_opt(a, st)
    integer, allocatable, optional, intent(out) :: a
    integer, intent(out) :: st
    if (present(a)) then
      if (allocated(a)) then
        st = -88
        return
      end if
      allocate(a, stat=st)
      if (st == 0) a = 123
    else
      st = 44
    end if
  end subroutine reset_alloc_opt

  subroutine reset_derived_scalar(d, was_alloc)
    type(r28_def_pt), intent(out) :: d
    logical, intent(out) :: was_alloc
    was_alloc = allocated(d%v)
  end subroutine reset_derived_scalar

  subroutine reset_derived_arr(da, any_alloc, sum_x)
    type(r28_def_pt), intent(out) :: da(:)
    logical, intent(out) :: any_alloc
    integer, intent(out) :: sum_x
    any_alloc = allocated(da(1)%v) .or. allocated(da(2)%v)
    sum_x = da(1)%x + da(2)%x
  end subroutine reset_derived_arr

  subroutine reset_derived_exp(da, any_alloc, sum_x)
    type(r28_def_pt), intent(out) :: da(2)
    logical, intent(out) :: any_alloc
    integer, intent(out) :: sum_x
    any_alloc = allocated(da(1)%v) .or. allocated(da(2)%v)
    sum_x = da(1)%x + da(2)%x
  end subroutine reset_derived_exp

  ! P3-10: Parenthesized actual arguments must not alias.
  subroutine clobber_scalar(dst, src)
    integer, intent(out) :: dst
    integer, intent(in) :: src
    dst = 999
    dst = dst + src
  end subroutine clobber_scalar

  subroutine clobber_exp_arr(dst, src)
    integer, intent(out) :: dst(3)
    integer, intent(in) :: src(3)
    dst = 100
    dst = dst + src
  end subroutine clobber_exp_arr

  subroutine clobber_as_arr(dst, src)
    integer, intent(out) :: dst(:)
    integer, intent(in) :: src(:)
    dst = 200
    dst = dst + src
  end subroutine clobber_as_arr

  subroutine clobber_char(dst, src)
    character(len=*), intent(out) :: dst
    character(len=*), intent(in) :: src
    dst = 'zzzz'
    dst = src(1:2) // dst(3:4)
  end subroutine clobber_char

  subroutine clobber_box(dst, src, out_s)
    type(r28_def_pt), intent(inout) :: dst
    type(r28_def_pt), intent(in) :: src
    integer, intent(out) :: out_s
    deallocate(dst%v)
    allocate(dst%v(2))
    dst%v = [50, 60]
    out_s = sum(src%v) + sum(dst%v)
  end subroutine clobber_box

  elemental subroutine elem_clobber(dst, src)
    integer, intent(out) :: dst
    integer, intent(in) :: src
    dst = 300
    dst = dst + src
  end subroutine elem_clobber
end module r28_mod

program r28_all
  use ieee_arithmetic
  use r28_c_exports
  use r28_mod
  implicit none

  integer :: r28_ext_f(4), r28_ext_g_val, sin(3)
  integer, parameter :: r28_ext_g = 10
  integer, external, bind(c, name="r28_c_add") :: c_add
  procedure(), bind(c, name="r28_c_sub") :: c_sub
  character(len=6) :: ch_arr(2)
  logical(1) :: l1a(2), l1b(2), l1m(2, 2)
  logical(8) :: l8a(2)
  real :: rx
  integer :: s, i, st, nseed, ios, err_cnt, mat(2, 2), a3(3), u
  integer, allocatable :: a_unalloc(:), a_alloc(:), s_arr(:), s_scal
  integer, pointer :: p_arr(:) => null()
  type(r28_cell) :: cells(3)
  integer :: idx(2)
  type(r28_holder) :: holders(2)
  type(r28_aholder) :: aholders(2)
  type(r28_box_i) :: bi
  type(r28_box_c5) :: bc5
  type(r28_box_def) :: bdef
  type(r28_box_d) :: bd
  type(r28_def_pt) :: dp, dpa(2)
  type(r28_pt) :: pt_rd
  real(8) :: r1, r2, r3, r4
  real :: rf
  logical :: lg, flag
  complex :: cz
  character(len=4) :: c4
  character(len=32) :: buf

  ! 1. P2-1: LEN on assumed-size CHARACTER array.
  ch_arr = 'abcdef'
  if (char_assumed_len(ch_arr) /= 6) stop 1

  ! 2. P2-4: BLOCK EXTERNAL / INTRINSIC shadowing outer arrays & PARAMETER.
  r28_ext_f = 42
  sin = 99
  block
    integer, external :: r28_ext_f, r28_ext_g
    intrinsic :: sin
    if (r28_ext_f(4) /= 13) stop 2
    if (r28_ext_g(4) /= 22) stop 3
    if (abs(sin(0.0)) > 1.0e-6) stop 4
  end block
  if (r28_ext_f(1) /= 42 .or. r28_ext_g /= 10 .or. sin(1) /= 99) stop 5

  ! 3. P2-7: IEEE_SUPPORT_* with non-variable expressions.
  rx = 1.0
  if (.not. ieee_support_nan(cos(rx))) stop 6
  if (.not. ieee_support_inf(rx + 2.0)) stop 7

  ! 4. P2-10: local & BLOCK EXTERNAL BIND(C) and bare PROCEDURE() BIND(C).
  if (c_add(3, 4) /= 17) stop 8
  call c_sub(5)
  block
    integer, external, bind(c, name="r28_c_add") :: blk_add
    if (blk_add(1, 2) /= 13) stop 9
  end block
  if (c_sub_hits /= 5) stop 10

  ! 5. P2-11: DOT_PRODUCT & MATMUL LOGICAL result kind.
  l1a = [.true._1, .false._1]
  l1b = [.true._1, .true._1]
  l1m = reshape([.true._1, .false._1, .false._1, .true._1], [2, 2])
  l8a = [.true._8, .true._8]
  if (kind(dot_product(l1a, l1b)) /= 1 .or. .not. dot_product(l1a, l1b)) stop 11
  if (kind(matmul(l1m, l1a)) /= 1) stop 12
  if (kind(dot_product(l1a, l8a)) /= 8) stop 13

  ! 6. P2-12: StructCtor omitting defaulted & allocatable components succeeds.
  dp = r28_def_pt()
  if (dp%x /= 77 .or. allocated(dp%v)) stop 14

  ! 7. P3-1: scalar ALLOCATABLE plain derived return (no allocatable components).
  if (make_pt(.true.)%x /= 10 .or. make_pt(.true.)%y /= 20) stop 15
  call read_pt(make_pt(.true.), s)
  if (s /= 30) stop 16
  if (check_opt_pt(make_pt(.false.)) /= -11) stop 17
  if (check_opt_pt(make_pt(.true.)) /= 1020) stop 18
  open(newunit=u, status='SCRATCH', form='UNFORMATTED')
  write(u) make_pt(.true.)
  rewind(u)
  read(u) pt_rd
  close(u)
  if (pt_rd%x /= 10 .or. pt_rd%y /= 20) stop 19

  ! 8. P3-2: FORALL Case 1 vector-subscripted LHS with unallocated array RHS.
  idx = [3, 1]
  forall (i = 1:1)
    cells(idx) = a_unalloc
  end forall
  if (cells(1)%v /= 99 .or. cells(2)%v /= -1 .or. cells(3)%v /= 99) stop 20

  ! 9. P3-3: FORALL Case 2 non-elemental defined assign with assumed-shape OPTIONAL & NULL() to ALLOCATABLE OPTIONAL.
  forall (i = 1:2)
    holders(i) = a_unalloc
  end forall
  if (holders(1)%v /= 77 .or. holders(2)%v /= 77) stop 21
  a_alloc = [4, 5, 6]
  forall (i = 1:2)
    holders(i) = a_alloc
  end forall
  if (holders(1)%v /= 15 .or. holders(2)%v /= 15) stop 22
  forall (i = 1:2)
    holders(i) = null(p_arr)
  end forall
  if (holders(1)%v /= 77 .or. holders(2)%v /= 77) stop 23
  forall (i = 1:2)
    aholders(i) = null(p_arr)
  end forall
  if (aholders(1)%v /= 55 .or. aholders(2)%v /= 55) stop 23

  ! 10. P3-4: unallocated scalar ALLOCATABLE component of temp derived passed to OPTIONAL.
  if (check_opt_int(make_box_i(.false.)%v) /= -7) stop 24
  if (check_opt_int(make_box_i(.true.)%v) /= 42) stop 25
  if (check_opt_int(r28_box_i(null())%v) /= -7) stop 26

  ! 11. P3-5: StructCtor initializing scalar ALLOCATABLE component from ALLOCATABLE-returning function.
  bi = r28_box_i(make_int_a(.false., 9))
  if (allocated(bi%v)) stop 27
  bi = r28_box_i(make_int_a(.true., 9))
  if (.not. allocated(bi%v) .or. bi%v /= 9) stop 28
  bc5 = r28_box_c5(make_c5_a(.false.))
  if (allocated(bc5%s)) stop 29
  bc5 = r28_box_c5(make_c5_a(.true.))
  if (.not. allocated(bc5%s) .or. bc5%s /= 'hello') stop 30
  bdef = r28_box_def(make_def_a(.false.))
  if (allocated(bdef%s)) stop 31
  bdef = r28_box_def(make_def_a(.true.))
  if (.not. allocated(bdef%s) .or. bdef%s /= 'world') stop 32
  bd = r28_box_d(make_def_pt_a(.false.))
  if (allocated(bd%d)) stop 33
  bd = r28_box_d(make_def_pt_a(.true.))
  if (.not. allocated(bd%d) .or. bd%d%x /= 88 .or. sum(bd%d%v) /= 9) stop 34

  ! 12. P3-6: READ ERR=/IOSTAT= for REAL, LOGICAL, and COMPLEX tokens.
  err_cnt = 0
  buf = 'not_a_real'
  read(buf, *, iostat=ios, err=801) rf
  stop 35
801 if (ios > 0) err_cnt = err_cnt + 1
  buf = 'not_a_bool'
  read(buf, *, iostat=ios, err=802) lg
  stop 36
802 if (ios > 0) err_cnt = err_cnt + 1
  buf = 'not_a_cmplx'
  read(buf, *, iostat=ios, err=803) cz
  stop 37
803 if (ios > 0) err_cnt = err_cnt + 1
  buf = '(1.5, bad)'
  read(buf, *, iostat=ios, err=804) cz
  stop 38
804 if (ios > 0) err_cnt = err_cnt + 1
  if (err_cnt /= 4) stop 39
  buf = ' ( 2.5 , -3.5 ) '
  read(buf, *, iostat=ios) cz
  if (ios /= 0 .or. abs(real(cz) - 2.5) > 1.0e-5 .or. abs(aimag(cz) + 3.5) > 1.0e-5) stop 40
  buf = '     '
  rf = 9.0
  read(buf, '(F5.1)', iostat=ios) rf
  if (ios /= 0 .or. rf /= 0.0) stop 41

  ! 13. P3-7: TRANSPOSE value semantics without aliasing corruption.
  mat = reshape([1, 2, 3, 4], [2, 2])
  call copy_mat(mat, transpose(mat))
  if (any(mat /= reshape([1, 3, 2, 4], [2, 2]))) stop 42

  ! 14. P3-8: RANDOM_SEED 64-bit round-trip reproducibility (default INTEGER).
  call random_seed(size=nseed)
  if (nseed /= 2) stop 43
  allocate(s_arr(nseed))
  call random_seed(get=s_arr)
  call random_number(r1)
  call random_number(r2)
  call random_seed(put=s_arr)
  call random_number(r3)
  call random_number(r4)
  if (r1 /= r3 .or. r2 /= r4) stop 44
  ! Repeat after advancing state to cover both odd and even 64-bit states.
  do i = 1, 5
    call random_seed(get=s_arr)
    call random_number(r1)
    call random_seed(put=s_arr)
    call random_number(r2)
    if (r1 /= r2) stop 45
  end do

  ! 15. P3-9: INTENT(OUT) entry deallocation & derived default init.
  a_alloc = [9, 9, 9, 9, 9]
  call reset_alloc_arr(a_alloc, st)
  if (st /= 0 .or. size(a_alloc) /= 3 .or. any(a_alloc /= [1, 2, 3])) stop 46
  call reset_alloc_opt(st=st)
  if (st /= 44) stop 47
  allocate(s_scal)
  s_scal = 5
  call reset_alloc_opt(s_scal, st)
  if (st /= 0 .or. s_scal /= 123) stop 48
  dp%x = 12
  dp%v = [1, 2]
  call reset_derived_scalar(dp, flag)
  if (flag .or. dp%x /= 77 .or. allocated(dp%v)) stop 49
  dpa(1)%x = 1; dpa(1)%v = [10]
  dpa(2)%x = 2; dpa(2)%v = [20]
  call reset_derived_arr(dpa, flag, s)
  if (flag .or. s /= 154 .or. allocated(dpa(1)%v) .or. allocated(dpa(2)%v)) stop 50
  dpa(1)%x = 3; dpa(1)%v = [30]
  dpa(2)%x = 4; dpa(2)%v = [40]
  call reset_derived_exp(dpa, flag, s)
  if (flag .or. s /= 154 .or. allocated(dpa(1)%v) .or. allocated(dpa(2)%v)) stop 51

  ! 16. P3-10: Parenthesized actual arguments do not alias (scalar, arrays, char, derived, elemental).
  s = 10
  call clobber_scalar(s, (s))
  if (s /= 1009) stop 52
  a3 = [1, 2, 3]
  call clobber_exp_arr(a3, (a3))
  if (any(a3 /= [101, 102, 103])) stop 53
  a3 = [4, 5, 6]
  call clobber_as_arr(a3, (a3))
  if (any(a3 /= [204, 205, 206])) stop 54
  c4 = 'abcd'
  call clobber_char(c4, (c4))
  if (c4 /= 'abzz') stop 55
  dp%v = [7, 8]
  call clobber_box(dp, (dp), s)
  if (s /= 15 + 110 .or. sum(dp%v) /= 110) stop 56
  a3 = [7, 8, 9]
  call elem_clobber(a3, (a3))
  if (any(a3 /= [307, 308, 309])) stop 57

  stop 288
end program r28_all
"#;
    assert_eq!(run_all(exec_src), 288);
}

#[test]
fn adversarial_round29_sema_modfile_and_irgen() {
    let invalid_cases: &[(&str, &str)] = &[
        // P2-5: BLOCK non-pointer PROCEDURE(type) shadows outer var_types.
        (
            "p2_5_block_proc_typed_shadows_outer_var_size",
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
            "p2_5_block_proc_typed_shadows_outer_var_kind",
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
        // P2-7: Remaining assumed-size escapes.
        (
            "p2_7_assumed_size_vector_subscript",
            r#"
subroutine s(a, b)
  integer :: a(*), b(5)
  print *, b(a)
end subroutine
"#,
        ),
        (
            "p2_7_assumed_size_local_init",
            r#"
subroutine s(a)
  integer :: a(*)
  integer :: x(3) = a
  print *, x
end subroutine
"#,
        ),
        (
            "p2_7_assumed_size_block_init",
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
            "p2_7_const_eval_assumed_size_binary",
            r#"
subroutine s(a, b)
  integer :: a(*), b(5)
  integer, parameter :: n = size(a + b)
end subroutine
"#,
        ),
        (
            "p2_7_const_eval_assumed_size_unary",
            r#"
subroutine s(a)
  integer :: a(*)
  integer, parameter :: k = kind(-a)
end subroutine
"#,
        ),
        (
            "p2_7_const_eval_assumed_size_array_ctor",
            r#"
subroutine s(a)
  integer :: a(*)
  integer, parameter :: k = kind([a])
end subroutine
"#,
        ),
        (
            "p2_7_const_eval_assumed_size_vec_sub",
            r#"
subroutine s(a, b)
  integer :: a(*), b(5)
  integer, parameter :: k = kind(b(a))
end subroutine
"#,
        ),
        // P2-8: Deferred/non-const CHARACTER length on EXTERNAL / PROCEDURE(type).
        (
            "p2_8_mod_ext_deferred_char",
            r#"
module m_r29_dc1
  character(len=:), external :: f
end module
"#,
        ),
        (
            "p2_8_mod_proc_deferred_char",
            r#"
module m_r29_dc2
  procedure(character(len=:)) :: f
end module
"#,
        ),
        (
            "p2_8_mod_ext_dyn_char",
            r#"
module m_r29_dc3
  integer :: n
  character(len=n), external :: f
end module
"#,
        ),
        (
            "p2_8_local_ext_deferred_char",
            r#"
program p
  character(len=:), external :: f
end program
"#,
        ),
        (
            "p2_8_local_proc_deferred_char",
            r#"
program p
  procedure(character(len=:)) :: f
end program
"#,
        ),
        (
            "p2_8_block_ext_deferred_char",
            r#"
program p
  block
    character(len=:), external :: f
  end block
end program
"#,
        ),
        (
            "p2_8_block_proc_deferred_char",
            r#"
program p
  block
    procedure(character(len=:)) :: f
  end block
end program
"#,
        ),
        // P2-9: CONTAINS collision bypasses.
        (
            "p2_9_mod_module_sub_var_collision",
            r#"
module m_r29_c1
  integer :: foo
contains
  module subroutine foo()
  end subroutine
end module
"#,
        ),
        (
            "p2_9_mod_ext_contains_collision",
            r#"
module m_r29_c2
  integer, external :: f
contains
  subroutine f()
  end subroutine
end module
"#,
        ),
        (
            "p2_9_prog_attr_only_contains_collision",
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
            "p2_9_mod_iface_contains_collision",
            r#"
module m_r29_c3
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
            "p2_9_prog_iface_contains_collision",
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
        // P2-10: BLOCK PROCEDURE, POINTER + EXTERNAL/INTRINSIC conflict.
        (
            "p2_10_block_proc_ptr_then_ext",
            r#"
program p
  abstract interface
    subroutine s()
    end subroutine
  end interface
  block
    procedure(s), pointer :: fp
    external :: fp
  end block
end program
"#,
        ),
        (
            "p2_10_block_ext_then_proc_ptr",
            r#"
program p
  abstract interface
    subroutine s()
    end subroutine
  end interface
  block
    external :: fp
    procedure(s), pointer :: fp
  end block
end program
"#,
        ),
        (
            "p2_10_block_param_then_ext",
            r#"
program p
  block
    integer, parameter :: x = 1
    external :: x
  end block
end program
"#,
        ),
        (
            "p2_10_block_param_then_intr",
            r#"
program p
  block
    integer, parameter :: x = 1
    intrinsic :: x
  end block
end program
"#,
        ),
    ];

    for (name, src) in invalid_cases {
        assert!(
            compile_source(src).is_err(),
            "Round 29 invalid case `{name}` should have failed semantic analysis"
        );
    }

    // P2-3: Module with CHARACTER(len=5), EXTERNAL dummy serializes to a valid .mod file.
    let mod_src = r#"
module r29_mod_pchar
  implicit none
contains
  subroutine caller(f, n)
    character(len=5), external :: f
    integer, intent(out) :: n
    n = len(f())
  end subroutine caller
end module r29_mod_pchar
"#;
    let parsed_mod = parse(mod_src, SourceForm::Free).expect("parse r29_mod_pchar");
    let (_, ifaces) = analyze_units(
        &[SourceUnit {
            file_name: String::from("r29_mod_pchar.f90"),
            external_only: false,
            file: parsed_mod,
        }],
        SemaOptions::default(),
    )
    .expect("sema r29_mod_pchar");
    let iface = ifaces
        .iter()
        .find(|m| m.name == "r29_mod_pchar")
        .expect("r29_mod_pchar interface");
    let ser = serialize_mod(iface);
    assert!(
        deserialize_mod(&ser).is_some(),
        "r29_mod_pchar .mod must round-trip cleanly:\n{ser}"
    );

    let exec_src = r#"
module r29_c_mod
  use iso_c_binding
  implicit none
contains
  integer(c_int) function r29_c_add_impl(a, b) bind(c, name="r29_c_add")
    integer(c_int) :: a, b
    r29_c_add_impl = a * 10 + b
  end function r29_c_add_impl
end module r29_c_mod

module r29_submod_parent
  implicit none
  type :: r29_st
    integer :: x = 42
    integer, allocatable :: v(:)
  end type r29_st
  interface
    module subroutine reset_both(a, b, was_a, was_bv)
      integer, allocatable, intent(out) :: a(:)
      type(r29_st), intent(out) :: b
      logical, intent(out) :: was_a, was_bv
    end subroutine reset_both
  end interface
end module r29_submod_parent

submodule (r29_submod_parent) r29_submod_impl
contains
  module procedure reset_both
    was_a = allocated(a)
    was_bv = allocated(b%v)
  end procedure reset_both
end submodule r29_submod_impl

module r29_mod
  implicit none

  type :: r29_box_s
    real(8), allocatable :: x
  end type r29_box_s

  type :: r29_box_a
    real(8), allocatable :: a(:)
  end type r29_box_a

  type :: r29_dbox
    integer, allocatable :: v(:)
  end type r29_dbox

  integer, allocatable :: g_arr(:)
  integer, allocatable :: g_scal

  interface gen_opt
    module procedure gen_opt_int, gen_opt_real
  end interface gen_opt

  interface gen_ptr
    module procedure gen_ptr_val, gen_ptr_ptr
  end interface gen_ptr

  interface gen_ap
    module procedure gen_ap_alloc, gen_ap_ptr
  end interface gen_ap

contains
  function make_int_a(ok, v) result(r)
    logical, intent(in) :: ok
    integer, intent(in) :: v
    integer, allocatable :: r
    if (ok) r = v
  end function make_int_a

  function make_int_arr_a(ok) result(r)
    logical, intent(in) :: ok
    integer, allocatable :: r(:)
    if (ok) r = [2, 4, 6]
  end function make_int_arr_a

  integer function gen_opt_int(x, opt)
    integer, intent(in) :: x
    real, optional, intent(in) :: opt(:)
    if (present(opt)) then
      gen_opt_int = x + int(sum(opt))
    else
      gen_opt_int = x + 100
    end if
  end function gen_opt_int

  integer function gen_opt_real(x, opt)
    real, intent(in) :: x
    real, optional, intent(in) :: opt(:)
    if (present(opt)) then
      gen_opt_real = int(x) + int(sum(opt))
    else
      gen_opt_real = int(x) + 200
    end if
  end function gen_opt_real

  integer function gen_ptr_val(x)
    integer, intent(in) :: x
    gen_ptr_val = x + 1
  end function gen_ptr_val

  integer function gen_ptr_ptr(p)
    integer, pointer, intent(in) :: p
    if (associated(p)) then
      gen_ptr_ptr = p + 50
    else
      gen_ptr_ptr = -50
    end if
  end function gen_ptr_ptr

  integer function gen_ap_alloc(a)
    integer, allocatable, intent(inout) :: a
    if (allocated(a)) then
      gen_ap_alloc = a + 10
    else
      gen_ap_alloc = -10
    end if
  end function gen_ap_alloc

  integer function gen_ap_ptr(p)
    integer, pointer, intent(inout) :: p
    if (associated(p)) then
      gen_ap_ptr = p + 50
    else
      gen_ap_ptr = -50
    end if
  end function gen_ap_ptr

  impure elemental integer function mutate_and_read(x)
    integer, intent(in) :: x
    mutate_and_read = x
    if (allocated(g_arr)) g_arr = 999
  end function mutate_and_read

  impure elemental integer function mutate_and_read_scal(idx, s)
    integer, intent(in) :: idx, s
    mutate_and_read_scal = idx + s
    if (allocated(g_scal)) g_scal = 888
  end function mutate_and_read_scal

  integer function clobber_g_arr()
    if (allocated(g_arr)) deallocate(g_arr)
    clobber_g_arr = 1
  end function clobber_g_arr

  elemental integer function add2_elem(x, y)
    integer, intent(in) :: x, y
    add2_elem = x + y
  end function add2_elem

  elemental integer function sum_dbox_elem(d, k)
    type(r29_dbox), intent(in) :: d
    integer, intent(in) :: k
    sum_dbox_elem = sum(d%v) + k
  end function sum_dbox_elem

  elemental integer function char_code_elem(c, k)
    character(len=*), intent(in) :: c
    integer, intent(in) :: k
    char_code_elem = ichar(c(1:1)) + k
  end function char_code_elem
end module r29_mod

program r29_all
  use r29_c_mod
  use r29_submod_parent
  use r29_mod
  implicit none

  external :: r29_ext_add
  integer, bind(c, name="r29_c_add") :: r29_ext_add

  integer, allocatable :: iv, ia(:), sa(:)
  integer, pointer :: ip => null()
  integer, target :: it
  type(r29_box_s) :: bs
  type(r29_box_a) :: ba
  type(r29_st) :: st_v
  type(r29_dbox) :: db
  logical :: was_a, was_bv, lg
  integer :: r3(3), ios, err_cnt, iv_rd
  real :: rf_rd
  complex :: cz_rd
  character(len=4) :: c4
  character(len=32) :: buf

  ! 1. P2-1 & P3-R29-3: StructCtor cross-type/kind ALLOCATABLE scalar & array (var + fn).
  bs = r29_box_s(iv)
  if (allocated(bs%x)) stop 1
  iv = 7
  bs = r29_box_s(iv)
  if (.not. allocated(bs%x) .or. abs(bs%x - 7.0_8) > 1.0e-12_8) stop 2
  bs = r29_box_s(make_int_a(.false., 11))
  if (allocated(bs%x)) stop 3
  bs = r29_box_s(make_int_a(.true., 11))
  if (.not. allocated(bs%x) .or. abs(bs%x - 11.0_8) > 1.0e-12_8) stop 4
  ba = r29_box_a(ia)
  if (allocated(ba%a)) stop 5
  ia = [3, 5]
  ba = r29_box_a(ia)
  if (.not. allocated(ba%a) .or. size(ba%a) /= 2 .or. abs(sum(ba%a) - 8.0_8) > 1.0e-12_8) stop 6
  ba = r29_box_a(make_int_arr_a(.false.))
  if (allocated(ba%a)) stop 7
  ba = r29_box_a(make_int_arr_a(.true.))
  if (.not. allocated(ba%a) .or. size(ba%a) /= 3 .or. abs(sum(ba%a) - 12.0_8) > 1.0e-12_8) stop 8

  ! 2. P2-2: SUBMODULE separate MODULE PROCEDURE inherits INTENT(OUT).
  allocate(sa(3)); sa = [1, 2, 3]
  st_v%x = 99
  st_v%v = [10, 20]
  call reset_both(sa, st_v, was_a, was_bv)
  if (was_a .or. was_bv .or. allocated(sa) .or. allocated(st_v%v) .or. st_v%x /= 42) stop 9

  ! 3. P2-4: Separate EXTERNAL + TypeDecl BIND(C) in PROGRAM and BLOCK.
  if (r29_ext_add(3, 4) /= 34) stop 10
  block
    external :: blk_ext_add
    integer, bind(c, name="r29_c_add") :: blk_ext_add
    if (blk_ext_add(5, 6) /= 56) stop 11
  end block

  ! 4. P2-6: Generic overload resolution with moldless NULL() and NULL(MOLD).
  if (gen_opt(5, null()) /= 105) stop 12
  if (gen_opt(5.0, null()) /= 205) stop 13
  if (gen_ptr(null(ip)) /= -50) stop 14
  if (gen_ptr(7) /= 8) stop 15
  it = 7
  ip => it
  if (gen_ap(ip) /= 57 .or. gen_ap(iv) /= 17) stop 16

  ! 5. P3-R29-1 & P3-R29-Simp 1: eval_elemental_call_masked force_copy on ALLOCATABLE/derived/char.
  allocate(g_arr(3)); g_arr = [10, 20, 30]
  r3 = mutate_and_read((g_arr))
  if (any(r3 /= [10, 20, 30]) .or. any(g_arr /= [999, 999, 999])) stop 17
  allocate(g_scal); g_scal = 50
  r3 = mutate_and_read_scal([1, 2, 3], (g_scal))
  if (any(r3 /= [51, 52, 53]) .or. g_scal /= 888) stop 18
  g_arr = [10, 20, 30]
  r3 = add2_elem((g_arr), clobber_g_arr())
  if (any(r3 /= [11, 21, 31]) .or. allocated(g_arr)) stop 19
  db%v = [3, 4]
  r3 = sum_dbox_elem((db), [1, 2, 3])
  if (any(r3 /= [8, 9, 10])) stop 20
  c4 = 'ABCD'
  r3 = char_code_elem((c4), [1, 2, 3])
  if (any(r3 /= [ichar('A') + 1, ichar('A') + 2, ichar('A') + 3])) stop 21

  ! 6. P3-R29-2: List-directed READ rejects blank COMPLEX components and empty quoted strings,
  !    while fixed-width formatted blank fields remain valid.
  err_cnt = 0
  buf = '(1.0, )'
  read(buf, *, iostat=ios, err=901) cz_rd
  stop 22
901 if (ios > 0) err_cnt = err_cnt + 1
  buf = '( , )'
  read(buf, *, iostat=ios, err=902) cz_rd
  stop 23
902 if (ios > 0) err_cnt = err_cnt + 1
  buf = '(, 2.0)'
  read(buf, *, iostat=ios, err=903) cz_rd
  stop 24
903 if (ios > 0) err_cnt = err_cnt + 1
  buf = "''"
  read(buf, *, iostat=ios, err=904) rf_rd
  stop 25
904 if (ios > 0) err_cnt = err_cnt + 1
  buf = "''"
  read(buf, *, iostat=ios, err=905) iv_rd
  stop 26
905 if (ios > 0) err_cnt = err_cnt + 1
  buf = "''"
  read(buf, *, iostat=ios, err=906) lg
  stop 27
906 if (ios > 0) err_cnt = err_cnt + 1
  buf = "'   '"
  read(buf, *, iostat=ios, err=907) cz_rd
  stop 28
907 if (ios > 0) err_cnt = err_cnt + 1
  if (err_cnt /= 7) stop 29
  buf = '     '
  iv_rd = 9; rf_rd = 9.0; lg = .true.
  read(buf, '(I5)', iostat=ios) iv_rd
  if (ios /= 0 .or. iv_rd /= 0) stop 30
  read(buf, '(F5.1)', iostat=ios) rf_rd
  if (ios /= 0 .or. rf_rd /= 0.0) stop 31
  read(buf, '(L5)', iostat=ios) lg
  if (ios /= 0 .or. lg) stop 32

  stop 299
end program r29_all
"#;
    assert_eq!(run_all(exec_src), 299);
}

#[test]
fn adversarial_round30_sema_modfile_and_irgen() {
    let invalid_cases: &[(&str, &str)] = &[
        (
            "p2_2a_mod_dim_contains",
            "module m\n  dimension :: foo(10)\ncontains\n  subroutine foo()\n  end subroutine\nend module\n",
        ),
        (
            "p2_2a_mod_common_contains",
            "module m\n  common /blk/ foo\ncontains\n  subroutine foo()\n  end subroutine\nend module\n",
        ),
        (
            "p2_2b_proc_ptr_contains",
            "program p\n  procedure(real), pointer :: foo\ncontains\n  subroutine foo()\n  end subroutine\nend program\n",
        ),
        (
            "p2_3a_assumed_size_paren_call",
            "subroutine s(a)\n  integer :: a(*)\n  call foo((a))\nend subroutine\n",
        ),
        (
            "p2_3a_assumed_size_paren_size_const",
            "subroutine s(a)\n  integer :: a(2, *)\n  integer, parameter :: n = size((a), 1)\nend subroutine\n",
        ),
        (
            "p2_3b_assumed_size_member_call",
            "subroutine s(pts)\n  type :: pt\n    integer :: x\n  end type\n  type(pt) :: pts(*)\n  call foo(pts%x)\nend subroutine\n",
        ),
        (
            "p2_3b_assumed_size_member_lbound",
            "subroutine s(pts)\n  type :: pt\n    integer :: x\n  end type\n  type(pt) :: pts(*)\n  integer :: n\n  n = lbound(pts%x, 1)\nend subroutine\n",
        ),
        (
            "p2_4_complexlit_array",
            "program p\n  complex :: z\n  integer :: a(2) = [1, 2]\n  z = (a, 1.0)\nend program\n",
        ),
        (
            "p2_4_complexlit_char_logical",
            "program p\n  complex :: z\n  z = ('hi', .true.)\nend program\n",
        ),
        (
            "p2_4_complexlit_nested_complex",
            "program p\n  complex :: z\n  z = ((1.0, 2.0), 3.0)\nend program\n",
        ),
        (
            "p2_5_iface_ext_deferred_char",
            "program p\n  interface\n    subroutine s1(f)\n      character(len=:), external :: f\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "p2_5_iface_proc_deferred_char",
            "program p\n  interface\n    subroutine s2(f)\n      procedure(character(len=:)) :: f\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "p2_5_iface_proc_unknown_type",
            "program p\n  interface\n    subroutine s3(f)\n      procedure(type(no_such_t)) :: f\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "p2_6a_prog_ext_intr",
            "program p\n  external :: f\n  intrinsic :: f\nend program\n",
        ),
        (
            "p2_6a_prog_inline_ext_intr",
            "program p\n  integer, external, intrinsic :: f\nend program\n",
        ),
        (
            "p2_6a_mod_ext_intr",
            "module m\n  external :: f\n  intrinsic :: f\nend module\n",
        ),
        (
            "p2_6a_blk_ext_intr",
            "program p\n  block\n    external :: f\n    intrinsic :: f\n  end block\nend program\n",
        ),
        (
            "p2_6b_prog_intr_proc_ptr",
            "program p\n  intrinsic :: sin\n  procedure(real), pointer :: sin\nend program\n",
        ),
        (
            "p2_6b_prog_proc_ptr_intr",
            "program p\n  procedure(real), pointer :: sin\n  intrinsic :: sin\nend program\n",
        ),
        (
            "p2_6b_prog_intr_dim",
            "program p\n  intrinsic :: sin\n  dimension :: sin(5)\nend program\n",
        ),
        (
            "p2_6b_prog_ext_init",
            "program p\n  integer, external :: f = 1\nend program\n",
        ),
        (
            "p2_6b_prog_intr_param",
            "program p\n  integer, parameter, intrinsic :: sin = 1\nend program\n",
        ),
        (
            "p2_6b_prog_var_nonptr_proc",
            "program p\n  integer :: f = 1\n  procedure(real) :: f\nend program\n",
        ),
        (
            "p2_6b_prog_dup_nonptr_proc",
            "program p\n  procedure(real) :: f\n  procedure(real) :: f\nend program\n",
        ),
        (
            "p2_6b_prog_var_iface",
            "program p\n  integer :: f = 1\n  interface\n    subroutine f()\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "p2_6c_mod_intr_dim",
            "module m\n  intrinsic :: sin\n  dimension :: sin(5)\nend module\n",
        ),
        (
            "p2_6c_mod_intr_param",
            "module m\n  intrinsic :: sin\n  parameter (sin = 1)\nend module\n",
        ),
        (
            "p2_6c_mod_var_nonptr_proc",
            "module m\n  integer :: f = 1\n  procedure(real) :: f\nend module\n",
        ),
        (
            "p2_6c_mod_dup_ext_typedecl",
            "module m\n  integer, external :: f\n  real, external :: f\nend module\n",
        ),
        (
            "p2_6c_mod_type_ext",
            "module m\n  type :: f\n    integer :: x\n  end type\n  real, external :: f\nend module\n",
        ),
        (
            "p2_6c_mod_var_iface",
            "module m\n  integer :: f = 1\n  interface\n    subroutine f()\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "p2_6d_blk_dup_ext_typedecl",
            "program p\n  block\n    integer, external :: f\n    real, external :: f\n  end block\nend program\n",
        ),
        (
            "p2_6d_blk_var_nonptr_proc",
            "program p\n  block\n    integer :: f = 1\n    procedure(real) :: f\n  end block\nend program\n",
        ),
        (
            "p2_6d_blk_intr_dim",
            "program p\n  block\n    intrinsic :: sin\n    dimension :: sin(5)\n  end block\nend program\n",
        ),
        (
            "p2_6d_blk_type_ext",
            "program p\n  block\n    type :: t\n      integer :: x\n    end type\n    external :: t\n  end block\nend program\n",
        ),
        (
            "p2_8_present_paren",
            "subroutine s(opt)\n  integer, optional :: opt\n  logical :: ok\n  ok = present((opt))\nend subroutine\n",
        ),
        (
            "p2_8_allocated_paren",
            "subroutine s(a)\n  integer, allocatable :: a\n  logical :: ok\n  ok = allocated(array=(a))\nend subroutine\n",
        ),
        (
            "p2_8_associated_paren",
            "subroutine s(p)\n  integer, pointer :: p\n  logical :: ok\n  ok = associated((p))\nend subroutine\n",
        ),
        (
            "p2_8_null_paren",
            "subroutine s(p)\n  integer, pointer :: p\n  p => null(mold=(p))\nend subroutine\n",
        ),
    ];
    for (tag, bad) in invalid_cases {
        let file = parse(bad, SourceForm::Free).unwrap_or_else(|e| panic!("parse {tag}: {e:?}"));
        let errs = analyze_units(
            &[SourceUnit {
                file_name: format!("{tag}.f90"),
                external_only: false,
                file,
            }],
            SemaOptions::default(),
        )
        .expect_err(&format!("expected Sema error for {tag}"));
        assert!(
            errs.iter().any(|d| d.phase == Phase::Sema),
            "expected Phase::Sema for {tag}, got: {errs:?}"
        );
    }

    let mod_src = r#"
module m_r30_p1
  implicit none
  abstract interface
    function fn_iface(n)
      integer, intent(in) :: n
      character(len=n) :: fn_iface
    end function
    integer function f_match(x)
      integer, intent(in) :: x
    end function
  end interface
  procedure(fn_iface), pointer :: fp => null()
  procedure(f_match), pointer :: x => null()
end module m_r30_p1

module m_r30_s1
  implicit none
  type :: pt
    sequence
    integer :: x
  end type
end module m_r30_s1

module m_r30_s2
  use m_r30_s1, only: pt1 => pt
  type :: pt
    sequence
    integer :: x
  end type
  type(pt1), parameter :: a = pt1(1)
  type(pt),  parameter :: b = pt(2)
  type(pt1), parameter :: arr(2) = merge(a, b, [.true., .false.])
  type(pt1), parameter :: sc = merge(a, b, .false.)
end module m_r30_s2
"#;
    let mf = parse(mod_src, SourceForm::Free).expect("parse mod_src");
    let (_hir, mods) = analyze_units(
        &[SourceUnit {
            file_name: String::from("r30_mods.f90"),
            external_only: false,
            file: mf,
        }],
        SemaOptions::default(),
    )
    .expect("sema mod_src");
    for mname in ["m_r30_p1", "m_r30_s2"] {
        let iface = mods.iter().find(|m| m.name == mname).expect(mname);
        let text = super::modfile::serialize_mod(iface);
        assert!(
            super::modfile::deserialize_mod(&text).is_some(),
            "{mname}.mod failed round-trip:\n{text}"
        );
    }

    let exec_src = r#"
module m_r30_rt
  implicit none
  type :: pt
    sequence
    integer :: x
  end type
  type :: rbox
    real(8), allocatable :: v
  end type
  type :: cbox
    complex(8), allocatable :: z
  end type
  type :: abox
    integer, allocatable :: a(:)
  end type
  type :: dwrap
    integer, allocatable :: v(:)
  end type
  abstract interface
    function fn_c(n)
      integer, intent(in) :: n
      character(len=n) :: fn_c
    end function
  end interface
  procedure(fn_c), pointer :: gfp => null()
  integer, target :: g_src(5:7) = [10, 20, 30]
contains
  function make_str(n) result(s)
    integer, intent(in) :: n
    character(len=n) :: s
    s = repeat('Z', n)
  end function
  function get_ptr() result(p)
    integer, pointer :: p(:)
    p => g_src
  end function
  subroutine check_pts(pts, ok)
    type(pt), intent(in) :: pts(*)
    integer, intent(out) :: ok
    integer :: s(2)
    s = pts(1:2)%x
    if (pts(1)%x == 11 .and. s(1) == 11 .and. s(2) == 22) then
      ok = 1
    else
      ok = 0
    end if
  end subroutine
  subroutine check_inq(opt, a, p, ok)
    integer, optional, intent(in) :: opt
    integer, allocatable, intent(in) :: a
    integer, pointer, intent(in) :: p
    integer, intent(out) :: ok
    if (present(opt) .and. allocated(a) .and. associated(p)) then
      ok = 1
    else
      ok = 0
    end if
  end subroutine
end module m_r30_rt

module m_r30_seq2
  use m_r30_rt, only: pt1 => pt
  type :: pt
    sequence
    integer :: x
  end type
  type(pt1), parameter :: pa = pt1(11)
  type(pt),  parameter :: pb = pt(22)
  type(pt1), parameter :: parr(2) = merge(pa, pb, [.true., .false.])
  type(pt1), parameter :: psc = merge(pa, pb, .false.)
end module m_r30_seq2

program r30_all
  use m_r30_rt
  use m_r30_seq2, only: parr, psc
  implicit none
  integer :: trunc
  real :: x, rpart
  complex :: c
  type(rbox) :: rb, rb2
  type(cbox) :: cb
  type(abox) :: ab, ab2
  type(dwrap) :: dw1, dw2, dwm
  type(pt) :: pts_v(2)
  integer, allocatable :: ia(:), ia2(:), sa
  real(8), allocatable :: ra(:)
  integer, target :: tv
  integer, pointer :: tp
  integer :: ok, ival, u
  character(len=8) :: ln1, ln2, ln3
  character(len=3) :: s3

  trunc(x) = x
  rpart(c) = c

  ! 1. P3-1: Statement function Cast in StructCtor allocatable components.
  x = 3.7
  rb = rbox(trunc(x))
  if (.not. allocated(rb%v) .or. abs(rb%v - 3.0d0) > 1.0d-12) stop 1
  cb = cbox(rpart((1.5, 2.5)))
  if (.not. allocated(cb%z) .or. abs(real(cb%z) - 1.5d0) > 1.0d-12 .or. abs(aimag(cb%z)) > 1.0d-12) stop 2
  ival = 42
  rb2 = rbox(ival)
  if (.not. allocated(rb2%v) .or. abs(rb2%v - 42.0d0) > 1.0d-12) stop 3

  ! 2. P3-2: Cross-type allocatable array assignment preserves RHS LBOUND (and forces 1 for Call).
  allocate(ia(5:7))
  ia = [1, 2, 3]
  ra = ia
  if (lbound(ra, 1) /= 5 .or. ubound(ra, 1) /= 7) stop 4
  if (abs(ra(5) - 1.0d0) > 1.0d-12 .or. abs(ra(7) - 3.0d0) > 1.0d-12) stop 5
  allocate(ia2(-2:0))
  ia2 = [4, 5, 6]
  ra = ia2
  if (lbound(ra, 1) /= 5 .or. ubound(ra, 1) /= 7 .or. abs(ra(5) - 4.0d0) > 1.0d-12) stop 6
  deallocate(ia2)
  allocate(ia2(-2:2))
  ia2 = [10, 20, 30, 40, 50]
  ra = ia2
  if (lbound(ra, 1) /= -2 .or. ubound(ra, 1) /= 2 .or. abs(ra(-2) - 10.0d0) > 1.0d-12) stop 7
  ra = get_ptr()
  if (lbound(ra, 1) /= 1 .or. ubound(ra, 1) /= 3 .or. abs(ra(1) - 10.0d0) > 1.0d-12) stop 8

  ! 3. P3-3: StructCtor allocatable array component forces LBOUND=1 for Call, preserves var LBOUND.
  ab = abox(get_ptr())
  if (.not. allocated(ab%a) .or. lbound(ab%a, 1) /= 1 .or. ubound(ab%a, 1) /= 3) stop 9
  if (ab%a(1) /= 10 .or. ab%a(3) /= 30) stop 10
  ab2 = abox(ia)
  if (.not. allocated(ab2%a) .or. lbound(ab2%a, 1) /= 5 .or. ubound(ab2%a, 1) /= 7) stop 11
  if (ab2%a(5) /= 1 .or. ab2%a(7) /= 3) stop 12

  ! 4. P3-4: BACKSPACE multi-line scratch file.
  open(newunit=u, status='scratch')
  write(u, '(A)') 'line1'
  write(u, '(A)') 'line2'
  write(u, '(A)') 'line3'
  backspace(u)
  read(u, '(A)') ln3
  if (trim(ln3) /= 'line3') stop 13
  backspace(u)
  backspace(u)
  read(u, '(A)') ln2
  if (trim(ln2) /= 'line2') stop 14
  backspace(u)
  backspace(u)
  read(u, '(A)') ln1
  if (trim(ln1) /= 'line1') stop 15
  close(u)

  ! 5. P3-Simp 1 + P2-1 + P2-3 + P2-7 + P2-8 runtime checks.
  dw1 = dwrap([1, 2])
  dw2 = dwrap([9, 8, 7])
  dwm = merge(dw1, dw2, .false.)
  if (.not. allocated(dwm%v) .or. size(dwm%v) /= 3 .or. dwm%v(1) /= 9) stop 16
  if (merge(10, 20, .true.) /= 10 .or. merge(10, 20, .false.) /= 20) stop 17
  if (parr(1)%x /= 11 .or. parr(2)%x /= 22 .or. psc%x /= 22) stop 18
  gfp => make_str
  s3 = gfp(3)
  if (s3 /= 'ZZZ') stop 19
  pts_v = [pt(11), pt(22)]
  call check_pts(pts_v, ok)
  if (ok /= 1) stop 20
  allocate(sa)
  sa = 5
  tv = 7
  tp => tv
  call check_inq(1, sa, tp, ok)
  if (ok /= 1) stop 21
  tp => null(tp)
  if (associated(tp)) stop 22

  stop 300
end program r30_all
"#;
    assert_eq!(run_all(exec_src), 300);
}

#[test]
fn adversarial_round31_sema_modfile_and_irgen() {
    let invalid_cases: &[(&str, &str)] = &[
        (
            "p2_1_assoc_paren_ptr",
            "program p\n  integer, pointer :: a, b\n  logical :: ok\n  ok = associated(a, (b))\nend program\n",
        ),
        (
            "p2_1_assoc_char_len_mismatch",
            "program p\n  character(len=4), pointer :: cp\n  character(len=5), target :: cs\n  logical :: ok\n  ok = associated(cp, cs)\nend program\n",
        ),
        (
            "p2_2_alt_return_extra",
            "module m\ncontains\n  subroutine s(x)\n    integer, intent(in) :: x\n  end subroutine\nend module\nprogram p\n  use m\n  call s(1, *10)\n10 continue\nend program\n",
        ),
        (
            "p2_2_alt_return_missing",
            "subroutine s(x, *, *)\n  integer, intent(in) :: x\nend subroutine\nprogram p\n  call s(1, *10)\n10 continue\nend program\n",
        ),
        (
            "p2_2_alt_return_generic_mismatch",
            "module m\n  interface g\n    module procedure s0\n  end interface\ncontains\n  subroutine s0(x)\n    integer, intent(in) :: x\n  end subroutine\nend module\nprogram p\n  use m\n  call g(1, *10)\n10 continue\nend program\n",
        ),
        (
            "p2_2_alt_return_intrinsic_sub",
            "program p\n  real :: r\n  call random_number(r, *10)\n10 continue\nend program\n",
        ),
        (
            "p2_3_intr_ptr_shape",
            "program p\n  intrinsic :: shape\n  procedure(), pointer :: fp\n  fp => shape\nend program\n",
        ),
        (
            "p2_3_intr_ptr_reshape",
            "program p\n  intrinsic :: reshape\n  procedure(), pointer :: fp\n  fp => reshape\nend program\n",
        ),
        (
            "p2_3_intr_ptr_associated",
            "program p\n  intrinsic :: associated\n  procedure(), pointer :: fp\n  fp => associated\nend program\n",
        ),
        (
            "p2_3_intr_arg_max",
            "program p\n  intrinsic :: max\n  call take_fn(max)\ncontains\n  subroutine take_fn(f)\n    external :: f\n  end subroutine\nend program\n",
        ),
        (
            "p2_4_mod_proc_ptr_in_generic",
            "module m\n  abstract interface\n    subroutine si(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\n  procedure(si), pointer :: pp => null()\n  interface g\n    procedure :: pp\n  end interface\nend module\n",
        ),
        (
            "p2_4_prog_proc_ptr_in_generic",
            "program p\n  abstract interface\n    subroutine si(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\n  procedure(si), pointer :: pp => null()\n  interface g\n    procedure :: pp\n  end interface\nend program\n",
        ),
        (
            "p2_4_blk_proc_ptr_in_generic",
            "program p\n  abstract interface\n    subroutine si(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\n  block\n    procedure(si), pointer :: pp => null()\n    interface g\n      procedure :: pp\n    end interface\n  end block\nend program\n",
        ),
        (
            "p2_5_iface_imp_none_dummy",
            "module m\n  interface\n    subroutine s(x)\n      implicit none\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "p2_5_iface_imp_none_result",
            "module m\n  interface\n    function f()\n      implicit none\n    end function\n  end interface\nend module\n",
        ),
        (
            "p2_5_iface_intr_dummy",
            "module m\n  interface\n    subroutine s(g)\n      real, intrinsic :: g\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "p2_5_iface_intr_result",
            "module m\n  interface\n    function f()\n      real, intrinsic :: f\n    end function\n  end interface\nend module\n",
        ),
        (
            "p2_5_iface_ext_and_intr",
            "module m\n  interface\n    subroutine s()\n      real, external, intrinsic :: h\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "p2_5_proc_intr_dummy",
            "module m\ncontains\n  subroutine s(g)\n    real, intrinsic :: g\n  end subroutine\nend module\n",
        ),
        (
            "p2_5_proc_intr_result",
            "module m\ncontains\n  function f()\n    real, intrinsic :: f\n  end function\nend module\n",
        ),
        (
            "p2_6_1_blk_var_iface",
            "program p\n  block\n    integer :: b\n    interface\n      subroutine b()\n      end subroutine\n    end interface\n  end block\nend program\n",
        ),
        (
            "p2_6_1_mod_dup_iface_body",
            "module m\n  interface\n    subroutine f()\n    end subroutine\n    subroutine f()\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "p2_6_1_prog_proc_iface_conflict",
            "program p\n  procedure(real) :: f\n  interface\n    real function f()\n    end function\n  end interface\nend program\n",
        ),
        (
            "p2_6_2_mod_type_dim",
            "module m\n  type :: t\n    integer :: x\n  end type\n  dimension :: t(3)\nend module\n",
        ),
        (
            "p2_6_2_prog_type_dim",
            "program p\n  type :: t\n    integer :: x\n  end type\n  dimension :: t(3)\nend program\n",
        ),
        (
            "p2_6_2_blk_type_dim",
            "program p\n  block\n    type :: t\n      integer :: x\n    end type\n    dimension :: t(3)\n  end block\nend program\n",
        ),
        (
            "p2_6_3_mod_alloc_f77_param",
            "module m\n  allocatable :: p(:)\n  parameter (p = 1)\nend module\n",
        ),
        (
            "p2_6_3_prog_param_save",
            "program p\n  integer, parameter, save :: k = 1\nend program\n",
        ),
        (
            "p2_6_3_blk_param_target",
            "program p\n  block\n    integer, parameter, target :: k = 1\n  end block\nend program\n",
        ),
        (
            "p2_6_4_mod_ext_save",
            "module m\n  external :: f\n  save :: f\nend module\n",
        ),
        (
            "p2_6_4_mod_ext_common",
            "module m\n  external :: f\n  common /c/ f\nend module\n",
        ),
        (
            "p2_6_4_prog_ext_data",
            "program p\n  external :: f\n  data f /1.0/\nend program\n",
        ),
        (
            "p2_6_4_blk_proc_save",
            "program p\n  block\n    procedure(real) :: ext_r\n    save :: ext_r\n  end block\nend program\n",
        ),
        (
            "p2_6_4_prog_intr_target",
            "program p\n  intrinsic :: sin\n  target :: sin\nend program\n",
        ),
        (
            "p2_6_5_mod_ext_and_proc",
            "module m\n  external :: g\n  procedure(real) :: g\nend module\n",
        ),
        (
            "p2_6_5_prog_ext_and_proc",
            "program p\n  external :: g\n  procedure(real) :: g\nend program\n",
        ),
        (
            "p2_6_5_blk_ext_and_proc",
            "program p\n  block\n    external :: g\n    procedure(real) :: g\n  end block\nend program\n",
        ),
    ];
    for (tag, bad) in invalid_cases {
        let file = parse(bad, SourceForm::Free).unwrap_or_else(|e| panic!("parse {tag}: {e:?}"));
        let errs = analyze_units(
            &[SourceUnit {
                file_name: format!("{tag}.f90"),
                external_only: false,
                file,
            }],
            SemaOptions::default(),
        )
        .expect_err(&format!("expected Sema error for {tag}"));
        assert!(
            errs.iter().any(|d| d.phase == Phase::Sema),
            "expected Phase::Sema for {tag}, got: {errs:?}"
        );
    }

    let exec_src = r#"
module m_r31
  implicit none
  type :: rbox
    real(8), allocatable :: a(:)
  end type
  interface alt_gen
    module procedure alt_0, alt_1, alt_2
  end interface
  integer, target :: g_itgt(5:7) = [10, 20, 30]
contains
  subroutine alt_0(x, out)
    integer, intent(in) :: x
    integer, intent(out) :: out
    out = x + 100
  end subroutine
  subroutine alt_1(x, out, *)
    integer, intent(in) :: x
    integer, intent(out) :: out
    out = x + 200
    if (x > 0) return 1
  end subroutine
  subroutine alt_2(x, out, *, *)
    integer, intent(in) :: x
    integer, intent(out) :: out
    out = x + 300
    if (x == 2) return 2
    if (x == 1) return 1
  end subroutine
  function get_iptr() result(p)
    integer, pointer :: p(:)
    p => g_itgt
  end function
  function make_i4(flag) result(r)
    logical, intent(in) :: flag
    integer(4), allocatable :: r
    if (flag) then
      allocate(r)
      r = 17
    end if
  end function
  function make_iarr(flag) result(r)
    logical, intent(in) :: flag
    integer(4), allocatable :: r(:)
    if (flag) then
      allocate(r(5:7))
      r = [4, 5, 6]
    end if
  end function
  subroutine chk_s(x, tag)
    real(8), value, optional :: x
    integer, intent(out) :: tag
    if (present(x)) then
      tag = nint(x)
    else
      tag = -1
    end if
  end subroutine
  subroutine chk_a(x, tag)
    real(8), value, optional :: x(:)
    integer, intent(out) :: tag
    if (present(x)) then
      tag = size(x) * 100 + nint(sum(x))
    else
      tag = -2
    end if
  end subroutine
  subroutine chk_e(x, tag)
    real(8), value, optional :: x(3)
    integer, intent(out) :: tag
    if (present(x)) then
      tag = nint(x(1) + x(2) + x(3))
    else
      tag = -3
    end if
  end subroutine
  subroutine fwd_opt(opt_i, opt_v, opt_a, t1, t2, t3, t4)
    integer(4), optional :: opt_i
    integer(4), value, optional :: opt_v
    integer(4), optional :: opt_a(:)
    integer, intent(out) :: t1, t2, t3, t4
    call chk_s(opt_i, t1)
    call chk_s(opt_v, t2)
    call chk_a(opt_a, t3)
    call chk_e(opt_a, t4)
  end subroutine
  elemental real(8) function ef_opt(u, y)
    real(8), intent(in) :: u
    real(8), value, optional :: y
    if (present(y)) then
      ef_opt = u + y
    else
      ef_opt = u * 10.0d0
    end if
  end function
end module m_r31

program r31_all
  use m_r31
  implicit none
  intrinsic :: dabs
  abstract interface
    real(8) function r8_fn(x)
      real(8), intent(in) :: x
    end function
  end interface
  procedure(r8_fn), pointer :: fn_p
  type(rbox) :: b(2)
  integer(4), allocatable :: sa, arr(:)
  integer(4), pointer :: sp => null(), pa(:) => null()
  real(8), pointer :: rp => null(), rpa(:) => null()
  integer(4), target :: stgt = 9, atgt(3) = [2, 3, 4]
  character(len=:), pointer :: cp_def
  character(len=5), target :: cs5 = 'hello'
  real(8) :: a(3), r(3)
  logical :: m(3)
  integer :: i, t1, t2, t3, t4, out, hit, u, iv
  character(len=8) :: lines(2)

  ! 1. P3-1: FORALL allocatable array assignment with cross-type Cast preserves RHS LBOUND.
  allocate(arr(5:7))
  arr = [1, 2, 3]
  forall (i = 1:2)
    b(i)%a = arr
  end forall
  if (lbound(b(1)%a, 1) /= 5 .or. ubound(b(1)%a, 1) /= 7) stop 1
  if (abs(b(1)%a(5) - 1.0d0) > 1.0d-12 .or. abs(b(2)%a(7) - 3.0d0) > 1.0d-12) stop 2
  deallocate(b(1)%a, b(2)%a)
  forall (i = 1:2)
    b(i)%a = get_iptr()
  end forall
  if (lbound(b(1)%a, 1) /= 1 .or. ubound(b(1)%a, 1) /= 3 .or. abs(b(1)%a(1) - 10.0d0) > 1.0d-12) stop 3
  deallocate(arr)

  ! 2. P3-2: Cross-type Cast on VALUE, OPTIONAL actuals (absent/unallocated/null vs present).
  call chk_s(sa, t1)
  call chk_s(sp, t2)
  call chk_s(null(rp), t3)
  call chk_s(make_i4(.false.), t4)
  if (t1 /= -1 .or. t2 /= -1 .or. t3 /= -1 .or. t4 /= -1) stop 4

  call chk_a(arr, t1)
  call chk_a(pa, t2)
  call chk_a(null(rpa), t3)
  call chk_a(make_iarr(.false.), t4)
  if (t1 /= -2 .or. t2 /= -2 .or. t3 /= -2 .or. t4 /= -2) stop 5

  call chk_e(arr, t1)
  call chk_e(pa, t2)
  call chk_e(null(rpa), t3)
  call chk_e(make_iarr(.false.), t4)
  if (t1 /= -3 .or. t2 /= -3 .or. t3 /= -3 .or. t4 /= -3) stop 6

  call fwd_opt(t1=t1, t2=t2, t3=t3, t4=t4)
  if (t1 /= -1 .or. t2 /= -1 .or. t3 /= -2 .or. t4 /= -3) stop 7

  a = [1.0d0, 2.0d0, 3.0d0]
  m = [.true., .false., .true.]
  r = ef_opt(a, sa)
  if (abs(r(1) - 10.0d0) > 1.0d-12 .or. abs(r(3) - 30.0d0) > 1.0d-12) stop 8
  r = ef_opt(a, arr)
  if (abs(r(2) - 20.0d0) > 1.0d-12) stop 9
  r = 0.0d0
  where (m) r = ef_opt(a, sa)
  if (abs(r(1) - 10.0d0) > 1.0d-12 .or. abs(r(2)) > 1.0d-12 .or. abs(r(3) - 30.0d0) > 1.0d-12) stop 10

  allocate(sa)
  sa = 12
  sp => stgt
  allocate(arr(5:7))
  arr = [1, 2, 3]
  pa => atgt
  call chk_s(sa, t1)
  call chk_s(sp, t2)
  call chk_s(make_i4(.true.), t3)
  if (t1 /= 12 .or. t2 /= 9 .or. t3 /= 17) stop 11
  call chk_a(arr, t1)
  call chk_a(pa, t2)
  call chk_a(make_iarr(.true.), t3)
  if (t1 /= 306 .or. t2 /= 309 .or. t3 /= 315) stop 12
  call chk_e(arr, t1)
  call chk_e(pa, t2)
  call chk_e(make_iarr(.true.), t3)
  if (t1 /= 6 .or. t2 /= 9 .or. t3 /= 15) stop 13
  call fwd_opt(sa, sp, arr, t1, t2, t3, t4)
  if (t1 /= 12 .or. t2 /= 9 .or. t3 /= 306 .or. t4 /= 6) stop 14
  r = ef_opt(a, sa)
  if (abs(r(1) - 13.0d0) > 1.0d-12 .or. abs(r(3) - 15.0d0) > 1.0d-12) stop 15
  r = ef_opt(a, arr)
  if (abs(r(1) - 2.0d0) > 1.0d-12 .or. abs(r(3) - 6.0d0) > 1.0d-12) stop 16
  r = 0.0d0
  where (m) r = ef_opt(a, arr)
  if (abs(r(1) - 2.0d0) > 1.0d-12 .or. abs(r(2)) > 1.0d-12 .or. abs(r(3) - 6.0d0) > 1.0d-12) stop 17

  ! 3. P2-2 valid generic alternate-return disambiguation.
  call alt_gen(5, out)
  if (out /= 105) stop 18
  hit = 0
  call alt_gen(5, out, *101)
  stop 19
101 hit = hit + 1
  if (out /= 205) stop 20
  call alt_gen(2, out, *102, *103)
  stop 21
102 stop 22
103 hit = hit + 2
  if (out /= 302 .or. hit /= 3) stop 23

  ! 4. P2-1 + P2-3 + P3-Simp 2 valid paths.
  cp_def => cs5
  if (.not. associated(cp_def, cs5) .or. .not. associated(sp, stgt)) stop 24
  fn_p => dabs
  if (abs(fn_p(-6.5d0) - 6.5d0) > 1.0d-12) stop 25
  lines(1) = 'bad'
  lines(2) = '123'
  hit = 0
  block
    integer, allocatable :: blk_tmp(:)
    allocate(blk_tmp(4))
    read(lines, *, err=201) iv
    stop 26
  end block
201 hit = hit + 1
  open(newunit=u, status='scratch')
  read(u, *, end=202) iv
  stop 27
202 hit = hit + 2
  close(u)
  if (hit /= 3) stop 28

  stop 311
end program r31_all
"#;
    assert_eq!(run_all(exec_src), 311);
}

#[test]
fn adversarial_round32_sema_modfile_and_irgen() {
    let invalid_cases: &[(&str, &str)] = &[
        // P2-1: Positional alternate-return and keyword ordering.
        (
            "p2_1_alt_wrong_pos",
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
            "p2_1_alt_after_kw",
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
            "p2_1_alt_omitted_before_alt",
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
            "p2_1_alt_generic_mismatch",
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
            "p2_1_generic_pos_after_kw",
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
        // P2-3a: BLOCK reverse-order conflicts with INTERFACE bodies.
        (
            "p2_3a_block_iface_before_var",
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
            "p2_3a_block_iface_before_param",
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
            "p2_3a_block_iface_before_proc_ptr",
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
            "p2_3a_block_iface_before_ext",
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
            "p2_3a_block_iface_before_intr",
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
            "p2_3a_block_iface_before_save",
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
            "p2_3a_block_iface_before_dim",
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
            "p2_3a_block_iface_before_data",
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
        // P2-3b: EXTERNAL + INTERFACE body in all 3 scopes.
        (
            "p2_3b_mod_ext_iface_body",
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
            "p2_3b_proc_ext_iface_body",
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
            "p2_3b_block_ext_iface_body",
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
        // P2-3c: INTERFACE body / PROCEDURE colliding with proc_name or result_name.
        (
            "p2_3c_iface_collides_sub",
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
            "p2_3c_proc_collides_sub",
            r#"
subroutine s()
  procedure() :: s
end subroutine
"#,
        ),
        (
            "p2_3c_iface_collides_result",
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
            "p2_3c_proc_ptr_collides_func_with_result",
            r#"
function f() result(r)
  real :: r
  procedure(real), pointer :: f
  r = 1.0
end function
"#,
        ),
        (
            "p2_3c_non_ptr_proc_collides_result",
            r#"
function f() result(r)
  procedure(real) :: r
  r = 1.0
end function
"#,
        ),
        // P2-3d: Non-dummy EXTERNAL array/pointer inside INTERFACE body.
        (
            "p2_3d_iface_body_ext_ptr",
            r#"
module m
  interface
    subroutine s()
      real, external, pointer :: h
    end subroutine
  end interface
end module
"#,
        ),
        (
            "p2_3d_iface_body_ext_dim",
            r#"
module m
  interface
    subroutine s()
      real, external, dimension(3) :: g
    end subroutine
  end interface
end module
"#,
        ),
        // P2-3e: Executable-body DATA targeting derived type or procedure.
        (
            "p2_3e_body_data_type",
            r#"
program p
  type :: t
    integer :: a
  end type
  continue
  data t /1/
end program
"#,
        ),
        (
            "p2_3e_body_data_contains",
            r#"
program p
  continue
  data foo /1/
contains
  subroutine foo()
  end subroutine
end program
"#,
        ),
        (
            "p2_3e_body_data_iface",
            r#"
program p
  interface
    subroutine foo()
    end subroutine
  end interface
  continue
  data foo /1/
end program
"#,
        ),
        // P2-3f: POINTER+TARGET and SAVE on dummy/result.
        (
            "p2_3f_mod_ptr_target_inline",
            r#"
module m
  integer, pointer, target :: p
end module
"#,
        ),
        (
            "p2_3f_mod_ptr_target_standalone",
            r#"
module m
  pointer :: p
  target :: p
end module
"#,
        ),
        (
            "p2_3f_mod_proc_ptr_target",
            r#"
module m
  abstract interface
    subroutine s()
    end subroutine
  end interface
  procedure(s), pointer, target :: fp
end module
"#,
        ),
        (
            "p2_3f_proc_ptr_target",
            r#"
program p
  integer, pointer :: x
  target :: x
end program
"#,
        ),
        (
            "p2_3f_block_ptr_target",
            r#"
program p
  block
    integer, pointer, target :: x
  end block
end program
"#,
        ),
        (
            "p2_3f_iface_ptr_target",
            r#"
module m
  interface
    subroutine s(x)
      integer, pointer, target :: x
    end subroutine
  end interface
end module
"#,
        ),
        (
            "p2_3f_save_on_dummy",
            r#"
subroutine s(x)
  integer, save :: x
  x = 1
end subroutine
"#,
        ),
        (
            "p2_3f_save_on_result",
            r#"
function f() result(r)
  integer :: r
  save :: r
  r = 1
end function
"#,
        ),
        (
            "p2_3f_iface_save_on_dummy",
            r#"
module m
  interface
    subroutine s(x)
      integer, save :: x
    end subroutine
  end interface
end module
"#,
        ),
        // P2-4: CALL on non-subroutines.
        (
            "p2_4_call_local_var",
            r#"
program p
  integer :: x
  x = 1
  call x()
end program
"#,
        ),
        (
            "p2_4_call_param",
            r#"
program p
  integer, parameter :: k = 1
  call k()
end program
"#,
        ),
        (
            "p2_4_call_derived_type",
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
            "p2_4_call_intrinsic_fn",
            r#"
program p
  intrinsic :: sin
  call sin(1.0)
end program
"#,
        ),
        (
            "p2_4_call_stmt_func",
            r#"
program p
  integer :: sf, x
  sf(x) = x + 1
  call sf(1)
end program
"#,
        ),
        // P2-5: Implicit variable shadowing non-variable entities.
        (
            "p2_5_assign_func_with_result",
            r#"
function f(x) result(r)
  integer :: x, r
  f = x + 1
  r = 0
end function
"#,
        ),
        (
            "p2_5_assign_subroutine_name",
            r#"
subroutine s()
  s = 1
end subroutine
"#,
        ),
        (
            "p2_5_assign_derived_type",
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
            "p2_5_assign_external",
            r#"
program p
  external :: sub
  sub = 5
end program
"#,
        ),
        (
            "p2_5_assign_intrinsic",
            r#"
program p
  intrinsic :: sin
  sin = 5.0
end program
"#,
        ),
        (
            "p2_5_assign_contains_proc",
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
            "p2_5_assign_stmt_func",
            r#"
program p
  sf(x) = x + 1.0
  sf = 2.0
end program
"#,
        ),
        // P2-6: IMPLICIT NONE undeclared function calls & INTRINSIC sub as fn.
        (
            "p2_6_implicit_none_typo_fn",
            r#"
program p
  implicit none
  integer :: arr(5), x
  x = ar(1)
end program
"#,
        ),
        (
            "p2_6_implicit_none_untyped_ext",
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
            "p2_6_implicit_none_untyped_dummy_proc",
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
            "p2_6_implicit_none_untyped_proc_ptr",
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
            "p2_6_intrinsic_sub_as_fn",
            r#"
program p
  intrinsic :: random_number
  real :: x, y
  x = random_number(y)
end program
"#,
        ),
        // P2-7: Derived-type component attributes, non-TypeDecl stmts, BIND(C)+SEQUENCE.
        (
            "p2_7_bind_c_and_sequence",
            r#"
program p
  type, bind(c) :: t
    sequence
    integer :: a
  end type
end program
"#,
        ),
        (
            "p2_7_comp_param_attr",
            r#"
program p
  type :: t
    integer, parameter :: k = 5
  end type
end program
"#,
        ),
        (
            "p2_7_comp_intent_attr",
            r#"
program p
  type :: t
    integer, intent(in) :: i
  end type
end program
"#,
        ),
        (
            "p2_7_comp_external_attr",
            r#"
program p
  type :: t
    integer, external :: f
  end type
end program
"#,
        ),
        (
            "p2_7_comp_contiguous_non_ptr",
            r#"
program p
  type :: t
    integer, contiguous :: a(3)
  end type
end program
"#,
        ),
        (
            "p2_7_comp_common_stmt",
            r#"
program p
  type :: t
    integer :: a
    common /blk/ c
  end type
end program
"#,
        ),
    ];

    for (name, src) in invalid_cases {
        assert!(
            compile_source(src).is_err(),
            "Round 32 invalid case `{name}` should have failed semantic analysis"
        );
    }

    // P2-Simp 3: intrinsic subroutine with `*label` emits exactly one diagnostic.
    let intr_alt_err = compile_source(
        r#"
program p
  real :: x
  call random_number(x, *10)
10 continue
end program
"#,
    )
    .expect_err("random_number with *10 must fail");
    assert_eq!(
        intr_alt_err.len(),
        1,
        "expected 1 error, got: {intr_alt_err:?}"
    );

    // P2-2: Generic INTERFACE body in MODULE is exported as a visible specific procedure in .mod.
    let mod_src = r#"
module r32_gen_mod
  implicit none
  interface my_gen
    integer function r32_ext_sum(a)
      integer, intent(in) :: a(:)
    end function
  end interface
end module r32_gen_mod
"#;
    let parsed_mod = parse(mod_src, SourceForm::Free).expect("parse r32_gen_mod");
    let (_, ifaces) = analyze_units(
        &[SourceUnit {
            file_name: String::from("r32_gen_mod.f90"),
            external_only: false,
            file: parsed_mod,
        }],
        SemaOptions::default(),
    )
    .expect("analyze r32_gen_mod");
    let m = ifaces
        .iter()
        .find(|i| i.name == "r32_gen_mod")
        .expect("r32_gen_mod");
    assert!(
        m.procs.contains_key("r32_ext_sum"),
        "specific body in generic INTERFACE must be exported in .mod"
    );
    let ser = serialize_mod(m);
    let decoded = deserialize_mod(&ser).expect("decode r32_gen_mod");
    assert!(decoded.procs.contains_key("r32_ext_sum"));

    let exec_src = r#"
integer function r32_ext_sum(a)
  implicit none
  integer, intent(in) :: a(:)
  r32_ext_sum = sum(a) + size(a) * 10
end function r32_ext_sum

subroutine r32_blk_add(x, y)
  implicit none
  integer, intent(in) :: x
  integer, intent(out) :: y
  y = x * 3 + 1
end subroutine r32_blk_add

module r32_mod
  use ieee_arithmetic
  implicit none
  type :: r32_box
    integer :: v = -1
    integer :: clen = -1
  end type
  interface my_gen
    integer function r32_ext_sum(a)
      integer, intent(in) :: a(:)
    end function
  end interface
  interface alt_pos_gen
    module procedure alt_s1, alt_s2
  end interface
  interface assignment(=)
    module procedure assign_box_elem_i, assign_box_arr_opt, assign_box_ptr_opt, assign_box_char_opt
  end interface
contains
  subroutine alt_s1(x, *, out)
    integer, intent(in) :: x
    integer, intent(out) :: out
    out = x + 100
    return 1
  end subroutine

  subroutine alt_s2(*, x, out)
    integer, intent(in) :: x
    integer, intent(out) :: out
    out = x + 200
    return 1
  end subroutine

  elemental subroutine assign_box_elem_i(lhs, rhs)
    type(r32_box), intent(out) :: lhs
    integer, intent(in), optional :: rhs
    if (present(rhs)) then
      lhs%v = rhs + 10
    else
      lhs%v = 0
    end if
    lhs%clen = 0
  end subroutine

  subroutine assign_box_arr_opt(lhs, rhs)
    type(r32_box), intent(out) :: lhs
    integer, intent(in), optional :: rhs(:)
    if (present(rhs)) then
      lhs%v = sum(rhs) + size(rhs) * 100
    else
      lhs%v = -7
    end if
    lhs%clen = 0
  end subroutine

  subroutine assign_box_ptr_opt(lhs, rhs)
    type(r32_box), intent(out) :: lhs
    real(8), pointer, intent(in), optional :: rhs(:)
    if (present(rhs)) then
      if (associated(rhs)) then
        lhs%v = int(sum(rhs)) + 1000
      else
        lhs%v = 500
      end if
    else
      lhs%v = -9
    end if
    lhs%clen = 0
  end subroutine

  subroutine assign_box_char_opt(lhs, rhs)
    type(r32_box), intent(out) :: lhs
    character(len=*), intent(in), optional :: rhs
    if (present(rhs)) then
      lhs%v = iachar(rhs(1:1))
      lhs%clen = len(rhs)
    else
      lhs%v = -5
      lhs%clen = 0
    end if
  end subroutine

  subroutine run_forall_ref(a, opt_x, opt_c, opt_arr, opt_p)
    type(r32_box), intent(inout) :: a(2)
    integer, intent(in), optional :: opt_x
    character(len=*), intent(in), optional :: opt_c
    integer, intent(in), optional :: opt_arr(:)
    real(8), pointer, intent(in), optional :: opt_p(:)
    integer :: i
    forall (i = 1:2)
      a(i) = opt_x
    end forall
    if (present(opt_x)) then
      if (any(a%v /= opt_x + 10)) stop 1
    else
      if (any(a%v /= 0)) stop 2
    end if
    forall (i = 1:2)
      a(i) = opt_c
    end forall
    if (present(opt_c)) then
      if (any(a%v /= iachar('Z')) .or. any(a%clen /= 3)) stop 3
    else
      if (any(a%v /= -5)) stop 4
    end if
    forall (i = 1:2)
      a(i) = opt_arr
    end forall
    if (present(opt_arr)) then
      if (any(a%v /= 306)) stop 5
    else
      if (any(a%v /= -7)) stop 6
    end if
    forall (i = 1:2)
      a(i) = opt_p
    end forall
    if (present(opt_p)) then
      if (associated(opt_p)) then
        if (any(a%v /= 1006)) stop 7
      else
        if (any(a%v /= 500)) stop 8
      end if
    else
      if (any(a%v /= -9)) stop 9
    end if
  end subroutine

  subroutine run_forall_val(a, opt_x)
    type(r32_box), intent(inout) :: a(2)
    integer, value, optional :: opt_x
    integer :: i
    forall (i = 1:2)
      a(i) = opt_x
    end forall
    if (present(opt_x)) then
      if (any(a%v /= opt_x + 10)) stop 10
    else
      if (any(a%v /= 0)) stop 11
    end if
  end subroutine

  subroutine run_forall_elem_arr(a, opt_arr)
    type(r32_box), intent(inout) :: a(2, 2)
    integer, intent(in), optional :: opt_arr(2)
    integer :: i
    forall (i = 1:2)
      a(i, :) = opt_arr
    end forall
    if (present(opt_arr)) then
      if (a(1, 1)%v /= 15 .or. a(2, 2)%v /= 17) stop 12
    else
      if (any(a%v /= 0)) stop 13
    end if
  end subroutine

  subroutine chk_char_ptr(p, exp_assoc, exp_len, exp_str)
    character(len=:), pointer, intent(in) :: p
    logical, intent(in) :: exp_assoc
    integer, intent(in) :: exp_len
    character(len=*), intent(in) :: exp_str
    if (associated(p) .neqv. exp_assoc) stop 20
    if (exp_assoc) then
      if (len(p) /= exp_len .or. p /= exp_str) stop 21
    end if
  end subroutine

  subroutine chk_char_ptr_opt(p, exp_pres, exp_assoc, exp_len)
    character(len=:), pointer, intent(in), optional :: p
    logical, intent(in) :: exp_pres, exp_assoc
    integer, intent(in) :: exp_len
    if (present(p) .neqv. exp_pres) stop 22
    if (exp_pres) then
      if (associated(p) .neqv. exp_assoc) stop 23
      if (exp_assoc .and. len(p) /= exp_len) stop 24
    end if
  end subroutine

  subroutine fwd_char_alloc(s, exp_pres)
    character(len=5), allocatable, target, intent(in), optional :: s
    logical, intent(in) :: exp_pres
    call chk_char_ptr_opt(s, exp_pres, exp_pres, 5)
  end subroutine

  subroutine test_dyn_char_alloc(n)
    integer, intent(in) :: n
    character(len=n), allocatable, target :: ds
    allocate(ds)
    ds = 'abcd'
    call chk_char_ptr(ds, .true., 4, 'abcd')
    deallocate(ds)
  end subroutine

  real function ret_seven()
    ret_seven = 7.0
  end function

  function get_fp() result(r)
    procedure(real), pointer :: r
    r => ret_seven
  end function
end module r32_mod

program r32_all
  use r32_mod
  use ieee_arithmetic
  implicit none
  type(r32_box) :: a(2), a2(2, 2)
  integer :: arr(3), ea(2), out, hit, bv
  real(8), target :: rt(3)
  real(8), pointer :: rp(:)
  character(len=5), allocatable, target :: ca
  character(len=5), target :: ct
  character(len=5), pointer :: cp
  real(4) :: f4(2), m4, f4_2d(2, 2), r4(2), z4, ninf4, pinf4
  real(8) :: f8(2), m8, f8_2d(2, 2), r8(2), z8, ninf8, pinf8
  logical :: mf(2)
  procedure(real), pointer :: fp

  ! 1. P2-1: Positional alternate-return overload disambiguation.
  hit = 0
  call alt_pos_gen(5, *101, out)
  stop 30
101 hit = hit + 1
  if (out /= 105) stop 31
  call alt_pos_gen(*102, 5, out)
  stop 32
102 hit = hit + 2
  if (out /= 205 .or. hit /= 3) stop 33

  ! 2. P2-2: Direct call to specific procedure inside generic INTERFACE.
  arr = [1, 2, 3]
  if (r32_ext_sum(arr) /= 36 .or. my_gen(arr) /= 36) stop 34

  ! 3. P2-3a: Forward-referenced INTERFACE body in BLOCK generic INTERFACE.
  bv = 0
  block
    interface g_blk
      procedure :: r32_blk_add
    end interface
    interface
      subroutine r32_blk_add(x, y)
        integer, intent(in) :: x
        integer, intent(out) :: y
      end subroutine
    end interface
    call g_blk(10, bv)
    if (bv /= 31) stop 35
    call r32_blk_add(4, bv)
    if (bv /= 13) stop 36
  end block

  ! 4. P2-3c: Valid function returning PROCEDURE, POINTER via RESULT.
  fp => get_fp()
  if (abs(fp() - 7.0) > 1.0e-6) stop 37

  ! 5. P3-1: FORALL defined assignment with absent and present OPTIONAL RHS.
  call run_forall_ref(a)
  call run_forall_val(a)
  call run_forall_val(a, 14)
  rt = [1.0d0, 2.0d0, 3.0d0]
  nullify(rp)
  call run_forall_ref(a, 9, 'ZXY', arr, rp)
  rp => rt
  call run_forall_ref(a, 9, 'ZXY', arr, rp)
  ea = [5, 7]
  call run_forall_elem_arr(a2)
  call run_forall_elem_arr(a2, ea)

  ! 6. P3-2: Non-deferred CHARACTER ALLOCATABLE/POINTER to CHARACTER(len=:), POINTER, INTENT(IN).
  allocate(ca)
  ca = 'hello'
  call chk_char_ptr(ca, .true., 5, 'hello')
  call fwd_char_alloc(ca, .true.)
  call fwd_char_alloc(exp_pres=.false.)
  deallocate(ca)
  ct = 'world'
  cp => ct
  call chk_char_ptr(cp, .true., 5, 'world')
  nullify(cp)
  call chk_char_ptr(cp, .false., 0, '')
  call test_dyn_char_alloc(4)

  ! 7. P3-3: MAXVAL/MINVAL on REAL(4)/REAL(8) arrays with -Inf/+Inf (full, DIM, empty/masked).
  z4 = 0.0
  ninf4 = -1.0 / z4
  pinf4 = 1.0 / z4
  z8 = 0.0d0
  ninf8 = -1.0d0 / z8
  pinf8 = 1.0d0 / z8

  f4 = ninf4
  m4 = maxval(f4)
  if (ieee_is_finite(m4) .or. m4 > 0.0) stop 40
  f4 = pinf4
  m4 = minval(f4)
  if (ieee_is_finite(m4) .or. m4 < 0.0) stop 41

  f8 = ninf8
  m8 = maxval(f8)
  if (ieee_is_finite(m8) .or. m8 > 0.0d0) stop 42
  mf = [.false., .false.]
  if (maxval(f8, mask=mf) /= -huge(0.0d0)) stop 43
  f8 = pinf8
  m8 = minval(f8)
  if (ieee_is_finite(m8) .or. m8 < 0.0d0) stop 44
  if (minval(f8, mask=mf) /= huge(0.0d0)) stop 45

  f4_2d(:, 1) = ninf4
  f4_2d(:, 2) = [ninf4, -2.5]
  r4 = maxval(f4_2d, dim=1)
  if (ieee_is_finite(r4(1)) .or. abs(r4(2) + 2.5) > 1.0e-6) stop 46

  f8_2d(:, 1) = pinf8
  f8_2d(:, 2) = [pinf8, 3.25d0]
  r8 = minval(f8_2d, dim=1)
  if (ieee_is_finite(r8(1)) .or. abs(r8(2) - 3.25d0) > 1.0d-12) stop 47

  stop 320
end program r32_all
"#;
    assert_eq!(run_all(exec_src), 320);
}

#[test]
fn adversarial_round33_sema_modfile_and_irgen() {
    let invalid_cases: &[(&str, &str)] = &[
        // P2-1: Non-procedure entities named after intrinsic subroutines + main program name.
        (
            "p2_1_call_var_named_cpu_time",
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
            "p2_1_call_param_named_cpu_time",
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
            "p2_1_call_type_named_cpu_time",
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
            "p2_1_call_stmt_func_named_cpu_time",
            r#"
program p
  real :: cpu_time, x, t
  cpu_time(x) = x + 1.0
  call cpu_time(t)
end program
"#,
        ),
        (
            "p2_1_call_main_prog_name",
            r#"
program my_main
  call my_main()
end program
"#,
        ),
        (
            "p2_1_fn_call_main_prog_name",
            r#"
program my_main
  print *, my_main(1)
end program
"#,
        ),
        // P2-2: BLOCK executable-body DATA on derived type & DATA on BLOCK generic.
        (
            "p2_2_block_body_data_type",
            r#"
program p
  block
    type :: t
      integer :: x
    end type
    integer :: a
    a = 1
    data t /1/
  end block
end program
"#,
        ),
        (
            "p2_2_block_data_on_generic",
            r#"
program p
  block
    interface g
      subroutine s(x)
        integer :: x
      end subroutine
    end interface
    data g /1/
  end block
end program
"#,
        ),
        // P2-3: Statement function checks.
        (
            "p2_3_typed_sf_assign",
            r#"
program p
  implicit none
  integer :: sf, x
  sf(x) = x + 1
  sf = 5
end program
"#,
        ),
        (
            "p2_3_typed_sf_read_var",
            r#"
program p
  implicit none
  integer :: sf, x, y
  sf(x) = x + 1
  y = sf + 1
end program
"#,
        ),
        (
            "p2_3_sf_collides_sub_name",
            r#"
subroutine s(x)
  integer :: x
  s(x) = x + 1
end subroutine
"#,
        ),
        (
            "p2_3_sf_on_saved_var",
            r#"
program p
  integer, save :: sf
  integer :: x
  sf(x) = x + 1
end program
"#,
        ),
        (
            "p2_3_sf_duplicate_def",
            r#"
program p
  integer :: sf, x, y
  sf(x) = x + 1
  sf(y) = y + 2
end program
"#,
        ),
        (
            "p2_3_sf_duplicate_dummy",
            r#"
program p
  integer :: sf, x
  sf(x, x) = x + 1
end program
"#,
        ),
        (
            "p2_3_sf_implicit_none_undeclared_name",
            r#"
program p
  implicit none
  integer :: x
  sf(x) = x + 1
  print *, sf(2)
end program
"#,
        ),
        (
            "p2_3_sf_implicit_none_undeclared_dummy",
            r#"
program p
  implicit none
  integer :: sf
  sf(x) = x + 1
  print *, sf(2)
end program
"#,
        ),
        // P2-5: Generic INTERFACE name conflicts across MODULE, process_unit, BLOCK.
        (
            "p2_5_mod_generic_vs_var",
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
            "p2_5_mod_generic_vs_param",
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
            "p2_5_proc_generic_vs_var",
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
            "p2_5_proc_generic_vs_proc_ptr",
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
            "p2_5_proc_generic_vs_dummy",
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
            "p2_5_block_generic_vs_var",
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
        // P2-6: Invalid OPERATOR / ASSIGNMENT inside BLOCK.
        (
            "p2_6_block_bad_assignment_fn",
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
            "p2_6_block_bad_operator_sub",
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
        // P2-7: Keyword arguments in implicit-interface calls.
        (
            "p2_7_implicit_sub_kw_arg",
            r#"
program p
  call ext_sub(b=2, a=1)
end program
"#,
        ),
        (
            "p2_7_implicit_fn_kw_arg",
            r#"
program p
  real, external :: f
  print *, f(x=1)
end program
"#,
        ),
        // P2-8: PROCEDURE(unknown_iface) and PROCEDURE(implicit_ext).
        (
            "p2_8_mod_unknown_proc_iface",
            r#"
module m
  procedure(no_such_iface), pointer :: fp
end module
"#,
        ),
        (
            "p2_8_proc_unknown_proc_iface",
            r#"
program p
  procedure(no_such_iface), pointer :: fp
end program
"#,
        ),
        (
            "p2_8_block_unknown_proc_iface",
            r#"
program p
  block
    procedure(no_such_iface) :: g
  end block
end program
"#,
        ),
        (
            "p2_8_implicit_ext_proc_iface",
            r#"
program p
  real, external :: f
  procedure(f), pointer :: fp
end program
"#,
        ),
        // P2-9: INTERFACE body attribute conflicts & process_unit non-result proc_name collisions.
        (
            "p2_9_iface_ext_target",
            r#"
module m
  interface
    subroutine s()
      real, external, target :: f
    end subroutine
  end interface
end module
"#,
        ),
        (
            "p2_9_iface_intr_save",
            r#"
module m
  interface
    subroutine s()
      intrinsic :: sin
      save :: sin
    end subroutine
  end interface
end module
"#,
        ),
        (
            "p2_9_iface_non_ptr_proc_target",
            r#"
module m
  interface
    subroutine s()
      procedure(real), target :: f
    end subroutine
  end interface
end module
"#,
        ),
        (
            "p2_9_iface_dummy_collides_sub",
            r#"
module m
  interface
    subroutine s(s)
      integer :: s
    end subroutine
  end interface
end module
"#,
        ),
        (
            "p2_9_sub_dummy_collides_name",
            r#"
subroutine s(s)
  integer :: s
end subroutine
"#,
        ),
        (
            "p2_9_sub_var_collides_name",
            r#"
subroutine s()
  integer :: s
  s = 1
end subroutine
"#,
        ),
        (
            "p2_9_func_result_var_collides_func_name",
            r#"
function f() result(r)
  integer :: f, r
  r = 1
end function
"#,
        ),
        (
            "p2_9_prog_var_collides_name",
            r#"
program p
  integer :: p
  p = 1
end program
"#,
        ),
        (
            "p2_9_prog_type_collides_name",
            r#"
program p
  type :: p
    integer :: a
  end type
end program
"#,
        ),
        (
            "p2_9_prog_ext_collides_name",
            r#"
program p
  external :: p
end program
"#,
        ),
        (
            "p2_9_prog_save_collides_name",
            r#"
program p
  save :: p
end program
"#,
        ),
        (
            "p2_9_sub_equiv_collides_name",
            r#"
subroutine s()
  integer :: a
  equivalence (s, a)
end subroutine
"#,
        ),
    ];

    for (name, src) in invalid_cases {
        assert!(
            compile_source(src).is_err(),
            "Round 33 invalid case `{name}` should have failed semantic analysis"
        );
    }

    let exec_src = r#"
subroutine r33_g(x, out)
  implicit none
  integer, intent(in) :: x
  integer, intent(out) :: out
  out = x + 100
end subroutine r33_g

integer function r33_blk_op(a, b)
  implicit none
  integer, intent(in) :: a, b
  r33_blk_op = a * 10 + b
end function r33_blk_op

module r33_m1
  implicit none
  interface r33_g
    module procedure g_real
  end interface
contains
  subroutine g_real(x, out)
    real, intent(in) :: x
    integer, intent(out) :: out
    out = int(x) + 200
  end subroutine
end module r33_m1

module r33_m2
  use r33_m1
  implicit none
  interface r33_g
    subroutine r33_g(x, out)
      integer, intent(in) :: x
      integer, intent(out) :: out
    end subroutine
  end interface
end module r33_m2

module r33_box_mod
  implicit none
  type :: r33_box
    integer :: v = 0
  end type
contains
  subroutine set_box_blk(lhs, rhs)
    type(r33_box), intent(out) :: lhs
    integer, intent(in) :: rhs
    lhs%v = rhs * 7
  end subroutine
end module r33_box_mod

program r33_all
  use r33_m2
  use r33_box_mod
  use iso_fortran_env, only: int8, int16, int32, int64
  use ieee_arithmetic
  implicit none
  integer :: sf, x, out1, out2, out3, opv
  type(r33_box) :: bx
  integer(int8) :: c1, r1, m1
  integer(int16) :: c2, r2, m2
  integer(int32) :: c4, r4, m4
  integer(int64) :: c8, r8, m8
  real(4) :: z4, nan4, pinf4, ninf4, a4(2), a4_2d(2, 2), d4(2)
  real(8) :: z8, nan8, pinf8, ninf8, a8(2), a8_2d(2, 2), d8(2)
  integer :: loc1(1), loc2(2), e_inf
  logical :: mf(2)

  sf(x) = x * 2 + 3

  ! 1. P2-3: Explicitly-typed statement function under IMPLICIT NONE.
  if (sf(10) /= 23) stop 1

  ! 2. P2-4: Extending imported generic `r33_g` with specific `r33_g` preserves both overloads.
  call r33_g(5, out1)
  call r33_g(5.0, out2)
  if (out1 /= 105 .or. out2 /= 205) stop 2
  block
    interface r33_g
      subroutine r33_g(x, out)
        integer, intent(in) :: x
        integer, intent(out) :: out
      end subroutine
    end interface
    call r33_g(7, out1)
    call r33_g(7.0, out2)
    if (out1 /= 107 .or. out2 /= 207) stop 3
  end block
  call r33_g(9.0, out3)
  if (out3 /= 209) stop 4

  ! 3. P2-6: BLOCK-scoped INTERFACE OPERATOR(.myop.) and INTERFACE ASSIGNMENT(=).
  block
    interface operator(.myop.)
      integer function r33_blk_op(a, b)
        integer, intent(in) :: a, b
      end function
    end interface
    interface assignment(=)
      procedure :: set_box_blk
    end interface
    opv = 4 .myop. 6
    if (opv /= 46) stop 5
    bx = 5
    if (bx%v /= 35) stop 6
  end block

  ! 4. P3-1: MAX/MIN/MAXVAL/MINVAL/MAXLOC/MINLOC with leading NaN (REAL(4) and REAL(8)).
  z4 = 0.0
  nan4 = z4 / z4
  pinf4 = 1.0 / z4
  ninf4 = -1.0 / z4
  z8 = 0.0d0
  nan8 = z8 / z8
  pinf8 = 1.0d0 / z8
  ninf8 = -1.0d0 / z8

  if (abs(max(nan4, 5.0) - 5.0) > 1.0e-6 .or. abs(max(5.0, nan4) - 5.0) > 1.0e-6) stop 10
  if (abs(min(nan4, 5.0) - 5.0) > 1.0e-6 .or. abs(min(5.0, nan4) - 5.0) > 1.0e-6) stop 11
  if (abs(max(nan8, 5.0d0) - 5.0d0) > 1.0d-12 .or. abs(min(nan8, 5.0d0) - 5.0d0) > 1.0d-12) stop 12

  a4 = [nan4, 5.0]
  if (abs(maxval(a4) - 5.0) > 1.0e-6 .or. abs(minval(a4) - 5.0) > 1.0e-6) stop 13
  loc1 = maxloc(a4)
  if (loc1(1) /= 2) stop 14
  loc1 = minloc(a4)
  if (loc1(1) /= 2) stop 15
  a4 = [5.0, nan4]
  if (abs(maxval(a4) - 5.0) > 1.0e-6 .or. abs(minval(a4) - 5.0) > 1.0e-6) stop 16
  loc1 = maxloc(a4)
  if (loc1(1) /= 1) stop 17
  loc1 = maxloc([nan4, 5.0, 5.0], back=.true.)
  if (loc1(1) /= 3) stop 18

  a8 = [nan8, ninf8]
  if (ieee_is_finite(maxval(a8)) .or. ieee_is_nan(maxval(a8)) .or. maxval(a8) > 0.0d0) stop 19
  a8 = [nan8, nan8]
  if (.not. ieee_is_nan(maxval(a8)) .or. .not. ieee_is_nan(minval(a8))) stop 20
  mf = [.false., .false.]
  if (maxval(a8, mask=mf) /= -huge(0.0d0) .or. minval(a8, mask=mf) /= huge(0.0d0)) stop 21

  a4_2d(:, 1) = [nan4, -3.5]
  a4_2d(:, 2) = [nan4, ninf4]
  d4 = maxval(a4_2d, dim=1)
  if (abs(d4(1) + 3.5) > 1.0e-6 .or. ieee_is_finite(d4(2)) .or. ieee_is_nan(d4(2))) stop 22
  a8_2d(:, 1) = [nan8, 4.25d0]
  a8_2d(:, 2) = [4.25d0, nan8]
  d8 = minval(a8_2d, dim=1)
  if (abs(d8(1) - 4.25d0) > 1.0d-12 .or. abs(d8(2) - 4.25d0) > 1.0d-12) stop 23
  loc2 = maxloc(a8_2d, dim=1)
  if (loc2(1) /= 2 .or. loc2(2) /= 1) stop 24

  ! 5. P3-2: SYSTEM_CLOCK kind-safe values for int8/int16/int32/int64.
  call system_clock(c1, r1, m1)
  if (c1 /= -127_int8 .or. r1 /= 0_int8 .or. m1 /= 0_int8) stop 30
  call system_clock(c2, r2, m2)
  if (c2 /= -32767_int16 .or. r2 /= 0_int16 .or. m2 /= 0_int16) stop 31
  call system_clock(c4, r4, m4)
  if (c4 < 0 .or. c4 > m4 .or. r4 <= 0 .or. m4 <= 0) stop 32
  call system_clock(c8, r8, m8)
  if (c8 < 0 .or. c8 > m8 .or. r8 <= 0 .or. m8 < int(m4, int64)) stop 33

  ! 6. P3-3: SPACING / RRSPACING / EXPONENT on NaN, Inf, and 0.
  if (.not. ieee_is_nan(spacing(nan4)) .or. .not. ieee_is_nan(spacing(pinf4))) stop 40
  if (.not. ieee_is_nan(spacing(ninf8)) .or. .not. ieee_is_nan(rrspacing(pinf4))) stop 41
  if (.not. ieee_is_nan(rrspacing(ninf8)) .or. .not. ieee_is_nan(rrspacing(nan8))) stop 42
  if (spacing(0.0) /= tiny(0.0) .or. spacing(0.0d0) /= tiny(0.0d0)) stop 43
  if (rrspacing(0.0) /= 0.0 .or. rrspacing(0.0d0) /= 0.0d0) stop 44
  e_inf = exponent(pinf8)
  if (e_inf /= e_inf) stop 45

  ! 7. P3-4: SCALE / SET_EXPONENT with huge INTEGER(8) exponents (> i32::MAX).
  if (ieee_is_finite(scale(1.0d0, 2_int64**32)) .or. scale(1.0d0, 2_int64**32) <= 0.0d0) stop 50
  if (ieee_is_finite(scale(1.0d0, 2_int64**31)) .or. scale(1.0d0, 2_int64**31) <= 0.0d0) stop 51
  if (scale(1.0d0, -(2_int64**32)) /= 0.0d0) stop 52
  if (ieee_is_finite(scale(1.0, 2_int64**32)) .or. scale(1.0, 2_int64**32) <= 0.0) stop 53
  if (ieee_is_finite(set_exponent(1.5d0, 2_int64**32)) .or. set_exponent(1.5d0, 2_int64**32) <= 0.0d0) stop 54
  if (set_exponent(1.5d0, -(2_int64**32)) /= 0.0d0) stop 55

  stop 330
end program r33_all
"#;
    assert_eq!(run_all(exec_src), 330);
}

#[test]
fn adversarial_round34_sema_modfile_and_irgen() {
    let invalid_cases: &[(&str, &str)] = &[
        // P2-1: erroneous unit-level decl matching main program name does not shadow it.
        (
            "p2_1_unit_iface_main_name",
            r#"
program p
  interface
    subroutine p()
    end subroutine
  end interface
  call p()
end program p
"#,
        ),
        (
            "p2_1_unit_typedef_main_name",
            r#"
program p
  type :: p
    integer :: x
  end type
  call p()
end program p
"#,
        ),
        (
            "p2_1_unit_proc_main_name",
            r#"
program p
  procedure() :: p
  call p()
end program p
"#,
        ),
        // P2-2: statement function shadows host variable and rejects duplicate with host array.
        (
            "p2_2_stmt_func_shadows_host_var",
            r#"
program p
  implicit none
  integer :: f
  f = 10
  call sub()
contains
  subroutine sub()
    integer :: f, x
    f(x) = x + 1
    f = 99
  end subroutine
end program
"#,
        ),
        (
            "p2_2_dup_stmt_func_host_array",
            r#"
program p
  implicit none
  integer :: f(10)
  f = 0
  call sub()
contains
  subroutine sub()
    integer :: f, x
    f(x) = x + 1
    f(x) = x + 2
    print *, f(1)
  end subroutine
end program
"#,
        ),
        // P2-3: resolve_proc_ref rejects non-proc entities even when top-level external exists.
        (
            "p2_3_proc_ref_parameter",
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
            "p2_3_proc_ref_mod_var",
            r#"
subroutine foo()
end subroutine
module m_r34_v
  integer :: foo = 1
end module
program p
  use m_r34_v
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
            "p2_3_proc_ref_host_var",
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
            "p2_3_proc_ref_typedef",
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
            "p2_3_proc_ref_stmt_func",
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
            "p2_3_proc_ref_pure_generic",
            r#"
subroutine foo()
end subroutine
module m_r34_g
  interface foo
    module procedure s1
  end interface
contains
  subroutine s1()
  end subroutine
end module
program p
  use m_r34_g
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
            "p2_3_proc_ref_main_program",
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
        // P2-4: Class-1 collisions for TypeDef vs dummy/result and INTERFACE body decls vs sub.name.
        (
            "p2_4_typedef_dummy",
            r#"
subroutine s(x)
  type :: x
    integer :: a
  end type
end subroutine
"#,
        ),
        (
            "p2_4_typedef_result",
            r#"
function f(x) result(r)
  integer, intent(in) :: x
  type :: r
    integer :: a
  end type
end function
"#,
        ),
        (
            "p2_4_typedef_func_result_name",
            r#"
function f(x)
  integer, intent(in) :: x
  type :: f
    integer :: a
  end type
end function
"#,
        ),
        (
            "p2_4_iface_body_typedecl_sub_name",
            r#"
program p
  interface
    subroutine s(x)
      integer :: x
      integer :: s
    end subroutine
  end interface
end program
"#,
        ),
        (
            "p2_4_iface_body_typedef_dummy",
            r#"
program p
  interface
    subroutine s(x)
      type :: x
        integer :: a
      end type
    end subroutine
  end interface
end program
"#,
        ),
        (
            "p2_4_iface_body_typedef_sub_name",
            r#"
program p
  interface
    subroutine s(x)
      integer :: x
      type :: s
        integer :: a
      end type
    end subroutine
  end interface
end program
"#,
        ),
        (
            "p2_4_iface_body_param_sub_name",
            r#"
program p
  interface
    subroutine s(x)
      integer :: x
      parameter (s = 1)
    end subroutine
  end interface
end program
"#,
        ),
        (
            "p2_4_iface_body_ext_sub_name",
            r#"
program p
  interface
    subroutine s(x)
      integer :: x
      external :: s
    end subroutine
  end interface
end program
"#,
        ),
        (
            "p2_4_iface_body_intr_sub_name",
            r#"
program p
  interface
    subroutine s(x)
      integer :: x
      intrinsic :: s
    end subroutine
  end interface
end program
"#,
        ),
        (
            "p2_4_iface_body_proc_sub_name",
            r#"
program p
  interface
    subroutine s(x)
      integer :: x
      procedure() :: s
    end subroutine
  end interface
end program
"#,
        ),
        (
            "p2_4_iface_body_fn_result_typedecl_fn_name",
            r#"
program p
  interface
    function f(x) result(r)
      integer, intent(in) :: x
      integer :: r
      integer :: f
    end function
  end interface
end program
"#,
        ),
        (
            "p2_4_iface_body_fn_result_nonptr_proc",
            r#"
program p
  interface
    function f(x) result(r)
      integer, intent(in) :: x
      procedure() :: r
    end function
  end interface
end program
"#,
        ),
        // P2-5: ABSTRACT INTERFACE with generic spec and invalid MODULE PROCEDURE / PROCEDURE lists.
        (
            "p2_5_mod_abstract_generic",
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
            "p2_5_mod_abstract_operator",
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
            "p2_5_mod_unnamed_modproc",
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
            "p2_5_mod_abstract_modproc",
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
            "p2_5_mod_generic_nonproc_var",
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
            "p2_5_mod_generic_nonexistent",
            r#"
module m
  interface g
    module procedure does_not_exist
  end interface
end module
"#,
        ),
        (
            "p2_5_mod_generic_implicit_ext",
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
            "p2_5_mod_generic_implicit_proc_decl",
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
            "p2_5_prog_abstract_generic",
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
            "p2_5_block_abstract_generic",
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
            "p2_5_block_generic_nonexistent",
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
        // P2-7: Untyped F77 PARAMETER under IMPLICIT NONE, incompatible implicit type, or rank mismatch.
        (
            "p2_7_f77_param_implicit_none_prog",
            r#"
program p
  implicit none
  parameter (n = 42)
  print *, n
end program
"#,
        ),
        (
            "p2_7_f77_param_implicit_none_mod",
            r#"
module m
  implicit none
  parameter (n = 42)
end module
"#,
        ),
        (
            "p2_7_f77_param_implicit_none_block",
            r#"
program p
  implicit none
  block
    parameter (n = 42)
    print *, n
  end block
end program
"#,
        ),
        (
            "p2_7_f77_param_implicit_none_iface",
            r#"
program p
  interface
    subroutine s(x)
      implicit none
      parameter (n = 42)
      integer :: x(n)
    end subroutine
  end interface
end program
"#,
        ),
        (
            "p2_7_f77_param_incompat_char",
            r#"
program p
  parameter (n = 'abc')
  print *, n
end program
"#,
        ),
        (
            "p2_7_f77_param_incompat_logical",
            r#"
program p
  parameter (x = .true.)
  print *, x
end program
"#,
        ),
        (
            "p2_7_f77_param_rank_mismatch",
            r#"
program p
  parameter (a = [1, 2, 3])
  print *, a
end program
"#,
        ),
    ];

    for (tag, src) in invalid_cases {
        let file = parse(src, SourceForm::Free).unwrap_or_else(|e| panic!("parse {tag}: {e:?}"));
        let errs = analyze_units(
            &[SourceUnit {
                file_name: format!("{tag}.f90"),
                external_only: false,
                file,
            }],
            SemaOptions::default(),
        )
        .expect_err(&format!("expected Sema error for {tag}"));
        assert!(
            errs.iter().any(|d| d.phase == Phase::Sema),
            "expected Phase::Sema for {tag}, got: {errs:?}"
        );
    }

    // P2-8: collect_unit_uses discovers USE statements inside BLOCK-scoped INTERFACE bodies.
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
    let found_uses = super::sema::collect_unit_uses(&uses_sf);
    assert_eq!(
        found_uses,
        vec![
            String::from("m_blk_if"),
            String::from("m_blk_do"),
            String::from("m_blk_sub"),
        ]
    );

    // P2-1 valid: BLOCK shadows enclosing main program name for INTRINSIC fn, INTRINSIC sub, EXTERNAL.
    assert_eq!(
        run_all(
            r#"
program sin
  implicit none
  real :: y
  block
    intrinsic :: sin
    y = sin(0.0)
  end block
  if (abs(y) > 1.0e-6) stop 1
  stop 11
end program sin
"#
        ),
        11
    );
    assert_eq!(
        run_all(
            r#"
program cpu_time
  implicit none
  real :: t
  t = -1.0
  block
    intrinsic :: cpu_time
    call cpu_time(t)
  end block
  if (t < 0.0) stop 1
  stop 12
end program cpu_time
"#
        ),
        12
    );
    assert_eq!(
        run_all(
            r#"
subroutine r34_p(v)
  integer, intent(out) :: v
  v = 77
end subroutine
program r34_p
  implicit none
  integer :: v
  v = 0
  block
    external :: r34_p
    call r34_p(v)
  end block
  if (v /= 77) stop 1
  stop 13
end program r34_p
"#
        ),
        13
    );

    // Combined execution test for P2-2, P2-6, P2-7 valid cases + all 6 Partition 3 runtime fixes.
    let exec_src = r#"
module m_r34_stmt_dep
  implicit none
  integer :: uvar = 100
  integer, parameter :: upar = 200
end module

module m_r34_g1
  implicit none
  type :: box
    integer :: v
  end type
  interface g
    module procedure g_int
  end interface
  interface box
    module procedure make_box_int
  end interface
contains
  subroutine g_int(x, out)
    integer, intent(in) :: x
    integer, intent(out) :: out
    out = x + 10
  end subroutine
  type(box) function make_box_int(x)
    integer, intent(in) :: x
    make_box_int%v = x * 2
  end function
end module

subroutine g_real_ext(x, out)
  real, intent(in) :: x
  integer, intent(out) :: out
  out = nint(x) + 100
end subroutine

module m_r34_g2
  use m_r34_g1
  implicit none
  abstract interface
    subroutine proto_r(x, out)
      real, intent(in) :: x
      integer, intent(out) :: out
    end subroutine
  end interface
  procedure(proto_r) :: g
  interface g
    procedure :: g
  end interface
  type :: box
    integer :: a, b
  end type
  interface box
    module procedure make_box_pair
  end interface
contains
  type(box) function make_box_pair(a, b)
    integer, intent(in) :: a, b
    make_box_pair%a = a
    make_box_pair%b = b
  end function
end module

subroutine g(x, out)
  real, intent(in) :: x
  integer, intent(out) :: out
  out = nint(x) + 200
end subroutine

module m_r34_f77p
  implicit character(len=4) (c)
  dimension ia(3)
  parameter (c = 'hi')
  parameter (ia = [3, 4, 5])
end module

program r34_all
  use iso_fortran_env, only: int8, int16, int32, int64
  use ieee_arithmetic, only: ieee_is_nan, ieee_is_finite
  use m_r34_stmt_dep
  use m_r34_g2
  use m_r34_f77p
  implicit none
  parameter (def_p = 42)
  integer :: def_p
  integer :: sf1, sf2, out_g, hvar, n_env, st_env, trim_calls
  type(box) :: b2
  real(4) :: z4, nan4, pinf4, ninf4, r_sp
  real(8) :: z8, nan8, pinf8, ninf8
  complex(8) :: cz, rz
  integer(int8) :: c1, r1, m1
  integer(int16) :: c2, r2, m2
  integer(int32) :: c4, r4, m4
  integer(int64) :: c8, r8, m8, re_bits, im_bits
  character(len=64) :: val_env
  character(len=600) :: long_env

  ! P2-2 valid: statement function under IMPLICIT NONE with USE-associated dummy names.
  sf1(uvar) = uvar + 7
  sf2(upar) = upar * 3
  if (sf1(5) /= 12 .or. sf2(4) /= 12) stop 1
  hvar = 10
  call check_host_stmt_fn(hvar)
  if (hvar /= 25) stop 2

  ! P2-6 valid: inherited generic preserved alongside local PROCEDURE :: g and TYPE :: box.
  call g(5, out_g)
  if (out_g /= 15) stop 3
  call g(3.0, out_g)
  if (out_g /= 203) stop 4
  b2 = box(7, 8)
  if (b2%a /= 7 .or. b2%b /= 8) stop 5
  block
    procedure(proto_r) :: g
    interface g
      procedure :: g
    end interface
    call g(6, out_g)
    if (out_g /= 16) stop 6
    call g(4.0, out_g)
    if (out_g /= 204) stop 7
  end block

  ! P2-7 valid: deferred typed PARAMETER under IMPLICIT NONE, IMPLICIT CHAR padding, DIMENSION F77 param.
  if (def_p /= 42) stop 8
  if (len(c) /= 4 .or. c /= 'hi  ') stop 9
  if (sum(ia) /= 12) stop 10

  ! P3-1: MAX1 / MIN1 compare in REAL before converting to INTEGER.
  z4 = 0.0
  nan4 = z4 / z4
  pinf4 = 1.0 / z4
  ninf4 = -1.0 / z4
  z8 = 0.0d0
  nan8 = z8 / z8
  pinf8 = 1.0d0 / z8
  ninf8 = -1.0d0 / z8

  if (min1(1.0e20, 5.0) /= 5) stop 20
  if (min1(pinf4, 5.0) /= 5) stop 21
  if (min1(nan4, 5.0) /= 5 .or. min1(5.0, nan4) /= 5) stop 22
  if (max1(nan4, -5.0) /= -5 .or. max1(-5.0, nan4) /= -5) stop 23
  if (max1(-1.0e20, -5.0) /= -5) stop 24

  ! P3-2: SYSTEM_CLOCK mixed-kind consistency.
  call system_clock(c4, r2, m4)
  if (c4 /= -huge(c4) .or. r2 /= 0_int16 .or. m4 /= 0) stop 30
  call system_clock(c8, r4, m1)
  if (c8 /= -huge(c8) .or. r4 /= 0 .or. m1 /= 0_int8) stop 31
  call system_clock(c4, r_sp, m2)
  if (c4 /= -huge(c4) .or. r_sp /= 0.0 .or. m2 /= 0_int16) stop 32
  call system_clock(c4, r4, m8)
  if (c4 < 0 .or. int(c4, int64) > m8 .or. m8 /= int(huge(c4), int64) .or. r4 <= 0) stop 33
  call system_clock(c8, r4, m4)
  if (c8 < 0 .or. c8 > int(m4, int64) .or. m4 /= huge(m4) .or. r4 <= 0) stop 34
  call system_clock(c8, r8, m8)
  if (c8 < 0 .or. c8 > m8 .or. r8 <= 0 .or. m8 < int(huge(c4), int64)) stop 35

  ! P3-3: EXPONENT, FRACTION, SET_EXPONENT on Inf, NaN, and 0.
  if (exponent(pinf4) /= huge(0) .or. exponent(ninf8) /= huge(0)) stop 40
  if (exponent(nan4) /= huge(0) .or. exponent(nan8) /= huge(0)) stop 41
  if (exponent(0.0) /= 0 .or. exponent(0.0d0) /= 0) stop 42
  if (.not. ieee_is_nan(fraction(pinf4)) .or. .not. ieee_is_nan(fraction(ninf8))) stop 43
  if (.not. ieee_is_nan(fraction(nan4)) .or. .not. ieee_is_nan(fraction(nan8))) stop 44
  if (.not. ieee_is_nan(set_exponent(pinf4, 1)) .or. .not. ieee_is_nan(set_exponent(ninf8, 2))) stop 45
  if (.not. ieee_is_nan(set_exponent(nan4, 0)) .or. .not. ieee_is_nan(set_exponent(nan8, -3))) stop 46
  if (set_exponent(0.0d0, 5) /= 0.0d0 .or. abs(set_exponent(1.5d0, 3) - 6.0d0) > 1.0d-12) stop 47

  ! P3-4: DIM signed wrap avoidance on INTEGER(8) and REAL overflow avoidance.
  if (dim(-5_int64, huge(0_int64)) /= 0_int64) stop 50
  if (dim(-huge(0_int64), huge(0_int64)) /= 0_int64) stop 51
  if (dim(10_int64, 3_int64) /= 7_int64 .or. dim(3_int64, 10_int64) /= 0_int64) stop 52
  if (dim(-1.0d308, 1.0d308) /= 0.0d0) stop 53
  if (abs(dim(5.5d0, 2.0d0) - 3.5d0) > 1.0d-12) stop 54

  ! P3-5: GET_ENVIRONMENT_VARIABLE honors TRIM_NAME and handles >511 byte names.
  trim_calls = 0
  call get_environment_variable('PATH   ', val_env, length=n_env, status=st_env, trim_name=get_trim(.false.))
  if (trim_calls /= 1 .or. st_env /= 1 .or. n_env /= 0 .or. val_env /= '') stop 60
  call get_environment_variable('PATH   ', val_env, length=n_env, status=st_env, trim_name=get_trim(.true.))
  if (trim_calls /= 2 .or. st_env > 0 .or. n_env <= 0) stop 61
  long_env = repeat('Z', 600)
  call get_environment_variable(long_env, val_env, length=n_env, status=st_env, trim_name=.false.)
  if (st_env /= 1 .or. n_env /= 0) stop 62

  ! P3-6: COMPLEX(8) SQRT scaling for large finite inputs and (-x, -0.0) branch cut.
  rz = sqrt(cmplx(1.0d308, 0.0d0, kind=8))
  if (.not. ieee_is_finite(real(rz)) .or. abs(real(rz) - 1.0d154) / 1.0d154 > 1.0d-12) stop 70
  if (abs(aimag(rz)) > 1.0d-12) stop 71
  rz = sqrt(cmplx(-1.0d308, 0.0d0, kind=8))
  if (abs(real(rz)) > 1.0d-12 .or. abs(aimag(rz) - 1.0d154) / 1.0d154 > 1.0d-12) stop 72
  rz = sqrt(cmplx(1.0d308, 1.0d308, kind=8))
  if (.not. ieee_is_finite(real(rz)) .or. .not. ieee_is_finite(aimag(rz))) stop 73
  if (abs(real(rz) - 1.09868411346781d154) / 1.09868411346781d154 > 1.0d-12) stop 74
  if (abs(aimag(rz) - 4.55089860562227d153) / 4.55089860562227d153 > 1.0d-12) stop 75
  rz = sqrt(cmplx(huge(0.0d0), huge(0.0d0), kind=8))
  if (.not. ieee_is_finite(real(rz)) .or. .not. ieee_is_finite(aimag(rz))) stop 76
  cz = cmplx(-1.0d0, -z8, kind=8)
  rz = sqrt(cz)
  re_bits = transfer(real(rz), 0_int64)
  if (re_bits /= 0_int64 .or. abs(aimag(rz) + 1.0d0) > 1.0d-12) stop 77
  cz = cmplx(-z8, -z8, kind=8)
  rz = sqrt(cz)
  re_bits = transfer(real(rz), 0_int64)
  im_bits = transfer(aimag(rz), 0_int64)
  if (re_bits /= 0_int64 .or. im_bits >= 0_int64) stop 78

  stop 340
contains
  subroutine check_host_stmt_fn(res)
    integer, intent(inout) :: res
    integer :: sf_h
    sf_h(hvar) = hvar + 15
    res = sf_h(res)
  end subroutine
  logical function get_trim(v)
    logical, intent(in) :: v
    trim_calls = trim_calls + 1
    get_trim = v
  end function
end program r34_all
"#;
    assert_eq!(run_all(exec_src), 340);
}

#[test]
fn adversarial_round35_sema_modfile_and_irgen() {
    let invalid_cases: &[(&str, &str)] = &[
        // P2-1: ABSTRACT INTERFACE bodies cannot be called, targeted, passed, or put in generic INTERFACE.
        (
            "p2_1_call_abstract_sub",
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
            "p2_1_call_abstract_fn",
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
            "p2_1_ptr_assign_abstract",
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
            "p2_1_ptr_init_abstract",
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
            "p2_1_associated_abstract",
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
            "p2_1_actual_arg_abstract",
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
            "p2_1_generic_member_abstract_prog",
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
            "p2_1_generic_member_abstract_mod",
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
            "p2_1_generic_member_abstract_block",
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
            "p2_1_abstract_collides_dummy",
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
            "p2_1_use_module_abstract_call",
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
            "p2_1_use_module_abstract_ptr",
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
        // P2-2: resolve_proc_ref rejects undeclared top-level external under IMPLICIT NONE.
        (
            "p2_2_undeclared_ext_ptr",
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
            "p2_2_undeclared_ext_assoc",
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
            "p2_2_undeclared_ext_actual",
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
        // P2-4: BLOCK Pass B PROCEDURE, POINTER conflicts with EXTERNAL/INTRINSIC/PARAMETER.
        (
            "p2_4_block_ext_proc_ptr",
            r#"
program p
  implicit none
  block
    external :: f
    procedure(), pointer :: f
  end block
end program
"#,
        ),
        (
            "p2_4_block_intr_proc_ptr",
            r#"
program p
  implicit none
  block
    intrinsic :: sin
    procedure(), pointer :: sin
  end block
end program
"#,
        ),
        (
            "p2_4_block_f77_param_proc_ptr",
            r#"
program p
  block
    parameter (f = 1)
    procedure(), pointer :: f
  end block
end program
"#,
        ),
        // P2-5: inner INTERFACE body colliding with POINTER function result in INTERFACE body.
        (
            "p2_5_iface_inner_body_ptr_result",
            r#"
program p
  implicit none
  interface
    function f(x) result(r)
      integer, intent(in) :: x
      integer, pointer :: r
      interface
        subroutine r()
        end subroutine
      end interface
    end function
  end interface
end program
"#,
        ),
        (
            "p2_5_iface_inner_body_ptr_fn_name",
            r#"
program p
  implicit none
  interface
    function f(x)
      integer, intent(in) :: x
      integer, pointer :: f
      interface
        subroutine f()
        end subroutine
      end interface
    end function
  end interface
end program
"#,
        ),
        // P2-6: SUBMODULE missing parent module and unmatched separate MODULE PROCEDURE.
        (
            "p2_6_submodule_missing_parent",
            r#"
submodule (no_such_parent) child
end submodule
"#,
        ),
        (
            "p2_6_submodule_unmatched_modproc",
            r#"
module parent_r35
end module
submodule (parent_r35) child_r35
contains
  module procedure ghost
  end procedure
end submodule
"#,
        ),
        (
            "p2_6_module_unmatched_modproc",
            r#"
module m_not_submod
contains
  module procedure ghost
  end procedure
end module
"#,
        ),
    ];

    for (tag, src) in invalid_cases {
        let file = parse(src, SourceForm::Free).unwrap_or_else(|e| panic!("parse {tag}: {e:?}"));
        let errs = analyze_units(
            &[SourceUnit {
                file_name: format!("{tag}.f90"),
                external_only: false,
                file,
            }],
            SemaOptions::default(),
        )
        .expect_err(&format!("expected Sema error for {tag}"));
        assert!(
            errs.iter().any(|d| d.phase == Phase::Sema),
            "expected Phase::Sema for {tag}, got: {errs:?}"
        );
    }

    // P2-1 modfile roundtrip for ABSTRACT INTERFACE + validation rejecting abstract generic members.
    let abs_mod_src = r#"
module m_r35_abs_mod
  implicit none
  abstract interface
    subroutine proto(x)
      integer, intent(in) :: x
    end subroutine
  end interface
  procedure(proto) :: concrete_p
end module m_r35_abs_mod
"#;
    let abs_sf = parse(abs_mod_src, SourceForm::Free).expect("parse abs_mod_src");
    let (_, mods) = analyze_units(
        &[SourceUnit {
            file_name: String::from("m_r35_abs_mod.f90"),
            external_only: false,
            file: abs_sf,
        }],
        SemaOptions::default(),
    )
    .expect("sema abs_mod_src");
    let iface = mods
        .iter()
        .find(|m| m.name == "m_r35_abs_mod")
        .expect("m_r35_abs_mod");
    assert!(iface.procs["proto"].is_abstract);
    assert!(!iface.procs["concrete_p"].is_abstract);
    let mod_txt = super::modfile::serialize_mod(iface);
    assert!(
        mod_txt.contains("ABSTRACT\n"),
        "missing ABSTRACT:\n{mod_txt}"
    );
    let decoded = super::modfile::deserialize_mod(&mod_txt).expect("deserialize m_r35_abs_mod");
    assert!(decoded.procs["proto"].is_abstract);
    assert!(!decoded.procs["concrete_p"].is_abstract);
    let bad_gen_mod = "!BADC_F90_MOD v1\nMODULE m_bad_abs\nGENERIC g proto proto_ S 0 0 1 0 0 - V\nABSTRACT\nENDPROC\n";
    assert!(super::modfile::deserialize_mod(bad_gen_mod).is_none());

    // Combined execution test for valid P2-2/P2-3 + all 6 Partition 3 runtime fixes.
    let exec_src = r#"
module m_r35_p1
  implicit none
  integer, parameter :: ext_s = 99
  interface f
    module procedure f_i
  end interface
contains
  subroutine f_i(x, out)
    integer, intent(in) :: x
    integer, intent(out) :: out
    out = x + 50
  end subroutine
end module

subroutine ext_s(out)
  integer, intent(out) :: out
  out = 321
end subroutine

module m_r35_p2
  use m_r35_p1
  implicit none
  external :: ext_s
contains
  subroutine call_ext_s(out)
    integer, intent(out) :: out
    call ext_s(out)
  end subroutine
end module

subroutine foo_r35(x, out)
  integer, intent(in) :: x
  integer, intent(out) :: out
  out = x * 3
end subroutine

real function f_r(x)
  real, intent(in) :: x
  f_r = x + 1.5
end function

subroutine rec_ext_r35(n, out)
  implicit none
  integer, intent(in) :: n
  integer, intent(out) :: out
  abstract interface
    subroutine rsig(k, res)
      integer, intent(in) :: k
      integer, intent(out) :: res
    end subroutine
  end interface
  procedure(rsig), pointer :: self_fp
  if (n <= 0) then
    out = 0
  else
    self_fp => rec_ext_r35
    call self_fp(n - 1, out)
    out = out + n
  end if
end subroutine

program r35_all
  use iso_c_binding, only: c_ptr, c_loc, c_associated
  use iso_fortran_env, only: int16, int32, int64
  use ieee_arithmetic, only: ieee_is_nan, ieee_is_finite
  use m_r35_p1, only: f
  use m_r35_p2, only: call_ext_s
  implicit none
  external :: foo_r35, rec_ext_r35
  real, external :: f
  interface foo_r35
    subroutine foo_r35_real(x, out)
      real, intent(in) :: x
      integer, intent(out) :: out
    end subroutine
  end interface
  interface f
    real function f_r(x)
      real, intent(in) :: x
    end function
  end interface
  abstract interface
    subroutine isub_r35(x, out)
      integer, intent(in) :: x
      integer, intent(out) :: out
    end subroutine
  end interface
  procedure(isub_r35), pointer :: fp
  integer :: outv, rec_out, len_v, st_v, rsz, dtv(8)
  integer(int16) :: r2
  integer(int32) :: c4, m4
  integer(int64) :: c8, mn, m1, re_bits
  real(8) :: z8, pinf, nan8, sub, rv8, e_res
  complex(8) :: cz, qz, pz
  character(len=32) :: env_v
  integer, target :: c_t1, c_t2
  type(c_ptr) :: cp1, cp2
  integer :: seed_a(2), seed_b(2)

  ! P2-2 valid: EXTERNAL :: foo_r35 + generic INTERFACE foo_r35 -> fp => foo_r35, plus recursive self-ref.
  fp => foo_r35
  call fp(7, outv)
  if (outv /= 21) stop 1
  call rec_ext_r35(4, rec_out)
  if (rec_out /= 10) stop 2

  ! P2-3 valid: EXTERNAL + local generic preserves imported generic; MODULE standalone EXTERNAL shadows USE const.
  call f(5, outv)
  if (outv /= 55) stop 3
  if (abs(f(2.0) - 3.5) > 1.0e-5) stop 4
  block
    real, external :: f
    interface f
      real function f_r(x)
        real, intent(in) :: x
      end function
    end interface
    call f(6, outv)
    if (outv /= 56) stop 5
  end block
  call call_ext_s(outv)
  if (outv /= 321) stop 6

  ! P3-1 & P3-2: ensure_csqrt8 on (x, +-Inf) and subnormal finite inputs.
  z8 = 0.0d0
  pinf = 1.0d0 / z8
  nan8 = z8 / z8
  cz = sqrt(cmplx(1.0d0, pinf, kind=8))
  if (ieee_is_nan(real(cz)) .or. ieee_is_nan(aimag(cz)) .or. real(cz) <= 0.0d0 .or. aimag(cz) <= 0.0d0) stop 10
  if (ieee_is_finite(real(cz)) .or. ieee_is_finite(aimag(cz))) stop 11
  cz = sqrt(cmplx(-1.0d0, -pinf, kind=8))
  if (ieee_is_nan(real(cz)) .or. ieee_is_nan(aimag(cz)) .or. real(cz) <= 0.0d0 .or. aimag(cz) >= 0.0d0) stop 12
  cz = sqrt(cmplx(nan8, pinf, kind=8))
  if (ieee_is_nan(real(cz)) .or. ieee_is_nan(aimag(cz)) .or. real(cz) <= 0.0d0 .or. aimag(cz) <= 0.0d0) stop 13

  sub = transfer(1_int64, 0.0d0)
  cz = sqrt(cmplx(0.0d0, sub, kind=8))
  if (abs(real(cz) - 1.5717277847026288d-162) / 1.5717277847026288d-162 > 1.0d-12) stop 14
  if (abs(aimag(cz) - 1.5717277847026288d-162) / 1.5717277847026288d-162 > 1.0d-12) stop 15
  cz = sqrt(cmplx(-sub, -z8, kind=8))
  re_bits = transfer(real(cz), 0_int64)
  if (re_bits /= 0_int64 .or. aimag(cz) > -1.0d-170) stop 16

  ! P3-3: Absent OPTIONAL dummy forwarding to intrinsic subroutines and functions.
  c8 = -1_int64
  call wrap_clock_mix(c8)
  if (c8 < 0_int64) stop 20
  call wrap_clock_mix(c8, r2)
  if (c8 /= -huge(c8) .or. r2 /= 0_int16) stop 21
  call wrap_clock_m4(c8, m4)
  if (c8 < 0_int64 .or. c8 > int(m4, int64) .or. m4 /= huge(m4)) stop 22

  env_v = 'unset'
  len_v = -1
  st_v = -99
  call wrap_env('PATH   ', env_v, len_v, st_v)
  if (st_v > 0 .or. len_v <= 0) stop 23
  call wrap_env('PATH   ', status=st_v)
  if (st_v /= 0) stop 24
  call wrap_env('PATH   ', status=st_v, trim_name=.false.)
  if (st_v /= 1) stop 25

  st_v = -99
  call wrap_cmd(0, length=len_v, status=st_v)
  if (st_v /= 0 .and. st_v /= 1) stop 26
  dtv = 0
  call wrap_dt(vals=dtv)
  if (dtv(1) < 2000) stop 27
  rsz = 0
  call wrap_rng(sz=rsz)
  if (rsz /= 2) stop 28
  seed_a = [12345, 67890]
  call wrap_rng(put=seed_a)
  seed_b = 0
  call wrap_rng(get=seed_b)
  if (seed_b(1) /= 12345 .or. seed_b(2) /= 67890) stop 29

  c_t1 = 1; c_t2 = 2
  cp1 = c_loc(c_t1); cp2 = c_loc(c_t2)
  if (.not. wrap_cassoc(cp1)) stop 30
  if (wrap_cassoc(cp1, cp2)) stop 31
  if (.not. wrap_cassoc(cp1, cp1)) stop 32

  call check_scalar_and_elem_opts()
  call check_red_and_xform_opts([1, 2, 3, 4], reshape([1, 2, 3, 4], [2, 2]))

  ! P3-4: ensure_cdiv8 scaling and finite / (Inf, Inf).
  qz = cmplx(1.0d308, 0.0d0, kind=8) / cmplx(1.0d308, 1.0d308, kind=8)
  if (abs(real(qz) - 0.5d0) > 1.0d-12 .or. abs(aimag(qz) + 0.5d0) > 1.0d-12) stop 40
  qz = cmplx(1.0d308, 1.0d308, kind=8) / cmplx(2.0d0, 2.0d0, kind=8)
  if (abs(real(qz) - 5.0d307) / 5.0d307 > 1.0d-12 .or. abs(aimag(qz)) > 1.0d295) stop 41
  qz = cmplx(huge(0.0d0), huge(0.0d0), kind=8) / cmplx(huge(0.0d0), huge(0.0d0), kind=8)
  if (abs(real(qz) - 1.0d0) > 1.0d-12 .or. abs(aimag(qz)) > 1.0d-12) stop 42
  qz = cmplx(1.0d0, 2.0d0, kind=8) / cmplx(pinf, pinf, kind=8)
  if (real(qz) /= 0.0d0 .or. aimag(qz) /= 0.0d0) stop 43
  qz = cmplx(1.0d-310, 1.0d-310, kind=8) / cmplx(1.0d-310, 1.0d-310, kind=8)
  if (abs(real(qz) - 1.0d0) > 1.0d-12 .or. abs(aimag(qz)) > 1.0d-12) stop 44

  ! P3-5: Real MODULO precision/overflow & integer MOD/MODULO(i64::MIN, -1).
  if (modulo(1.0d308, 0.5d0) /= 0.0d0) stop 50
  if (modulo(1.0d20, 3.0d0) /= 1.0d0) stop 51
  if (modulo(1.0d0, pinf) /= 1.0d0) stop 52
  if (modulo(-1.0d0, 3.0d0) /= 2.0d0 .or. modulo(1.0d0, -3.0d0) /= -2.0d0) stop 53
  mn = -huge(0_int64) - 1_int64
  m1 = -1_int64
  if (mod(mn, m1) /= 0_int64 .or. modulo(mn, m1) /= 0_int64) stop 54

  ! P3-6: ensure_rpowi8 and ensure_cpowi8 subnormal negative integer powers.
  c4 = -1024
  rv8 = 2.0d0 ** c4
  e_res = rv8 * (2.0d0 ** 1000)
  if (rv8 <= 0.0d0 .or. abs(e_res - 2.0d0 ** (-24)) > 1.0d-15) stop 60
  c4 = -2
  rv8 = (1.0d160) ** c4
  if (rv8 <= 0.0d0 .or. abs(rv8 * 1.0d300 - 1.0d-20) / 1.0d-20 > 1.0d-3) stop 61
  c4 = -1024
  pz = cmplx(2.0d0, 0.0d0, kind=8) ** c4
  if (ieee_is_nan(real(pz)) .or. ieee_is_nan(aimag(pz)) .or. real(pz) <= 0.0d0 .or. aimag(pz) /= 0.0d0) stop 62
  if (abs(real(pz) * (2.0d0 ** 1000) - 2.0d0 ** (-24)) > 1.0d-15) stop 63
  c4 = -2
  pz = cmplx(1.0d160, 0.0d0, kind=8) ** c4
  if (ieee_is_nan(real(pz)) .or. real(pz) <= 0.0d0 .or. abs(real(pz) * 1.0d300 - 1.0d-20) / 1.0d-20 > 1.0d-3) stop 64

  stop 350
contains
  subroutine wrap_clock_mix(c, r)
    integer(int64), intent(out), optional :: c
    integer(int16), intent(out), optional :: r
    call system_clock(c, r)
  end subroutine
  subroutine wrap_clock_m4(c, m)
    integer(int64), intent(out), optional :: c
    integer(int32), intent(out), optional :: m
    call system_clock(count=c, count_max=m)
  end subroutine
  subroutine wrap_env(name, val, length, status, trim_name)
    character(*), intent(in) :: name
    character(*), intent(out), optional :: val
    integer, intent(out), optional :: length, status
    logical, intent(in), optional, value :: trim_name
    call get_environment_variable(name, val, length, status, trim_name)
  end subroutine
  subroutine wrap_cmd(n, val, length, status)
    integer, intent(in) :: n
    character(*), intent(out), optional :: val
    integer, intent(out), optional :: length, status
    call get_command_argument(n, val, length, status)
  end subroutine
  subroutine wrap_dt(d, t, z, vals)
    character(*), intent(out), optional :: d, t, z
    integer, intent(out), optional :: vals(:)
    call date_and_time(d, t, z, vals)
  end subroutine
  subroutine wrap_rng(sz, put, get)
    integer, intent(out), optional :: sz
    integer, intent(in), optional :: put(:)
    integer, intent(out), optional :: get(:)
    call random_seed(size=sz, put=put, get=get)
  end subroutine
  logical function wrap_cassoc(p1, p2)
    type(c_ptr), intent(in) :: p1
    type(c_ptr), intent(in), optional :: p2
    wrap_cassoc = c_associated(p1, p2)
  end function
  subroutine check_scalar_and_elem_opts(back_o, sz_o, y_o, a3_o, c3_o, y_arr_o)
    logical, intent(in), optional :: back_o
    integer, intent(in), optional :: sz_o, a3_o
    real(8), intent(in), optional :: y_o, y_arr_o(2)
    character(*), intent(in), optional :: c3_o
    complex(8) :: zc, za(2)
    integer :: ia(2)
    logical :: wm(2)
    if (index('ababa', 'a', back=back_o) /= 1) stop 70
    if (scan('ababa', 'b', back=back_o) /= 2) stop 71
    if (verify('aabaa', 'a', back=back_o) /= 3) stop 72
    if (ishftc(1, 1, sz_o) /= 2) stop 73
    zc = cmplx(3.0d0, y_o, kind=8)
    if (real(zc) /= 3.0d0 .or. aimag(zc) /= 0.0d0) stop 74
    if (max(4, 9, a3_o) /= 9 .or. min(4, 9, a3_o) /= 4) stop 75
    if (max('aa', 'zz', c3_o) /= 'zz') stop 76
    za = cmplx([1.0d0, 2.0d0], y_arr_o, kind=8)
    if (real(za(1)) /= 1.0d0 .or. aimag(za(2)) /= 0.0d0) stop 77
    ia = 0
    wm = [.true., .false.]
    where (wm) ia = max([1, 2], [5, 6], a3_o)
    if (ia(1) /= 5 .or. ia(2) /= 0) stop 78
  end subroutine
  subroutine check_red_and_xform_opts(a1, a2, m1, m2, back_o, vec_o, pad_o, ord_o, bnd_o, bnda_o, dim_o, sz_o)
    integer, intent(in) :: a1(:), a2(:, :)
    logical, intent(in), optional :: m1(:), m2(:, :), back_o
    integer, intent(in), optional :: vec_o(:), pad_o(:), ord_o(:), bnd_o, bnda_o(:), dim_o, sz_o
    integer :: pk(4), rs(2, 2), eo(4), eo2(2, 2), cs(4), tr(4), loc(1), s2(2)
    if (sum(a1, mask=m1) /= 10) stop 80
    if (product(a1, mask=m1) /= 24) stop 81
    if (maxval(a1, mask=m1) /= 4 .or. minval(a1, mask=m1) /= 1) stop 82
    loc = maxloc(a1, mask=m1, back=back_o)
    if (loc(1) /= 4) stop 83
    s2 = sum(a2, dim=1, mask=m2)
    if (s2(1) /= 3 .or. s2(2) /= 7) stop 84
    s2 = maxloc(a2, dim=1, mask=m2, back=back_o)
    if (s2(1) /= 2 .or. s2(2) /= 2) stop 85
    pk = pack(a1, .true., vector=vec_o)
    if (sum(pk) /= 10) stop 86
    rs = reshape(a1, [2, 2], pad=pad_o, order=ord_o)
    if (rs(2, 1) /= 2 .or. rs(1, 2) /= 3) stop 87
    eo = eoshift(a1, 1, boundary=bnd_o, dim=dim_o)
    if (eo(1) /= 2 .or. eo(4) /= 0) stop 88
    eo2 = eoshift(a2, 1, boundary=bnda_o, dim=dim_o)
    if (eo2(1, 1) /= 2 .or. eo2(2, 1) /= 0) stop 89
    cs = cshift(a1, 1, dim=dim_o)
    if (cs(1) /= 2 .or. cs(4) /= 1) stop 90
    tr = transfer(a1, [0], size=sz_o)
    if (sum(tr) /= 10) stop 91
  end subroutine
end program r35_all
"#;
    assert_eq!(run_all(exec_src), 350);
}

#[test]
fn adversarial_round36_sema_modfile_and_irgen() {
    let invalid_cases: Vec<(&str, &str)> = vec![
        // P2-2: SUBMODULE separate module procedure validation gaps.
        (
            "SUBMODULE MODULE PROCEDURE redefines parent CONTAINS proc",
            "module m\n  implicit none\ncontains\n  subroutine already_here()\n  end subroutine\nend module\nsubmodule (m) s\ncontains\n  module procedure already_here\n  end procedure\nend submodule\n",
        ),
        (
            "duplicate separate MODULE PROCEDURE across two submodules",
            "module m\n  implicit none\n  interface\n    module subroutine foo(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\nend module\nsubmodule (m) s1\ncontains\n  module procedure foo\n  end procedure\nend submodule\nsubmodule (m) s2\ncontains\n  module procedure foo\n  end procedure\nend submodule\n",
        ),
        (
            "SUBMODULE MODULE PROCEDURE matches USE-associated proc",
            "module other\n  implicit none\ncontains\n  subroutine bar()\n  end subroutine\nend module\nmodule m\n  use other\n  implicit none\nend module\nsubmodule (m) s\ncontains\n  module procedure bar\n  end procedure\nend submodule\n",
        ),
        (
            "SUBMODULE MODULE PROCEDURE matches external INTERFACE body",
            "module m\n  implicit none\n  interface\n    subroutine ext()\n    end subroutine\n  end interface\nend module\nsubmodule (m) s\ncontains\n  module procedure ext\n  end procedure\nend submodule\n",
        ),
        (
            "SUBMODULE explicit MODULE SUBROUTINE signature mismatch",
            "module m\n  implicit none\n  interface\n    module subroutine foo(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\nend module\nsubmodule (m) s\ncontains\n  module subroutine foo(a, b)\n    real, intent(in) :: a, b\n  end subroutine\nend submodule\n",
        ),
        (
            "SUBMODULE explicit MODULE SUBROUTINE dummy name mismatch",
            "module m\n  implicit none\n  interface\n    module subroutine foo(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\nend module\nsubmodule (m) s\ncontains\n  module subroutine foo(y)\n    integer, intent(in) :: y\n  end subroutine\nend submodule\n",
        ),
        (
            "SUBMODULE explicit MODULE SUBROUTINE with no parent interface",
            "module m\n  implicit none\nend module\nsubmodule (m) s\ncontains\n  module subroutine ghost()\n  end subroutine\nend submodule\n",
        ),
        (
            "SUBMODULE explicit MODULE SUBROUTINE matches ABSTRACT INTERFACE",
            "module m\n  implicit none\n  abstract interface\n    subroutine proto()\n    end subroutine\n  end interface\nend module\nsubmodule (m) s\ncontains\n  module subroutine proto()\n  end subroutine\nend submodule\n",
        ),
        (
            "MODULE SUBROUTINE inside ABSTRACT INTERFACE",
            "module m\n  implicit none\n  abstract interface\n    module subroutine bad_abs()\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "MODULE SUBROUTINE inside PROGRAM INTERFACE",
            "program p\n  implicit none\n  interface\n    module subroutine bad_prog()\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "MODULE SUBROUTINE inside BLOCK INTERFACE",
            "program p\n  implicit none\n  block\n    interface\n      module subroutine bad_blk()\n      end subroutine\n    end interface\n  end block\nend program\n",
        ),
        // P2-3: untyped EXTERNAL :: sin under IMPLICIT NONE must not silently call intrinsic sin.
        (
            "MODULE IMPLICIT NONE untyped EXTERNAL :: sin called as function",
            "module m\n  implicit none\n  external :: sin\ncontains\n  real function f(x)\n    real, intent(in) :: x\n    f = sin(x)\n  end function\nend module\n",
        ),
        // P2-5: dummy and RESULT shadow outer derived type, generic, and abstract interface.
        (
            "RESULT variable shadows outer derived TYPE",
            "module m\n  implicit none\n  type :: r\n    integer :: a\n  end type\ncontains\n  integer function foo() result(r)\n    type(r) :: bad_t\n    r = bad_t%a\n  end function\nend module\n",
        ),
        (
            "RESULT variable shadows outer generic INTERFACE",
            "module m\n  implicit none\n  interface r\n    module procedure sub_r\n  end interface\ncontains\n  subroutine sub_r(x)\n    integer, intent(in) :: x\n  end subroutine\n  integer function foo() result(r)\n    call r(1)\n    r = 0\n  end function\nend module\n",
        ),
        (
            "implicitly typed dummy shadows outer ABSTRACT INTERFACE",
            "module m\n  abstract interface\n    subroutine f()\n    end subroutine\n  end interface\ncontains\n  subroutine bar(f)\n    procedure(f), pointer :: p\n    p => null()\n  end subroutine\nend module\n",
        ),
        (
            "INTERFACE body RESULT shadows outer derived TYPE",
            "module m\n  implicit none\n  type :: r\n    integer :: a\n  end type\n  interface\n    integer function ext_f(x) result(r)\n      import :: r\n      type(r), intent(in) :: x\n    end function\n  end interface\nend module\n",
        ),
        // P2-6: ABSTRACT INTERFACE and generic INTERFACE share the same name.
        (
            "MODULE ABSTRACT INTERFACE and generic INTERFACE share name",
            "module m\n  implicit none\n  abstract interface\n    subroutine f(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\n  interface f\n    module procedure impl\n  end interface\ncontains\n  subroutine impl(x)\n    integer, intent(in) :: x\n  end subroutine\nend module\n",
        ),
        (
            "PROGRAM ABSTRACT INTERFACE and generic INTERFACE share name",
            "program p\n  implicit none\n  abstract interface\n    subroutine f(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\n  interface f\n    procedure impl\n  end interface\ncontains\n  subroutine impl(x)\n    integer, intent(in) :: x\n  end subroutine\nend program\n",
        ),
        (
            "BLOCK ABSTRACT INTERFACE and generic INTERFACE share name",
            "program p\n  implicit none\n  block\n    abstract interface\n      subroutine f(x)\n        integer, intent(in) :: x\n      end subroutine\n    end interface\n    interface f\n      procedure impl\n    end interface\n  end block\ncontains\n  subroutine impl(x)\n    integer, intent(in) :: x\n  end subroutine\nend program\n",
        ),
        // P2-7: INTERFACE body TypeDecl vs Interface/Procedure & duplicate/invalid nested INTERFACE.
        (
            "INTERFACE body dummy has both TypeDecl and nested INTERFACE",
            "program p\n  implicit none\n  interface\n    subroutine s(f)\n      integer :: f\n      interface\n        subroutine f()\n        end subroutine\n      end interface\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "INTERFACE body dummy has duplicate nested INTERFACE bodies",
            "program p\n  implicit none\n  interface\n    subroutine s(f)\n      interface\n        subroutine f()\n        end subroutine\n        subroutine f()\n        end subroutine\n      end interface\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "INTERFACE body has nested MODULE SUBROUTINE",
            "program p\n  implicit none\n  interface\n    subroutine s(f)\n      interface\n        module subroutine f()\n        end subroutine\n      end interface\n    end subroutine\n  end interface\nend program\n",
        ),
        (
            "INTERFACE body dummy has both TypeDecl and PROCEDURE",
            "program p\n  implicit none\n  interface\n    subroutine s(f)\n      integer :: f\n      procedure() :: f\n    end subroutine\n  end interface\nend program\n",
        ),
    ];
    for (desc, src) in &invalid_cases {
        let parsed = parse(src, SourceForm::Free).expect(desc);
        let res = analyze_units(
            &[SourceUnit {
                file_name: String::from("r36_neg.f90"),
                external_only: false,
                file: parsed,
            }],
            SemaOptions::default(),
        );
        assert!(
            res.is_err(),
            "expected Sema error for Round 36 case `{desc}`, but it compiled"
        );
    }

    // Modfile roundtrip for SEPARATE, EXT, INTR, plus rejection of invalid `.mod` combos.
    let mod_src = r#"
module r36_mod_rt
  implicit none
  private
  public :: ext_s, ext_s2, dsin, sep_s, plain_s, pub_g
  external :: ext_s
  procedure() :: ext_s2
  intrinsic :: dsin
  interface
    module subroutine sep_s(x)
      integer, intent(inout) :: x
    end subroutine
  end interface
  interface pub_g
    module subroutine priv_sep(x)
      integer, intent(inout) :: x
    end subroutine
  end interface
contains
  subroutine plain_s()
  end subroutine
end module
"#;
    let parsed_m = parse(mod_src, SourceForm::Free).expect("parse r36_mod_rt");
    let (_, mods_m) = analyze_units(
        &[SourceUnit {
            file_name: String::from("r36_mod_rt.f90"),
            external_only: false,
            file: parsed_m,
        }],
        SemaOptions::default(),
    )
    .expect("sema r36_mod_rt");
    let iface = mods_m
        .iter()
        .find(|m| m.name == "r36_mod_rt")
        .expect("r36_mod_rt iface");
    let txt = super::modfile::serialize_mod(iface);
    assert!(
        txt.contains("SEPARATE\n"),
        "expected SEPARATE in .mod:\n{txt}"
    );
    assert!(
        txt.contains("PRIV priv_sep\n"),
        "expected PRIV priv_sep in .mod:\n{txt}"
    );
    assert!(
        txt.contains("EXT ext_s\n"),
        "expected EXT ext_s in .mod:\n{txt}"
    );
    assert!(
        txt.contains("EXT ext_s2\n"),
        "expected EXT ext_s2 in .mod:\n{txt}"
    );
    assert!(
        txt.contains("INTR dsin\n"),
        "expected INTR dsin in .mod:\n{txt}"
    );
    let rt = super::modfile::deserialize_mod(&txt).expect("deserialize r36_mod_rt");
    assert!(rt.procs["sep_s"].is_separate_iface);
    assert!(rt.procs["priv_sep"].is_separate_iface);
    assert!(rt.private_names.contains("priv_sep"));
    assert!(!rt.procs["plain_s"].is_separate_iface);
    assert!(rt.external_names.contains_key("ext_s"));
    assert!(rt.external_names.contains_key("ext_s2"));
    assert!(rt.intrinsic_names.contains_key("dsin"));

    // Separate-compilation submodule against deserialized `.mod`: accepts public & private SEPARATE procs, rejects plain_s.
    let sub_ok = parse(
        "submodule (r36_mod_rt) sm_ok\ncontains\n  module subroutine sep_s(x)\n    integer, intent(inout) :: x\n    x = x + 1\n  end subroutine\n  module procedure priv_sep\n    x = x + 2\n  end procedure\nend submodule\n",
        SourceForm::Free,
    )
    .unwrap();
    assert!(
        analyze_units(
            &[SourceUnit {
                file_name: String::from("sm_ok.f90"),
                external_only: false,
                file: sub_ok,
            }],
            SemaOptions {
                external_modules: vec![rt.clone()],
                ..Default::default()
            },
        )
        .is_ok(),
        "separate submodule implementing SEPARATE proc via .mod should succeed"
    );
    let sub_bad = parse(
        "submodule (r36_mod_rt) sm_bad\ncontains\n  module procedure plain_s\n  end procedure\nend submodule\n",
        SourceForm::Free,
    )
    .unwrap();
    assert!(
        analyze_units(
            &[SourceUnit {
                file_name: String::from("sm_bad.f90"),
                external_only: false,
                file: sub_bad,
            }],
            SemaOptions {
                external_modules: vec![rt.clone()],
                ..Default::default()
            },
        )
        .is_err(),
        "separate submodule redefining CONTAINS proc via .mod must fail"
    );
    // Reject `.mod` with EXT + INTR conflict and ABSTRACT + GENERIC same-name collision.
    let bad_ext_intr = format!("{txt}INTR ext_s\n");
    assert!(super::modfile::deserialize_mod(&bad_ext_intr).is_none());
    let bad_abs_gen = format!(
        "{}\nMODULE m_bad_ag\nIMPLICIT NONE\nPROC f f f_ S 0 0 1 0 0 - V\nABSTRACT\nENDPROC\nGENERIC f impl __m_bad_ag_MOD_impl S 0 0 1 0 0 - V\nENDPROC\n",
        super::modfile::MOD_MAGIC
    );
    assert!(super::modfile::deserialize_mod(&bad_abs_gen).is_none());

    // End-to-end runtime verification across VM and JIT for all Round 36 P2 & P3 fixes.
    let exec_src = r#"
real function sin(x)
  real, intent(in) :: x
  sin = x + 42.0
end function

subroutine r36_ext_inc(n)
  integer, intent(inout) :: n
  n = n + 7
end subroutine

subroutine r36_ext_inc2(n)
  integer, intent(inout) :: n
  n = n + 13
end subroutine

module r36_other_m
  implicit none
contains
  subroutine foo(x)
    real, intent(inout) :: x
    x = x + 1.5
  end subroutine
end module

module r36_parent_m
  use r36_other_m, only: other_foo => foo
  implicit none
  interface g
    module procedure other_foo
    module procedure foo
  end interface
  interface
    module subroutine foo(i)
      integer, intent(inout) :: i
    end subroutine
    module subroutine foo_hdr(a, b)
      integer, intent(in) :: a
      integer, intent(out) :: b
    end subroutine
  end interface
end module

submodule (r36_parent_m) r36_sub_m
contains
  module procedure foo
    i = i + 100
  end procedure
  module subroutine foo_hdr(a, b)
    integer, intent(in) :: a
    integer, intent(out) :: b
    b = a * 4
  end subroutine
end submodule

module r36_ext_mod
  external :: sin
  external :: r36_ext_inc
  procedure() :: r36_ext_inc2
  intrinsic :: dsin
contains
  real function call_ext_sin(x)
    real, intent(in) :: x
    call_ext_sin = sin(x)
  end function
  subroutine test_ptrs(out_n, out_d)
    integer, intent(out) :: out_n
    real(8), intent(out) :: out_d
    procedure(), pointer :: p
    procedure(real(8)), pointer :: pf
    out_n = 0
    p => r36_ext_inc
    call p(out_n)
    p => r36_ext_inc2
    call p(out_n)
    pf => dsin
    out_d = pf(0.0d0)
  end subroutine
end module

module r36_gen_self_m
  implicit none
  interface gen_f
    module procedure gen_f, gen_f_real
  end interface
contains
  integer function gen_f(x) result(res)
    integer, intent(in) :: x
    res = int(gen_f(real(x)))
  end function
  real function gen_f_real(x)
    real, intent(in) :: x
    gen_f_real = x * 2.0 + 1.0
  end function
end module

subroutine r36_apply_cb(cb, n, acc)
  implicit none
  interface
    subroutine cb(k, a)
      integer, intent(in) :: k
      integer, intent(inout) :: a
    end subroutine
  end interface
  integer, intent(in) :: n
  integer, intent(inout) :: acc
  call cb(n, acc)
end subroutine

recursive subroutine r36_outer(n, acc)
  implicit none
  integer, intent(in) :: n
  integer, intent(inout) :: acc
  procedure(r36_outer), pointer :: self_p
  interface apply
    subroutine r36_apply_cb(cb, n, acc)
      interface
        subroutine cb(k, a)
          integer, intent(in) :: k
          integer, intent(inout) :: a
        end subroutine
      end interface
      integer, intent(in) :: n
      integer, intent(inout) :: acc
    end subroutine
  end interface
  acc = acc + n
  if (n > 1) then
    self_p => r36_outer
    call apply(r36_outer, n - 1, acc)
    call inner()
  end if
contains
  subroutine inner()
    procedure(r36_outer), pointer :: hp
    hp => r36_outer
    call hp(0, acc)
  end subroutine
end subroutine

program r36_all
  use ieee_arithmetic, only: ieee_is_nan, ieee_is_finite
  use r36_parent_m
  use r36_ext_mod
  use r36_gen_self_m
  implicit none
  type :: inner_box
    integer, allocatable :: v
  end type
  type :: outer_box
    integer, allocatable :: val
    logical, allocatable :: mask(:)
    character(len=:), allocatable :: str
    type(inner_box), allocatable :: sub
  end type
  abstract interface
    integer function unary_i(x)
      integer, intent(in) :: x
    end function
  end interface

  real :: rv
  integer :: iv, out_n, acc
  real(8) :: out_d, zero, nzero, tv
  complex(8) :: z1, z2, z3, z4, z5, z6
  integer :: mat(2, 3), wa(3), wb(3), wout(3)
  integer, target :: t_arr(3), t_arr2(3), t_sca, t_sca2
  integer, pointer :: p_arr(:), p_sca, p_null_arr(:), p_null_sca
  character(len=4), target :: t_ch, t_ch2
  character(len=4), pointer :: p_ch, p_null_ch
  procedure(unary_i), pointer :: p_fn, p_null_fn
  integer, allocatable :: u_dim
  integer, pointer :: p_dim
  type(outer_box) :: bx

  ! P2-1 & P2-2: SUBMODULE generic proc_id patching does not clobber renamed USE proc.
  rv = 2.5
  iv = 5
  call g(rv)
  call g(iv)
  if (abs(rv - 4.0) > 1.0e-5 .or. iv /= 105) stop 1
  call foo_hdr(7, iv)
  if (iv /= 28) stop 2

  ! P2-3: MODULE EXTERNAL / bare PROCEDURE() / INTRINSIC.
  if (abs(call_ext_sin(1.0) - 43.0) > 1.0e-5) stop 3
  call test_ptrs(out_n, out_d)
  if (out_n /= 20 .or. out_d /= 0.0d0) stop 4

  ! P2-4: external subprogram in own visible_procs (generic self-pass, PROCEDURE(self), CONTAINS).
  acc = 0
  call r36_outer(4, acc)
  if (acc /= 10) stop 5

  ! P2-5: module generic self-overload still works when function result shares proc name.
  if (gen_f(5) /= 11) stop 6

  ! P2-6: BLOCK generic INTERFACE cleanly shadows outer ABSTRACT INTERFACE.
  block
    interface unary_i
      procedure blk_add10
    end interface
    if (unary_i(5) /= 15) stop 7
  end block

  ! P3-1: SIZE(ARRAY, DIM) with absent OPTIONAL (by-ref & VALUE), unallocated, null pointer, NULL().
  mat = 0
  if (get_sz_ref(mat) /= 6 .or. get_sz_ref(mat, 1) /= 2 .or. get_sz_ref(mat, 2) /= 3) stop 10
  if (get_sz_val(mat) /= 6 .or. get_sz_val(mat, 1) /= 2 .or. get_sz_val(mat, 2) /= 3) stop 11
  p_dim => null()
  if (size(mat, u_dim) /= 6 .or. size(mat, p_dim) /= 6) stop 12
  allocate(u_dim, source=2)
  if (size(mat, u_dim) /= 3) stop 13
  deallocate(u_dim)

  ! P3-2: ASSOCIATED(POINTER, TARGET) with absent OPTIONAL TARGET vs present disassociated POINTER TARGET.
  t_arr = [1, 2, 3]
  t_arr2 = [4, 5, 6]
  t_sca = 7
  t_sca2 = 8
  t_ch = 'abcd'
  t_ch2 = 'wxyz'
  p_arr => t_arr
  p_sca => t_sca
  p_ch => t_ch
  p_fn => blk_add10
  p_null_arr => null()
  p_null_sca => null()
  p_null_ch => null()
  p_null_fn => null()
  if (.not. chk_assoc_arr(p_arr) .or. chk_assoc_arr(p_null_arr)) stop 20
  if (.not. chk_assoc_arr(p_arr, t_arr) .or. chk_assoc_arr(p_arr, t_arr2)) stop 21
  if (.not. chk_assoc_arr(p_arr, p_null_arr)) stop 210
  if (.not. chk_assoc_arr_ptr(p_arr) .or. chk_assoc_arr_ptr(p_arr, p_null_arr) .or. associated(p_arr, p_null_arr)) stop 211
  if (.not. chk_assoc_sca(p_sca) .or. chk_assoc_sca(p_null_sca)) stop 22
  if (.not. chk_assoc_sca(p_sca, t_sca) .or. chk_assoc_sca(p_sca, t_sca2)) stop 23
  if (.not. chk_assoc_sca(p_sca, p_null_sca)) stop 230
  if (.not. chk_assoc_sca_ptr(p_sca) .or. chk_assoc_sca_ptr(p_sca, p_null_sca) .or. associated(p_sca, p_null_sca)) stop 231
  if (.not. chk_assoc_ch(p_ch) .or. chk_assoc_ch(p_null_ch)) stop 24
  if (.not. chk_assoc_ch(p_ch, t_ch) .or. chk_assoc_ch(p_ch, t_ch2)) stop 25
  if (.not. chk_assoc_ch(p_ch, p_null_ch)) stop 250
  if (.not. chk_assoc_ch_ptr(p_ch) .or. chk_assoc_ch_ptr(p_ch, p_null_ch) .or. associated(p_ch, p_null_ch)) stop 251
  if (.not. chk_assoc_fn(p_fn) .or. chk_assoc_fn(p_null_fn)) stop 26
  if (.not. chk_assoc_fn(p_fn, blk_add10) .or. chk_assoc_fn(p_fn, blk_add20)) stop 27
  if (.not. chk_assoc_fn(p_fn, p_null_fn)) stop 270
  if (.not. chk_assoc_fn_ptr(p_fn) .or. chk_assoc_fn_ptr(p_fn, p_null_fn) .or. associated(p_fn, p_null_fn)) stop 271

  ! P3-3: ALLOCATABLE/POINTER derived-type component (including nested chains) in optional intrinsic args.
  if (max(10, 20, bx%val) /= 20) stop 30
  if (sum([1, 2, 3], mask=bx%mask) /= 6) stop 31
  if (size(mat, bx%val) /= 6) stop 32
  if (max(10, 20, bx%sub%v) /= 20) stop 33
  allocate(bx%sub)
  if (max(10, 20, bx%sub%v) /= 20) stop 34
  allocate(bx%sub%v, source=99)
  if (max(10, 20, bx%sub%v) /= 99) stop 35
  allocate(bx%val, source=2)
  if (size(mat, bx%val) /= 3) stop 36
  allocate(bx%mask(3), source=[.true., .false., .true.])
  if (sum([1, 2, 3], mask=bx%mask) /= 4) stop 37
  if (max('aa', 'mm', bx%str) /= 'mm') stop 38
  bx%str = 'zz'
  if (max('aa', 'mm', bx%str) /= 'zz') stop 39

  ! P3-4: ensure_cdiv8 division by (0, 0) and ensure_cpowi8 underflow retry.
  zero = 0.0d0
  nzero = -0.0d0
  z1 = cmplx(1.0d0, 2.0d0, kind=8) / cmplx(zero, zero, kind=8)
  if (ieee_is_finite(real(z1)) .or. ieee_is_nan(real(z1)) .or. real(z1) <= 0.0d0) stop 40
  if (ieee_is_finite(aimag(z1)) .or. ieee_is_nan(aimag(z1)) .or. aimag(z1) <= 0.0d0) stop 41
  z2 = cmplx(1.0d0, 2.0d0, kind=8) / cmplx(nzero, zero, kind=8)
  if (ieee_is_finite(real(z2)) .or. ieee_is_nan(real(z2)) .or. real(z2) >= 0.0d0) stop 42
  z3 = cmplx(zero, zero, kind=8) / cmplx(zero, zero, kind=8)
  if (.not. ieee_is_nan(real(z3)) .or. .not. ieee_is_nan(aimag(z3))) stop 43
  iv = -1075
  z4 = cmplx(0.5d0, 0.0d0, kind=8) ** iv
  if (ieee_is_finite(real(z4)) .or. ieee_is_nan(real(z4)) .or. real(z4) <= 0.0d0) stop 44
  tv = 1.0d-200
  iv = -2
  z5 = cmplx(tv, tv, kind=8) ** iv
  if (ieee_is_finite(aimag(z5)) .or. ieee_is_nan(aimag(z5)) .or. aimag(z5) >= 0.0d0) stop 45
  iv = -1
  z6 = cmplx(zero, zero, kind=8) ** iv
  if (ieee_is_finite(real(z6)) .or. ieee_is_nan(real(z6)) .or. real(z6) <= 0.0d0) stop 46

  ! P3-5: masked WHERE with elemental intrinsic taking absent/present optional arg (no SIGFPE on 10/0).
  wa = [2, 0, 5]
  wb = -1
  call run_where_opt(wa, wb, wout)
  if (wb(1) /= 5 .or. wb(2) /= -1 .or. wb(3) /= 2) stop 50
  if (wout(1) /= 6 .or. wout(2) /= -1 .or. wout(3) /= 3) stop 51
  wb = -1
  call run_where_opt(wa, wb, wout, 3)
  if (wb(1) /= 5 .or. wb(2) /= -1 .or. wb(3) /= 3) stop 52
  if (wout(1) /= 6 .or. wout(2) /= -1 .or. wout(3) /= 4) stop 53

  stop 360
contains
  integer function blk_add10(x)
    integer, intent(in) :: x
    blk_add10 = x + 10
  end function
  integer function blk_add20(x)
    integer, intent(in) :: x
    blk_add20 = x + 20
  end function
  integer function get_sz_ref(x, d)
    integer, intent(in) :: x(:, :)
    integer, intent(in), optional :: d
    get_sz_ref = size(x, d)
  end function
  integer function get_sz_val(x, d)
    integer, intent(in) :: x(:, :)
    integer, intent(in), optional, value :: d
    get_sz_val = size(x, d)
  end function
  logical function chk_assoc_arr(p, t)
    integer, pointer, intent(in) :: p(:)
    integer, target, intent(in), optional :: t(:)
    chk_assoc_arr = associated(p, t)
  end function
  logical function chk_assoc_arr_ptr(p, t)
    integer, pointer, intent(in) :: p(:)
    integer, pointer, intent(in), optional :: t(:)
    chk_assoc_arr_ptr = associated(p, t)
  end function
  logical function chk_assoc_sca(p, t)
    integer, pointer, intent(in) :: p
    integer, target, intent(in), optional :: t
    chk_assoc_sca = associated(p, t)
  end function
  logical function chk_assoc_sca_ptr(p, t)
    integer, pointer, intent(in) :: p
    integer, pointer, intent(in), optional :: t
    chk_assoc_sca_ptr = associated(p, t)
  end function
  logical function chk_assoc_ch(p, t)
    character(len=4), pointer, intent(in) :: p
    character(len=4), target, intent(in), optional :: t
    chk_assoc_ch = associated(p, t)
  end function
  logical function chk_assoc_ch_ptr(p, t)
    character(len=4), pointer, intent(in) :: p
    character(len=4), pointer, intent(in), optional :: t
    chk_assoc_ch_ptr = associated(p, t)
  end function
  logical function chk_assoc_fn(p, t)
    procedure(unary_i), pointer, intent(in) :: p
    procedure(unary_i), optional :: t
    chk_assoc_fn = associated(p, t)
  end function
  logical function chk_assoc_fn_ptr(p, t)
    procedure(unary_i), pointer, intent(in) :: p
    procedure(unary_i), pointer, intent(in), optional :: t
    chk_assoc_fn_ptr = associated(p, t)
  end function
  subroutine run_where_opt(a, b, c_out, opt_c)
    integer, intent(in) :: a(:)
    integer, intent(inout) :: b(:)
    integer, intent(out) :: c_out(:)
    integer, intent(in), optional :: opt_c
    c_out = -1
    where (a /= 0)
      b = max(10 / a, 0, opt_c)
      c_out = max(10 / a, 0, opt_c) + 1
    end where
  end subroutine
end program r36_all
"#;
    assert_eq!(run_all(exec_src), 360);
}

#[test]
fn adversarial_round37_sema_modfile_and_irgen() {
    let bad_cases: &[(&str, &str)] = &[
        (
            "use_renamed_intr_fn_as_sub",
            "module m\n  intrinsic :: dsin\nend module\nprogram p\n  use m, only: my_sin => dsin\n  call my_sin(0.0d0)\nend program\n",
        ),
        (
            "use_renamed_intr_sub_as_fn",
            "module m\n  intrinsic :: cpu_time\nend module\nprogram p\n  use m, only: my_cpu => cpu_time\n  real :: x\n  x = my_cpu()\nend program\n",
        ),
        (
            "use_abs_then_gen_prog",
            "module m1\n  abstract interface\n    subroutine f(x)\n      integer :: x\n    end subroutine\n  end interface\nend module\nmodule m2\n  interface f\n    module procedure g\n  end interface\ncontains\n  subroutine g(x)\n    integer :: x\n  end subroutine\nend module\nprogram p\n  use m1\n  use m2\nend program\n",
        ),
        (
            "use_gen_then_abs_prog",
            "module m1\n  interface f\n    module procedure g\n  end interface\ncontains\n  subroutine g(x)\n    integer :: x\n  end subroutine\nend module\nmodule m2\n  abstract interface\n    subroutine f(x)\n      integer :: x\n    end subroutine\n  end interface\nend module\nprogram p\n  use m1\n  use m2\nend program\n",
        ),
        (
            "use_abs_then_gen_mod",
            "module m1\n  abstract interface\n    subroutine f(x)\n      integer :: x\n    end subroutine\n  end interface\nend module\nmodule m2\n  interface f\n    module procedure g\n  end interface\ncontains\n  subroutine g(x)\n    integer :: x\n  end subroutine\nend module\nmodule m3\n  use m1\n  use m2\nend module\n",
        ),
        (
            "use_gen_then_abs_mod",
            "module m1\n  interface f\n    module procedure g\n  end interface\ncontains\n  subroutine g(x)\n    integer :: x\n  end subroutine\nend module\nmodule m2\n  abstract interface\n    subroutine f(x)\n      integer :: x\n    end subroutine\n  end interface\nend module\nmodule m3\n  use m1\n  use m2\nend module\n",
        ),
        (
            "sep_char_dyn_vs_deferred",
            "module m\n  interface\n    module subroutine s(n, c)\n      integer, intent(in) :: n\n      character(len=n), intent(inout) :: c\n    end subroutine\n  end interface\nend module\nsubmodule (m) sm\ncontains\n  module subroutine s(n, c)\n    integer, intent(in) :: n\n    character(len=:), allocatable, intent(inout) :: c\n  end subroutine\nend submodule\n",
        ),
        (
            "sep_char_dyn_vs_assumed",
            "module m\n  interface\n    module subroutine s(n, c)\n      integer, intent(in) :: n\n      character(len=n), intent(inout) :: c\n    end subroutine\n  end interface\nend module\nsubmodule (m) sm\ncontains\n  module subroutine s(n, c)\n    integer, intent(in) :: n\n    character(len=*), intent(inout) :: c\n  end subroutine\nend submodule\n",
        ),
        (
            "mod_typedef_clears_use_intrinsic",
            "module base\n  intrinsic :: sin\nend module\nmodule m\n  use base\n  type :: sin\n    integer :: x\n  end type\nend module\nsubroutine take_proc(f)\n  external :: f\nend subroutine\nprogram p\n  use m\n  call take_proc(sin)\nend program\n",
        ),
        (
            "iface_body_abs_then_proc_same_name",
            "module m\n  interface\n    subroutine foo(x)\n      abstract interface\n        subroutine bar(a)\n          integer :: a\n        end subroutine\n      end interface\n      procedure(bar) :: bar\n      integer :: x\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_proc_standalone_alloc",
            "module m\n  interface\n    subroutine foo(x)\n      procedure() :: p\n      allocatable :: p\n      integer :: x\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_proc_standalone_dim",
            "module m\n  interface\n    subroutine foo(x)\n      procedure() :: p\n      dimension :: p(3)\n      integer :: x\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_proc_vs_typedef",
            "module m\n  interface\n    subroutine foo(x)\n      type :: bar\n        integer :: v\n      end type\n      procedure() :: bar\n      integer :: x\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_abs_vs_f77_param",
            "module m\n  interface\n    subroutine foo(x)\n      parameter(bar=1)\n      abstract interface\n        subroutine bar(a)\n          integer :: a\n        end subroutine\n      end interface\n      integer :: x\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_mod_proc_in_unnamed_iface",
            "module m\n  interface\n    subroutine foo(x)\n      interface\n        module procedure g\n      end interface\n      integer :: x\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "top_level_module_sub",
            "module subroutine foo(x)\n  integer :: x\nend subroutine\n",
        ),
        (
            "contains_module_sub",
            "program p\ncontains\n  module subroutine foo(x)\n    integer :: x\n  end subroutine\nend program\n",
        ),
        (
            "contains_module_proc",
            "program p\ncontains\n  module procedure foo\n  end procedure\nend program\n",
        ),
        (
            "block_gen_shadows_host_abs_for_proc_decl",
            "program p\n  abstract interface\n    subroutine f(x)\n      integer :: x\n    end subroutine\n  end interface\n  block\n    interface f\n      procedure :: g\n    end interface\n    procedure(f), pointer :: fp\n  end block\ncontains\n  subroutine g(x)\n    integer :: x\n  end subroutine\nend program\n",
        ),
        (
            "contains_gen_shadows_host_abs_for_proc_decl",
            "program p\n  abstract interface\n    subroutine f(x)\n      integer :: x\n    end subroutine\n  end interface\n  call h()\ncontains\n  subroutine g(x)\n    integer :: x\n  end subroutine\n  subroutine h()\n    interface f\n      procedure :: g\n    end interface\n    procedure(f), pointer :: fp\n  end subroutine\nend program\n",
        ),
        (
            "submodule_gen_shadows_parent_abs_for_proc_decl",
            "module m\n  abstract interface\n    subroutine f(x)\n      integer :: x\n    end subroutine\n  end interface\n  interface\n    module subroutine run()\n    end subroutine\n  end interface\nend module\nsubmodule (m) sm\n  interface f\n    module procedure g\n  end interface\n  procedure(f), pointer :: fp\ncontains\n  subroutine g(x)\n    integer :: x\n  end subroutine\n  module subroutine run()\n  end subroutine\nend submodule\n",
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

    // `.mod` roundtrip for renamed EXT and INTR entries (re-exported via USE rename).
    let mod_rt_src = r#"
module r37_base_rt
  external :: real_sub
  procedure() :: real_sub2
  intrinsic :: dsin
end module
module r37_reexp_rt
  use r37_base_rt, only: aliased_sub => real_sub, aliased_sub2 => real_sub2, aliased_sin => dsin
end module
"#;
    let parsed_rt = parse(mod_rt_src, SourceForm::Free).expect("parse r37_reexp_rt");
    let (_, mods_rt) = analyze_units(
        &[SourceUnit {
            file_name: String::from("r37_reexp_rt.f90"),
            external_only: false,
            file: parsed_rt,
        }],
        SemaOptions::default(),
    )
    .expect("sema r37_reexp_rt");
    let iface_re = mods_rt
        .iter()
        .find(|m| m.name == "r37_reexp_rt")
        .expect("r37_reexp_rt iface");
    let txt_re = super::modfile::serialize_mod(iface_re);
    assert!(
        txt_re.contains("EXT aliased_sub real_sub R4\n"),
        "expected renamed EXT in .mod:\n{txt_re}"
    );
    assert!(
        txt_re.contains("EXT aliased_sub2 real_sub2 R4\n"),
        "expected renamed bare PROCEDURE EXT in .mod:\n{txt_re}"
    );
    assert!(
        txt_re.contains("INTR aliased_sin dsin\n"),
        "expected renamed INTR in .mod:\n{txt_re}"
    );
    let rt_re = super::modfile::deserialize_mod(&txt_re).expect("deserialize r37_reexp_rt");
    assert_eq!(
        rt_re
            .external_names
            .get("aliased_sub")
            .map(|i| i.target.as_str()),
        Some("real_sub")
    );
    assert_eq!(
        rt_re
            .external_names
            .get("aliased_sub")
            .and_then(|i| i.implicit_ret),
        Some(super::types::BaseType::Real(4))
    );
    assert_eq!(
        rt_re
            .external_names
            .get("aliased_sub2")
            .map(|i| i.target.as_str()),
        Some("real_sub2")
    );
    assert_eq!(
        rt_re.intrinsic_names.get("aliased_sin").map(String::as_str),
        Some("dsin")
    );

    // End-to-end runtime verification across VM and JIT for Round 37 P2 & P3 fixes.
    let exec_src = r#"
subroutine r37_real_sub(x)
  integer, intent(inout) :: x
  x = x + 42
end subroutine

subroutine r37_real_sub2(x)
  integer, intent(inout) :: x
  x = x + 10
end subroutine

subroutine r37_coex()
  ! Specific external procedure sharing name with generic interface from another module.
end subroutine

subroutine r37_call_cb(cb, v)
  external :: cb
  integer, intent(inout) :: v
  call cb(v)
end subroutine

subroutine r37_call_cb0(cb, ok)
  external :: cb
  logical, intent(out) :: ok
  call cb()
  ok = .true.
end subroutine

real(8) function r37_call_fn(f, x)
  real(8), external :: f
  real(8), intent(in) :: x
  r37_call_fn = f(x)
end function

module r37_m_ext
  external :: r37_real_sub
  procedure() :: r37_real_sub2
  external :: r37_coex
  intrinsic :: dsin
  intrinsic :: sin
  intrinsic :: cpu_time
  intrinsic :: kind
end module

module r37_m_reexp
  use r37_m_ext, only: re_sub => r37_real_sub, re_sin => dsin
end module

module r37_m_gen_coex
  implicit none
  interface r37_coex
    module procedure r37_coex_int
  end interface
contains
  subroutine r37_coex_int(x)
    integer, intent(inout) :: x
    x = x + 77
  end subroutine
end module

module r37_m_const_shadow
  integer, parameter :: mfun = 999
  integer, parameter :: mfun2 = 888
  integer, parameter :: r37_fact = 777
  integer, parameter :: r37_rec_s = 666
  integer, parameter :: r37_int_fact = 555
end module

module r37_m_sep_shadow
  use r37_m_const_shadow
  implicit none
  interface
    module function mfun(x)
      integer, intent(in) :: x
      integer :: mfun
    end function
  end interface
contains
  module function mfun2(x)
    integer, intent(in) :: x
    integer :: mfun2
    mfun2 = x * 3
  end function
end module

submodule (r37_m_sep_shadow) r37_sm_sep_shadow
contains
  module function mfun(x)
    integer, intent(in) :: x
    integer :: mfun
    mfun = x + 15
  end function
end submodule

module r37_m_gen_self
  implicit none
  interface gself
    module procedure gself, gself_r
  end interface
contains
  function gself(x)
    integer :: gself
    integer, intent(in) :: x
    gself = int(gself(1.5)) + x
  end function
  real function gself_r(x)
    real, intent(in) :: x
    gself_r = x * 4.0
  end function
end module

module r37_m_sub_gen_self
  implicit none
  interface sgself
    module function sgself(x)
      integer :: sgself
      integer, intent(in) :: x
    end function
    module function sgself_r(x)
      real :: sgself_r
      real, intent(in) :: x
    end function
  end interface
end module

submodule (r37_m_sub_gen_self) r37_sm_gen_self
contains
  module function sgself(x)
    integer :: sgself
    integer, intent(in) :: x
    sgself = int(sgself(2.5)) + x
  end function
  module function sgself_r(x)
    real :: sgself_r
    real, intent(in) :: x
    sgself_r = x * 4.0
  end function
end submodule

recursive function r37_fact(n) result(r)
  use r37_m_const_shadow
  implicit none
  integer, intent(in) :: n
  integer :: r
  if (n <= 1) then
    r = 1
  else
    r = n * r37_fact(n - 1)
  end if
end function

recursive subroutine r37_rec_s(n, acc)
  use r37_m_const_shadow
  implicit none
  integer, intent(in) :: n
  integer, intent(inout) :: acc
  if (n > 0) then
    acc = acc + n
    call r37_rec_s(n - 1, acc)
  end if
end subroutine

program r37_all
  use r37_m_ext, only: my_sub => r37_real_sub, my_sub2 => r37_real_sub2, &
      my_sin => dsin, my_cpu => cpu_time, my_kind => kind, r37_coex
  use r37_m_reexp
  use r37_m_gen_coex
  use r37_m_sep_shadow, only: mfun, mfun2
  use r37_m_gen_self
  use r37_m_sub_gen_self
  implicit none
  integer, external :: r37_fact
  real(8), external :: r37_call_fn
  integer :: iv, acc, a(3), b(3), res_arr(3)
  integer, allocatable :: u_arr(:), p_arr(:)
  real :: ct, sv
  real(8) :: dv
  logical :: ok
  character(len=0), target :: zch(3)
  character(len=0), pointer :: pzch(:)
  character(len=8) :: ch_out(3)

  ! P2-1: USE rename of EXTERNAL, bare PROCEDURE(), INTRINSIC, and re-export chain.
  iv = 0
  call my_sub(iv)
  call my_sub2(iv)
  call re_sub(iv)
  if (iv /= 94) stop 1
  call r37_call_cb(my_sub, iv)
  if (iv /= 136) stop 2
  dv = my_sin(0.0d0) + re_sin(0.0d0) + r37_call_fn(my_sin, 0.0d0)
  if (abs(dv) > 1.0d-12) stop 3
  if (my_kind(1.0d0) /= 8) stop 4
  ct = -1.0
  call my_cpu(ct)
  if (ct < 0.0) stop 5

  ! P2-2: USE of INTRINSIC shadows host proc; USE generic preserves earlier USE external.
  sv = test_use_intr_shadow()
  if (abs(sv) > 1.0e-5) stop 6
  iv = 3
  call r37_coex(iv)
  if (iv /= 80) stop 7
  ok = .false.
  call r37_call_cb0(r37_coex, ok)
  if (.not. ok) stop 8

  ! P2-4 & P2-10: MODULE/SUBMODULE function shadows USE constant; F2008 module-prefixed CONTAINS.
  if (mfun(5) /= 20 .or. mfun2(6) /= 18) stop 9

  ! P2-6: MODULE & SUBMODULE generic self-overload without RESULT clause.
  if (gself(5) /= 11 .or. sgself(7) /= 17) stop 10

  ! P2-7: USE m does not clobber own subprogram name (external fn, external sub, internal fn).
  if (r37_fact(5) /= 120) stop 11
  acc = 0
  call r37_rec_s(4, acc)
  if (acc /= 10) stop 12
  if (r37_int_fact(4) /= 24) stop 13

  ! P3-1: ASSOCIATED(p, a) is .FALSE. for CHARACTER(LEN=0) array (ISO 13.7.16 Case vii/viii).
  pzch => zch
  if (.not. associated(pzch)) stop 20
  if (associated(pzch, zch)) stop 21

  ! P3-2: eval_elemental_intrinsic with absent optional array arg under WHERE & mixed unalloc/alloc.
  a = [2, 0, 5]
  b = -1
  call where_opt_arr(a, b)
  if (b(1) /= 5 .or. b(2) /= -1 .or. b(3) /= 2) stop 22
  b = -1
  call where_opt_arr(a, b, [1, 99, 4])
  if (b(1) /= 5 .or. b(2) /= -1 .or. b(3) /= 4) stop 23
  allocate(p_arr(3), source=[10, 0, 20])
  res_arr = max(1, 2, u_arr, p_arr)
  if (res_arr(1) /= 10 .or. res_arr(2) /= 2 .or. res_arr(3) /= 20) stop 24

  ! P3-3: dynamic-length BinaryOp::Concat under WHERE without SIGFPE on masked-out elements.
  ch_out = 'keep'
  call where_dyn_concat(a, 'ab', ch_out)
  if (ch_out(1) /= 'abE' .or. ch_out(2) /= 'keep' .or. ch_out(3) /= 'abB') stop 25

  stop 370
contains
  real function sin(x)
    real, intent(in) :: x
    sin = 999.0 + x
  end function
  real function test_use_intr_shadow()
    use r37_m_ext, only: sin
    test_use_intr_shadow = sin(0.0)
  end function
  recursive function r37_int_fact(n) result(r)
    use r37_m_const_shadow
    integer, intent(in) :: n
    integer :: r
    if (n <= 1) then
      r = 1
    else
      r = n * r37_int_fact(n - 1)
    end if
  end function
  subroutine where_opt_arr(x, y, opt_z)
    integer, intent(in) :: x(:)
    integer, intent(inout) :: y(:)
    integer, intent(in), optional :: opt_z(:)
    where (x /= 0) y = max(10 / x, 0, opt_z)
  end subroutine
  subroutine where_dyn_concat(x, pfx, res)
    integer, intent(in) :: x(:)
    character(len=*), intent(in) :: pfx
    character(len=8), intent(inout) :: res(:)
    where (x /= 0) res = pfx // char(64 + 10 / x)
  end subroutine
end program r37_all
"#;
    assert_eq!(run_all(exec_src), 370);
}

#[test]
fn adversarial_round38_sema_and_modfile() {
    let bad_cases: &[(&str, &str)] = &[
        // Bug 1A: EXTERNAL or non-intrinsic proc must not constant-fold as intrinsic.
        (
            "ext_abs_folded_in_prog",
            "program p\n  integer, external :: abs\n  integer, parameter :: n = abs(-5)\nend program\n",
        ),
        (
            "ext_abs_after_param_in_prog",
            "program p\n  integer, parameter :: n = abs(-5)\n  integer, external :: abs\nend program\n",
        ),
        (
            "ext_abs_folded_in_mod",
            "module m\n  external :: abs\n  integer, parameter :: n = abs(-5)\nend module\n",
        ),
        (
            "contains_abs_folded_in_mod",
            "module m\n  integer, parameter :: n = abs(-5)\ncontains\n  integer function abs(x)\n    integer, intent(in) :: x\n    abs = x\n  end function\nend module\n",
        ),
        (
            "ext_abs_folded_in_block",
            "program p\n  block\n    integer, parameter :: n = abs(-5)\n    integer, external :: abs\n  end block\nend program\n",
        ),
        (
            "ext_abs_folded_in_iface_body",
            "module m\n  interface\n    subroutine s(a)\n      integer, external :: abs\n      integer, parameter :: n = abs(-5)\n      integer :: a(n)\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "ext_overrides_use_renamed_intr_const",
            "module m1\n  intrinsic :: abs\nend module\nprogram p\n  use m1, only: my_abs => abs\n  external :: my_abs\n  integer, parameter :: n = my_abs(-5)\nend program\n",
        ),
        // Bug 2: untyped EXTERNAL from IMPLICIT NONE module cannot be called as a function.
        (
            "use_impnone_ext_as_fn",
            "module m\n  implicit none\n  external :: foo\nend module\nprogram p\n  use m\n  print *, foo(1.0)\nend program\n",
        ),
        // Bug 3: USE ABSTRACT INTERFACE vs USE generic + same-named specific proc (both orders, prog & mod).
        (
            "use_abs_then_gen_with_specific_prog",
            "module m_abs\n  abstract interface\n    subroutine f(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\nend module\nmodule m_gen\n  interface f\n    module procedure f, f_real\n  end interface\ncontains\n  subroutine f(x)\n    integer, intent(in) :: x\n  end subroutine\n  subroutine f_real(x)\n    real, intent(in) :: x\n  end subroutine\nend module\nprogram p\n  use m_abs\n  use m_gen\n  call f(1)\nend program\n",
        ),
        (
            "use_gen_with_specific_then_abs_prog",
            "module m_abs\n  abstract interface\n    subroutine f(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\nend module\nmodule m_gen\n  interface f\n    module procedure f, f_real\n  end interface\ncontains\n  subroutine f(x)\n    integer, intent(in) :: x\n  end subroutine\n  subroutine f_real(x)\n    real, intent(in) :: x\n  end subroutine\nend module\nprogram p\n  use m_gen\n  use m_abs\n  call f(1)\nend program\n",
        ),
        (
            "use_abs_then_gen_with_specific_mod",
            "module m_abs\n  abstract interface\n    subroutine f(x)\n      integer, intent(in) :: x\n    end subroutine\n  end interface\nend module\nmodule m_gen\n  interface f\n    module procedure f, f_real\n  end interface\ncontains\n  subroutine f(x)\n    integer, intent(in) :: x\n  end subroutine\n  subroutine f_real(x)\n    real, intent(in) :: x\n  end subroutine\nend module\nmodule m_bad\n  use m_abs\n  use m_gen\nend module\n",
        ),
        // Bug 4: INTERFACE body conflicts between EXTERNAL/INTRINSIC/TypeDecl/PARAMETER and TYPE/PARAMETER.
        (
            "iface_body_ext_vs_f90_param",
            "module m\n  interface\n    subroutine bad(x)\n      integer :: x\n      external :: k1\n      integer, parameter :: k1 = 1\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_intr_vs_f77_param",
            "module m\n  interface\n    subroutine bad(x)\n      integer :: x\n      intrinsic :: k2\n      parameter (k2 = 2)\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_ext_vs_typedef",
            "module m\n  interface\n    subroutine bad(x)\n      integer :: x\n      type :: t1\n        integer :: v\n      end type\n      external :: t1\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_typedecl_vs_typedef",
            "module m\n  interface\n    subroutine bad(x)\n      integer :: x\n      type :: t2\n        integer :: v\n      end type\n      integer :: t2\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_body_param_vs_typedef",
            "module m\n  interface\n    subroutine bad(x)\n      integer :: x\n      type :: t3\n        integer :: v\n      end type\n      parameter (t3 = 3)\n    end subroutine\n  end interface\nend module\n",
        ),
        // Bug 6: ALLOCATABLE and non-INTENT(IN) POINTER deferred vs non-deferred CHARACTER mismatch.
        (
            "alloc_char_fix_to_def_out",
            "module m\ncontains\n  subroutine s(c)\n    character(len=:), allocatable, intent(out) :: c\n    c = 'hello'\n  end subroutine\nend module\nprogram p\n  use m\n  character(len=5), allocatable :: a\n  call s(a)\nend program\n",
        ),
        (
            "alloc_char_def_to_fix_out",
            "module m\ncontains\n  subroutine s(c)\n    character(len=5), allocatable, intent(out) :: c\n    allocate(c)\n    c = 'hello'\n  end subroutine\nend module\nprogram p\n  use m\n  character(len=:), allocatable :: a\n  call s(a)\nend program\n",
        ),
        (
            "alloc_char_fix_to_def_in",
            "module m\ncontains\n  subroutine s(c)\n    character(len=:), allocatable, intent(in) :: c\n  end subroutine\nend module\nprogram p\n  use m\n  character(len=5), allocatable :: a\n  call s(a)\nend program\n",
        ),
        (
            "ptr_char_fix_to_def_no_intent",
            "module m\ncontains\n  subroutine s(c)\n    character(len=:), pointer :: c\n  end subroutine\nend module\nprogram p\n  use m\n  character(len=5), pointer :: a\n  call s(a)\nend program\n",
        ),
        (
            "ptr_char_def_to_fix_inout",
            "module m\ncontains\n  subroutine s(c)\n    character(len=5), pointer, intent(inout) :: c\n  end subroutine\nend module\nprogram p\n  use m\n  character(len=:), pointer :: a\n  call s(a)\nend program\n",
        ),
        (
            "alloc_char_arr_fix_to_def",
            "module m\ncontains\n  subroutine s(c)\n    character(len=:), allocatable, intent(inout) :: c(:)\n  end subroutine\nend module\nprogram p\n  use m\n  character(len=5), allocatable :: a(:)\n  call s(a)\nend program\n",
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

    // Bug 2 `.mod` roundtrip: IMPLICIT DOUBLE PRECISION & IMPLICIT TYPE(box) on untyped EXTERNAL.
    let mod_rt_src = r#"
module r38_ext_dble_rt
  type :: box_t
    integer :: v
  end type
  implicit double precision (a-h, o-z)
  implicit type(box_t) (b)
  external :: dfun, bfun
end module
module r38_ext_re_rt
  use r38_ext_dble_rt, only: idfun => dfun, ibfun => bfun
  implicit none
end module
"#;
    let parsed_rt = parse(mod_rt_src, SourceForm::Free).expect("parse r38_ext_re_rt");
    let (_, mods_rt) = analyze_units(
        &[SourceUnit {
            file_name: String::from("r38_ext_re_rt.f90"),
            external_only: false,
            file: parsed_rt,
        }],
        SemaOptions::default(),
    )
    .expect("sema r38_ext_re_rt");
    let iface_re = mods_rt
        .iter()
        .find(|m| m.name == "r38_ext_re_rt")
        .expect("r38_ext_re_rt iface");
    let txt_re = super::modfile::serialize_mod(iface_re);
    assert!(
        txt_re.contains("EXT idfun dfun R8\n"),
        "expected EXT idfun dfun R8 in .mod:\n{txt_re}"
    );
    assert!(
        txt_re.contains("EXT ibfun bfun T"),
        "expected derived implicit EXT ibfun bfun T... in .mod:\n{txt_re}"
    );
    let rt_re = super::modfile::deserialize_mod(&txt_re).expect("deserialize r38_ext_re_rt");
    assert_eq!(
        rt_re
            .external_names
            .get("idfun")
            .map(|i| (i.target.as_str(), i.implicit_ret)),
        Some(("dfun", Some(super::types::BaseType::Real(8))))
    );
    assert!(matches!(
        rt_re
            .external_names
            .get("ibfun")
            .and_then(|i| i.implicit_ret),
        Some(super::types::BaseType::Derived(_))
    ));
    // Reject malformed EXT / INTR lines in `.mod`.
    let bad_ext_void = format!("{txt_re}EXT bad_e bad_e V\n");
    assert!(super::modfile::deserialize_mod(&bad_ext_void).is_none());
    let bad_ext_def = format!("{txt_re}EXT bad_e bad_e S:\n");
    assert!(super::modfile::deserialize_mod(&bad_ext_def).is_none());
    let bad_ext_oob = format!("{txt_re}EXT bad_e bad_e T999\n");
    assert!(super::modfile::deserialize_mod(&bad_ext_oob).is_none());
    let bad_intr_3tok = format!("{txt_re}INTR a b c\n");
    assert!(super::modfile::deserialize_mod(&bad_intr_3tok).is_none());

    // End-to-end runtime verification across VM and JIT for all Round 38 fixes.
    let exec_src = r#"
real(8) function r38_dfun(x)
  real(8), intent(in) :: x
  r38_dfun = x * 3.0d0
end function

real function r38_rfun(x)
  real, intent(in) :: x
  r38_rfun = x + 2.5
end function

module r38_m_intr
  intrinsic :: selected_int_kind, selected_real_kind, abs
end module

module r38_m_const_use
  use r38_m_intr, only: sik => selected_int_kind, my_abs => abs
  implicit none
  integer, parameter :: k4 = sik(9)
  integer, parameter :: n4 = my_abs(-4)
  integer(k4) :: mod_arr(my_abs(-3)) = [11, 22, 33]
  type :: box_k
    integer(sik(9)) :: v
  end type
end module

module r38_m_ext_dble
  implicit double precision (a-h, o-z)
  external :: r38_dfun
end module

module r38_m_ext_re
  use r38_m_ext_dble, only: ifun => r38_dfun
  implicit none
end module

module r38_m_ext_def
  external :: r38_rfun
end module

module r38_m_gext_extra
  implicit none
  interface gext
    module procedure gext_real
  end interface
contains
  subroutine gext_real(x, out_i)
    real, intent(in) :: x
    integer, intent(out) :: out_i
    out_i = int(x * 10.0)
  end subroutine
end module

module r38_m_gext_main
  implicit none
  interface gext
    module procedure gext
  end interface
contains
  subroutine gext(n, out_i)
    use r38_m_gext_extra
    integer, intent(in) :: n
    integer, intent(out) :: out_i
    integer :: tmp
    call gext(1.5, tmp)
    out_i = tmp + n
  end subroutine
end module

module r38_m_char_gen
  implicit none
  interface set_str
    module procedure set_str_def, set_str_fix
  end interface
contains
  subroutine set_str_def(s, tag)
    character(len=:), allocatable, intent(out) :: s
    integer, intent(out) :: tag
    s = 'deferred'
    tag = 1
  end subroutine
  subroutine set_str_fix(s, tag)
    character(len=5), allocatable, intent(out) :: s
    integer, intent(out) :: tag
    allocate(s)
    s = 'fixed'
    tag = 2
  end subroutine
  integer function read_ptr_in(p)
    character(len=:), pointer, intent(in) :: p
    read_ptr_in = len(p)
  end function
end module

module r38_m_cpu_ext
  implicit none
  interface cpu_time
    module procedure my_cpu_int
  end interface
contains
  subroutine my_cpu_int(t)
    integer, intent(out) :: t
    t = 42
  end subroutine
end module

module r38_m_ovl_edge
  implicit none
  interface g_vr
    module procedure g_val, g_ref
  end interface
  interface g_ap
    module procedure g_alloc, g_plain
  end interface
  interface g_pp
    module procedure g_ptr, g_plain_p
  end interface
contains
  subroutine g_val(a, tag)
    integer, value :: a(4)
    integer, intent(out) :: tag
    tag = 100 + a(1)
  end subroutine
  subroutine g_ref(a, tag)
    integer, intent(in) :: a(4)
    integer, intent(out) :: tag
    tag = 200 + sum(a)
  end subroutine
  subroutine g_alloc(x, tag)
    integer, allocatable, intent(in) :: x
    integer, intent(out) :: tag
    tag = 10 + x
  end subroutine
  subroutine g_plain(x, tag)
    integer, intent(in) :: x
    integer, intent(out) :: tag
    tag = 20 + x
  end subroutine
  subroutine g_ptr(x, tag)
    integer, pointer, intent(in) :: x
    integer, intent(out) :: tag
    tag = 30 + x
  end subroutine
  subroutine g_plain_p(x, tag)
    integer, intent(in) :: x
    integer, intent(out) :: tag
    tag = 40 + x
  end subroutine
end module

program r38_all
  use r38_m_intr, only: sik => selected_int_kind, my_abs => abs
  use r38_m_const_use
  use r38_m_ext_re, only: jfun => ifun
  use r38_m_ext_def, only: irfun => r38_rfun
  use r38_m_gext_main
  use r38_m_char_gen
  use r38_m_cpu_ext
  use r38_m_ovl_edge
  use iso_c_binding, only: c_ptr, my_loc => c_loc, my_assoc => c_associated, my_cfp => c_f_pointer
  use ieee_arithmetic, only: my_isnan => ieee_is_nan, my_isfin => ieee_is_finite, &
      my_csign => ieee_copy_sign, my_sup => ieee_support_nan
  implicit none

  type :: selected_int_kind
    integer :: x
  end type
  logical, parameter :: has_nan = my_sup(1.0)
  integer :: d_arr(3), i, tag, out_i, mat(2, 2)
  data (d_arr(i), i = 1, my_abs(-3)) / 10, 20, 30 /
  integer, target :: c_tgt
  integer, pointer :: c_fp
  type(c_ptr) :: cp
  real :: ct_r
  character(len=:), allocatable :: s_def
  character(len=5), allocatable :: s_fix
  character(len=5), target :: ch_tgt
  integer, allocatable :: a_val
  integer, pointer :: p_val
  type(box_k) :: bk

  ! Bug 1A & 1B: renamed intrinsics in PARAMETER, module arrays, DATA implied-DO,
  ! BLOCK intrinsic override, and selected_int_kind not hijacked by local derived type.
  if (k4 /= 4 .or. n4 /= 4 .or. sum(mod_arr) /= 66 .or. sum(d_arr) /= 60) stop 1
  if (sik(9) /= 4 .or. sik(18) /= 8) stop 2
  bk = box_k(7)
  if (kind(bk%v) /= 4 .or. bk%v /= 7) stop 3
  block
    integer, external :: abs
    block
      intrinsic :: abs
      integer, parameter :: blk_k = abs(-9)
      if (blk_k /= 9) stop 4
    end block
  end block

  ! Bug 2: USE-renamed untyped EXTERNAL preserves defining module implicit type.
  if (kind(jfun(2.5d0)) /= 8 .or. abs(jfun(2.5d0) - 7.5d0) > 1.0d-12) stop 5
  if (kind(irfun(1.5)) /= 4 .or. abs(irfun(1.5) - 4.0) > 1.0e-5) stop 6

  ! Bug 5: USE-extended generic overload preserved inside member subprogram.
  call gext(4, out_i)
  if (out_i /= 19) stop 7

  ! Bug 6: deferred vs fixed ALLOCATABLE generic dispatch, and POINTER INTENT(IN) still works.
  call set_str(s_def, tag)
  if (tag /= 1 .or. s_def /= 'deferred') stop 8
  call set_str(s_fix, tag)
  if (tag /= 2 .or. s_fix /= 'fixed') stop 9
  ch_tgt = 'abcde'
  if (read_ptr_in(ch_tgt) /= 5) stop 10

  ! Bug 7: ISO_C_BINDING and IEEE_ARITHMETIC renamed procedures & constant inquiry.
  if (.not. has_nan .or. .not. my_sup(1.0d0)) stop 11
  c_tgt = 77
  cp = my_loc(c_tgt)
  if (.not. my_assoc(cp)) stop 12
  call my_cfp(cp, c_fp)
  if (c_fp /= 77) stop 13
  if (my_isnan(1.0) .or. .not. my_isfin(1.0)) stop 14
  if (abs(my_csign(3.0, -1.0) + 3.0) > 1.0e-5) stop 15

  ! Bug 8: generic INTERFACE extending intrinsic subroutine cpu_time.
  out_i = 0
  call cpu_time(out_i)
  ct_r = -1.0
  call cpu_time(ct_r)
  if (out_i /= 42 .or. ct_r < 0.0) stop 16

  ! Bug 9: matches_overload skips VALUE array on rank mismatch and rejects parenthesized args.
  mat = reshape([1, 2, 3, 4], [2, 2])
  call g_vr(mat, tag)
  if (tag /= 210) stop 17
  allocate(a_val, source=5)
  call g_ap(a_val, tag)
  if (tag /= 15) stop 18
  call g_ap((a_val), tag)
  if (tag /= 25) stop 19
  p_val => c_tgt
  call g_pp(p_val, tag)
  if (tag /= 107) stop 20
  call g_pp((p_val), tag)
  if (tag /= 117) stop 21

  stop 380
end program r38_all
"#;
    assert_eq!(run_all(exec_src), 380);
}

#[test]
fn adversarial_round39_sema_and_modfile() {
    let bad_cases: &[(&str, &str)] = &[
        // Bug 1: IMPLICIT NONE untyped EXTERNAL must remain untyped in CONTAINS and re-exports.
        (
            "use_impnone_ext_in_contains",
            "module m\n  implicit none\n  external :: f\nend module\nprogram p\n  use m\ncontains\n  subroutine s()\n    print *, f(1.0)\n  end subroutine\nend program\n",
        ),
        (
            "host_impnone_ext_in_contains",
            "program p\n  implicit none\n  external :: f\ncontains\n  subroutine s()\n    implicit real (a-z)\n    print *, f(1.0)\n  end subroutine\nend program\n",
        ),
        (
            "mod_reexport_impnone_ext_in_contains",
            "module m1\n  implicit none\n  external :: f\nend module\nmodule m2\n  use m1\ncontains\n  subroutine s()\n    print *, f(1.0)\n  end subroutine\nend module\n",
        ),
        (
            "mod_impnone_ext_in_contains",
            "module m\n  implicit none\n  external :: f\ncontains\n  subroutine s()\n    implicit real (a-z)\n    print *, f(1.0)\n  end subroutine\nend module\n",
        ),
        // Bug 2: module implicit DIMENSION and DATA subscript must respect module CONTAINS shadowing.
        (
            "mod_implicit_dim_contains_abs",
            "module m\n  dimension a(abs(-3))\ncontains\n  integer function abs(x)\n    integer, intent(in) :: x\n    abs = x\n  end function\nend module\n",
        ),
        (
            "mod_data_sub_contains_abs",
            "module m\n  integer :: a(5)\n  data a(abs(-2)) / 99 /\ncontains\n  integer function abs(x)\n    integer, intent(in) :: x\n    abs = x\n  end function\nend module\n",
        ),
        // Bug 3: PROCEDURE(...) declaration blocks intrinsic constant folding (before, after, and in BLOCK).
        (
            "proc_ptr_abs_after_param",
            "program p\n  integer, parameter :: k = abs(-3)\n  abstract interface\n    integer function fi(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  procedure(fi), pointer :: abs\nend program\n",
        ),
        (
            "proc_ptr_abs_before_param",
            "program p\n  abstract interface\n    integer function fi(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  procedure(fi), pointer :: abs\n  integer, parameter :: k = abs(-3)\nend program\n",
        ),
        (
            "proc_ptr_abs_in_block",
            "program p\n  abstract interface\n    integer function fi(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  block\n    integer, parameter :: k = abs(-3)\n    procedure(fi), pointer :: abs\n  end block\nend program\n",
        ),
        // Bug 4: dummy scalar, module var, statement function, and function self-name block intrinsic folding.
        (
            "dummy_scalar_blocks_intr",
            "subroutine f(abs)\n  integer, intent(in) :: abs\n  integer, parameter :: k = abs(-3)\nend subroutine\n",
        ),
        (
            "mod_scalar_var_blocks_intr",
            "module m\n  integer :: abs = 5\nend module\nprogram p\n  use m\n  integer, parameter :: k = abs(-3)\nend program\n",
        ),
        (
            "stmt_func_blocks_intr_in_block",
            "program p\n  integer :: abs, x\n  abs(x) = x + 10\n  block\n    integer, parameter :: k = abs(-3)\n  end block\nend program\n",
        ),
        (
            "self_fn_name_blocks_intr_in_param",
            "module m\ncontains\n  integer function abs(x)\n    integer, intent(in) :: x\n    integer, parameter :: k = abs(-3)\n    abs = x + k\n  end function\nend module\n",
        ),
        (
            "iface_proc_decl_blocks_intr",
            "module m\n  abstract interface\n    integer function fi(x)\n      integer, intent(in) :: x\n    end function\n  end interface\n  interface\n    subroutine s(a)\n      import fi\n      procedure(fi), pointer :: abs\n      integer, parameter :: n = abs(-3)\n      integer :: a(n)\n    end subroutine\n  end interface\nend module\n",
        ),
        // Bug 6: derived type + generic shadowing intrinsic subroutine must not fall back to intrinsic sub.
        (
            "type_shadows_intr_sub",
            "module m\n  type :: cpu_time\n    integer :: x\n  end type\n  interface cpu_time\n    module procedure make_ct\n  end interface\ncontains\n  type(cpu_time) function make_ct(a, b)\n    integer, intent(in) :: a, b\n    make_ct = cpu_time(a + b)\n  end function\nend module\nprogram p\n  use m\n  real :: t\n  call cpu_time(t)\nend program\n",
        ),
        // Bug 7.2: INTERFACE body attribute collisions & duplicate TypeDecl / PARAMETER declarations.
        (
            "iface_dim_vs_type",
            "module m\n  interface\n    subroutine s(a)\n      type :: t\n        integer :: v\n      end type\n      dimension :: t(5)\n      integer :: a\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_dim_vs_sub_name",
            "module m\n  interface\n    subroutine s(a)\n      dimension :: s(5)\n      integer :: a\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_dup_typedecl",
            "module m\n  interface\n    subroutine s(x)\n      integer :: x\n      real :: x\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_dup_f77_param",
            "module m\n  interface\n    subroutine s(x)\n      integer :: x\n      parameter (k = 1)\n      parameter (k = 2)\n    end subroutine\n  end interface\nend module\n",
        ),
        (
            "iface_dup_f90_param",
            "module m\n  interface\n    subroutine s(x)\n      integer :: x\n      integer, parameter :: k = 1\n      real, parameter :: k = 2.0\n    end subroutine\n  end interface\nend module\n",
        ),
        // Bug 7.3: unextended mismatched-rank binary op must still be rejected.
        (
            "mismatched_rank_add_unextended",
            "program p\n  integer :: v(2), m(2, 2)\n  print *, v + m\nend program\n",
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

    // Bug 1 `.mod` roundtrip: EXTERNAL before IMPLICIT INTEGER(a-z) captures post-IMPLICIT return type.
    let mod_ord_src = r#"
module r39_ext_order_rt
  external :: r39_ifun
  implicit integer (a-z)
end module
"#;
    let parsed_ord = parse(mod_ord_src, SourceForm::Free).expect("parse r39_ext_order_rt");
    let (_, mods_ord) = analyze_units(
        &[SourceUnit {
            file_name: String::from("r39_ext_order_rt.f90"),
            external_only: false,
            file: parsed_ord,
        }],
        SemaOptions::default(),
    )
    .expect("sema r39_ext_order_rt");
    let iface_ord = mods_ord
        .iter()
        .find(|m| m.name == "r39_ext_order_rt")
        .expect("r39_ext_order_rt iface");
    let txt_ord = super::modfile::serialize_mod(iface_ord);
    assert!(
        txt_ord.contains("EXT r39_ifun r39_ifun I4\n"),
        "expected EXT r39_ifun r39_ifun I4 in .mod:\n{txt_ord}"
    );
    let rt_ord = super::modfile::deserialize_mod(&txt_ord).expect("deserialize r39_ext_order_rt");
    assert_eq!(
        rt_ord.external_names.get("r39_ifun").map(|i| (
            i.target.as_str(),
            i.implicit_ret,
            i.fixed_implicit
        )),
        Some(("r39_ifun", Some(super::types::BaseType::Integer(4)), true))
    );

    // End-to-end runtime verification across VM and JIT for all Round 39 fixes.
    let exec_src = r#"
integer function r39_ifun(x)
  integer, intent(in) :: x
  r39_ifun = x * 3
end function

real function r39_rfun(x)
  real, intent(in) :: x
  r39_rfun = x + 4.5
end function

real(8) function r39_dfun(x)
  real(8), intent(in) :: x
  r39_dfun = x * 2.5d0
end function

module r39_m_ext_order
  external :: r39_ifun
  implicit integer (a-z)
end module

module r39_m_param_shadow
  implicit none
  integer, parameter :: r39_rfun = 1
end module

module r39_m_intr_mod
  intrinsic :: abs, null
end module

module r39_m_imp_dim_intr
  use r39_m_intr_mod, only: my_abs => abs
  dimension a(my_abs(-3))
  data a(my_abs(-2)) / 99.0 /
end module

module r39_m_abi
  implicit none
contains
  function make_mod_str()
    character(len=abs(-3)) :: make_mod_str
    make_mod_str = 'abcdefg'
  end function
  integer function abs(y)
    integer, intent(in) :: y
    abs = 7
  end function
end module

module r39_m_var_abs
  implicit none
  integer :: abs = 5
end module

module r39_m_rank_op
  implicit none
  interface operator(+)
    module procedure add_vec_mat
  end interface
contains
  function add_vec_mat(v, m) result(r)
    integer, intent(in) :: v(:), m(:, :)
    integer :: r(size(m, 1), size(m, 2))
    integer :: i, j
    do j = 1, size(m, 2)
      do i = 1, size(m, 1)
        r(i, j) = v(i) + m(i, j)
      end do
    end do
  end function
end module

subroutine r39_block_ext_shadow(res)
  use r39_m_param_shadow
  real, intent(out) :: res
  block
    external :: r39_rfun
    res = r39_rfun(2.0)
  end block
end subroutine

subroutine r39_host_ext_check(res)
  implicit double precision (a-h, o-z)
  external :: r39_dfun
  real(8), intent(out) :: res
  call inner_call(res)
contains
  subroutine inner_call(out_d)
    implicit none
    real(8), intent(out) :: out_d
    out_d = r39_dfun(4.0d0)
  end subroutine
end subroutine

subroutine r39_internal_abi_check(out_len, out_ok)
  implicit none
  integer, intent(out) :: out_len, out_ok
  character(len=9) :: s
  s = make_int_str()
  out_len = len(make_int_str())
  if (s == '123456789') then
    out_ok = 1
  else
    out_ok = 0
  end if
contains
  function make_int_str()
    character(len=abs(-3)) :: make_int_str
    make_int_str = '123456789'
  end function
  integer function abs(y)
    integer, intent(in) :: y
    abs = 9
  end function
end subroutine

subroutine r39_block_intr_restore(abs, out_k)
  implicit none
  integer, intent(in) :: abs
  integer, intent(out) :: out_k
  block
    intrinsic :: abs
    integer, parameter :: k = abs(-11)
    out_k = k
  end block
  out_k = out_k + abs
end subroutine

subroutine r39_f77_dsqrt_check(x, y)
  double precision dsqrt, x, y
  y = dsqrt(x)
end subroutine

subroutine r39_user_cptr_check(out_sum)
  implicit none
  type :: c_ptr
    integer :: x
    integer :: y
  end type
  type :: c_funptr
    integer :: tag
  end type
  type(c_ptr) :: cp
  type(c_funptr) :: fp
  integer, intent(out) :: out_sum
  cp = c_ptr(40, 2)
  fp = c_funptr(7)
  out_sum = cp%x + cp%y + fp%tag
end subroutine

subroutine r39_mod_var_block_restore(out_k)
  use r39_m_var_abs
  implicit none
  integer, intent(out) :: out_k
  block
    intrinsic :: abs
    integer, parameter :: km = abs(-6)
    out_k = km
  end block
  out_k = out_k + abs
end subroutine

program r39_all
  use r39_m_ext_order, only: my_ifun => r39_ifun
  use r39_m_imp_dim_intr, only: imp_a => a
  use r39_m_abi, only: make_mod_str
  use r39_m_intr_mod, only: my_null => null
  use r39_m_rank_op
  use iso_c_binding, only: c_ptr, c_loc, c_associated
  implicit none

  real(8) :: null(5)
  real(8), pointer :: rp
  integer, parameter :: k_n1 = kind(null(1))
  integer, parameter :: k_n3 = kind(my_null(rp))
  integer :: out_len, out_ok, out_k, out_m, out_sum
  real :: r_res
  real(8) :: d_res, sq_res
  integer :: v(2), mat(2, 2), mres(2, 2)
  integer, target :: ct
  type(c_ptr) :: real_cp

  ! Bug 1: EXTERNAL before IMPLICIT INTEGER(a-z), BLOCK local EXTERNAL shadowing USE, and HostView freeze.
  if (kind(my_ifun(5)) /= 4 .or. my_ifun(5) /= 15) stop 1
  call r39_block_ext_shadow(r_res)
  if (abs(r_res - 6.5) > 1.0e-5) stop 2
  call r39_host_ext_check(d_res)
  if (abs(d_res - 10.0d0) > 1.0d-12) stop 3

  ! Bug 2: renamed intrinsic in module implicit DIMENSION & DATA subscript.
  if (size(imp_a) /= 3 .or. abs(imp_a(2) - 99.0) > 1.0e-5) stop 4

  ! Bug 4: caller/callee ABI consistency when CONTAINS shadows intrinsic in result length,
  ! BLOCK INTRINSIC restoration over dummy & module var, and F77 DOUBLE PRECISION DSQRT preserved.
  if (len(make_mod_str()) /= 7 .or. make_mod_str() /= 'abcdefg') stop 5
  call r39_internal_abi_check(out_len, out_ok)
  if (out_len /= 9 .or. out_ok /= 1) stop 6
  call r39_block_intr_restore(4, out_k)
  if (out_k /= 15) stop 7
  call r39_mod_var_block_restore(out_m)
  if (out_m /= 11) stop 8
  call r39_f77_dsqrt_check(16.0d0, sq_res)
  if (abs(sq_res - 4.0d0) > 1.0d-12) stop 9

  ! Bug 5: local array / PARAMETER / substring named null precedes intrinsic null(mold);
  ! USE-renamed my_null(rp) still resolves intrinsic null(mold).
  if (k_n1 /= 8 .or. k_n3 /= 8) stop 10
  block
    real(8), parameter :: null(2) = [1.0d0, 2.0d0]
    integer, parameter :: k_n2 = kind(null(1))
    if (k_n2 /= 8) stop 11
  end block
  block
    character(len=6) :: null
    null = 'abcdef'
    if (len(null(2:4)) /= 3 .or. null(2:4) /= 'bcd') stop 12
  end block

  ! Bug 7.1: user-defined TYPE :: c_ptr / c_funptr works alongside ISO_C_BINDING c_ptr.
  call r39_user_cptr_check(out_sum)
  if (out_sum /= 49) stop 13
  ct = 123
  real_cp = c_loc(ct)
  if (.not. c_associated(real_cp)) stop 14

  ! Bug 7.3: defined operator(+) extending + to mismatched ranks (1D + 2D) while keeping conforming +.
  v = [10, 20]
  mat = reshape([1, 2, 3, 4], [2, 2])
  mres = v + mat
  if (any(mres /= reshape([11, 22, 13, 24], [2, 2]))) stop 15
  if (any(v + v /= [20, 40])) stop 16

  stop 390
end program r39_all
"#;
    assert_eq!(run_all(exec_src), 390);
}

#[test]
fn adversarial_round40_sema_and_modfile() {
    let bad_cases: &[(&str, &str)] = &[
        // Bug 1b & 1c: compute_subprogram_sig_with_host shadowing of sig_intr_names and derived_map.
        (
            "sig_local_var_shadows_use_renamed_intr",
            "module m1\n  intrinsic :: kind\nend module\nmodule m2\ncontains\n  subroutine s(a)\n    use m1, only: k => kind\n    integer :: k\n    integer(kind=k(1_8)) :: a\n    a = 1\n  end subroutine\nend module\n",
        ),
        (
            "iface_body_var_shadows_imported_type",
            "program p\n  type :: t\n    integer :: x\n  end type\n  interface\n    subroutine ext(a)\n      import :: t\n      integer :: t\n      type(t) :: a\n    end subroutine\n  end interface\nend program\n",
        ),
        // Bug 2: RESULT name and named main PROGRAM name block intrinsic folding.
        (
            "result_name_blocks_kind_in_own_decl",
            "module m\ncontains\n  function f(x) result(kind)\n    integer, intent(in) :: x\n    integer(kind=kind(1_8)) :: kind\n    kind = x\n  end function\nend module\n",
        ),
        (
            "result_name_blocks_abs_in_param",
            "function f(x) result(abs)\n  integer, intent(in) :: x\n  integer, parameter :: k = abs(-3)\n  integer :: abs\n  abs = x + k\nend function\n",
        ),
        (
            "program_name_blocks_abs_in_param",
            "program abs\n  integer, parameter :: k = abs(-3)\n  print *, k\nend program\n",
        ),
        // Bug 5: non-constant KIND= expressions must be rejected on all intrinsic types.
        (
            "nonconst_kind_var",
            "program p\n  implicit none\n  integer :: n = 8\n  integer(kind=n) :: x\nend program\n",
        ),
        (
            "nonconst_kind_undeclared",
            "program p\n  implicit none\n  real(kind=undeclared_param) :: y\nend program\n",
        ),
        (
            "nonconst_kind_real_lit",
            "program p\n  implicit none\n  integer(kind=3.5) :: z\nend program\n",
        ),
        (
            "nonconst_kind_char",
            "program p\n  implicit none\n  integer :: n = 1\n  character(len=4, kind=n) :: c\nend program\n",
        ),
        // Bug 7a: bare PROCEDURE(), POINTER blocks intrinsic folding in BLOCK and DATA.
        (
            "proc_ptr_abs_in_block",
            "program p\n  procedure(), pointer :: abs\n  block\n    integer, parameter :: k = abs(-3)\n    print *, k\n  end block\nend program\n",
        ),
        (
            "proc_ptr_abs_in_data",
            "program p\n  integer :: a(5)\n  procedure(), pointer :: abs\n  data a(abs(-2)) / 99 /\nend program\n",
        ),
        // Bug 7b: BLOCK-local and initialized/saved scalar locals block intrinsic folding / call fallthrough.
        (
            "block_init_var_abs_const",
            "program p\n  implicit none\n  block\n    integer :: abs = 5\n    integer, parameter :: k = abs(-3)\n    print *, abs, k\n  end block\nend program\n",
        ),
        (
            "block_save_var_under_outer_save",
            "program p\n  implicit none\n  save\n  block\n    integer, save :: abs\n    print *, abs(-3)\n  end block\nend program\n",
        ),
        (
            "proc_init_var_abs_const",
            "program p\n  implicit none\n  integer :: abs = 5\n  integer, parameter :: k = abs(-3)\n  print *, abs, k\nend program\n",
        ),
        // Bug 7c: construct-local loop indices (DO CONCURRENT, FORALL, implied-DO) cannot fall through to intrinsics.
        (
            "do_concurrent_idx_abs",
            "program p\n  implicit none\n  integer :: a(3)\n  do concurrent (integer :: abs = 1:3)\n    a(abs) = abs(-5)\n  end do\nend program\n",
        ),
        (
            "forall_idx_abs",
            "program p\n  implicit none\n  integer :: a(3), abs\n  forall (abs = 1:3) a(abs) = abs(-5)\nend program\n",
        ),
        (
            "implied_do_idx_abs",
            "program p\n  implicit none\n  integer :: a(3), abs\n  a = [(abs(-5), abs = 1, 3)]\nend program\n",
        ),
        // Bug 8b: shadowed EXTERNAL :: null cannot be used as NULL() pointer initializer.
        (
            "ext_null_ptr_init_mod",
            "module m\n  external :: null\n  integer, pointer :: p => null()\nend module\n",
        ),
        (
            "ext_null_ptr_init_comp",
            "module m\n  external :: null\n  type :: t\n    integer, pointer :: p => null()\n  end type\nend module\n",
        ),
        (
            "ext_null_ptr_init_block",
            "program p\n  external :: null\n  block\n    integer, pointer :: q => null()\n  end block\nend program\n",
        ),
        // Bug 9a & 9b: shadow_mod_attr! and module COMMON split-borrow shadowing.
        (
            "mod_save_shadows_use_intr",
            "module m1\n  intrinsic :: kind\nend module\nmodule m2\n  use m1, only: k => kind\n  save :: k\n  integer, parameter :: n = k(1_8)\nend module\n",
        ),
        (
            "mod_save_shadows_use_type",
            "module m1\n  type :: t\n    integer :: x\n  end type\nend module\nmodule m2\n  use m1\n  save :: t\n  type(t) :: y\nend module\n",
        ),
        (
            "mod_save_blocks_intr",
            "module m\n  save :: abs\n  integer, parameter :: k = abs(-3)\nend module\n",
        ),
        (
            "mod_common_uses_mod_var_abs",
            "module m1\n  integer :: abs = 5\nend module\nmodule m2\n  use m1\n  integer :: a\n  common /c/ a(abs(-3))\nend module\n",
        ),
        // S1: kind(my_null()) rejected identically to kind(null()).
        (
            "kind_of_renamed_null",
            "module m\n  intrinsic :: null\nend module\nprogram p\n  use m, only: my_null => null\n  integer, parameter :: k = kind(my_null())\nend program\n",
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
module r40_m_kind_type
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

module r40_m_spec
  implicit none
contains
  integer function foo(x)
    integer, intent(in) :: x
    foo = x * 2
  end function
end module

module r40_m_gen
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

module r40_m_rec_gen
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

module r40_m_null_src
  intrinsic :: null
end module

module r40_m_null_init
  use r40_m_null_src, only: my_null => null
  implicit none
  integer, pointer :: mod_p => my_null()
  type :: pbox_t
    integer, pointer :: q => my_null()
  end type
end module

subroutine r40_sf_host_check(res)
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

program r40_all
  use r40_m_kind_type, only: set_i8
  use r40_m_spec
  use r40_m_gen
  use r40_m_rec_gen
  use r40_m_null_src, only: my_null => null
  use r40_m_null_init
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

  ! Bug 1a: INTRINSIC :: kind shadows module TYPE :: kind in both signature and body.
  call set_i8(v8)
  if (v8 /= 123456789012_8) stop 1

  ! Bug 3: constant derived member, constant array member index, constant substrings.
  if (kind(x8) /= 8 .or. m_ik /= 8 .or. m_e2 /= 20) stop 2
  if (any(m_iks /= [4, 8])) stop 3
  if (t1 /= 'el' .or. t2 /= 'el' .or. t3 /= 'el' .or. len(t_empty) /= 0) stop 4
  x8 = 987654321098_8
  if (x8 /= 987654321098_8) stop 5

  ! Bug 4: statement functions lexically bound (no dynamic capture in implied-DO, FORALL, DO CONCURRENT, BLOCK).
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
  call r40_sf_host_check(host_sf_res)
  if (host_sf_res /= 12) stop 12

  ! Bug 6: specific + generic function coexistence & recursive generic function.
  if (foo(5) /= 10 .or. abs(foo(2.5) - 7.5) > 1.0e-5) stop 13
  if (rec_f(5) /= 120 .or. abs(rec_f(2.5) - 5.0) > 1.0e-5) stop 14

  ! Bug 8a: USE-renamed my_null() in module, derived component, and BLOCK pointer initializers.
  if (associated(mod_p) .or. associated(pb%q)) stop 15
  block
    integer, pointer :: bp => my_null()
    if (associated(bp)) stop 16
  end block

  stop 400
end program r40_all
"#;
    assert_eq!(run_all(exec_src), 400);
}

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
    let mod_text = super::modfile::serialize_mod(iface_spec);
    assert!(
        mod_text.contains("PDIM a ") && mod_text.contains("PCLEN s "),
        "PDIM/PCLEN must be serialized for ArrayCtor/ComplexLit/BozLit:\n{mod_text}"
    );
    assert!(
        mod_text.contains("PDIM b ") && mod_text.contains("PDIM c "),
        "PDIM b/c must be serialized for BozLit/ComplexLit:\n{mod_text}"
    );
    let rt_spec = super::modfile::deserialize_mod(&mod_text).expect("deserialize r42_m_spec");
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
    let mod_mem_txt = super::modfile::serialize_mod(iface_mem);
    assert!(
        mod_mem_txt.contains("allocated(b%a)")
            && mod_mem_txt.contains("associated(b%p)")
            && mod_mem_txt.contains("len(b%s(2:4))"),
        "Member expressions must not be wrapped in spurious parens in .mod:\n{mod_mem_txt}"
    );
    let rt_mem = super::modfile::deserialize_mod(&mod_mem_txt).expect("deserialize r43_m_mem");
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
    let mod_fmt_txt = super::modfile::serialize_mod(iface_fmt);
    assert!(
        mod_fmt_txt.contains("PCLEN r format(1)") && mod_fmt_txt.contains("PDIM a format(1)"),
        "expected format(1) in PCLEN/PDIM:\n{mod_fmt_txt}"
    );
    let rt_fmt = super::modfile::deserialize_mod(&mod_fmt_txt).expect("deserialize r44_m_fmt");
    let bad_label_pclen = mod_fmt_txt.replace("PCLEN r format(1)", "PCLEN r 10 format(1)");
    assert!(
        super::modfile::deserialize_mod(&bad_label_pclen).is_none(),
        "malformed leading-label PCLEN must be rejected"
    );
    let bad_label_pdim = mod_fmt_txt.replace("PDIM a format(1)", "PDIM a 10 format(1)");
    assert!(
        super::modfile::deserialize_mod(&bad_label_pdim).is_none(),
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
    let mod_spec_txt = super::modfile::serialize_mod(iface_spec);
    assert!(
        super::modfile::deserialize_mod(&mod_spec_txt).is_some(),
        "valid r45_m_spec .mod should deserialize"
    );
    let bad_pdim = mod_spec_txt.replace("PDIM a 1:n", "PDIM a 1:n) ! garbage");
    assert_ne!(bad_pdim, mod_spec_txt);
    assert!(
        super::modfile::deserialize_mod(&bad_pdim).is_none(),
        "corrupt PDIM with inline comment should be rejected"
    );
    let bad_pclen = mod_spec_txt.replace("PCLEN r n", "PCLEN r n) ! garbage");
    assert_ne!(bad_pclen, mod_spec_txt);
    assert!(
        super::modfile::deserialize_mod(&bad_pclen).is_none(),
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
        super::modfile::deserialize_mod(ok_derived_mod).is_some(),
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
        super::modfile::deserialize_mod(ok_cptr_null_mod).is_some(),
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
        super::modfile::deserialize_mod(bad_null_derived_mod).is_none(),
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
