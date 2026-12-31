//! Argument association, internal procedures, generics, defined operators, and procedure pointers.

use super::*;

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
fn pointer_results_absent_optional_forwarding_and_elemental_calls() {
    let src = r#"
module m_holder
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
end module m_holder

program ptr_results
  use m_holder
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

  ! 6. Structure constructor with unallocated allocatables, LBOUND, default init, and ALLOCATE.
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

  ! 7. Copy-out of the strided component section actual argument cells(2)%v(1:4:2).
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

  ! 10. Dynamic character expressions in a long loop do not exhaust the stack.
  do k = 1, 20000
    s_loop = trim(pfx) // trim(pfx)
  end do
  if (s_loop /= 'abab') stop 45

  stop 94
end program ptr_results
"#;
    assert_eq!(run_all(src), 94);
}

#[test]
#[cfg(feature = "std")]
fn defined_operators_use_renames_equivalence_and_specific_intrinsic_actuals() {
    // OPERATOR(/), (/=), and (//), USE in an interface body, repeated renames, module COMMON with
    // EQUIVALENCE, DATA on substrings, a forward-referenced component type, BIND(C) from an abstract
    // interface, specific intrinsics as actual arguments, and BLOCK specification statements.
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
  common /mod_blk/ shared_x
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
  common /proc_blk/ ca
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

program ops_eqv
  use m_ops_and_eqv, renamed_a => orig_val, renamed_b => orig_val
  implicit none
  type(outer_t) :: ot
  type(box) :: b1, b2, b3
  integer :: x, c1, c2, s1, s2, i, blk_sum, save_acc
  integer :: c_common_slot
  common /proc_blk/ c_common_slot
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

  ! BLOCK: F77 PARAMETER, SAVE across iterations, DATA, and allocatable cleanup on EXIT/CYCLE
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
end program ops_eqv
"#;
    assert_eq!(run_all(src), 95);
}

#[test]
#[cfg(feature = "std")]
fn assumed_shape_bounds_value_dummies_and_dynamic_character_results() {
    let src = r#"
module m_dummies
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
end module m_dummies

program value_dummies
  use m_dummies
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

  ! 2. VALUE dummies of CHARACTER, OPTIONAL CHARACTER, LOGICAL(1), COMPLEX, derived, and array type.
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

  ! 5. Dynamic-length character results, elemental and in SELECT CASE / DO WHILE, in long loops.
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
end program value_dummies
"#;
    assert_eq!(run_all(src), 96);
}

#[test]
#[cfg(feature = "std")]
fn procedure_pointer_results_specific_intrinsic_dummies_and_host_externals() {
    // CMPLX(scalar, array), MOD and DFLOAT as actual arguments, procedure pointer results passed to
    // an implicit interface, host EXTERNAL and INTRINSIC in internal procedures, a pointer function
    // reference as the first executable statement, and DATA statements scoped to a BLOCK.
    let src = r#"
module m_var
  implicit none
  integer :: shared_sym = 123
end module m_var

module m_proc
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
end module m_proc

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

program proc_ptrs
  use m_var
  use m_proc, only: shared_sym, slots, iop_iface, get_op, set_first_stmt, apply_imod, apply_dfloat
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
end program proc_ptrs
"#;
    assert_eq!(run_all(src), 62);
}

#[test]
#[cfg(feature = "std")]
fn generic_resolution_by_kind_null_mold_and_block_interfaces() {
    let src = r#"
module m_parent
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
end module m_parent

module m_helper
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
end module m_helper

submodule (m_parent) sm_child
  use m_helper
contains
  module integer function sub_call_pick(x)
    real(8), intent(in) :: x
    sub_call_pick = pick_g(x) + pick_g(.true.)
  end function sub_call_pick
end submodule sm_child

module m_blk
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
end module m_blk

subroutine f77_param_order(a, s)
  parameter (n = 3)
  integer :: a(n), s
  s = a(1) + a(2) + a(3)
end subroutine f77_param_order

subroutine implicit_dp(out_k1, out_k2, out_stf)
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
end subroutine implicit_dp

integer function ext_no_leak()
  implicit none
  integer :: later_fn
  integer :: later_stf, x
  later_stf(x) = x * 3
  later_fn = 40
  ext_no_leak = later_fn + later_stf(4)
end function ext_no_leak

integer function later_fn(x)
  integer, intent(in) :: x
  later_fn = x + 999
end function later_fn

integer function later_stf(x)
  integer, intent(in) :: x
  later_stf = x + 888
end function later_stf

program generic_kinds
  use m_parent
  use m_blk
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
  integer :: ext_no_leak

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

  ! 3. F77 PARAMETER before its type declaration, KIND() under IMPLICIT DOUBLE PRECISION, and
  !    an implied-DO variable in a statement function.
  a3 = [5, 6, 7]
  call f77_param_order(a3, s_f77)
  if (s_f77 /= 18) stop 5
  call implicit_dp(k1, k2, stf_v)
  if (k1 /= 8 .or. k2 /= 8 .or. stf_v /= 135) stop 6

  ! 4. MERGE const-eval scalar-to-array broadcast & array mask.
  if (any(m_arr /= [10, 2, 10])) stop 7

  ! 5. Exact-kind F77 sequence-association generic dispatch.
  v4 = [1, 2, 3]
  v8 = [10_8, 20_8, 30_8]
  if (seq_g(v4(1), 3) /= 106 .or. seq_g(v8(1), 3) /= 260) stop 8

  ! 6. A later external function does not capture a same-named local or statement function.
  if (ext_no_leak() /= 52) stop 9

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
end program generic_kinds
"#;
    assert_eq!(run_all(src), 102);
}

