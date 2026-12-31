//! Numeric, bit, inquiry, and transformational intrinsics, IEEE, and complex arithmetic.

use super::*;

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
fn assumed_rank_storage_size_ieee_value_and_namelist_read() {
    // Assumed-rank A(..), RANK/SIZE/SHAPE/LBOUND/UBOUND, STORAGE_SIZE, NEW_LINE,
    // constant TRANSFER, ASSOCIATE, IEEE_VALUE, FLUSH, IS_IOSTAT_END/EOR,
    // COMPILER_VERSION/OPTIONS, STOP QUIET, and NAMELIST READ/WRITE.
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
}

#[test]
#[cfg(feature = "std")]
fn constant_folding_char_mod_reshape_and_derived_constructors() {
    // Constant folding of CHAR(128..255), MOD of the most negative INTEGER(8), REAL of COMPLEX(8),
    // RESHAPE with PAD and ORDER, keyword structure constructors, dummies shadowing PARAMETERs,
    // repeated COMMON statements, EQUIVALENCE with SAVE, and BLOCK initializers.
    let src = r#"
        module const_mod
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
        end module const_mod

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
          use const_mod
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
}

#[test]
#[cfg(feature = "std")]
fn bit_counts_shifts_pointers_where_and_reductions() {
    let src = r#"
        module runtime_mod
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
        end module runtime_mod

        program runtime_mix
          use runtime_mod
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

          ! 4. Deferred CHARACTER & ALLOCATABLE self-aliasing + MOVE_ALLOC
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
        end program runtime_mix
    "#;
    assert_eq!(run_all(src), 77);
}

#[test]
#[cfg(feature = "std")]
fn reductions_shifts_transfer_and_formatted_array_write() {
    let src = r#"
module char_fn_mod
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
end module char_fn_mod

program array_intr
  use char_fn_mod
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
end program array_intr
"#;
    assert_eq!(run_all(src), 88);
}

#[test]
#[cfg(feature = "std")]
fn complex_literal_keeps_explicit_kind_under_default_real_8() {
    let src_r8 = r#"
program cmplx_kind4
  implicit none
  complex(4), parameter :: zc = (1.5_4, 2)
  complex(4) :: zv
  zv = (1.5_4, 2)
  if (kind(zc) /= 4 .or. kind(zv) /= 4) stop 1
  if (nint(real(zc) * 2.0) /= 3 .or. nint(aimag(zv)) /= 2) stop 2
  stop 84
end program cmplx_kind4
"#;
    let opts = CompileOptions {
        default_real_kind: 8,
        ..CompileOptions::default()
    };
    assert_eq!(run_all_opts(src_r8, &opts), 84);
}

