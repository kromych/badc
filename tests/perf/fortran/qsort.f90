function bench(n) bind(c)
  use iso_c_binding
  implicit none
  integer(c_int), value :: n
  real(c_double) :: bench
  integer, save :: a(0:1999999)
  integer :: i, seed

  seed = 12345
  do i = 0, n-1
    seed = seed * 1103515245 + 12345
    a(i) = iand(seed, 2147483647)
  end do
  call sort(a, 0, n-1)
  do i = 1, n-1
    if (a(i) < a(i-1)) then
      bench = -1
      return
    end if
  end do
  bench = dble(a(0)) + dble(a(n-1))
contains
  recursive subroutine sort(arr, lo, hi)
    integer, intent(inout) :: arr(0:*)
    integer, intent(in) :: lo, hi
    integer :: i, j, pivot, tmp

    if (lo >= hi) return
    pivot = arr((lo + hi) / 2)
    i = lo
    j = hi
    do while (i <= j)
      do while (arr(i) < pivot)
        i = i + 1
      end do
      do while (arr(j) > pivot)
        j = j - 1
      end do
      if (i <= j) then
        tmp = arr(i)
        arr(i) = arr(j)
        arr(j) = tmp
        i = i + 1
        j = j - 1
      end if
    end do
    call sort(arr, lo, j)
    call sort(arr, i, hi)
  end subroutine
end function