#[test]
#[cfg(feature = "std")]
fn implicit_double_precision_kinds_block_shadowing_and_save_pointers() {
    let src = r#"
module m_imp
  implicit double precision (a-h, o-z)
  integer, parameter :: mod_kp = kind(alpha)
  type :: imp_rec
    real(kind(alpha)) :: v
  end type imp_rec
  allocatable :: m_al
  pointer :: m_pt
  integer :: m_al, m_pt
  integer :: shared_dim = 777
end module m_imp

module m_gen
  implicit none
  type :: pt
    integer(8) :: x
  end type pt
  interface pt
    module procedure make_pt_i4
  end interface
  interface abs
    module procedure abs_i1_custom
  end interface
contains
  type(pt) function make_pt_i4(a)
    integer(4), intent(in) :: a
    make_pt_i4 = pt(int(a, 8) + 100_8)
  end function make_pt_i4

  integer function abs_i1_custom(x)
    integer(1), intent(in) :: x
    abs_i1_custom = int(x) + 50
  end function abs_i1_custom
end module m_gen

integer function ext_i(x)
  integer, intent(in) :: x
  ext_i = x * 3 + 1
end function ext_i

real(8) function ext_r8(x)
  real(8), intent(in) :: x
  ext_r8 = x * 2.5d0
end function ext_r8

real(8) function dabs(x)
  real(8), intent(in) :: x
  dabs = -999.0d0 + x * 0.0d0
end function dabs

real(kind(x)) function hdr_imp(x)
  implicit double precision (a-h, o-z)
  hdr_imp = x + 0.5d0
end function hdr_imp

subroutine host_dummy_ext(fi, fr, out_i, out_r)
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
end subroutine host_dummy_ext

subroutine f77_param_coercion(out_x, out_d, out_s)
  parameter (px = 2, pd = 3.9d0, ps = 'hi')
  real(8) :: px, out_x
  double precision :: pd, out_d
  character(len=5) :: ps, out_s
  out_x = px
  out_d = pd
  out_s = ps
end subroutine f77_param_coercion

subroutine save_ptr_proc(first_time, out_v)
  logical, intent(in) :: first_time
  integer, intent(out) :: out_v
  integer, target, save :: t1 = 11, t2 = 22
  integer, pointer :: p => t1
  out_v = p
  if (first_time) p => t2
end subroutine save_ptr_proc

subroutine dim_shadow_host(out_v)
  use m_imp, only: shared_dim
  integer :: out_v
  dimension :: shared_dim(2)
  shared_dim = [4, 9]
  call read_inner()
contains
  subroutine read_inner()
    out_v = shared_dim(1) + shared_dim(2)
  end subroutine read_inner
end subroutine dim_shadow_host

real(8) function apply_r8(f, v)
  interface
    real(8) function f(x)
      real(8), intent(in) :: x
    end function f
  end interface
  real(8), intent(in) :: v
  apply_r8 = f(v)
end function apply_r8

subroutine implicit_i8_loops(out_fa, out_ac)
  implicit integer(8) (i-n)
  integer(8), intent(out) :: out_fa, out_ac
  integer(8) :: a(2), b(2)
  forall (i = 1_8:2_8)
    a(i) = int(kind(i), 8) * 100_8 + i
  end forall
  b = [(int(kind(j), 8) * 10_8 + j, j = 1_8, 2_8)]
  out_fa = a(1) + a(2)
  out_ac = b(1) + b(2)
end subroutine implicit_i8_loops

program implicit_kinds
  use m_imp
  use m_gen
  implicit none
  integer, external :: ext_i
  real(8), external :: ext_r8, hdr_imp, apply_r8
  intrinsic :: dabs
  integer :: oi, v1, v2, n_len, b_sum, k, stf_x, stf
  real(8) :: or8, px, pd
  character(len=5) :: ps
  type(imp_rec) :: ir
  type(pt) :: p1, p2
  integer(8) :: ofa, oac
  integer, target :: mtgt = 55, ltgt = 66
  allocatable :: loc_al
  pointer :: loc_pt
  integer :: loc_al, loc_pt

  ! Statement function in host scope, later shadowed inside BLOCK.
  stf(stf_x) = stf_x + 100

  ! 1. Host dummy EXTERNAL functions called from CONTAINS.
  call host_dummy_ext(ext_i, ext_r8, oi, or8)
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

  ! 3. F77 PARAMETER before its type declaration (coerced to REAL(8), DOUBLE PRECISION, CHARACTER(5)).
  call f77_param_coercion(px, pd, ps)
  if (abs(px - 2.0d0) > 1.0e-12_8 .or. abs(pd - 3.9d0) > 1.0e-12_8 .or. ps /= 'hi   ') stop 4

  ! 4. IMPLICIT DOUBLE PRECISION KIND(x) in function header, module PARAMETER, and TYPE field.
  if (mod_kp /= 8 .or. kind(ir%v) /= 8) stop 5
  if (abs(hdr_imp(1.25d0) - 1.75d0) > 1.0e-12_8) stop 6

  ! 5. BLOCK shadowing statement function, EXTERNAL, two INTERFACEs, and TYPE+INTERFACE ctor.
  block
    integer :: stf(3), ext_i, bi1, bi2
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
    ext_i = 9
    bp1 = bpair(5)
    bi1 = bpair(2.0)
    bi2 = bg(4) + bg(3.0)
    b_sum = sum(stf) + ext_i + bp1%v + bi1 + bi2
  end block
  if (b_sum /= 6 + 9 + 5 + 22 + 14 + 23) stop 7
  if (stf(7) /= 107 .or. ext_i(2) /= 7) stop 8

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
  call save_ptr_proc(.true., v1)
  call save_ptr_proc(.false., v2)
  if (v1 /= 11 .or. v2 /= 22) stop 10

  ! 7. Attribute-only scalar ALLOCATABLE/POINTER (module & local) + DIMENSION shadowing USE var.
  allocate(m_al, loc_al)
  m_al = 31
  loc_al = 32
  m_pt => mtgt
  loc_pt => ltgt
  if (m_al + loc_al + m_pt + loc_pt /= 31 + 32 + 55 + 66) stop 11
  deallocate(m_al, loc_al)
  call dim_shadow_host(oi)
  if (oi /= 13 .or. shared_dim /= 777) stop 12

  ! 8. INTRINSIC :: dabs takes precedence over unrelated external function dabs.
  if (abs(apply_r8(dabs, -7.5d0) - 7.5d0) > 1.0e-12_8) stop 13

  ! 9. Extended intrinsic ABS falls through to intrinsic ABS(i4); generic ctor no recursion.
  if (abs(-5_4) /= 5 .or. abs(4_1) /= 54) stop 14
  p1 = pt(7_4)
  p2 = pt(9_8)
  if (p1%x /= 107_8 .or. p2%x /= 9_8) stop 15

  ! 10. FORALL and array constructor implied-DO honor IMPLICIT INTEGER(8) (i-n).
  call implicit_i8_loops(ofa, oac)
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
end program implicit_kinds
"#;
    assert_eq!(run_all(src), 111);
}

#[test]
#[cfg(feature = "std")]
fn absent_optional_dummies_as_size_associated_and_elemental_intrinsic_arguments() {
    let src = r#"
real function sin(x)
  real, intent(in) :: x
  sin = x + 42.0
end function

subroutine ext_inc(n)
  integer, intent(inout) :: n
  n = n + 7
end subroutine

subroutine ext_inc2(n)
  integer, intent(inout) :: n
  n = n + 13
end subroutine

module other_m
  implicit none
contains
  subroutine foo(x)
    real, intent(inout) :: x
    x = x + 1.5
  end subroutine
end module

module parent_m
  use other_m, only: other_foo => foo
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

submodule (parent_m) sub_m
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

module ext_mod
  external :: sin
  external :: ext_inc
  procedure() :: ext_inc2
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
    p => ext_inc
    call p(out_n)
    p => ext_inc2
    call p(out_n)
    pf => dsin
    out_d = pf(0.0d0)
  end subroutine
end module

module gen_self_m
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

subroutine apply_cb(cb, n, acc)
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

recursive subroutine outer(n, acc)
  implicit none
  integer, intent(in) :: n
  integer, intent(inout) :: acc
  procedure(outer), pointer :: self_p
  interface apply
    subroutine apply_cb(cb, n, acc)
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
    self_p => outer
    call apply(outer, n - 1, acc)
    call inner()
  end if
contains
  subroutine inner()
    procedure(outer), pointer :: hp
    hp => outer
    call hp(0, acc)
  end subroutine
end subroutine

program main
  use ieee_arithmetic, only: ieee_is_nan, ieee_is_finite
  use parent_m
  use ext_mod
  use gen_self_m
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

  ! A generic of a USE-renamed procedure and a separate module procedure defined in a submodule.
  rv = 2.5
  iv = 5
  call g(rv)
  call g(iv)
  if (abs(rv - 4.0) > 1.0e-5 .or. iv /= 105) stop 1
  call foo_hdr(7, iv)
  if (iv /= 28) stop 2

  ! Module EXTERNAL, PROCEDURE(), and INTRINSIC declarations.
  if (abs(call_ext_sin(1.0) - 43.0) > 1.0e-5) stop 3
  call test_ptrs(out_n, out_d)
  if (out_n /= 20 .or. out_d /= 0.0d0) stop 4

  ! An external subroutine passing itself through a generic and to PROCEDURE(outer) pointers.
  acc = 0
  call outer(4, acc)
  if (acc /= 10) stop 5

  ! A generic named like its specific function that has a RESULT clause.
  if (gen_f(5) /= 11) stop 6

  ! A generic interface in a BLOCK hides the host abstract interface of the same name.
  block
    interface unary_i
      procedure blk_add10
    end interface
    if (unary_i(5) /= 15) stop 7
  end block

  ! SIZE(ARRAY, DIM) with DIM an absent OPTIONAL dummy, by reference and VALUE, an unallocated
  ! allocatable, or a disassociated pointer.
  mat = 0
  if (get_sz_ref(mat) /= 6 .or. get_sz_ref(mat, 1) /= 2 .or. get_sz_ref(mat, 2) /= 3) stop 10
  if (get_sz_val(mat) /= 6 .or. get_sz_val(mat, 1) /= 2 .or. get_sz_val(mat, 2) /= 3) stop 11
  p_dim => null()
  if (size(mat, u_dim) /= 6 .or. size(mat, p_dim) /= 6) stop 12
  allocate(u_dim, source=2)
  if (size(mat, u_dim) /= 3) stop 13
  deallocate(u_dim)

  ! ASSOCIATED(POINTER, TARGET) with TARGET an absent OPTIONAL dummy or a disassociated pointer.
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

  ! Unallocated and allocated ALLOCATABLE components, nested ones included, as optional intrinsic arguments.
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

  ! COMPLEX(8) division by zero and negative integer powers that overflow.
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

  ! WHERE skips the masked-out 10 / 0 in an elemental MAX with an absent or present optional argument.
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
end program main
"#;
    assert_eq!(run_all(src), 360);
}