#[test]
#[cfg(feature = "std")]
fn ieee_special_values_in_min_max_spacing_and_scale_with_block_generics() {
    let src = r#"
subroutine g(x, out)
  implicit none
  integer, intent(in) :: x
  integer, intent(out) :: out
  out = x + 100
end subroutine g

integer function blk_op(a, b)
  implicit none
  integer, intent(in) :: a, b
  blk_op = a * 10 + b
end function blk_op

module real_gen_mod
  implicit none
  interface g
    module procedure g_real
  end interface
contains
  subroutine g_real(x, out)
    real, intent(in) :: x
    integer, intent(out) :: out
    out = int(x) + 200
  end subroutine
end module real_gen_mod

module ext_gen_mod
  use real_gen_mod
  implicit none
  interface g
    subroutine g(x, out)
      integer, intent(in) :: x
      integer, intent(out) :: out
    end subroutine
  end interface
end module ext_gen_mod

module box_mod
  implicit none
  type :: box
    integer :: v = 0
  end type
contains
  subroutine set_box_blk(lhs, rhs)
    type(box), intent(out) :: lhs
    integer, intent(in) :: rhs
    lhs%v = rhs * 7
  end subroutine
end module box_mod

program main
  use ext_gen_mod
  use box_mod
  use iso_fortran_env, only: int8, int16, int32, int64
  use ieee_arithmetic
  implicit none
  integer :: sf, x, out1, out2, out3, opv
  type(box) :: bx
  integer(int8) :: c1, r1, m1
  integer(int16) :: c2, r2, m2
  integer(int32) :: c4, r4, m4
  integer(int64) :: c8, r8, m8
  real(4) :: z4, nan4, pinf4, ninf4, a4(2), a4_2d(2, 2), d4(2)
  real(8) :: z8, nan8, pinf8, ninf8, a8(2), a8_2d(2, 2), d8(2)
  integer :: loc1(1), loc2(2), e_inf
  logical :: mf(2)

  sf(x) = x * 2 + 3

  ! Explicitly typed statement function under IMPLICIT NONE.
  if (sf(10) /= 23) stop 1

  ! A generic interface g whose specific is the external g extends the USE-associated generic g.
  call g(5, out1)
  call g(5.0, out2)
  if (out1 /= 105 .or. out2 /= 205) stop 2
  block
    interface g
      subroutine g(x, out)
        integer, intent(in) :: x
        integer, intent(out) :: out
      end subroutine
    end interface
    call g(7, out1)
    call g(7.0, out2)
    if (out1 /= 107 .or. out2 /= 207) stop 3
  end block
  call g(9.0, out3)
  if (out3 /= 209) stop 4

  ! INTERFACE OPERATOR(.myop.) and INTERFACE ASSIGNMENT(=) in a BLOCK.
  block
    interface operator(.myop.)
      integer function blk_op(a, b)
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

  ! MAX, MIN, MAXVAL, MINVAL, MAXLOC, MINLOC with NaN operands, REAL(4) and REAL(8).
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

  ! SYSTEM_CLOCK with arguments of kinds int8, int16, int32, and int64.
  call system_clock(c1, r1, m1)
  if (c1 /= -127_int8 .or. r1 /= 0_int8 .or. m1 /= 0_int8) stop 30
  call system_clock(c2, r2, m2)
  if (c2 /= -32767_int16 .or. r2 /= 0_int16 .or. m2 /= 0_int16) stop 31
  call system_clock(c4, r4, m4)
  if (c4 < 0 .or. c4 > m4 .or. r4 <= 0 .or. m4 <= 0) stop 32
  call system_clock(c8, r8, m8)
  if (c8 < 0 .or. c8 > m8 .or. r8 <= 0 .or. m8 < int(m4, int64)) stop 33

  ! SPACING, RRSPACING, and EXPONENT of NaN, infinity, and zero.
  if (.not. ieee_is_nan(spacing(nan4)) .or. .not. ieee_is_nan(spacing(pinf4))) stop 40
  if (.not. ieee_is_nan(spacing(ninf8)) .or. .not. ieee_is_nan(rrspacing(pinf4))) stop 41
  if (.not. ieee_is_nan(rrspacing(ninf8)) .or. .not. ieee_is_nan(rrspacing(nan8))) stop 42
  if (spacing(0.0) /= tiny(0.0) .or. spacing(0.0d0) /= tiny(0.0d0)) stop 43
  if (rrspacing(0.0) /= 0.0 .or. rrspacing(0.0d0) /= 0.0d0) stop 44
  e_inf = exponent(pinf8)
  if (e_inf /= huge(0)) stop 45

  ! SCALE and SET_EXPONENT with INTEGER(8) exponents beyond the INTEGER(4) range.
  if (ieee_is_finite(scale(1.0d0, 2_int64**32)) .or. scale(1.0d0, 2_int64**32) <= 0.0d0) stop 50
  if (ieee_is_finite(scale(1.0d0, 2_int64**31)) .or. scale(1.0d0, 2_int64**31) <= 0.0d0) stop 51
  if (scale(1.0d0, -(2_int64**32)) /= 0.0d0) stop 52
  if (ieee_is_finite(scale(1.0, 2_int64**32)) .or. scale(1.0, 2_int64**32) <= 0.0) stop 53
  if (ieee_is_finite(set_exponent(1.5d0, 2_int64**32)) .or. set_exponent(1.5d0, 2_int64**32) <= 0.0d0) stop 54
  if (set_exponent(1.5d0, -(2_int64**32)) /= 0.0d0) stop 55

  stop 330
end program main
"#;
    assert_eq!(run_all(src), 330);
}

