function bench(n) bind(c)
  use iso_c_binding
  implicit none
  integer(c_int), value :: n
  real(c_double) :: bench
  double precision :: uv, vv
  double precision, save :: u(0:1999), v(0:1999), tmp(0:1999)
  integer :: i, k

  do i = 0, n-1
    u(i) = 1.0d0
  end do
  do k = 1, 10
    call mul_ata(u, v)
    call mul_ata(v, u)
  end do
  uv = 0.0d0
  vv = 0.0d0
  do i = 0, n-1
    uv = uv + u(i)*v(i)
    vv = vv + v(i)*v(i)
  end do
  bench = sqrt(uv / vv)
contains
  double precision function element(i, j)
    integer, intent(in) :: i, j
    element = 1.0d0 / ((i+j)*(i+j+1)/2 + i + 1)
  end function

  subroutine mul_ata(x, y)
    double precision, intent(in) :: x(0:*)
    double precision, intent(out) :: y(0:*)
    double precision :: sum
    integer :: i, j
    do i = 0, n-1
      sum = 0.0d0
      do j = 0, n-1
        sum = sum + element(i,j)*x(j)
      end do
      tmp(i) = sum
    end do
    do i = 0, n-1
      sum = 0.0d0
      do j = 0, n-1
        sum = sum + element(j,i)*tmp(j)
      end do
      y(i) = sum
    end do
  end subroutine
end function
