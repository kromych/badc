function bench(steps) bind(c)
  use iso_c_binding
  implicit none
  integer(c_int), value :: steps
  real(c_double) :: bench
  integer, parameter :: n = 640
  double precision, save :: u(0:n-1,0:n-1), v(0:n-1,0:n-1)
  double precision :: checksum
  integer :: x, y, step

  do y = 0, n-1
    do x = 0, n-1
      u(x,y) = mod(17*x + 23*y + x*y, 251) / 256.0d0
    end do
  end do

  do step = 1, steps
    do y = 1, n-2
      do x = 1, n-2
        v(x,y) = 0.5d0*u(x,y) + 0.125d0*(u(x-1,y) + u(x+1,y) &
                                       + u(x,y-1) + u(x,y+1))
      end do
    end do
    do y = 1, n-2
      do x = 1, n-2
        u(x,y) = v(x,y)
      end do
    end do
  end do

  checksum = 0.0d0
  do y = 0, n-1
    do x = 0, n-1
      checksum = checksum + u(x,y)*(1 + mod(x + 3*y, 13))
    end do
  end do
  bench = checksum
end function
