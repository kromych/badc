function bench(reps) bind(c)
  use iso_c_binding
  implicit none
  integer(c_int), value :: reps
  real(c_double) :: bench
  integer, parameter :: size = 65536
  integer(c_int8_t), save :: buf(0:size-1)
  integer :: i, r, sum

  do i = 0, size-1
    buf(i) = int(131*i + ishft(i,-9),1)
  end do
  sum = 1
  do r = 0, reps-1
    sum = adler32(sum, buf)
    i = iand(r,size-1)
    buf(i) = ieor(buf(i),int(sum,1))
  end do
  bench = dble(iand(int(sum,8),4294967295_8))
contains
  integer function adler32(prior, data)
    integer, intent(in) :: prior
    integer(c_int8_t), intent(in) :: data(0:*)
    integer :: a, b, first, j

    a = iand(prior,65535)
    b = ishft(prior,-16)
    do first = 0, size-1, 5536
      do j = first, min(size,first+5536)-1
        a = a + iand(int(data(j)),255)
        b = b + a
      end do
      a = mod(a,65521)
      b = int(mod(iand(int(b,8),4294967295_8),65521_8))
    end do
    adler32 = ior(a,ishft(b,16))
  end function
end function
