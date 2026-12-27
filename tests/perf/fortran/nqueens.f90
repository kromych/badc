function bench(max_n) bind(c)
  use iso_c_binding
  implicit none
  integer(c_int), value :: max_n
  real(c_double) :: bench
  integer :: n
  integer(8) :: count, total

  total = 0_8
  do n = 1, max_n
    count = place(0, 0, 0, ishft(1, n) - 1)
    total = total + count
  end do
  bench = dble(total)
contains
  recursive function place(cols, left, right, full) result(cnt)
    integer, intent(in) :: cols, left, right, full
    integer(8) :: cnt
    integer :: free_sq, bit

    if (cols == full) then
      cnt = 1_8
      return
    end if
    cnt = 0_8
    free_sq = iand(full, not(ior(cols, ior(left, right))))
    do while (free_sq /= 0)
      bit = iand(free_sq, -free_sq)
      free_sq = ieor(free_sq, bit)
      cnt = cnt + place(ior(cols, bit), ishft(ior(left, bit), 1), &
                ishft(ior(right, bit), -1), full)
    end do
  end function place
end function