#[test]
#[cfg(feature = "std")]
fn local_names_hiding_intrinsic_procedures_and_iso_c_binding_types() {
    let src = r#"
integer function ifun(x)
  integer, intent(in) :: x
  ifun = x * 3
end function

real function rfun(x)
  real, intent(in) :: x
  rfun = x + 4.5
end function

real(8) function dfun(x)
  real(8), intent(in) :: x
  dfun = x * 2.5d0
end function

module m_ext_order
  external :: ifun
  implicit integer (a-z)
end module

module m_param_shadow
  implicit none
  integer, parameter :: rfun = 1
end module

module m_intr_mod
  intrinsic :: abs, null
end module

module m_imp_dim_intr
  use m_intr_mod, only: my_abs => abs
  dimension a(my_abs(-3))
  data a(my_abs(-2)) / 99.0 /
end module

module m_abi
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

module m_var_abs
  implicit none
  integer :: abs = 5
end module

module m_rank_op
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

subroutine block_ext_shadow(res)
  use m_param_shadow
  real, intent(out) :: res
  block
    external :: rfun
    res = rfun(2.0)
  end block
end subroutine

subroutine host_ext_check(res)
  implicit double precision (a-h, o-z)
  external :: dfun
  real(8), intent(out) :: res
  call inner_call(res)
contains
  subroutine inner_call(out_d)
    implicit none
    real(8), intent(out) :: out_d
    out_d = dfun(4.0d0)
  end subroutine
end subroutine

subroutine internal_abi_check(out_len, out_ok)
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

subroutine block_intr_restore(abs, out_k)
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

subroutine f77_dsqrt_check(x, y)
  double precision dsqrt, x, y
  y = dsqrt(x)
end subroutine

subroutine user_cptr_check(out_sum)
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

subroutine mod_var_block_restore(out_k)
  use m_var_abs
  implicit none
  integer, intent(out) :: out_k
  block
    intrinsic :: abs
    integer, parameter :: km = abs(-6)
    out_k = km
  end block
  out_k = out_k + abs
end subroutine

program main
  use m_ext_order, only: my_ifun => ifun
  use m_imp_dim_intr, only: imp_a => a
  use m_abi, only: make_mod_str
  use m_intr_mod, only: my_null => null
  use m_rank_op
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

  ! EXTERNAL before IMPLICIT INTEGER (a-z); a BLOCK EXTERNAL hiding a USE-associated constant;
  ! a host EXTERNAL typed by the host IMPLICIT in an internal procedure.
  if (kind(my_ifun(5)) /= 4 .or. my_ifun(5) /= 15) stop 1
  call block_ext_shadow(r_res)
  if (abs(r_res - 6.5) > 1.0e-5) stop 2
  call host_ext_check(d_res)
  if (abs(d_res - 10.0d0) > 1.0d-12) stop 3

  ! A USE-renamed intrinsic in a module DIMENSION bound and DATA subscript.
  if (size(imp_a) /= 3 .or. abs(imp_a(2) - 99.0) > 1.0e-5) stop 4

  ! A result length using a contained function named like an intrinsic, alike for caller and callee;
  ! INTRINSIC in a BLOCK over a dummy and a module variable; DSQRT declared DOUBLE PRECISION.
  if (len(make_mod_str()) /= 7 .or. make_mod_str() /= 'abcdefg') stop 5
  call internal_abi_check(out_len, out_ok)
  if (out_len /= 9 .or. out_ok /= 1) stop 6
  call block_intr_restore(4, out_k)
  if (out_k /= 15) stop 7
  call mod_var_block_restore(out_m)
  if (out_m /= 11) stop 8
  call f77_dsqrt_check(16.0d0, sq_res)
  if (abs(sq_res - 4.0d0) > 1.0d-12) stop 9

  ! A local array, PARAMETER, and substring named null take precedence over the intrinsic NULL;
  ! a USE-renamed NULL(MOLD) is still the intrinsic.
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

  ! Derived types named c_ptr and c_funptr beside the ISO_C_BINDING c_ptr.
  call user_cptr_check(out_sum)
  if (out_sum /= 49) stop 13
  ct = 123
  real_cp = c_loc(ct)
  if (.not. c_associated(real_cp)) stop 14

  ! A defined operator(+) for rank-1 plus rank-2 operands beside the intrinsic + of conforming operands.
  v = [10, 20]
  mat = reshape([1, 2, 3, 4], [2, 2])
  mres = v + mat
  if (any(mres /= reshape([11, 22, 13, 24], [2, 2]))) stop 15
  if (any(v + v /= [20, 40])) stop 16

  stop 390
end program main
"#;
    assert_eq!(run_all(src), 390);
}

#[test]
#[cfg(feature = "std")]
fn unallocated_allocatable_results_as_absent_optional_arguments() {
    let dir = ScratchDir::new("unallocated_allocatable_results_as_absent_optional_arguments");
    let src = r#"
module param_x_mod
  implicit none
  integer, parameter :: shared_x = 10
end module param_x_mod

module var_x_mod
  implicit none
  integer :: shared_x = 20
end module var_x_mod

module alloc_result_mod
  implicit none

  type :: box
    integer, allocatable :: v(:)
  end type box

  type :: cell
    integer :: flag = -1
    integer :: val = 0
  end type cell

  interface assignment(=)
    module procedure assign_cell_char, assign_cell_int
  end interface assignment(=)

contains
  pure subroutine assign_cell_char(lhs, rhs)
    type(cell), intent(out) :: lhs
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
    type(cell), intent(out) :: lhs
    integer, optional, intent(in) :: rhs
    if (present(rhs)) then
      lhs%flag = 2
      lhs%val = rhs
    else
      lhs%flag = 0
      lhs%val = -9
    end if
  end subroutine assign_cell_int

  ! Unspecified-INTENT dummies and a parenthesized actual argument.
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
    type(box) :: b(2)
    integer, intent(out) :: s
    s = sum(b(1)%v) + sum(b(2)%v)
  end subroutine inner_box_unspec

  subroutine outer_box_unspec(b, s)
    type(box), intent(in) :: b(:)
    integer, intent(out) :: s
    call inner_box_unspec(b, s)
  end subroutine outer_box_unspec

  ! ALLOCATABLE results: deferred and constant length character, scalar, complex, derived, array.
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
    type(box), allocatable :: r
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
    type(box), intent(in), optional :: b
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

  ! TRANSFER with a zero-length character mold of run-time length.
  integer function transfer_zero_dyn(n)
    integer, intent(in) :: n
    character(len=n) :: mold(1)
    transfer_zero_dyn = size(transfer(123, mold))
  end function transfer_zero_dyn

  ! Valid assumed-size references: LBOUND, SIZE and UBOUND before the last dimension, section.
  integer function check_assumed_size_valid(a)
    integer, intent(in) :: a(3, *)
    check_assumed_size_valid = lbound(a, 1) + size(a, 1) + ubound(a, 1) + sum(a(1:3, 1:2))
  end function check_assumed_size_valid
end module alloc_result_mod

program alloc_results
  use param_x_mod
  use var_x_mod
  use alloc_result_mod
  implicit none

  ! Specific FORTRAN 77 intrinsics in constant expressions: result kinds and double precision.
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
  type(box), target :: boxes(2)
  type(box), allocatable, target :: bx_a(:)
  type(box), pointer :: pbx(:) => null()
  integer, pointer :: pv(:) => null()
  type(cell) :: cells(2)
  integer :: out2(2), a2(2), s, i, u, ios, rv, mat(3, 2), err_hit
  logical :: mask2(2)
  logical(1) :: l1_mask(2)
  character(len=0) :: mold0(1)
  character(len=16) :: st_v, pos_v, act_v, line_buf
  character(len=512) :: tmp_path
  procedure() :: fp_late => null()
  pointer :: fp_late

  ! 1. A variable from a later USE overrides an earlier PARAMETER of the same name.
  if (shared_x /= 20) stop 1
  shared_x = 35
  if (shared_x /= 35) stop 2

  ! 2. Specific FORTRAN 77 intrinsics in constant expressions: result kinds and double precision.
  if (k_dsqrt /= 8 .or. k_dabs /= 8 .or. k_dconjg /= 8 .or. k_alog /= 4) stop 3
  if (k_datan2 /= 8 .or. k_dmod /= 8 .or. k_dsign /= 8) stop 4
  if (abs(p_sq2 * p_sq2 - 2.0_8) > 1.0e-14_8) stop 5

  ! 3. ALL/ANY preserve the logical kind; IAND promotes mixed integer kinds.
  l1_mask = [.true._1, .true._1]
  if (kind(all(l1_mask)) /= 1 .or. kind(any(l1_mask)) /= 1) stop 6
  if (kind(iand(1_4, 3_8)) /= 8 .or. iand(5_4, 3_8) /= 1_8) stop 7

  ! 4. Valid assumed-size references, POINTER after PROCEDURE, PROCEDURE and SAVE in BLOCK.
  mat = reshape([1, 2, 3, 4, 5, 6], [3, 2])
  if (check_assumed_size_valid(mat) /= 1 + 3 + 3 + 21) stop 8
  if (associated(fp_late)) stop 9
  block
    save
    procedure(real) :: ext_r
    procedure(real), pointer :: fp_blk
    save :: fp_blk
  end block

  ! 5. PARAMETER array -> INTENT(IN) assumed-shape -> unspecified-INTENT explicit-shape,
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

  ! 6. Same-shape ALLOCATABLE TARGET array and same-length deferred character stay associated.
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

  ! 7. Unallocated deferred-length result through elemental, WHERE, FORALL defined assignment.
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

  ! 8. Unallocated and allocated array results to OPTIONAL and elemental dummies.
  if (check_opt_arr_as(make_alloc_arr(.false.)) /= -7) stop 25
  if (check_opt_arr_as(make_alloc_arr(.true.)) /= 60) stop 26
  if (check_opt_arr_exp(make_alloc_arr(.false.)) /= -8) stop 27
  if (check_opt_arr_exp(make_alloc_arr(.true.)) /= 60) stop 28
  b_arr = add_opt_int(make_alloc_arr(.false.), [1, 2, 3])
  if (size(b_arr) /= 3 .or. any(b_arr /= [-1, -2, -3])) stop 29
  b_arr = add_opt_int(make_alloc_arr(.true.), [1, 2, 3])
  if (size(b_arr) /= 3 .or. any(b_arr /= [11, 22, 33])) stop 30

  ! 9. Unallocated and allocated scalar results (character(5), integer, complex(8), derived).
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

  ! 10. TRANSFER with a zero-length character mold and SIZE omitted.
  if (size(transfer(123, mold0)) /= 0) stop 45
  if (transfer_zero_dyn(0) /= 0) stop 46

  ! 11. OPEN with STATUS, ACTION, and POSITION given by variables.
  tmp_path = '@OPEN_FILE@'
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

  ! 12. READ ERR= for unformatted and formatted unopened units and a conversion error.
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
end program alloc_results
"#
    .replace("@OPEN_FILE@", &dir.path("open_status.txt"));
    assert_eq!(run_all(&src), 277);
}