#[test]
#[cfg(feature = "std")]
fn min1_max1_dim_exponent_system_clock_getenv_and_complex_sqrt_edge_values() {
    let src = r#"
module stmt_dep_mod
  implicit none
  integer :: uvar = 100
  integer, parameter :: upar = 200
end module

module gen_box_mod1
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

module gen_box_mod2
  use gen_box_mod1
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

module f77_param_mod
  implicit character(len=4) (c)
  dimension ia(3)
  parameter (c = 'hi')
  parameter (ia = [3, 4, 5])
end module

program main
  use iso_fortran_env, only: int8, int16, int32, int64
  use ieee_arithmetic, only: ieee_is_nan, ieee_is_finite
  use stmt_dep_mod
  use gen_box_mod2
  use f77_param_mod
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

  ! Statement functions under IMPLICIT NONE with dummies named like USE-associated entities.
  sf1(uvar) = uvar + 7
  sf2(upar) = upar * 3
  if (sf1(5) /= 12 .or. sf2(4) /= 12) stop 1
  hvar = 10
  call check_host_stmt_fn(hvar)
  if (hvar /= 25) stop 2

  ! A USE-associated generic keeps its specifics beside PROCEDURE :: g and TYPE :: box of the same names.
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

  ! PARAMETER statement before the type declaration; implicitly CHARACTER and DIMENSION constants.
  if (def_p /= 42) stop 8
  if (len(c) /= 4 .or. c /= 'hi  ') stop 9
  if (sum(ia) /= 12) stop 10

  ! MAX1 and MIN1 compare in REAL before converting to INTEGER.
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

  ! SYSTEM_CLOCK with arguments of mixed kinds.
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

  ! EXPONENT, FRACTION, and SET_EXPONENT of infinity, NaN, and zero.
  if (exponent(pinf4) /= huge(0) .or. exponent(ninf8) /= huge(0)) stop 40
  if (exponent(nan4) /= huge(0) .or. exponent(nan8) /= huge(0)) stop 41
  if (exponent(0.0) /= 0 .or. exponent(0.0d0) /= 0) stop 42
  if (.not. ieee_is_nan(fraction(pinf4)) .or. .not. ieee_is_nan(fraction(ninf8))) stop 43
  if (.not. ieee_is_nan(fraction(nan4)) .or. .not. ieee_is_nan(fraction(nan8))) stop 44
  if (.not. ieee_is_nan(set_exponent(pinf4, 1)) .or. .not. ieee_is_nan(set_exponent(ninf8, 2))) stop 45
  if (.not. ieee_is_nan(set_exponent(nan4, 0)) .or. .not. ieee_is_nan(set_exponent(nan8, -3))) stop 46
  if (set_exponent(0.0d0, 5) /= 0.0d0 .or. abs(set_exponent(1.5d0, 3) - 6.0d0) > 1.0d-12) stop 47

  ! DIM without INTEGER(8) wraparound or REAL overflow.
  if (dim(-5_int64, huge(0_int64)) /= 0_int64) stop 50
  if (dim(-huge(0_int64), huge(0_int64)) /= 0_int64) stop 51
  if (dim(10_int64, 3_int64) /= 7_int64 .or. dim(3_int64, 10_int64) /= 0_int64) stop 52
  if (dim(-1.0d308, 1.0d308) /= 0.0d0) stop 53
  if (abs(dim(5.5d0, 2.0d0) - 3.5d0) > 1.0d-12) stop 54

  ! GET_ENVIRONMENT_VARIABLE with TRIM_NAME and with a 600-character name.
  trim_calls = 0
  call get_environment_variable('PATH   ', val_env, length=n_env, status=st_env, trim_name=get_trim(.false.))
  if (trim_calls /= 1 .or. st_env /= 1 .or. n_env /= 0 .or. val_env /= '') stop 60
  call get_environment_variable('PATH   ', val_env, length=n_env, status=st_env, trim_name=get_trim(.true.))
  if (trim_calls /= 2 .or. st_env > 0 .or. n_env <= 0) stop 61
  long_env = repeat('Z', 600)
  call get_environment_variable(long_env, val_env, length=n_env, status=st_env, trim_name=.false.)
  if (st_env /= 1 .or. n_env /= 0) stop 62

  ! COMPLEX(8) SQRT of large finite values and on the branch cut with a negative zero.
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
end program main
"#;
    assert_eq!(run_all(src), 340);
}

