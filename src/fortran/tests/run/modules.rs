//! Modules, USE renames and ONLY, host association, and submodules.

use super::*;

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

/// A submodule's `decls` share storage that `member` is written and read
/// through at run-time indices `1..=n`, with a variable declared after it set
/// first: the stop code is the sum read back over 10, or 99 if the variable
/// changed.
#[cfg(feature = "std")]
fn shared_storage(decls: &str, member: &str, n: u32) -> String {
    format!(
        r#"
module st_parent
  implicit none
  interface
    module subroutine st_put(i, v)
      integer, intent(in) :: i, v
    end subroutine st_put
    module integer function st_get(i)
      integer, intent(in) :: i
    end function st_get
    module integer function st_after()
    end function st_after
  end interface
end module st_parent

submodule (st_parent) st_sub
  implicit none
{decls}
  integer :: after
contains
  module procedure st_put
    if (i == 1) after = 5
    {member}(i) = v
  end procedure st_put
  module procedure st_get
    st_get = {member}(i)
  end procedure st_get
  module procedure st_after
    st_after = after
  end procedure st_after
end submodule st_sub

program st_main
  use st_parent
  implicit none
  integer :: k, total
  do k = 1, {n}
    call st_put(k, 10 * k)
  end do
  total = 0
  do k = 1, {n}
    total = total + st_get(k)
  end do
  if (st_after() /= 5) stop 99
  stop total / 10
end program st_main
"#
    )
}

#[test]
#[cfg(feature = "std")]
fn an_equivalence_member_inside_another_starts_no_object() {
    let decls = "  integer :: a(4), b\n  equivalence (a(3), b)";
    assert_eq!(run_all(&shared_storage(decls, "a", 4)), 10);
}

#[test]
#[cfg(feature = "std")]
fn an_equivalence_member_overlapping_another_starts_no_object() {
    let decls = "  integer :: a(4), b(4), c\n  equivalence (a(3), b(1)), (b(4), c)";
    assert_eq!(run_all(&shared_storage(decls, "b", 4)), 10);
}

#[test]
#[cfg(feature = "std")]
fn equivalence_members_at_one_address_span_the_larger() {
    let decls = "  integer :: a(2), b(4), d\n  equivalence (a(1), b(1)), (b(4), d)";
    assert_eq!(run_all(&shared_storage(decls, "b", 4)), 10);
}

#[test]
#[cfg(feature = "std")]
fn a_zero_sized_equivalence_member_starts_no_object() {
    let decls = "  integer :: a(4), z(0)\n  equivalence (a(3), z)";
    assert_eq!(run_all(&shared_storage(decls, "a", 4)), 10);
}

#[test]
#[cfg(feature = "std")]
fn common_members_of_a_submodule_share_its_block() {
    let decls = "  integer :: x(2), y\n  common /st_blk/ x, y";
    assert_eq!(run_all(&shared_storage(decls, "x", 2)), 3);
}

#[test]
#[cfg(feature = "std")]
fn submodule_isolation_block_data_and_host_character_capture() {
    // Submodule-local names stay isolated, BLOCK DATA units coexist, an internal procedure sees the
    // host's assumed-length dummy, BLOCK scopes end, F77 PARAMETER takes LOGICAL and CHARACTER,
    // AINT(KIND=8), COMPLEX == INTEGER, and a non-module interface body keeps implicit typing.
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

program sub_isolation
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
end program sub_isolation
"#;
    assert_eq!(run_all(sema_src), 66);
}

#[test]
#[cfg(feature = "std")]
fn use_shadowing_generics_and_submodule_procedures() {
    let sema_src = r#"
module shadow_mod
  implicit none
  integer, parameter :: shared_v = 77
  integer :: eq_a, eq_b
  equivalence (eq_a, eq_b)
  data eq_a /321/
end module shadow_mod

module gen_mod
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
end module gen_mod

submodule (gen_mod) gen_sub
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
end submodule gen_sub

module def_mod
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
      use shadow_mod
      inner_use = shared_v
    end function inner_use
  end function use_shadows_host
end module def_mod

program use_shadowing
  use shadow_mod
  use gen_mod
  use def_mod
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
end program use_shadowing
"#;
    assert_eq!(run_all(sema_src), 63);
}

