function bench(depth) bind(c)
  use iso_c_binding
  implicit none
  integer(c_int), value :: depth
  real(c_double) :: bench
  type node
    type(node), pointer :: left, right
  end type
  type(node), pointer :: tree, long_lived
  integer(c_int64_t) :: total, iterations, i
  integer :: d

  call build(tree, depth + 1)
  total = count_nodes(tree)
  call destroy(tree)
  call build(long_lived, depth)
  do d = 4, depth, 2
    iterations = ishft(1_8, depth - d + 4)
    do i = 1, iterations
      call build(tree, d)
      total = total + count_nodes(tree)
      call destroy(tree)
    end do
  end do
  total = total + count_nodes(long_lived)
  call destroy(long_lived)
  bench = dble(total)
contains
  recursive subroutine build(t, d)
    type(node), pointer :: t
    integer, intent(in) :: d
    allocate(t)
    if (d > 0) then
      call build(t%left, d - 1)
      call build(t%right, d - 1)
    else
      nullify(t%left, t%right)
    end if
  end subroutine

  recursive function count_nodes(t) result(count)
    type(node), pointer :: t
    integer(c_int64_t) :: count
    count = 1
    if (associated(t%left)) count = count + count_nodes(t%left) + count_nodes(t%right)
  end function

  recursive subroutine destroy(t)
    type(node), pointer :: t
    if (associated(t%left)) then
      call destroy(t%left)
      call destroy(t%right)
    end if
    deallocate(t)
  end subroutine
end function