#[test]
#[cfg(feature = "std")]
fn complex_sqrt_division_powers_at_limits_and_absent_optional_intrinsic_arguments() {
    let src = r#"
module const_gen_mod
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

module ext_hide_mod
  use const_gen_mod
  implicit none
  external :: ext_s
contains
  subroutine call_ext_s(out)
    integer, intent(out) :: out
    call ext_s(out)
  end subroutine
end module

subroutine foo(x, out)
  integer, intent(in) :: x
  integer, intent(out) :: out
  out = x * 3
end subroutine

real function f_r(x)
  real, intent(in) :: x
  f_r = x + 1.5
end function

subroutine rec_ext(n, out)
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
    self_fp => rec_ext
    call self_fp(n - 1, out)
    out = out + n
  end if
end subroutine

program main
  use iso_c_binding, only: c_ptr, c_loc, c_associated
  use iso_fortran_env, only: int16, int32, int64
  use ieee_arithmetic, only: ieee_is_nan, ieee_is_finite
  use const_gen_mod, only: f
  use ext_hide_mod, only: call_ext_s
  implicit none
  external :: foo, rec_ext
  real, external :: f
  interface foo
    subroutine foo_real(x, out)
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
    subroutine isub(x, out)
      integer, intent(in) :: x
      integer, intent(out) :: out
    end subroutine
  end interface
  procedure(isub), pointer :: fp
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

  ! EXTERNAL foo with a generic interface foo as a pointer target; a subroutine pointing to itself.
  fp => foo
  call fp(7, outv)
  if (outv /= 21) stop 1
  call rec_ext(4, rec_out)
  if (rec_out /= 10) stop 2

  ! EXTERNAL f with a local generic f keeps the USE-associated generic f;
  ! a module EXTERNAL hides a USE-associated constant.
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

  ! COMPLEX(8) SQRT with an infinite imaginary part and of subnormal values.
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

  ! Absent OPTIONAL dummies as optional arguments of intrinsic subroutines and functions.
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

  ! COMPLEX(8) division near overflow and underflow and by an infinite divisor.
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

  ! REAL(8) MODULO of large values; INTEGER(8) MOD and MODULO of -huge - 1 by -1.
  if (modulo(1.0d308, 0.5d0) /= 0.0d0) stop 50
  if (modulo(1.0d20, 3.0d0) /= 1.0d0) stop 51
  if (modulo(1.0d0, pinf) /= 1.0d0) stop 52
  if (modulo(-1.0d0, 3.0d0) /= 2.0d0 .or. modulo(1.0d0, -3.0d0) /= -2.0d0) stop 53
  mn = -huge(0_int64) - 1_int64
  m1 = -1_int64
  if (mod(mn, m1) /= 0_int64 .or. modulo(mn, m1) /= 0_int64) stop 54

  ! REAL(8) and COMPLEX(8) to negative integer powers with subnormal results.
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
end program main
"#;
    assert_eq!(run_all(src), 350);
}

