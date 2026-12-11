//! Adversarial regression tests (Rounds 13-20) for the Fortran 90/77 frontend.

use super::*;
use alloc::string::String;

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
