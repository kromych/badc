function bench(limit) bind(c)
  use iso_c_binding
  implicit none
  integer(c_int), value :: limit
  real(c_double) :: bench
  integer :: cache(0:9), i, found
  integer(c_int64_t) :: sum

  cache(0) = 0
  do i = 1, 9
    cache(i) = int(dble(i)**dble(i))
  end do
  found = 0
  sum = 0
  do i = 0, limit-1
    if (matches(i)) then
      sum = sum + i
      found = found + 1
    end if
  end do
  bench = dble(sum)
  if (found /= 3) bench = -1
contains
  logical function matches(number)
    integer, intent(in) :: number
    integer :: total, n
    total = 0
    n = number
    do while (n > 0)
      total = total + cache(mod(n,10))
      if (total > number) exit
      n = n / 10
    end do
    matches = total == number
  end function
end function
