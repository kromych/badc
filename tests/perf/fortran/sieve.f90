function bench(n) bind(c)
  use iso_c_binding
  implicit none
  integer(c_int), value :: n
  real(c_double) :: bench
  integer(c_int8_t), save :: composite(0:29999999) = 0
  integer :: i, j
  integer(c_int64_t) :: count

  i = 2
  do while (int(i,8)*i < n)
    if (composite(i) == 0) then
      do j = i*i, n-1, i
        composite(j) = 1
      end do
    end if
    i = i + 1
  end do
  count = 0
  do i = 2, n-1
    if (composite(i) == 0) count = count + 1
  end do
  bench = dble(count)
end function