#[test]
#[cfg(feature = "std")]
fn kind_conversion_constants_defined_operators_and_submodule_specs() {
    // Kind conversion of constants, SELECTED_REAL_KIND error codes, PARAMETER after the type
    // declaration, module COMMON, defined unary and mixed-type operators, PROCEDURE(iface),
    // BLOCK pointer initialization, ALLOCATE(CHARACTER :: s), and submodule dummy specifications.
    let src_sema = r#"
module m_base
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
  common /base_blk/ m_shared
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
end module m_base

submodule (m_base) m_base_sub
contains
  module procedure sub_sum
    r = sum(a) + len(tag)
  end procedure sub_sum
end submodule m_base_sub

function ext_inc(v) result(r)
  implicit none
  integer, intent(in) :: v
  integer :: r
  r = v + 5
end function ext_inc

program kind_consts
  use m_base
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

  ! BLOCK-scoped automatic array and pointer initialization in a long loop.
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
    common /base_blk/ c_val
    integer :: r
    r = c_val
  end function check_common
end program kind_consts
"#;
    assert_eq!(run_all(src_sema), 83);
}

#[test]
#[cfg(feature = "std")]
fn named_do_concurrent_cycle_and_use_and_host_shadowing() {
    // CYCLE of a named multi-index DO CONCURRENT, host EXTERNAL and INTRINSIC shadowing, explicit
    // USE shadowing, BLOCK default initialization with DATA, and procedure names passed to
    // PROCEDURE, POINTER, INTENT(IN) dummies.
    let src = r#"
module m_defs
  implicit none
  type :: mk
    integer :: v
  end type mk
  type :: box_d
    integer :: v = 99
  end type box_d
  abstract interface
    integer function iop(x)
      integer, intent(in) :: x
    end function iop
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
    procedure(iop), pointer, intent(in) :: fp
    integer, intent(in) :: x
    integer, intent(out) :: out
    out = fp(x)
  end subroutine invoke_ptr

  subroutine bind_ptr_out(fp)
    procedure(iop), pointer, intent(out) :: fp
    fp => add_ten
  end subroutine bind_ptr_out
end module m_defs

module m_var
  implicit none
  integer :: sz_p = 7
end module m_var

module m_param
  implicit none
  integer, parameter :: sz_p = 2
contains
  integer function read_var_shadow()
    use m_var, only: sz_p
    read_var_shadow = sz_p
  end function read_var_shadow
end module m_param

integer function ext_host_fn(x)
  integer, intent(in) :: x
  ext_host_fn = x + 1
end function ext_host_fn

program shadowing
  use m_defs, only: box_d, iop, add_ten, invoke_ptr, bind_ptr_out
  use m_param, only: read_var_shadow
  implicit none
  integer, parameter :: mk = 99
  integer :: fv, i, j, cnt, acc, r1, r2, r3, host_delta
  integer, external :: ext_host_fn
  intrinsic :: sin
  procedure(iop), pointer :: p_out => null()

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
    use m_defs, only: mk, fv
    type(mk) :: t
    t = mk(5)
    child_use_shadow = t%v + fv(5)
  end function child_use_shadow

  integer function add_host(x)
    integer, intent(in) :: x
    add_host = x + host_delta
  end function add_host
end program shadowing
"#;
    assert_eq!(run_all(src), 71);
}

