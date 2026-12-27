function bench(n) bind(c)
  use iso_c_binding
  implicit none
  integer(c_int), value :: n
  real(c_double) :: bench
  integer :: perm(0:15), perm1(0:15), count(0:15)
  integer :: i, r, lo, hi, t, flips, most, checksum
  integer(c_int64_t) :: index

  do i = 0, n-1
    perm1(i) = i
  end do
  checksum = 0
  most = 0
  r = n
  index = 0
  do
    do while (r /= 1)
      count(r-1) = r
      r = r - 1
    end do
    do i = 0, n-1
      perm(i) = perm1(i)
    end do
    flips = 0
    do while (perm(0) /= 0)
      lo = 0
      hi = perm(0)
      do while (lo < hi)
        t = perm(lo)
        perm(lo) = perm(hi)
        perm(hi) = t
        lo = lo + 1
        hi = hi - 1
      end do
      flips = flips + 1
    end do
    if (flips > most) most = flips
    if (mod(index,2_8) == 0) then
      checksum = checksum + flips
    else
      checksum = checksum - flips
    end if
    do
      if (r == n) then
        bench = dble(checksum)
        if (most /= 38) bench = -1
        return
      end if
      t = perm1(0)
      do i = 0, r-1
        perm1(i) = perm1(i+1)
      end do
      perm1(r) = t
      count(r) = count(r) - 1
      if (count(r) > 0) exit
      r = r + 1
    end do
    index = index + 1
  end do
end function