const INTENT_OUT_AND_PARENTHESIZED_ACTUALS: &str = r#"
module c_exports
  use iso_c_binding
  implicit none
  integer, save :: c_sub_hits = 0
contains
  integer(c_int) function c_add_impl(a, b) bind(c, name="bind_c_add")
    integer(c_int) :: a, b
    c_add_impl = a + b + 10
  end function c_add_impl

  subroutine c_sub_impl(x) bind(c, name="bind_c_sub")
    integer(c_int) :: x
    c_sub_hits = c_sub_hits + x
  end subroutine c_sub_impl
end module c_exports

integer function ext_f(x)
  implicit none
  integer, intent(in) :: x
  ext_f = x * 3 + 1
end function ext_f

integer function ext_g(x)
  implicit none
  integer, intent(in) :: x
  ext_g = x * 5 + 2
end function ext_g

module arg_mod
  implicit none

  type :: pt
    integer :: x, y
  end type pt

  type :: def_pt
    integer :: x = 77
    integer, allocatable :: v(:)
  end type def_pt

  type :: box_i
    integer, allocatable :: v
  end type box_i

  type :: box_c5
    character(len=5), allocatable :: s
  end type box_c5

  type :: box_def
    character(len=:), allocatable :: s
  end type box_def

  type :: box_d
    type(def_pt), allocatable :: d
  end type box_d

  type :: cell
    integer :: v = -1
  end type cell

  type :: holder
    integer :: v = -1
  end type holder

  type :: aholder
    integer :: v = -1
  end type aholder

  interface assignment(=)
    module procedure assign_cell_elem, assign_holder_arr, assign_aholder_alloc
  end interface assignment(=)

contains
  ! LEN of an assumed-size CHARACTER array.
  integer function char_assumed_len(s)
    character(len=*), intent(in) :: s(*)
    char_assumed_len = len(s)
  end function char_assumed_len

  ! Scalar ALLOCATABLE derived result without allocatable components.
  function make_pt(ok) result(r)
    logical, intent(in) :: ok
    type(pt), allocatable :: r
    if (ok) then
      allocate(r)
      r = pt(10, 20)
    end if
  end function make_pt

  subroutine read_pt(p, out)
    type(pt), intent(in) :: p
    integer, intent(out) :: out
    out = p%x + p%y
  end subroutine read_pt

  integer function check_opt_pt(p)
    type(pt), optional, intent(in) :: p
    if (present(p)) then
      check_opt_pt = p%x * 100 + p%y
    else
      check_opt_pt = -11
    end if
  end function check_opt_pt

  ! Elemental and non-elemental defined assignments in FORALL.
  elemental subroutine assign_cell_elem(lhs, rhs)
    type(cell), intent(out) :: lhs
    integer, optional, intent(in) :: rhs
    if (present(rhs)) then
      lhs%v = rhs + 1
    else
      lhs%v = 99
    end if
  end subroutine assign_cell_elem

  pure subroutine assign_holder_arr(lhs, rhs)
    type(holder), intent(out) :: lhs
    integer, optional, intent(in) :: rhs(:)
    if (present(rhs)) then
      lhs%v = sum(rhs)
    else
      lhs%v = 77
    end if
  end subroutine assign_holder_arr

  pure subroutine assign_aholder_alloc(lhs, rhs)
    type(aholder), intent(out) :: lhs
    integer, pointer, intent(in) :: rhs(:)
    if (associated(rhs)) then
      lhs%v = 100
    else
      lhs%v = 55
    end if
  end subroutine assign_aholder_alloc

  ! Scalar ALLOCATABLE components and results.
  function make_box_i(ok) result(b)
    logical, intent(in) :: ok
    type(box_i) :: b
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
    type(def_pt), allocatable :: r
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

  ! TRANSPOSE copied into an assumed-shape INTENT(INOUT) dummy.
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

  ! INTENT(OUT) deallocation and default initialization on entry.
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
    type(def_pt), intent(out) :: d
    logical, intent(out) :: was_alloc
    was_alloc = allocated(d%v)
  end subroutine reset_derived_scalar

  subroutine reset_derived_arr(da, any_alloc, sum_x)
    type(def_pt), intent(out) :: da(:)
    logical, intent(out) :: any_alloc
    integer, intent(out) :: sum_x
    any_alloc = allocated(da(1)%v) .or. allocated(da(2)%v)
    sum_x = da(1)%x + da(2)%x
  end subroutine reset_derived_arr

  subroutine reset_derived_exp(da, any_alloc, sum_x)
    type(def_pt), intent(out) :: da(2)
    logical, intent(out) :: any_alloc
    integer, intent(out) :: sum_x
    any_alloc = allocated(da(1)%v) .or. allocated(da(2)%v)
    sum_x = da(1)%x + da(2)%x
  end subroutine reset_derived_exp

  ! Parenthesized actual arguments do not alias their dummies.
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
    type(def_pt), intent(inout) :: dst
    type(def_pt), intent(in) :: src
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
end module arg_mod