#[test]
#[cfg(feature = "std")]
fn submodule_names_shadowed_externals_and_null_pointer_data() {
    let src = r#"
integer function add1(x)
  integer :: x
  add1 = x + 1
end function add1

integer function ext_shadow(x)
  integer :: x
  ext_shadow = x + 50
end function ext_shadow

module m_first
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
end module m_first

module m_second
  implicit none
  interface
    module integer function sub_get()
    end function sub_get
  end interface
end module m_second

submodule (m_second) m_first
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
end submodule m_first

module m_shadow
  implicit none
  integer :: ext_shadow = 7
  interface gen_triple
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
end module m_shadow

module m_bigdef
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
end module m_bigdef

program scoping
  use m_first
  use m_second
  use m_shadow
  use m_bigdef
  implicit none
  procedure(integer) :: add1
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

  if (add1(41) /= 42) stop 3

  if (associated(mod_cp) .or. associated(mod_ap)) stop 4
  if (check_local_null_data(1) /= 0 .or. check_local_null_data(2) /= 1) stop 5

  if (ext_shadow /= 7) stop 6
  if (child_shadow_ext() /= 55) stop 7
  if (abs(sin(0.0) - 100.0) > 1.0e-5) stop 8
  if (abs(child_shadow_intr(0.0)) > 1.0e-5) stop 9
  if (child_shadow_pptr() /= 4) stop 10
  if (gen_triple(4) /= 12) stop 11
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
    integer, external :: ext_shadow
    child_shadow_ext = ext_shadow(5)
  end function child_shadow_ext

  real function child_shadow_intr(x)
    real, intent(in) :: x
    intrinsic :: sin
    child_shadow_intr = sin(x)
  end function child_shadow_intr

  integer function child_shadow_pptr()
    procedure(inner_plus2), pointer :: add1
    add1 => inner_plus2
    child_shadow_pptr = add1(2)
  end function child_shadow_pptr

  integer function inner_plus2(x)
    integer :: x
    inner_plus2 = x + 2
  end function inner_plus2

  integer function child_shadow_gen_type()
    type :: gen_triple
      integer :: v
    end type gen_triple
    type(gen_triple) :: x
    x = gen_triple(88)
    child_shadow_gen_type = x%v
  end function child_shadow_gen_type
end program scoping
"#;
    assert_eq!(run_all(src), 81);
}

#[test]
#[cfg(feature = "std")]
fn submodule_use_host_association_and_inherited_specs() {
    let src = r#"
module m_parent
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
end module m_parent

module m_other
  implicit none
  integer :: x = 99
end module m_other

submodule (m_parent) m_child
  use m_other, only: x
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
end submodule m_child

module m_box1
  implicit none
  type :: box_t
    integer :: v
  end type box_t
end module m_box1

module m_box2
  use m_box1, only: box_t
  implicit none
  interface box_t
    module procedure make_box
  end interface
contains
  type(box_t) function make_box(x)
    integer, intent(in) :: x
    make_box%v = x * 10
  end function make_box
end module m_box2

module m_rec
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
end module m_rec

subroutine dp_impl(v)
  integer, intent(out) :: v
  v = 55
end subroutine dp_impl

subroutine outer_dim(a, out_sum)
  dimension a(4)
  real :: res(4)
  res = f()
  out_sum = res(1) + res(4)
contains
  function f() result(r)
    real :: r(size(a))
    r = a
  end function f
end subroutine outer_dim

subroutine outer_dbl(x, out_v)
  implicit double precision (a-h, o-z)
  out_v = inner(1.5d0)
contains
  function inner(y) result(r)
    real(kind(x)) :: y, r
    r = y + x
  end function inner
end subroutine outer_dbl

character(len=5) function outer_chr()
  outer_chr = inner_c()
contains
  function inner_c() result(r)
    character(len=len(outer_chr)) :: r
    r = 'hello'
  end function inner_c
end function outer_chr

program host_assoc
  use ieee_exceptions
  use m_parent
  use m_box2, only: box_t
  use m_box1, only: box_t
  use m_rec
  implicit none
  external :: dp_impl
  character(len=5), external :: outer_chr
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
  type(box_t) :: bx
  integer :: kind
  double precision :: huge
  real :: arr4(4), s4, f4(3)
  double precision :: d_out
  integer :: o1, o2, sz, k, dpv
  integer, target :: tgt

  if (ieee_invalid == 0 .or. ieee_all == 0) stop 1

  arr4 = [1.0, 2.0, 3.0, 4.0]
  call outer_dim(arr4, s4)
  if (abs(s4 - 5.0) > 1.0e-5) stop 2
  call outer_dbl(2.5d0, d_out)
  if (abs(d_out - 4.0d0) > 1.0e-12) stop 3
  if (outer_chr() /= 'hello') stop 4

  call run_sub(o1, o2)
  if (o1 /= 99 .or. o2 /= 77) stop 5

  bx = box_t(5)
  if (bx%v /= 50) stop 6

  f4 = [1.0, 2.0, 3.0]
  call check_inh(f4, sz, k)
  if (sz /= 3 .or. k /= 4) stop 7
  call call_dp(dp_impl, dpv)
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
end program host_assoc
"#;
    assert_eq!(run_all(src), 93);
}