#[test]
#[cfg(feature = "std")]
fn null_pointer_data_and_specific_max_intrinsics() {
    assert_eq!(
        run_all(
            r#"
module m_null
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

program null_data
  use iso_c_binding
  use m_null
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
end program null_data
"#
        ),
        450
    );
}

#[test]
#[cfg(feature = "std")]
fn self_referential_inquiries_eoshift_and_conversions() {
    assert_eq!(
        run_all(
            r#"
module m_self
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

program self_inquiries
  use iso_c_binding, only: c_associated
  use m_self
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

  ! A statement function keeps the length of [character(len=5) :: x].
  if (sf_len('ab') /= 5) stop 1
  if (sf_len2('x', 'yzz') /= 3) stop 2

  ! Self-referential inquiries in a module, a program (implicit and explicit), and BLOCK.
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

  ! Host statement function abs hides the intrinsic in a contained function's result length.
  call check_stmt_fn_contains_abi(hit)
  if (hit /= 4) stop 7

  ! Non-pointer TYPE(C_PTR) component of a PARAMETER structure.
  if (c_associated(m_cp)) stop 8

  ! Literal kind parameters, including character kind 1.
  r8v = 1.5_rk
  str_k = ck_'xyz'
  if (abs(r8v - 1.5d0) > 1.0d-12 .or. str_k /= 1_'xyz') stop 9

  ! SELECT CASE with an empty range, open ranges, and blank-padded characters.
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

  ! ALLOCATE with SOURCE and MOLD for deferred and matching fixed-length CHARACTER.
  allocate(def_s, source='hello')
  allocate(fix_s, mold='xyz')
  if (len(def_s) /= 5 .or. def_s /= 'hello' .or. len(fix_s) /= 3) stop 12

  ! EOSHIFT, ICHAR/IACHAR, specific conversion intrinsics, CHAR(kind=1).
  cells = [cell_t(10), cell_t(20)]
  shifted = eoshift(cells, 1, boundary=cell_t(99))
  if (shifted(1)%v /= 20 .or. shifted(2)%v /= 99) stop 13
  ca = ['ab', 'cd']
  ca = eoshift(ca, 1, boundary='ef')
  if (ca(1) /= 'cd' .or. ca(2) /= 'ef') stop 14
  if (ichar('A') /= 65 .or. iachar('A') /= 65 .or. char(65, kind=1) /= 'A') stop 15
  if (ifix(3.9) /= 3 .or. abs(float(4) - 4.0) > 1.0e-6 .or. abs(dfloat(5) - 5.0d0) > 1.0d-12) stop 16

  ! FORALL and DO CONCURRENT reading their construct index.
  arr = 0
  forall (integer :: j = 1:4)
    arr(j) = j * 2
  end forall
  do concurrent (integer :: k = 1:4:1)
    arr(k) = arr(k) + k
  end do
  if (any(arr /= [3, 6, 9, 12])) stop 17

  stop 490
end program self_inquiries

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
"#
        ),
        490
    );
}

#[test]
#[cfg(feature = "std")]
fn intrinsic_result_kinds_follow_default_integer_kind_8() {
    let opts = CompileOptions {
        default_int_kind: 8,
        ..CompileOptions::default()
    };
    assert_eq!(
        run_all_opts(
            r#"
program int8_defaults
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
end program int8_defaults
"#,
            &opts
        ),
        501
    );
}