program arg_semantics
  use ieee_arithmetic
  use c_exports
  use arg_mod
  implicit none

  integer :: ext_f(4), ext_g_val, sin(3)
  integer, parameter :: ext_g = 10
  integer, external, bind(c, name="bind_c_add") :: c_add
  procedure(), bind(c, name="bind_c_sub") :: c_sub
  character(len=6) :: ch_arr(2)
  logical(1) :: l1a(2), l1b(2), l1m(2, 2)
  logical(8) :: l8a(2)
  real :: rx
  integer :: s, i, st, nseed, ios, err_cnt, mat(2, 2), a3(3), u
  integer, allocatable :: a_unalloc(:), a_alloc(:), s_arr(:), s_scal
  integer, pointer :: p_arr(:) => null()
  type(cell) :: cells(3)
  integer :: idx(2)
  type(holder) :: holders(2)
  type(aholder) :: aholders(2)
  type(box_i) :: bi
  type(box_c5) :: bc5
  type(box_def) :: bdef
  type(box_d) :: bd
  type(def_pt) :: dp, dpa(2)
  type(pt) :: pt_rd
  real(8) :: r1, r2, r3, r4
  real :: rf
  logical :: lg, flag
  complex :: cz
  character(len=4) :: c4
  character(len=32) :: buf

  ! 1. LEN of an assumed-size CHARACTER array.
  ch_arr = 'abcdef'
  if (char_assumed_len(ch_arr) /= 6) stop 1

  ! 2. BLOCK EXTERNAL and INTRINSIC hide outer arrays and a PARAMETER.
  ext_f = 42
  sin = 99
  block
    integer, external :: ext_f, ext_g
    intrinsic :: sin
    if (ext_f(4) /= 13) stop 2
    if (ext_g(4) /= 22) stop 3
    if (abs(sin(0.0)) > 1.0e-6) stop 4
  end block
  if (ext_f(1) /= 42 .or. ext_g /= 10 .or. sin(1) /= 99) stop 5

  ! 3. IEEE_SUPPORT_* with expression arguments.
  rx = 1.0
  if (.not. ieee_support_nan(cos(rx))) stop 6
  if (.not. ieee_support_inf(rx + 2.0)) stop 7

  ! 4. Local and BLOCK EXTERNAL with BIND(C), and PROCEDURE() with BIND(C).
  if (c_add(3, 4) /= 17) stop 8
  call c_sub(5)
  block
    integer, external, bind(c, name="bind_c_add") :: blk_add
    if (blk_add(1, 2) /= 13) stop 9
  end block
  if (c_sub_hits /= 5) stop 10

  ! 5. Result kind of DOT_PRODUCT and MATMUL on LOGICAL operands.
  l1a = [.true._1, .false._1]
  l1b = [.true._1, .true._1]
  l1m = reshape([.true._1, .false._1, .false._1, .true._1], [2, 2])
  l8a = [.true._8, .true._8]
  if (kind(dot_product(l1a, l1b)) /= 1 .or. .not. dot_product(l1a, l1b)) stop 11
  if (kind(matmul(l1m, l1a)) /= 1) stop 12
  if (kind(dot_product(l1a, l8a)) /= 8) stop 13

  ! 6. Structure constructor omitting defaulted and allocatable components.
  dp = def_pt()
  if (dp%x /= 77 .or. allocated(dp%v)) stop 14

  ! 7. Scalar ALLOCATABLE derived result without allocatable components.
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

  ! 8. FORALL with a vector-subscripted left side and an unallocated array right side.
  idx = [3, 1]
  forall (i = 1:1)
    cells(idx) = a_unalloc
  end forall
  if (cells(1)%v /= 99 .or. cells(2)%v /= -1 .or. cells(3)%v /= 99) stop 20

  ! 9. FORALL non-elemental defined assignment with absent OPTIONAL and NULL() right sides.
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

  ! 10. Unallocated scalar ALLOCATABLE component of a function result passed to OPTIONAL.
  if (check_opt_int(make_box_i(.false.)%v) /= -7) stop 24
  if (check_opt_int(make_box_i(.true.)%v) /= 42) stop 25
  if (check_opt_int(box_i(null())%v) /= -7) stop 26

  ! 11. Structure constructor of a scalar ALLOCATABLE component from an ALLOCATABLE result.
  bi = box_i(make_int_a(.false., 9))
  if (allocated(bi%v)) stop 27
  bi = box_i(make_int_a(.true., 9))
  if (.not. allocated(bi%v) .or. bi%v /= 9) stop 28
  bc5 = box_c5(make_c5_a(.false.))
  if (allocated(bc5%s)) stop 29
  bc5 = box_c5(make_c5_a(.true.))
  if (.not. allocated(bc5%s) .or. bc5%s /= 'hello') stop 30
  bdef = box_def(make_def_a(.false.))
  if (allocated(bdef%s)) stop 31
  bdef = box_def(make_def_a(.true.))
  if (.not. allocated(bdef%s) .or. bdef%s /= 'world') stop 32
  bd = box_d(make_def_pt_a(.false.))
  if (allocated(bd%d)) stop 33
  bd = box_d(make_def_pt_a(.true.))
  if (.not. allocated(bd%d) .or. bd%d%x /= 88 .or. sum(bd%d%v) /= 9) stop 34

  ! 12. READ ERR= and IOSTAT= for invalid REAL, LOGICAL, and COMPLEX input.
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

  ! 13. TRANSPOSE has value semantics.
  mat = reshape([1, 2, 3, 4], [2, 2])
  call copy_mat(mat, transpose(mat))
  if (any(mat /= reshape([1, 3, 2, 4], [2, 2]))) stop 42

  ! 14. RANDOM_SEED GET and PUT reproduce the sequence (default INTEGER seed).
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

  ! 15. INTENT(OUT) deallocation and derived default initialization on entry.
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

  ! 16. Parenthesized actual arguments do not alias (scalar, arrays, character, derived, elemental).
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
end program arg_semantics
"#;

#[test]
#[cfg(feature = "std")]
fn intent_out_deallocation_and_parenthesized_actual_arguments() {
    assert_eq!(run_all(INTENT_OUT_AND_PARENTHESIZED_ACTUALS), 288);
}

#[test]
#[cfg(feature = "std")]
fn value_optional_dummies_with_absent_and_unallocated_actuals() {
    assert_eq!(
        run_all(
            r#"
module opt_mod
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
end module opt_mod

program value_optional
  use opt_mod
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

  ! 1. FORALL assignment to ALLOCATABLE components of another type keeps the right side's bounds.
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

  ! 2. Converted VALUE OPTIONAL actuals: absent, unallocated, or disassociated versus present.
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

  ! 3. Generic resolution by the number of alternate returns.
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

  ! 4. Character pointer association, specific intrinsic target, READ ERR= out of BLOCK.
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
end program value_optional
"#
        ),
        311
    );
}

#[test]
#[cfg(feature = "std")]
fn alternate_return_generics_and_defined_assignment_in_forall() {
    assert_eq!(
        run_all(
            r#"
integer function ext_sum(a)
  implicit none
  integer, intent(in) :: a(:)
  ext_sum = sum(a) + size(a) * 10
end function ext_sum

subroutine blk_add(x, y)
  implicit none
  integer, intent(in) :: x
  integer, intent(out) :: y
  y = x * 3 + 1
end subroutine blk_add

module alt_mod
  use ieee_arithmetic
  implicit none
  type :: box
    integer :: v = -1
    integer :: clen = -1
  end type
  interface my_gen
    integer function ext_sum(a)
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
    type(box), intent(out) :: lhs
    integer, intent(in), optional :: rhs
    if (present(rhs)) then
      lhs%v = rhs + 10
    else
      lhs%v = 0
    end if
    lhs%clen = 0
  end subroutine

  subroutine assign_box_arr_opt(lhs, rhs)
    type(box), intent(out) :: lhs
    integer, intent(in), optional :: rhs(:)
    if (present(rhs)) then
      lhs%v = sum(rhs) + size(rhs) * 100
    else
      lhs%v = -7
    end if
    lhs%clen = 0
  end subroutine

  subroutine assign_box_ptr_opt(lhs, rhs)
    type(box), intent(out) :: lhs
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
    type(box), intent(out) :: lhs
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
    type(box), intent(inout) :: a(2)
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
    type(box), intent(inout) :: a(2)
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
    type(box), intent(inout) :: a(2, 2)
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
end module alt_mod

program alt_generics
  use alt_mod
  use ieee_arithmetic
  implicit none
  type(box) :: a(2), a2(2, 2)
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

  ! 1. Generic resolution by the position of the alternate return.
  hit = 0
  call alt_pos_gen(5, *101, out)
  stop 30
101 hit = hit + 1
  if (out /= 105) stop 31
  call alt_pos_gen(*102, 5, out)
  stop 32
102 hit = hit + 2
  if (out /= 205 .or. hit /= 3) stop 33

  ! 2. Direct reference to a specific procedure of a generic INTERFACE.
  arr = [1, 2, 3]
  if (ext_sum(arr) /= 36 .or. my_gen(arr) /= 36) stop 34

  ! 3. Interface body referenced by a BLOCK generic INTERFACE before it.
  bv = 0
  block
    interface g_blk
      procedure :: blk_add
    end interface
    interface
      subroutine blk_add(x, y)
        integer, intent(in) :: x
        integer, intent(out) :: y
      end subroutine
    end interface
    call g_blk(10, bv)
    if (bv /= 31) stop 35
    call blk_add(4, bv)
    if (bv /= 13) stop 36
  end block

  ! 4. Function with a procedure pointer RESULT.
  fp => get_fp()
  if (abs(fp() - 7.0) > 1.0e-6) stop 37

  ! 5. FORALL defined assignment with absent and present OPTIONAL right sides.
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

  ! 6. CHARACTER ALLOCATABLE and POINTER actuals to CHARACTER(len=:), POINTER, INTENT(IN).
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

  ! 7. MAXVAL and MINVAL on REAL(4) and REAL(8) arrays with infinities (whole, DIM, masked).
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
end program alt_generics
"#
        ),
        320
    );
}