#[test]
#[cfg(feature = "std")]
fn use_renamed_externals_intrinsics_and_separate_module_functions() {
    let src = r#"
subroutine real_sub(x)
  integer, intent(inout) :: x
  x = x + 42
end subroutine

subroutine real_sub2(x)
  integer, intent(inout) :: x
  x = x + 10
end subroutine

subroutine coex()
  ! Specific external procedure sharing name with generic interface from another module.
end subroutine

subroutine call_cb(cb, v)
  external :: cb
  integer, intent(inout) :: v
  call cb(v)
end subroutine

subroutine call_cb0(cb, ok)
  external :: cb
  logical, intent(out) :: ok
  call cb()
  ok = .true.
end subroutine

real(8) function call_fn(f, x)
  real(8), external :: f
  real(8), intent(in) :: x
  call_fn = f(x)
end function

module m_ext
  external :: real_sub
  procedure() :: real_sub2
  external :: coex
  intrinsic :: dsin
  intrinsic :: sin
  intrinsic :: cpu_time
  intrinsic :: kind
end module

module m_reexp
  use m_ext, only: re_sub => real_sub, re_sin => dsin
end module

module m_gen_coex
  implicit none
  interface coex
    module procedure coex_int
  end interface
contains
  subroutine coex_int(x)
    integer, intent(inout) :: x
    x = x + 77
  end subroutine
end module

module m_const_shadow
  integer, parameter :: mfun = 999
  integer, parameter :: mfun2 = 888
  integer, parameter :: fact = 777
  integer, parameter :: rec_s = 666
  integer, parameter :: int_fact = 555
end module

module m_sep_shadow
  use m_const_shadow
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

submodule (m_sep_shadow) sm_sep_shadow
contains
  module function mfun(x)
    integer, intent(in) :: x
    integer :: mfun
    mfun = x + 15
  end function
end submodule

module m_gen_self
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

module m_sub_gen_self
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

submodule (m_sub_gen_self) sm_gen_self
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

recursive function fact(n) result(r)
  use m_const_shadow
  implicit none
  integer, intent(in) :: n
  integer :: r
  if (n <= 1) then
    r = 1
  else
    r = n * fact(n - 1)
  end if
end function

recursive subroutine rec_s(n, acc)
  use m_const_shadow
  implicit none
  integer, intent(in) :: n
  integer, intent(inout) :: acc
  if (n > 0) then
    acc = acc + n
    call rec_s(n - 1, acc)
  end if
end subroutine

program main
  use m_ext, only: my_sub => real_sub, my_sub2 => real_sub2, &
      my_sin => dsin, my_cpu => cpu_time, my_kind => kind, coex
  use m_reexp
  use m_gen_coex
  use m_sep_shadow, only: mfun, mfun2
  use m_gen_self
  use m_sub_gen_self
  implicit none
  integer, external :: fact
  real(8), external :: call_fn
  integer :: iv, acc, a(3), b(3), res_arr(3)
  integer, allocatable :: u_arr(:), p_arr(:)
  real :: ct, sv
  real(8) :: dv
  logical :: ok
  character(len=0), target :: zch(3)
  character(len=0), pointer :: pzch(:)
  character(len=8) :: ch_out(3)

  ! USE renames of EXTERNAL, PROCEDURE(), and INTRINSIC names, directly and through a re-export.
  iv = 0
  call my_sub(iv)
  call my_sub2(iv)
  call re_sub(iv)
  if (iv /= 94) stop 1
  call call_cb(my_sub, iv)
  if (iv /= 136) stop 2
  dv = my_sin(0.0d0) + re_sin(0.0d0) + call_fn(my_sin, 0.0d0)
  if (abs(dv) > 1.0d-12) stop 3
  if (my_kind(1.0d0) /= 8) stop 4
  ct = -1.0
  call my_cpu(ct)
  if (ct < 0.0) stop 5

  ! A USE-associated INTRINSIC name hides a host procedure; a USE-associated generic keeps
  ! an earlier USE-associated external of the same name.
  sv = test_use_intr_shadow()
  if (abs(sv) > 1.0e-5) stop 6
  iv = 3
  call coex(iv)
  if (iv /= 80) stop 7
  ok = .false.
  call call_cb0(coex, ok)
  if (.not. ok) stop 8

  ! Separate module functions, defined in a submodule and in the module, hide USE-associated
  ! constants of the same names.
  if (mfun(5) /= 20 .or. mfun2(6) /= 18) stop 9

  ! Generics named like a specific function without a RESULT clause, in a module and a submodule.
  if (gself(5) /= 11 .or. sgself(7) /= 17) stop 10

  ! Recursive subprograms that USE a module with a constant of their own name still call themselves.
  if (fact(5) /= 120) stop 11
  acc = 0
  call rec_s(4, acc)
  if (acc /= 10) stop 12
  if (int_fact(4) /= 24) stop 13

  ! ASSOCIATED(p, a) is .FALSE. for a zero-length CHARACTER array target (F2008 13.7.16).
  pzch => zch
  if (.not. associated(pzch)) stop 20
  if (associated(pzch, zch)) stop 21

  ! Elemental MAX under WHERE with an absent optional array argument, and with unallocated and
  ! allocated array arguments.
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

  ! Concatenation with an assumed-length string under WHERE skips the masked-out 10 / 0.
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
    use m_ext, only: sin
    test_use_intr_shadow = sin(0.0)
  end function
  recursive function int_fact(n) result(r)
    use m_const_shadow
    integer, intent(in) :: n
    integer :: r
    if (n <= 1) then
      r = 1
    else
      r = n * int_fact(n - 1)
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
end program main
"#;
    assert_eq!(run_all(src), 370);
}