#[test]
#[cfg(feature = "std")]
fn kind_one_intrinsic_results_and_constant_folding() {
    let dir = ScratchDir::new("kind_one_intrinsic_results_and_constant_folding");
    let src = r#"
module m_fn
  implicit none
contains
  integer(8) function abs(x)
    real(4), intent(in) :: x
    abs = int(x, 8) + 10_8
  end function abs
end module m_fn

module m_bigdef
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
end module m_bigdef

module m_op1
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
end module m_op1

module m_op2
  use m_op1, only: box_t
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
end module m_op2

subroutine spec_shadow(sin, ok)
  integer(2), intent(in) :: sin(3)
  integer(kind=kind(sin(1))) :: y
  integer, intent(out) :: ok
  y = sin(1)
  ok = kind(y)
end subroutine spec_shadow

subroutine local_shadow(ok)
  implicit none
  integer, intent(out) :: ok
  integer(2) :: abs(3) = [1_2, 2_2, 3_2]
  if (kind(abs(1)) /= 2) stop 31
  if (bit_size(abs(1)) /= 16) stop 32
  if (huge(abs(1)) /= huge(1_2)) stop 33
  ok = 1
end subroutine local_shadow

subroutine mod_shadow(ok)
  use m_fn
  implicit none
  integer, intent(out) :: ok
  if (kind(abs(1.0_4)) /= 8) stop 34
  ok = 1
end subroutine mod_shadow

program narrow_kinds
  use m_bigdef
  use m_op1
  use m_op2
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
  integer(1) :: v1, vi1
  real(4) :: x4, y4, f4
  integer :: i4v
  real(8) :: r_at2
  character(len=16) :: l1, l2
  type(box_t) :: bx1, bx2

  ! 1. Intrinsic results of KIND=1 wrap to negative values at run time and in constant expressions.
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

  ! 2. BACKSPACE on a unit opened with ACTION='WRITE'.
  open(newunit=u, file='{write_backspace}', status='replace', action='write')
  write(u, '(A)') 'first'
  write(u, '(A)') 'second'
  backspace(u)
  write(u, '(A)') 'SECOND'
  close(u)
  open(newunit=u, file='{write_backspace}', status='old', action='read')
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
  call local_shadow(ok)
  if (ok /= 1) stop 20
  call mod_shadow(ok)
  if (ok /= 1) stop 21
  call spec_shadow([1_2, 2_2, 3_2], ok)
  if (ok /= 2) stop 22

  ! 5. Constant-extent array section triplet preserves rank in RESHAPE(..., sh4(1:2)).
  if (size(shape(reshape(a4, sh4(1:2)))) /= 2) stop 23
  b22 = reshape(a4, sh4(1:2))
  if (b22(1, 2) /= 3 .or. b22(2, 2) /= 4) stop 24

  ! 6. Default initialization of a derived type of several megabytes sets every component.
  if (g_big%a1(1) /= 7 .or. g_big%a17(65000) /= 7 .or. g_big%tag(1:4) /= 'ok  ' .or. g_big%magic /= 42) stop 25

  ! 7. Constant expressions agree with run time: SIGN and ICHAR of kind 1, REAL(4) ATAN2, comparison, addition, complex literal, unavailable KIND.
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

  ! 8. Zero-sized multi-dim array with huge earlier dims computes SIZE == 0 without overflow.
  if (zn /= 0) stop 37

  ! 9. PRIVATE :: OPERATOR(+) and ASSIGNMENT(=) stay private outside m_op1.
  bx1 = box_t(3) + box_t(4)
  bx2 = 5
  if (bx1%x /= 7 .or. bx2%x /= 15) stop 38
  if (use_priv_in_m1(box_t(1), box_t(2)) /= -1887) stop 39

  stop 191
end program narrow_kinds
"#
        .replace("{write_backspace}", &dir.path("write_backspace.txt"));
    assert_eq!(run_all(&src), 191);
}