#[test]
#[cfg(feature = "std")]
fn function_result_specifications_and_hidden_statement_functions() {
    assert_eq!(
        run_all(
            r#"
module m_hdr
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

subroutine f77_bump(x)
  integer :: x
  x = x + 100
end subroutine

program result_specs
  use m_hdr
  integer :: i, n, out_k1, out_k2, out_k3, arr(3)
  integer :: a_vec(4), b_vec(4), slice_res(3)
  type :: tv
    integer :: x
  end type
  type(tv) :: v
  real(8) :: rv(3), s1, s2, s3, s4
  character(len=10) :: cs
  external :: f77_bump

  ! Host statement function i(n) is hidden by an internal dummy, result, and SAVE variable,
  ! and by the dummy i of statement function sf2.
  i(n) = n + 1
  sf2(i) = i * 3

  ! Function result DIMENSION, TARGET, and kind specified after the header.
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

  ! Parenthesized subscript, section of an expression, copy-in of (v)%x to an external.
  arr = [1, 2, 3]
  arr((1)) = 77
  if (arr(1) /= 77) stop 6
  a_vec = [1, 2, 3, 4]
  b_vec = [10, 20, 30, 40]
  slice_res = (a_vec + b_vec)(2:4)
  if (any(slice_res /= [22, 33, 44])) stop 7
  v%x = 5
  call f77_bump((v)%x)
  if (v%x /= 5) stop 8

  ! Statement function names hidden in contained procedures.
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
end program result_specs
"#
        ),
        430
    );
}

#[test]
#[cfg(feature = "std")]
fn host_entities_hidden_in_contained_procedures_and_blocks() {
    let src = r#"
module m_rec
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
end module m_rec

real function ext_f(x)
  real, intent(in) :: x
  ext_f = x * 3.0 + 0.5
end function ext_f

integer function proc_fn(n)
  integer, intent(in) :: n
  proc_fn = n * 4 + 3
end function proc_fn

module m_ext_shadow
  integer(8) :: ext_f = 42_8
contains
  subroutine caller_ext(res)
    real, intent(out) :: res
    external :: ext_f
    res = ext_f(2.0)
  end subroutine caller_ext
end module m_ext_shadow

module m_gen_proc
  implicit none
  abstract interface
    integer function int_unary(n)
      integer, intent(in) :: n
    end function int_unary
  end interface
  procedure(int_unary) :: proc_fn
  interface generic_proc
    procedure :: proc_fn
  end interface generic_proc
end module m_gen_proc

module m_imp_mod
  integer :: eq_a
  equivalence (eq_a, eq_b)
  data k_imp / 42 /
  save :: s_imp
end module m_imp_mod

module m_attr_shadow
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
end module m_attr_shadow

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
  procedure(int_u) :: proc_fn
  interface loc_gen
    procedure :: proc_fn
  end interface loc_gen
  integer, intent(out) :: out_v
  out_v = loc_gen(6)
end subroutine check_proc_level_gen_proc

program host_shadowing
  use m_rec, only: show_node
  use m_ext_shadow, only: caller_ext
  use m_gen_proc, only: generic_proc
  use m_imp_mod
  use m_attr_shadow, only: test_dim_shadow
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

  ! 1. Recursive SEQUENCE derived type declared in two scopes, through a generic INTERFACE.
  n1%val = 10
  n2%val = 32
  n1%next => n2
  if (show_node(n1) /= 42) stop 1

  ! 2. EXTERNAL in a module procedure hides the module variable of the same name.
  call caller_ext(rv)
  if (abs(rv - 6.5) > 1.0e-5) stop 2

  ! 3. DATA in a BLOCK declares a scalar construct entity that hides the host array.
  arr = [1.0, 2.0, 3.0]
  call check_blk_dim_data(arr, bv)
  if (abs(bv - 42.5) > 1.0e-5) stop 3

  ! 4 & 7. A RESULT variable and a statement function hide host variables of the same names.
  call check_res_and_sf(fv, sfv)
  if (abs(fv - 5.0) > 1.0e-5 .or. abs(sfv - 2.5) > 1.0e-5) stop 4

  ! 5. Result kinds of contained functions declared from names that hide host TARGET and DIMENSION entities.
  call check_target_host_abi(r8t)
  call test_dim_shadow(r8a)
  if (abs(r8t - 3.25d0) > 1.0d-9 .or. abs(r8a - 3.25d0) > 1.0d-9) stop 5

  ! 6. A generic INTERFACE `PROCEDURE :: p` resolves `PROCEDURE(iface) :: p` (module and procedure).
  if (generic_proc(5) /= 23) stop 6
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
end program host_shadowing
"#;
    assert_eq!(run_all(src), 131);
}

#[test]
#[cfg(feature = "std")]
fn derived_function_results_and_optional_elemental_actuals() {
    let src = r#"
module m_temps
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
end module m_temps

program temps
  use m_temps
  implicit none
  integer :: iter, tv, sv, trv, u, rd_v, i, j, k, slen
  integer :: a(4), o1(4), o2(4), o3(4), o4(4), oa(4), tri1(3, 3), tri2(3, 3)
  type(wrap_t) :: warr(2), w1, w2, w3
  type(cwrap_t) :: carr(2), cw1
  type(bitem_t) :: ba(3)
  character(len=3) :: sa(3)
  procedure(bound_fn), pointer :: fp

  ! 1. Components of derived function results as nested references, actuals, TRANSFER sources, and output items.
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

  ! 2. WHERE evaluates elemental references only where the mask is true: host variable, absent and present optional, defined assignment.
  a = [0, 2, 0, 5]
  call test_where_all(a, o1, o2, o3, o4)
  if (any(o1 /= [-1, 12, -1, 9])) stop 6
  if (any(o2 /= [-1, 105, -1, 102])) stop 7
  if (any(o3 /= [-1, 6, -1, 3])) stop 8
  if (any(o4 /= [-1, 105, -1, 102])) stop 9
  call test_where_all(a, o1, o2, o3, o4, 20)
  if (any(o4 /= [-1, 25, -1, 22])) stop 10

  ! 3. Optional elemental actuals that alias the INTENT(INOUT) array (numeric, derived with allocatable, character, absent).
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

  ! 4. Allocatable component references in structure constructors and actuals evaluate their subscripts once.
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

  ! 5. Nested triangular FORALL with an implied-DO bound and a procedure pointer bound on the outer index.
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
end program temps
"#;
    assert_eq!(run_all(src), 132);
}

#[test]
#[cfg(feature = "std")]
fn null_and_unallocated_actuals_to_optional_dummies() {
    let src = r#"
module m_optional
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
end module m_optional

program optional_actuals
  use m_optional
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

  ! A structure constructor with C_NULL_PTR gives a null TYPE(C_PTR) component.
  cb = cbox(c_null_ptr)
  if (c_associated(cb%cp)) stop 1

  ! ASSOCIATED(proc_ptr, target_proc).
  if (associated(fp, inc1)) stop 2
  fp => inc1
  if (.not. associated(fp, inc1) .or. associated(fp, inc2)) stop 3

  ! KIND of an implied-DO array constructor and LEN of a constructor of mixed-length items.
  if (k_imp /= 8 .or. k_do /= 8 .or. l_ac /= 5) stop 4

  ! WHERE with unallocated ALLOCATABLE and NULL() optional actuals in elemental references.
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

  ! Vector subscripts that alias the array they define: assignment, WHERE, elemental call, MVBITS, and READ.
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

  ! NULL() to nonpointer OPTIONAL dummies is absent (scalar, array, character pair, elemental)
  ! while c_null_ptr still counts as PRESENT.
  if (opt_scal_fn(null()) /= -11) stop 14
  if (opt_arr_fn(null()) /= -22) stop 15
  if (opt_char_pair(null(), 'hello') /= 5) stop 16
  if (opt_char_pair('ab', 'hello') /= 205) stop 17
  out4 = add_opt([1, 2, 3, 4], null())
  if (any(out4 /= [10, 20, 30, 40])) stop 18
  if (opt_cptr_fn(c_null_ptr) /= 1 .or. opt_cptr_fn(null()) /= 0) stop 19

  ! Unallocated ALLOCATABLE to an OPTIONAL assumed-shape dummy through a procedure pointer.
  fp_opt => opt_arr_fn
  if (fp_opt(u_arr) /= -22) stop 20
  allocate(u_arr(2))
  u_arr = [7, 8]
  if (fp_opt(u_arr) /= 15) stop 21
  deallocate(u_arr)

  ! An absent OPTIONAL procedure pointer dummy forwarded to an OPTIONAL dummy procedure.
  if (fwd_opt_pptr() /= -33) stop 22
  if (fwd_opt_pptr(fp) /= 11) stop 23

  ! Unallocated CHARACTER ALLOCATABLE arrays of constant and dynamic length as MOLD=,
  ! and MOLD= naming an object of the same ALLOCATE.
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
end program optional_actuals
"#;
    assert_eq!(run_all(src), 233);
}