#[test]
#[cfg(feature = "std")]
fn use_renamed_intrinsics_in_constant_expressions_and_generic_resolution() {
    let src = r#"
real(8) function dfun(x)
  real(8), intent(in) :: x
  dfun = x * 3.0d0
end function

real function rfun(x)
  real, intent(in) :: x
  rfun = x + 2.5
end function

module m_intr
  intrinsic :: selected_int_kind, selected_real_kind, abs
end module

module m_const_use
  use m_intr, only: sik => selected_int_kind, my_abs => abs
  implicit none
  integer, parameter :: k4 = sik(9)
  integer, parameter :: n4 = my_abs(-4)
  integer(k4) :: mod_arr(my_abs(-3)) = [11, 22, 33]
  type :: box_k
    integer(sik(9)) :: v
  end type
end module

module m_ext_dble
  implicit double precision (a-h, o-z)
  external :: dfun
end module

module m_ext_re
  use m_ext_dble, only: ifun => dfun
  implicit none
end module

module m_ext_def
  external :: rfun
end module

module m_gext_extra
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

module m_gext_main
  implicit none
  interface gext
    module procedure gext
  end interface
contains
  subroutine gext(n, out_i)
    use m_gext_extra
    integer, intent(in) :: n
    integer, intent(out) :: out_i
    integer :: tmp
    call gext(1.5, tmp)
    out_i = tmp + n
  end subroutine
end module

module m_char_gen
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

module m_cpu_ext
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

module m_ovl_edge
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

program main
  use m_intr, only: sik => selected_int_kind, my_abs => abs
  use m_const_use
  use m_ext_re, only: jfun => ifun
  use m_ext_def, only: irfun => rfun
  use m_gext_main
  use m_char_gen
  use m_cpu_ext
  use m_ovl_edge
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

  ! USE-renamed intrinsics in PARAMETER values, module array bounds, and DATA implied-DO limits;
  ! INTRINSIC in a BLOCK nested in one declaring EXTERNAL; a derived type named selected_int_kind.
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

  ! A USE-renamed untyped EXTERNAL keeps the implicit type of its defining module.
  if (kind(jfun(2.5d0)) /= 8 .or. abs(jfun(2.5d0) - 7.5d0) > 1.0d-12) stop 5
  if (kind(irfun(1.5)) /= 4 .or. abs(irfun(1.5) - 4.0) > 1.0e-5) stop 6

  ! A generic extended by a USE inside its own specific keeps both specifics.
  call gext(4, out_i)
  if (out_i /= 19) stop 7

  ! Generic resolution between deferred- and fixed-length ALLOCATABLE dummies; a deferred-length
  ! POINTER INTENT(IN) dummy.
  call set_str(s_def, tag)
  if (tag /= 1 .or. s_def /= 'deferred') stop 8
  call set_str(s_fix, tag)
  if (tag /= 2 .or. s_fix /= 'fixed') stop 9
  ch_tgt = 'abcde'
  if (read_ptr_in(ch_tgt) /= 5) stop 10

  ! USE-renamed ISO_C_BINDING and IEEE_ARITHMETIC procedures, one in a constant expression.
  if (.not. has_nan .or. .not. my_sup(1.0d0)) stop 11
  c_tgt = 77
  cp = my_loc(c_tgt)
  if (.not. my_assoc(cp)) stop 12
  call my_cfp(cp, c_fp)
  if (c_fp /= 77) stop 13
  if (my_isnan(1.0) .or. .not. my_isfin(1.0)) stop 14
  if (abs(my_csign(3.0, -1.0) + 3.0) > 1.0e-5) stop 15

  ! A generic interface extending the intrinsic subroutine CPU_TIME.
  out_i = 0
  call cpu_time(out_i)
  ct_r = -1.0
  call cpu_time(ct_r)
  if (out_i /= 42 .or. ct_r < 0.0) stop 16

  ! Generic resolution: a VALUE array dummy does not match an actual of another rank, and a
  ! parenthesized actual does not match an ALLOCATABLE or POINTER dummy.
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
end program main
"#;
    assert_eq!(run_all(src), 380);
}