#[test]
#[cfg(feature = "std")]
fn specific_names_and_default_logical_follow_default_kinds_8() {
    let opts = CompileOptions {
        default_int_kind: 8,
        default_real_kind: 8,
        ..CompileOptions::default()
    };
    let src = r#"
program p
  implicit none
  integer :: i, j
  real :: x
  logical :: l
  integer, parameter :: pa = iabs(-(2**35)), pm = max0(2**40, 1), pi = ifix(1.0e12)
  real, parameter :: pf = float(2**40 + 3)
  integer, parameter :: kl = kind(.true.), kc = kind(1 == 1), kb = kind(btest(1, 0))
  integer, parameter :: ka = kind(amax1(1.0, 2.0)), kz = kind(cabs((3.0, 4.0)))
  i = 2**40 + 3
  j = -(2**35)
  x = 2.0
  l = .true.
  if (iabs(j) /= 2**35 .or. pa /= 2**35) stop 1
  if (max0(i, 1) /= i .or. min0(j, 1) /= j .or. pm /= 2**40) stop 2
  if (isign(i, -1) /= -i .or. idim(i, 1) /= i - 1) stop 3
  if (ifix(1.0e12) /= 10**12 .or. pi /= 10**12) stop 4
  if (float(i) /= 1099511627779d0 .or. pf /= 1099511627779d0) stop 5
  if (kind(alog(x)) /= 8 .or. kind(amax1(x, 0.0)) /= 8 .or. kind(cabs((3.0, 4.0))) /= 8) stop 6
  if (ka /= 8 .or. kz /= 8) stop 7
  if (kl /= 8 .or. kc /= 8 .or. kb /= 8) stop 8
  if (kind(l) /= 8 .or. storage_size(l) /= 64 .or. kind(i == j) /= 8) stop 9
  stop 77
end program
"#;
    assert_eq!(run_all_opts(src, &opts), 77);
}

#[test]
#[cfg(feature = "std")]
fn selected_kinds_come_from_the_supported_kinds() {
    let src = r#"
program p
  use iso_fortran_env, only: real128, real64
  implicit none
  integer, parameter :: i18 = selected_int_kind(18), i19 = selected_int_kind(19)
  integer, parameter :: r15 = selected_real_kind(15), r16 = selected_real_kind(16)
  integer, parameter :: r400 = selected_real_kind(6, 400), rx = selected_real_kind(6, 0, 10)
  if (i18 /= 8 .or. i19 /= -1) stop 1
  if (r15 /= 8 .or. r16 /= -1 .or. r400 /= -2 .or. rx /= -5) stop 2
  if (real128 /= -1 .or. real64 /= 8) stop 3
  stop 78
end program
"#;
    assert_eq!(run_all(src), 78);
}

#[test]
#[cfg(feature = "std")]
fn boz_arguments_convert_by_their_context() {
    let src = r#"
program p
  implicit none
  integer(1) :: b, a1(3)
  integer(2) :: h
  integer(8) :: w
  real :: x
  complex :: c
  complex(8) :: z
  integer, parameter :: kb = kind(iand(1_1, z'0F')), pi = int(z'FF', 1)
  real, parameter :: px = real(z'3F800000')
  real(8), parameter :: pd = dble(z'4000000000000000')
  data a1 /2*z'FF', o'17'/
  b = -16
  h = 3
  w = 1
  x = real(z'40400000')
  c = cmplx(z'3F800000', z'40000000')
  z = dcmplx(z'3FF0000000000000')
  if (kb /= 1 .or. pi /= -1 .or. px /= 1.0 .or. pd /= 2d0) stop 1
  if (any(a1 /= [-1_1, -1_1, 15_1])) stop 2
  if (iand(b, z'F0') /= -16 .or. ieor(b, z'FF') /= 15 .or. kind(ieor(b, z'FF')) /= 1) stop 3
  if (ior(z'FF00', h) /= -253 .or. kind(ior(z'FF00', h)) /= 2) stop 4
  if (ior(w, z'FFFFFFFF00000000') /= -4294967295_8) stop 5
  if (x /= 3.0 .or. c /= (1.0, 2.0) .or. z /= (1d0, 0d0)) stop 6
  if (int(o'777', 2) /= 511 .or. int(z'FFFFFFFFFFFFFFFF', 8) /= -1) stop 7
  stop 79
end program
"#;
    assert_eq!(run_all(src), 79);
}

