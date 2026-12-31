function bench(reps) bind(c)
  use iso_c_binding
  implicit none
  integer(c_int), value :: reps
  real(c_double) :: bench
  integer, parameter :: count = 4096
  double precision :: coef(0:15), xs(0:count-1)
  double precision :: h_sum, e_sum
  integer :: i, k, r

  coef(0) = 1.0d0
  do k = 1, 15
    coef(k) = coef(k-1) / k
  end do
  do i = 0, count-1
    xs(i) = (i + 0.5d0) / count - 0.5d0
  end do
  h_sum = 0.0d0
  do r = 1, reps
    do i = 0, count-1
      h_sum = h_sum + horner(coef, xs(i))
    end do
  end do
  e_sum = 0.0d0
  do r = 1, reps
    do i = 0, count-1
      e_sum = e_sum + estrin(coef, xs(i))
    end do
  end do
  bench = h_sum + e_sum
contains
  double precision function horner(c, x)
    double precision, intent(in) :: c(0:15), x
    horner = c(0) + x * (c(1) + x * (c(2) + x * (c(3) + x * (c(4) + x * (c(5) + x * (c(6) &
             + x * (c(7) + x * (c(8) + x * (c(9) + x * (c(10) + x * (c(11) + x * (c(12) &
             + x * (c(13) + x * (c(14) + x * c(15)))))))))))))))
  end function

  double precision function estrin(c, x)
    double precision, intent(in) :: c(0:15), x
    double precision :: x2, x4, x8, p0, p1, p2, p3, p4, p5, p6, p7, q0, q1, q2, q3, r0, r1

    x2 = x*x
    x4 = x2*x2
    x8 = x4*x4
    p0 = c(0) + c(1)*x
    p1 = c(2) + c(3)*x
    p2 = c(4) + c(5)*x
    p3 = c(6) + c(7)*x
    p4 = c(8) + c(9)*x
    p5 = c(10) + c(11)*x
    p6 = c(12) + c(13)*x
    p7 = c(14) + c(15)*x
    q0 = p0 + p1*x2
    q1 = p2 + p3*x2
    q2 = p4 + p5*x2
    q3 = p6 + p7*x2
    r0 = q0 + q1*x4
    r1 = q2 + q3*x4
    estrin = r0 + r1*x8
  end function
end function
