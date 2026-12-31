function bench(reps) bind(c)
  use iso_c_binding
  implicit none
  integer(c_int), value :: reps
  real(c_double) :: bench
  integer, parameter :: n = 360
  double precision, save :: a(0:n-1,0:n-1), b(0:n-1,0:n-1), c(0:n-1,0:n-1)
  double precision :: checksum, total
  integer :: i, j, r

  do j = 0, n-1
    do i = 0, n-1
      a(i,j) = (mod(17*i + 37*j + 3*i*j, 251) - 125) / 128.0d0
      b(i,j) = (mod(47*i + 13*j + 5*i*j, 257) - 128) / 128.0d0
    end do
  end do

  total = 0.0d0
  do r = 1, reps
    do i = 0, n-1
      b(i,i) = b(i,i) + 1.0d0 / 128.0d0
    end do
    call multiply(n, a, b, c)
    checksum = 0.0d0
    do j = 0, n-1
      do i = 0, n-1
        checksum = checksum + c(i,j) * ((mod(i,7)+1) * (mod(j,11)+1))
      end do
    end do
    if (checksum*16384.0d0 /= -233852579.0d0 - 281295.0d0*r) then
      bench = -1
      return
    end if
    total = total + checksum
  end do

  bench = total
contains
  subroutine multiply(m, x, y, z)
    integer, intent(in) :: m
    double precision, intent(in) :: x(m,m), y(m,m)
    double precision, intent(out) :: z(m,m)
    double precision :: scale
    integer :: i, j, k

    do j = 1, m
      do i = 1, m
        z(i,j) = 0.0d0
      end do
      do k = 1, m
        scale = y(k,j)
        do i = 1, m
          z(i,j) = z(i,j) + scale * x(i,k)
        end do
      end do
    end do
  end subroutine
end function