#[test]
#[cfg(feature = "std")]
fn zero_trip_constructors_and_submodule_generic_interfaces() {
    assert_eq!(
        run_all(
            r#"
module m_gen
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

submodule (m_gen) sm_gen
contains
  module subroutine foo(v)
    integer, intent(inout) :: v
    call sub1(v)
  end subroutine
end submodule

program zero_trip
  use m_gen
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
end program zero_trip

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
"#
        ),
        480
    );
}

#[test]
#[cfg(feature = "std")]
fn submodule_and_contained_declarations_hide_host_entities() {
    let src = r#"
module m_const
  integer(8), parameter :: k_outer = 100_8
  integer(4) :: k_mod
  integer, parameter :: m_mod_k = kind(k_mod)
  parameter (k_mod = 2)
  real :: mod_c
  common /mc/ mod_c(4)
  integer, parameter :: n_mod_c = size(mod_c)
  dimension :: mod_d(5)
  integer, parameter :: n_mod_d = size(mod_d)
end module m_const

module m_parent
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
    module subroutine sub_check(r_out)
      integer, intent(out) :: r_out
    end subroutine sub_check
  end interface
contains
  integer function p_fn(x)
    integer, intent(in) :: x
    p_fn = x + 100
  end function p_fn
end module m_parent

submodule (m_parent) m_child
  implicit none
  integer :: sx, sy, sz, ss
  common /sm_blk/ sx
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

  module subroutine sub_check(r_out)
    integer, intent(out) :: r_out
    sx = 777
    sy = 888
    ss = 999
    sa = [11, 22, 33, 44]
    sfp => c_fn
    if (sz /= 888 .or. size(sa) /= 4 .or. sfp(5) /= 505) stop 51
    r_out = sx + sz + ss + sum(sa) + sfp(1)
  end subroutine sub_check
end submodule m_child

integer function ext_f(n)
  integer, intent(in) :: n
  ext_f = n * 7
end function ext_f

subroutine block_no_leak(out_ext, out_kind)
  implicit real(8) (b)
  integer, intent(out) :: out_ext, out_kind
  integer :: ext_f
  block
    save :: ext_f
    ext_f = 5.0
    if (int(ext_f) /= 5) stop 61
  end block
  block
    save :: bx
    bx = 1.0d0
    if (bx /= 1.0d0) stop 62
  end block
  out_ext = ext_f(6)
  call check_child_kind(out_kind)
contains
  subroutine check_child_kind(k_out)
    implicit integer(4) (b)
    integer, intent(out) :: k_out
    k_out = kind(bx)
  end subroutine check_child_kind
end subroutine block_no_leak

subroutine host_shadow_tests(ok)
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
    common /c1/ cx(5)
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
    common /c2/ cx(4)
    equivalence (ea, eb)
    real :: ly
    common /c3/ ly(4)
    integer, parameter :: n_ly = size(ly)
    dimension :: dz(6)
    integer, parameter :: n_dz = size(dz)
    if (n_ly /= 4 .or. n_dz /= 6) stop 4
    out_sz = size(cx)
    out_ck = kind(cx)
    out_ek = kind(ea)
  end subroutine check_pass2_shadow
end subroutine host_shadow_tests

program shadowing
  use m_const
  use m_parent
  implicit none
  integer :: ok, sub_r, out_ext, out_kind

  if (m_mod_k /= 4 .or. k_mod /= 2 .or. n_mod_c /= 4 .or. n_mod_d /= 5) stop 10

  call host_shadow_tests(ok)
  if (ok /= 1) stop 11

  sfp => p_fn
  call sub_check(sub_r)
  if (sub_r /= 3275) stop 12
  if (sx /= 10 .or. sy /= 20 .or. ss /= 30 .or. size(sa) /= 2) stop 13
  if (any(sa /= [1, 2]) .or. sfp(5) /= 105) stop 14

  call block_no_leak(out_ext, out_kind)
  if (out_ext /= 42 .or. out_kind /= 4) stop 15

  stop 141
end program shadowing
"#;
    assert_eq!(run_all(src), 141);
}

