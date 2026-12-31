//! Arrays, sections, constructors, WHERE, FORALL, and DO CONCURRENT.

use super::*;

#[cfg(all(feature = "optimizer", feature = "std"))]
#[test]
fn paired_column_updates_preserve_order_and_odd_tail() {
    let src = r#"
module columns
contains
  subroutine update(a, b, c, lda, n, k)
    integer :: lda, n, k, i, j
    real(8) :: a(lda,k), b(k), c(n), t
    do j = 1, k
      t = b(j)
      do i = 1, n
        c(i) = c(i) + t*a(i,j)
      end do
    end do
  end subroutine
end module
program p
  use columns
  integer :: i
  real(8) :: a(35,3), b(3), c(33)
  real(8), parameter :: big = 2.0d0**60
  c = big
  b = (/ -1.0d0, 1.0d0, 0.5d0 /)
  do i = 1, 35
    a(i,1) = big
    a(i,2) = i
    a(i,3) = 4*i
  end do
  call update(a, b, c, 35, 32, 3)
  ! The first update cancels big. Adding i before cancellation loses it.
  do i = 1, 32
    if (c(i) /= 3*i) stop 1
  end do
  if (c(33) /= big) stop 2
end program
"#;
    assert_eq!(run_all(src), 0);
}

#[cfg(all(feature = "optimizer", feature = "std"))]
#[test]
fn countdown_column_vectorizes_with_signed_neighbor_indices() {
    let src = r#"
module vectors
contains
  subroutine column(a, b, n)
    integer :: n, i
    real(8) :: a(0:n+1), b(0:n+1)
    do i = 1, n
      b(i) = b(i) + (a(i-1) + a(i+1)) * 0.5d0
    end do
    if (i /= n+1) stop 1
  end subroutine
end module
program p
  use vectors
  integer :: j
  real(8), save :: a(0:64), b(0:64)
  do j = 0, 64
    a(j) = j
    b(j) = 1.0d0
  end do
  call column(a, b, 63)
  if (b(0) /= 1.0d0 .or. b(64) /= 1.0d0) stop 2
  do j = 1, 63
    if (b(j) /= j+1) stop 3
  end do
end program
"#;
    assert_eq!(run_all(src), 0);
    for target in [
        #[cfg(badc_x86_64)]
        Target::LinuxX64,
        #[cfg(badc_aarch64)]
        Target::LinuxAarch64,
    ] {
        let opts = CompileOptions::default().with_target(target);
        let prog = compile_source_with_options(src, &opts).unwrap();
        let width = if target.is_x86_64() { 32 } else { 16 };
        assert!(prog.data_align >= width);
        assert!(
            prog.data_align_marks
                .iter()
                .filter(|&&(offset, align)| { align >= width as i64 && offset % width as i64 == 0 })
                .count()
                >= 2
        );
        let native = crate::NativeOptions::new()
            .with_optimize()
            .with_verify_ssa()
            .with_inline_cap(0)
            .with_dump_ssa();
        let dump = crate::badc_codegen::ssa::reg_alloc::with_pool_size_override(
            usize::MAX,
            usize::MAX,
            || {
                crate::badc_codegen::lower_for(&prog, target, native)
                    .unwrap()
                    .ssa_dump
            },
        );
        assert!(
            dump.contains("VecBinop { op=Fadd, lane=F64"),
            "{target:?}: {dump}"
        );
    }
}

/// The next value of a DO variable does not overflow (F2018 10.1.5), so
/// a subscript takes the variable as it is, without an extension of its own in
/// each iteration.
#[test]
#[cfg(all(feature = "optimizer", feature = "std", badc_x86_64))]
fn a_do_variable_is_not_extended_in_the_loop() {
    let src = r#"
subroutine sum_y(b, n, first)
  implicit none
  type :: point
    real(8) :: x, y, z
  end type point
  integer, intent(in) :: n, first
  type(point), intent(inout) :: b(n)
  integer :: j
  do j = first, n
    b(1)%x = b(1)%x + b(j)%y
  end do
end subroutine
"#;
    let target = Target::LinuxX64;
    let opts = CompileOptions::default().with_target(target);
    let prog = compile_source_with_options(src, &opts).unwrap();
    let native = crate::NativeOptions::new().with_optimize().with_dump_ssa();
    let dump = crate::badc_codegen::lower_for(&prog, target, native)
        .unwrap()
        .ssa_dump;
    let body = dump.split("  block ").find(|b| b.contains("op=fadd"));
    // A result that nothing reads has no register.
    let mut read = body.unwrap().lines().filter(|l| !l.ends_with("-> -"));
    assert!(!read.any(|l| l.contains("Extend {")), "{dump}");
}