/// TRANSFER copies the bytes of its source in the order of the elements,
/// wherever these lie, and clears what the source leaves of the result.
#[test]
#[cfg(feature = "std")]
fn transfer_of_arrays_in_one_piece_and_of_sections() {
    let src = r#"
program p
  use iso_fortran_env, only: int8, int16, int32, int64
  implicit none
  type :: rec
    integer(int32) :: tag
    integer(int16) :: part(4)
  end type
  integer(int8) :: b(16), c(3, 4)
  integer(int64) :: w(2), long(3)
  integer(int32) :: four(4), i
  integer(int32), allocatable, target :: held(:)
  integer(int32), pointer :: back(:)
  character(2) :: names(4)
  type(rec) :: r
  b = [(int(i, int8), i = 1, 16)]
  w = transfer(b, w)
  if (w(1) /= int(z'0807060504030201', int64)) stop 1
  if (w(2) /= int(z'100F0E0D0C0B0A09', int64)) stop 2
  ! The source ends before the result, and the result before the source.
  long = transfer(b, long, 3)
  if (any(long(1:2) /= w) .or. long(3) /= 0) stop 3
  if (any(transfer(b, four, 2) /= transfer(b(1:8), four))) stop 4
  ! Elements that lie apart, one behind the other backwards, or in columns.
  if (transfer(b(1:15:2), 0_int64) /= int(z'0F0D0B0907050301', int64)) stop 5
  held = [1, 2, 3, 4]
  back => held(4:1:-2)
  if (any(transfer(held, w) /= [int(z'0000000200000001', int64), int(z'0000000400000003', int64)])) stop 6
  if (transfer(back, 0_int64) /= int(z'0000000200000004', int64)) stop 7
  r%tag = -1
  r%part = [1_int16, 2_int16, 3_int16, 4_int16]
  if (transfer(r%part, 0_int64) /= int(z'0004000300020001', int64)) stop 8
  names = ['ab', 'cd', 'ef', 'gh']
  if (any(transfer(names, 'abcd', 2) /= ['abcd', 'efgh'])) stop 9
  c = reshape(b(1:12), [3, 4])
  if (any(transfer(c, four, 3) /= transfer(b, four, 3))) stop 10
  if (transfer(c(2, :), 0) /= int(z'0B080502')) stop 11
  call words(b, w)
  if (any(w /= long(1:2))) stop 12
contains
  subroutine words(from, to)
    integer(int8), intent(in) :: from(16)
    integer(int64), intent(out) :: to(2)
    to = transfer(from, to)
  end subroutine
end program
"#;
    assert_eq!(run_all(src), 0);
}

/// A whole array lies in one piece, so its bytes go into the result with one
/// copy, and the result is the only allocation.
#[test]
#[cfg(all(feature = "optimizer", feature = "std", badc_aarch64))]
fn transfer_of_a_whole_array_allocates_its_result_only() {
    let src = r#"
subroutine words(b, w)
  use iso_fortran_env, only: int8, int64
  integer(int8), intent(in) :: b(128)
  integer(int64), intent(out) :: w(16)
  w = transfer(b, w)
end subroutine
"#;
    let target = Target::LinuxAarch64;
    let opts = CompileOptions::default().with_target(target);
    let prog = compile_source_with_options(src, &opts).unwrap();
    let native = crate::NativeOptions::new().with_optimize().with_dump_ssa();
    let dump = crate::badc_codegen::lower_for(&prog, target, native)
        .unwrap()
        .ssa_dump;
    let calls = dump.lines().filter(|l| l.contains(" CallExt ")).count();
    // `malloc`, `memcpy`, and `free`.
    assert!(calls <= 3, "{dump}");
}