#[test]
#[cfg(feature = "std")]
fn dimension_parameter_and_data_statements_in_any_order() {
    let src = r#"
module m_dim_param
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
end module m_dim_param

module m_parent
  real :: p = 1.0
  real :: n = 1.0
  integer, parameter :: g_over = 999
  integer, parameter :: e_over = 888
  integer, parameter :: pr_over = 777
  interface t_shadow
    module procedure t_shadow_fn
  end interface
  interface
    module subroutine sub_check(r1, r2, r3, r4, r5, r6, r7, r8)
      integer, intent(out) :: r1, r2, r3, r4, r5, r6, r7, r8
    end subroutine sub_check
  end interface
contains
  integer function t_shadow_fn(x)
    integer, intent(in) :: x
    t_shadow_fn = x + 500
  end function t_shadow_fn
end module m_parent

integer function ext_iface(x)
  integer, intent(in) :: x
  ext_iface = x + 70
end function ext_iface

integer function pr_over(x)
  integer, intent(in) :: x
  pr_over = x + 80
end function pr_over

submodule (m_parent) m_child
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
    integer function ext_iface(x)
      integer, intent(in) :: x
    end function ext_iface
    integer function e_over(x) bind(c, name="c_eover")
      integer, intent(in) :: x
    end function e_over
  end interface
  procedure(ext_iface) :: pr_over
contains
  integer function g_impl(x)
    integer, intent(in) :: x
    g_impl = x + 30
  end function g_impl

  module subroutine sub_check(r1, r2, r3, r4, r5, r6, r7, r8)
    integer, intent(out) :: r1, r2, r3, r4, r5, r6, r7, r8
    type(t_shadow) :: ts
    ts = t_shadow(17)
    r1 = p
    r2 = n
    r3 = kind(n)
    r4 = ts%v
    r5 = g_over(5)
    r6 = ext_iface(2)
    r7 = e_over(3)
    r8 = pr_over(4)
  end subroutine sub_check
end submodule m_child

integer function c_eover(x) bind(c, name="c_eover")
  integer, intent(in) :: x
  c_eover = x + 90
end function c_eover

subroutine proc_checks(ok)
  integer, intent(out) :: ok
  integer(8) :: dx
  integer :: pa
  integer, parameter :: pn = 5
  dimension :: pa(pn)
  integer, parameter :: pm = size(pa)
  data pa / 10, 20, 30, 40, 50 /

  integer :: ca, cb
  integer, parameter :: cn = 5
  common /cblk/ ca(cn), cb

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
end subroutine proc_checks

program decl_order
  use m_dim_param
  use m_parent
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

  call sub_check(r1, r2, r3, r4, r5, r6, r7, r8)
  if (r1 /= 42 .or. r2 /= 5 .or. r3 /= 4 .or. r4 /= 17 .or. r5 /= 35) stop 28
  if (r6 /= 72 .or. r7 /= 93 .or. r8 /= 84) stop 28
  if (p /= 1.0 .or. n /= 1.0 .or. g_over /= 999 .or. e_over /= 888 .or. pr_over /= 777) stop 29
  if (t_shadow(1) /= 501) stop 29

  call proc_checks(ok)
  if (ok /= 1) stop 30

  stop 151
end program decl_order
"#;
    assert_eq!(run_all(src), 151);
}