/// A scalar dummy that is not optional is present (F2018 15.5.2.12p2), and a
/// procedure that changes `a` does so through `a` alone (15.5.2.13), so the
/// scalars are read ahead of the loop, whether it runs or not.
#[test]
#[cfg(all(feature = "optimizer", feature = "std", badc_x86_64))]
fn scalar_dummies_are_read_ahead_of_a_loop() {
    let source = |attribute: &str| {
        format!(
            r#"
subroutine rows(n, a, p, q, f)
  implicit none
  integer, intent(in) :: n, p, q
  real(8), intent(inout) :: a(n,n)
  real(8), intent(in){attribute} :: f
  integer :: r
  do r = 1, n
    a(p,r) = a(p,r) * f + a(q,r)
  end do
end subroutine
"#
        )
    };
    let read_in_loop = |src: &str| {
        let target = Target::LinuxX64;
        let opts = CompileOptions::default().with_target(target);
        let prog = compile_source_with_options(src, &opts).unwrap();
        let native = crate::NativeOptions::new().with_optimize().with_dump_ssa();
        let lowered = crate::badc_codegen::lower_for(&prog, target, native).unwrap();
        let dump = lowered.ssa_dump;
        let body = dump.split("  block ").find(|b| b.contains("op=fmul"));
        // A load that nothing reads has no register.
        let is_load = |l: &&str| l.contains(" Load {") && !l.ends_with("-> -");
        body.expect("the loop").lines().filter(is_load).count()
    };
    assert_eq!(read_in_loop(&source("")), 0);
    assert_eq!(read_in_loop(&source(", optional")), 1);
}

