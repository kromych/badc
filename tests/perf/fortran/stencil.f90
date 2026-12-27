! Five-point diffusion with fixed boundaries and a separate copy pass.
! The first index is contiguous, matching the inner loop in stencil.c.
program stencil
  implicit none
  integer, parameter :: n = 640, steps = 400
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
  print '(F20.8)', checksum
  if (.not. (abs(checksum - 1399402.687868d0) < 1.0d-6)) stop 1
end program stencil
