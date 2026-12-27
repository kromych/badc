function bench(reps) bind(c)
  use iso_c_binding
  implicit none
  integer(c_int), value :: reps
  real(c_double) :: bench
  integer, parameter :: size = 65536
  integer(c_int8_t), save :: buf(0:size-1)
  integer :: table(0:255)
  integer :: i, k, r, c, crc

  do i = 0, 255
    c = i
    do k = 1, 8
      if (btest(c,0)) then
        c = ieor(int(z'EDB88320'),ishft(c,-1))
      else
        c = ishft(c,-1)
      end if
    end do
    table(i) = c
  end do
  do i = 0, size-1
    buf(i) = int(131*i + ishft(i,-9),1)
  end do
  crc = 0
  do r = 0, reps-1
    c = not(crc)
    do i = 0, size-1
      c = ieor(table(iand(ieor(c,int(buf(i))),255)),ishft(c,-8))
    end do
    crc = not(c)
    i = iand(r,size-1)
    buf(i) = ieor(buf(i),int(crc,1))
  end do
  bench = dble(iand(int(crc,8),4294967295_8))
end function