/// Every use of a named constant reads one place, so the uses in a loop share
/// the address of a row.
#[test]
#[cfg(feature = "std")]
fn uses_of_a_constant_array_read_one_place() {
    let src = r#"
program p
  implicit none
  integer, parameter :: t(4,3) = reshape([11,22,33,44,55,66,77,88,99,110,121,132], [4,3])
  integer :: i, s
  s = 0
  do i = 1, 3
    s = s + t(1,i) - t(2,i) * t(3,i) + t(4,i)
  end do
  if (s /= -18689) stop 1
  if (sum(t) /= 858) stop 2
end program
"#;
    assert_eq!(run_all(src), 0);
    let table: Vec<u8> = (1..=12).flat_map(|k| (k * 11i32).to_le_bytes()).collect();
    let prog = compile_source(src).unwrap();
    let places = prog.data.windows(table.len()).filter(|w| *w == table);
    assert_eq!(places.count(), 1);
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
fn elemental_subroutines_masked_elemental_calls_and_nested_forall_where() {
    let src = r#"
module m_elem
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
end module m_elem

program elem_where
  use m_elem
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

  ! 1. ELEMENTAL SUBROUTINE with INTENT(OUT)/(INOUT) in a later argument, overlap, and vector subscripts.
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

  ! 4. An elemental function in a masked assignment is not evaluated where the mask is false.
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

  ! 7. Derived temporaries with ALLOCATABLE components are freed on every expression and
  !    intrinsic path in a long loop.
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
end program elem_where
"#;
    assert_eq!(run_all(src), 122);
}

#[test]
#[cfg(feature = "std")]
fn implied_do_constant_sizes_and_parenthesized_array_bounds() {
    assert_eq!(
        run_all(
            r#"
module m_box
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

program implied_do_sizes
  use m_box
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

  ! SIZE and LEN of implied-DO constructors.
  if (n1 /= 6 .or. n2 /= 6 .or. n3 /= 3 .or. m1 /= 3) stop 1
  if (size(z0) /= 0) stop 2

  ! Attribute-only POINTER in BLOCK and nested BLOCK.
  call check_blk_ptr(blk_k1, blk_k2)
  if (blk_k1 /= 4 .or. blk_k2 /= 4) stop 3

  ! LBOUND((a)) and UBOUND((a)) are 1 and SIZE(a) (positional and keyword).
  a = [10, 20, 30, 40]
  b = 1
  if (lbound((a), 1) /= 1 .or. ubound((a), 1) /= 4) stop 4
  if (lbound(dim=1, array=(a)) /= 1 .or. ubound(dim=1, array=(a)) /= 4) stop 5
  if (lbound(a, 1) /= -3 .or. ubound(a, 1) /= 0) stop 6
  lb2 = lbound((b))
  ub2 = ubound((b))
  if (lb2(1) /= 1 .or. lb2(2) /= 1 .or. ub2(1) /= 3 .or. ub2(2) /= 3) stop 7

  ! PARAMETER structure constructor with NULL(MOLD).
  rb1 = cb1
  rb2 = cb2
  if (associated(rb1%ip) .or. associated(rb2%ap)) stop 8

  stop 460
end program implied_do_sizes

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
"#
        ),
        460
    );
}

#[test]
#[cfg(feature = "std")]
fn implied_do_inquiry_constants_and_allocated_keywords() {
    assert_eq!(
        run_all(
            r#"
module m_decl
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

program inquiry_constants
  use m_decl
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
  ! Implied-DO constructors in constant inquiries.
  integer, parameter :: s_abs = size([(abs(i), i = 1, 5)])
  integer, parameter :: k_abs = kind([(abs(i), i = 1, 5)])
  integer, parameter :: s_r8 = size([(real(i, 8), i = 1, 4)])
  integer, parameter :: k_r8 = kind([(real(i, 8), i = 1, 4)])
  integer, parameter :: s_ctor = size([(pair_t(i, i + 1), i = 1, 3)])
  integer, parameter :: s_pertrip = size([(x(1:i), i = 1, 3)])
  integer, parameter :: l_pertrip = len([(s(1:i), i = 1, 3)])
  integer, parameter :: s_big = size([(x(1), i = 1, 100000)])
  ! Zero-trip constant array constructors keep element type, kind, and length.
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

  ! Components of variables and of pointer function results are designators.
  b = pb
  if (associated(b%ip)) stop 8
  g_box%ip => g_val
  if (.not. associated(get_gbox_ptr()%ip, g_val)) stop 9
  if (allocated(w%ia)) stop 10
  allocate(w%ia, source=19)
  if (.not. allocated(w%ia) .or. w%ia /= 19) stop 11

  ! POINTER before the type declaration in BLOCK.
  blk_k = 0
  block
    pointer :: bm
    integer(8) :: bm
    integer, parameter :: bk = kind(null(bm))
    blk_k = bk
  end block
  if (blk_k /= 8) stop 12

  ! ALLOCATED(SCALAR=...) and ALLOCATED(ARRAY=...) of matching rank.
  if (allocated(scalar=sc) .or. allocated(array=arr)) stop 13
  allocate(sc, source=7)
  allocate(arr(3), source=[1, 2, 3])
  if (.not. allocated(scalar=sc) .or. .not. allocated(array=arr)) stop 14
  if (.not. allocated(sc) .or. .not. allocated(arr)) stop 15
  deallocate(sc, arr)
  if (allocated(scalar=sc) .or. allocated(array=arr)) stop 16

  stop 470
end program inquiry_constants
"#
        ),
        470
    );
}

#[test]
#[cfg(feature = "std")]
fn section_extents_with_negative_strides_and_vector_subscripts() {
    let src = r#"
subroutine spec_sec(k, out_n)
  implicit none
  integer, intent(in) :: k
  integer, intent(out) :: out_n
  integer :: a(10)
  integer :: b(size(a(1:k)))
  out_n = size(b)
end subroutine spec_sec

function mk_arr() result(r)
  implicit none
  integer, allocatable :: r(:)
  allocate(r(4))
  r = [10, 20, 30, 40]
end function mk_arr

program sections
  implicit none
  interface
    function mk_arr() result(r)
      integer, allocatable :: r(:)
    end function mk_arr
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

  ! 1. SIZE of sections in constant and specification expressions, including vector subscripts.
  if (n1 /= 5 .or. n2 /= 3 .or. n3 /= 4 .or. n4 /= 2) stop 1
  if (n5 /= 0 .or. n6 /= 1 .or. n7 /= 1 .or. n8 /= 0) stop 2
  call spec_sec(4, out_n)
  if (out_n /= 4) stop 3

  ! 2. RESHAPE with ORDER= and zero extent does not overflow.
  if (size(z_ord) /= 0) stop 4

  ! 3. Omitted triplet bounds with a negative stride; a vector-subscripted section has lower bound 1.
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

  ! 4. A section `f()(2:3)` of an array function result.
  b2 = mk_arr()(2:3)
  if (b2(1) /= 20 .or. b2(2) /= 30) stop 13

  ! 5. A BLOCK type definition hides a host array of the same name only inside the BLOCK.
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
end program sections
"#;
    assert_eq!(run_all(src), 201);
}

#[test]
#[cfg(feature = "std")]
fn zero_sized_sections_assumed_size_and_internal_procedure_actuals() {
    let src = r#"
module m_imp
  implicit none
  integer, parameter :: mod_a(2, 3) = reshape([1, 2, 3, 4, 5, 6], [2, 3])
end module m_imp

subroutine spec_uninf(m, idx, out_n)
  implicit none
  integer, intent(in) :: m(4, 5), idx(3)
  integer, intent(out) :: out_n
  integer :: b(size(m(:, idx + 1)))
  out_n = size(b)
end subroutine spec_uninf

subroutine sum_assumed_size(a, out_s)
  implicit none
  integer, intent(in) :: a(5:*)
  integer, intent(out) :: out_s
  out_s = sum(a(6:8))
end subroutine sum_assumed_size

program zero_size
  use m_imp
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

  ! 2. Vector subscript expression `idx + 1` in the specification expression SIZE(m(:, idx + 1)).
  m45 = 1
  idx3 = [1, 2, 3]
  call spec_uninf(m45, idx3, out_n)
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
  call sum_assumed_size(buf, out_s)
  if (out_s /= 90) stop 9

  ! 4. An internal function returning REAL(4) through a dummy procedure and a procedure pointer.
  base_r4 = 1.5_4
  y1 = apply_r4(inner_r4, 2.0_4)
  fp => inner_r4
  y2 = fp(4.0_4)
  if (abs(y1 - 3.5_4) > 1.0e-5_4) stop 10
  if (abs(y2 - 5.5_4) > 1.0e-5_4) stop 11

  ! 5. READ from an internal file.
  ibuf = '77'
  read (ibuf, *) out_n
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
end program zero_size
"#;
    assert_eq!(run_all(src), 211);
}