#[test]
#[cfg(feature = "std")]
fn defined_assignment_in_forall_and_move_alloc_within_one_object() {
    let src = r#"
module m_forall_assign
  implicit none
  type :: box
    integer :: tag = 0
    integer, allocatable :: v(:)
  end type box

  type :: opt_box
    integer, allocatable :: val
    type(box), allocatable :: sub
  end type opt_box

  type :: node
    integer :: val = 0
    type(node), allocatable :: next
  end type node

  type :: cell
    integer :: n = 0
  end type cell

  type :: grid_row
    integer :: vals(3) = 0
  end type grid_row

  type :: slot
    integer :: flag = 0
    integer :: sumv = 0
  end type slot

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
  ! ELEMENTAL defined assignment with a VALUE derived dummy (allocatable component) and a VALUE REAL(4) dummy.
  elemental subroutine assign_box_val(lhs, rhs)
    type(box), intent(out) :: lhs
    type(box), value :: rhs
    lhs%tag = rhs%tag + 50
    if (allocated(rhs%v)) then
      allocate(lhs%v(size(rhs%v)))
      lhs%v = rhs%v + 1
    end if
  end subroutine assign_box_val

  elemental subroutine assign_box_f32(lhs, rhs)
    type(box), intent(out) :: lhs
    real(4), value :: rhs
    lhs%tag = int(rhs * 10.0_4)
  end subroutine assign_box_f32

  ! Nonelemental defined assignment with scalar LHS and 1D array RHS.
  subroutine assign_cell_from_arr(lhs, rhs)
    type(cell), intent(out) :: lhs
    integer, intent(in) :: rhs(:)
    lhs%n = sum(rhs)
  end subroutine assign_cell_from_arr

  ! Nonelemental defined assignment with explicit-shape 1D dummies (copy-in/copy-out).
  subroutine assign_arr_expl(lhs, rhs)
    type(grid_row), intent(inout) :: lhs(2)
    integer, intent(in) :: rhs(3)
    lhs(1)%vals = rhs
    lhs(2)%vals = rhs * 2
  end subroutine assign_arr_expl

  ! Nonelemental defined assignment with POINTER, INTENT(IN) scalar and array RHS.
  subroutine assign_slot_ptr_scal(lhs, rhs)
    type(slot), intent(out) :: lhs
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
    type(slot), intent(out) :: lhs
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
    type(slot), intent(out) :: lhs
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
    type(box) :: b
    b%tag = k * 10
    allocate(b%v(2))
    b%v = [k, k + 1]
  end function make_box

  function make_opt_box(fill) result(ob)
    logical, intent(in) :: fill
    type(opt_box) :: ob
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
    type(box), intent(in), optional :: b
    if (present(b)) then
      read_opt_box = b%tag + sum(b%v)
    else
      read_opt_box = -22
    end if
  end function read_opt_box

  ! The target of a POINTER, INTENT(IN) dummy is definable; an INTENT(IN), TARGET dummy may be a pointer target.
  subroutine mutate_ptr_intent_in(p, mat, acc)
    integer, pointer, intent(in) :: p
    integer, target, intent(in) :: mat(2, 3)
    integer, intent(out) :: acc
    integer, pointer :: row(:)
    integer, allocatable :: tmp(:)
    character(len=24) :: buf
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

  ! A BLOCK-local DATA variable may hide the function result name.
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
end module m_forall_assign

program forall_assign
  use m_forall_assign
  implicit none
  integer, target :: tgt = 0, mat(2, 3), pt_val = 12, pt_arr(3) = [3, 4, 5]
  character(len=4), target :: pt_ch = 'ABCD'
  integer, pointer :: p => null(), np => null(), ap(:) => null(), nap(:) => null()
  character(len=:), pointer :: cp => null(), ncp => null()
  integer :: i, acc, a5(5), b5(5), src6(6)
  real(4) :: f32(3), f32_a(5), f32_b(5)
  type(box) :: bx(3), b_dst(3)
  type(cell) :: cells(2)
  type(grid_row) :: grid(2, 2)
  type(slot) :: slots(2)
  type(node), allocatable :: head
  integer, allocatable :: self_s, self_a(:)

  ! 1. Definitions through a POINTER, INTENT(IN) dummy, a BLOCK hiding the result, MAX with keywords.
  p => tgt
  mat = reshape([1, 4, 2, 5, 3, 6], [2, 3])
  call mutate_ptr_intent_in(p, mat, acc)
  if (tgt /= 77 .or. acc /= 21) stop 4
  if (block_shadow_res(5) /= 5) stop 5
  if (max(a2=9, a1=3, a4=7) /= 9) stop 6

  ! 2. FORALL with elemental defined assignment from VALUE derived, VALUE REAL(4), and derived function results.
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
  ! Elemental defined assignment in FORALL from a section of an array expression.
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

  ! 3. FORALL with nonelemental defined assignment of an array to a scalar, including a section of an array expression.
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

  ! 4. FORALL with nonelemental defined assignment to explicit-shape dummies from strided sections.
  src6 = [1, 2, 3, 4, 5, 6]
  forall (i = 1:2)
    grid(i, :) = (src6 + i)(1:6:2)
  end forall
  if (any(grid(1, 1)%vals /= [2, 4, 6]) .or. any(grid(1, 2)%vals /= [4, 8, 12])) stop 13
  if (any(grid(2, 1)%vals /= [3, 5, 7]) .or. any(grid(2, 2)%vals /= [6, 10, 14])) stop 14

  ! 5. FORALL with nonelemental defined assignment from POINTER, INTENT(IN) scalar and array (associated and null).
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

  ! 6. MOVE_ALLOC(head%next, head) linked-list pop and MOVE_ALLOC(x, x).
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

  ! 7. Unallocated and allocated scalar and derived ALLOCATABLE components of function results to OPTIONAL dummies.
  if (read_opt_int(make_opt_box(.false.)%val) /= -11) stop 26
  if (read_opt_int(make_opt_box(.true.)%val) /= 88) stop 27
  if (read_opt_box(make_opt_box(.false.)%sub) /= -22) stop 28
  if (read_opt_box(make_opt_box(.true.)%sub) /= 110) stop 29

  stop 255
end program forall_assign
"#;
    assert_eq!(run_all(src), 255);
}

#[test]
#[cfg(feature = "std")]
fn intent_in_explicit_shape_actuals_and_optional_character_results() {
    let src = r#"
module m_copy_in
  implicit none
  type :: box
    integer, allocatable :: v(:)
  end type box

  type :: lb_cell
    integer :: lb = 0
    integer :: ub = 0
  end type lb_cell

  type :: ptr_cell
    integer :: lb = 0
    integer :: ub = 0
  end type ptr_cell

  abstract interface
    integer function unary_fn(x)
      integer, intent(in) :: x
    end function unary_fn
  end interface

  interface assignment(=)
    module procedure assign_lb_alloc
    module procedure assign_lb_ptr
  end interface
contains
  pure subroutine assign_lb_alloc(lhs, rhs)
    type(lb_cell), intent(out) :: lhs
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
    type(ptr_cell), intent(out) :: lhs
    integer, pointer, intent(in) :: rhs(:)
    if (associated(rhs)) then
      lhs%lb = lbound(rhs, 1)
      lhs%ub = ubound(rhs, 1)
    else
      lhs%lb = -88
      lhs%ub = -88
    end if
  end subroutine assign_lb_ptr

  ! PARAMETER array forwarded through INTENT(IN) assumed-shape -> INTENT(IN) explicit-shape.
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

  ! TARGET derived array section to an INTENT(IN) explicit-shape dummy is not copied out.
  subroutine inner_box_in(y, out_sum)
    type(box), intent(in) :: y(2)
    integer, intent(out) :: out_sum
    out_sum = sum(y(1)%v) + sum(y(2)%v)
  end subroutine inner_box_in

  ! Unallocated, zero-length, and nonempty deferred and dynamic CHARACTER results to OPTIONAL dummies.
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
end module m_copy_in

program copy_in
  use m_copy_in
  implicit none
  integer, parameter :: c_ro(3) = [10, 20, 30]
  ! Constant MAX with keywords and the specific names DMAX1, AMAX0, and MAX1.
  integer, parameter :: p_max_kw = max(a2=9, a1=3, a3=7)
  real(8), parameter :: p_dmax = dmax1(1.0_8, 2.0_8)
  real(4), parameter :: p_amax0 = amax0(1, 5)
  integer, parameter :: p_max1 = max1(1.9, 3.7)

  type(box), target :: boxes(2)
  integer, pointer :: ptr(:) => null()
  integer, target :: t_arr(-4:-2)
  type(lb_cell) :: cells(2)
  type(ptr_cell) :: pcells(1)
  character(len=:), allocatable :: ca(:)
  integer :: s, n, i

  ! 1. Constant MAX and its specific names.
  if (p_max_kw /= 9 .or. abs(p_dmax - 2.0_8) > 1.0e-12_8) stop 1
  if (abs(p_amax0 - 5.0_4) > 1.0e-6_4 .or. p_max1 /= 3) stop 2

  ! 2. PARAMETER array -> INTENT(IN) assumed-shape -> INTENT(IN) explicit-shape.
  call outer_ro(c_ro, s)
  if (s /= 60) stop 3

  ! 3. TARGET derived array section -> INTENT(IN) explicit-shape keeps pointer association and data.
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

  ! 4. FORALL defined assignment keeps a lower bound other than 1 of ALLOCATABLE and POINTER array RHS.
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

  ! 5. Unallocated and allocated deferred and dynamic CHARACTER results to OPTIONAL dummies.
  if (check_opt_char(make_def_char(0)) /= -1) stop 9
  if (check_opt_char(make_def_char(1)) /= 100) stop 10
  if (check_opt_char(make_def_char(2)) /= 102) stop 11
  if (check_opt_char(make_dyn_char(5, .false.)) /= -1) stop 12
  if (check_opt_char(make_dyn_char(5, .true.)) /= 105) stop 13

  ! 6. [character(len=n) :: ...] of dynamic length (nonempty and empty).
  n = 5
  ca = [character(len=n) :: 'ab', 'wxyz123']
  if (size(ca) /= 2 .or. len(ca) /= 5) stop 14
  if (ca(1) /= 'ab   ' .or. ca(2) /= 'wxyz1') stop 15
  ca = [character(len=n) ::]
  if (size(ca) /= 0 .or. len(ca) /= 5) stop 16

  ! 7. PROCEDURE pointer declared in a BLOCK.
  block
    procedure(unary_fn), pointer :: fp => null()
    if (associated(fp)) stop 17
    fp => add_ten
    if (.not. associated(fp) .or. fp(7) /= 17) stop 18
  end block

  stop 266
end program copy_in
"#;
    assert_eq!(run_all(src), 266);
}

/// The name of a contained procedure is no global identifier, so every call of
/// it is in its unit: one with a single call is a part of its host once
/// optimized, and no copy of it stays.
#[test]
#[cfg(all(feature = "optimizer", feature = "std"))]
fn a_contained_procedure_with_one_call_is_a_part_of_its_host() {
    let src = r#"
real(8) function settled(steps)
  implicit none
  integer, intent(in) :: steps
  real(8) :: x(8), v(8)
  integer :: s, i
  do i = 1, 8
    x(i) = i
    v(i) = 9 - i
  end do
  do s = 1, steps
    call advance(0.01d0)
  end do
  settled = dot_product(x, v)
contains
  subroutine advance(dt)
    real(8), intent(in) :: dt
    integer :: i, j
    real(8) :: d, m
    do i = 1, 8
      do j = i + 1, 8
        d = x(i) - x(j)
        m = dt / (d * d + 1.0d0)
        v(i) = v(i) - d * m
        v(j) = v(j) + d * m
      end do
    end do
    do i = 1, 8
      x(i) = x(i) + dt * v(i)
      if (x(i) > 9.0d0) then
        x(i) = 18.0d0 - x(i)
        v(i) = -v(i)
      end if
    end do
  end subroutine advance
end function settled

program p
  implicit none
  real(8), external :: settled
  if (abs(settled(10) - 138.453367262339924d0) > 1.0d-12) stop 1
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
        let native = crate::NativeOptions {
            output_kind: crate::OutputKind::Relocatable,
            ..crate::NativeOptions::new().with_optimize()
        };
        let object = crate::emit_native_with_options(&prog, target, native).unwrap();
        let names = |name: &str| object.windows(name.len()).any(|w| w == name.as_bytes());
        assert!(names("settled_") && !names("advance"), "{target:?}");
    }
}

/// The table that a host passes to a contained procedure holds the addresses of
/// its variables, which stay where they are while the procedure runs. The
/// length of a deferred-length variable may change and is no part of it.
#[test]
#[cfg(feature = "linker")]
fn the_addresses_of_host_variables_are_read_at_the_entry() {
    use crate::badc_codegen::ir::{Inst, LoadKind};
    let src = r#"
program p
  implicit none
  integer :: a(100), b(100)
  character(:), allocatable :: s
  a = 1
  b = 2
  s = 'ab'
  call add(100)
  if (sum(b) /= 300) stop 1
  call grow
  if (s /= 'abab' .or. len(s) /= 4) stop 2
  stop 42
contains
  subroutine add(m)
    integer, intent(in) :: m
    integer :: i
    do i = 1, m
      b(i) = b(i) + a(i)
    end do
  end subroutine
  subroutine grow
    s = s // s
    if (len(s) /= 4) stop 3
  end subroutine
end program
"#;
    assert_eq!(run_all(src), 42);
    let prog = compile_source(src).unwrap();
    let funcs = crate::badc_codegen::ssa::bodies::prebuilt(&prog);
    let f = funcs.iter().find(|f| f.name.ends_with("_add")).unwrap();
    let words: Vec<u32> = (0..f.insts.len() as u32)
        .filter(|&v| {
            matches!(
                f.insts[v as usize],
                Inst::Load {
                    kind: LoadKind::I64,
                    ..
                }
            )
        })
        .collect();
    assert_eq!(words.len(), 4);
    let entry = &f.blocks[0].inst_range;
    assert!(words.iter().all(|v| entry.contains(v)));
}

/// `ALLOCATE` of a small object takes a block and fills it with zeros, which
/// the stores to the object replace; an array comes from `calloc`.
#[test]
#[cfg(feature = "linker")]
fn a_small_object_is_allocated_without_calloc() {
    let source = |object: &str, bounds: &str| {
        format!(
            r#"
module m
  implicit none
  type node
    integer :: a, b
    type(node), pointer :: next => null()
    integer, allocatable :: list(:)
  end type
  {object}, pointer :: head{bounds}
end module
program p
  use m
  implicit none
  allocate(head{size})
  if (.not. associated(head)) stop 1
  stop 42
end program
"#,
            size = if bounds.is_empty() { "" } else { "(4)" },
        )
    };
    for (object, bounds, called, other) in [
        ("type(node)", "", "malloc", "calloc"),
        ("real(8)", "", "malloc", "calloc"),
        ("real(8)", "(:)", "calloc", "malloc"),
    ] {
        let src = source(object, bounds);
        assert_eq!(run_all(&src), 42, "{src}");
        let prog = compile_source(&src).unwrap();
        let native = crate::NativeOptions {
            output_kind: crate::OutputKind::Relocatable,
            ..crate::NativeOptions::new().with_optimize()
        };
        let target = crate::Target::LinuxX64;
        let code = crate::emit_native_with_options(&prog, target, native).unwrap();
        let names = |name: &str| {
            let name = format!("\0{name}\0");
            code.windows(name.len()).any(|w| w == name.as_bytes())
        };
        assert!(names(called) && !names(other), "{src}");
    }
    let src = r#"
program p
  implicit none
  type node
    integer :: a = 5, b
    type(node), pointer :: next => null()
    integer, allocatable :: list(:)
  end type
  type(node), pointer :: head
  integer :: i
  do i = 1, 100
    allocate(head)
    if (head%a /= 5 .or. associated(head%next) .or. allocated(head%list)) stop 1
    head%a = i
    allocate(head%list(i))
    head%next => head
    deallocate(head%list)
    deallocate(head)
  end do
  stop 42
end program
"#;
    assert_eq!(run_all(src), 42);
}
