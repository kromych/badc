function bench(orbits) bind(c)
  use iso_c_binding
  implicit none
  integer(c_int), value :: orbits
  real(c_double) :: bench
  double precision, parameter :: two_pi = 6.283185307179586476925286766559d0
  double precision, parameter :: weight(4) = [ &
    1.73927422568726925d-01, 3.26072577431273047d-01, 3.26072577431273047d-01, 1.73927422568726925d-01 ]
  ! Each column stores one stage of the Gauss-Legendre tableau.
  double precision, parameter :: a(4,4) = reshape([ &
     8.69637112843634624d-02, -2.66041800849987943d-02,  1.26274626894047250d-02, -3.55514968579568333d-03, &
     1.88118117499868065d-01,  1.63036288715636524d-01, -2.78804286024708949d-02,  6.73550059453815585d-03, &
     1.67191921974188779d-01,  3.53953006033743967d-01,  1.63036288715636524d-01, -1.41906949311411436d-02, &
     1.77482572254522603d-01,  3.13445114741868369d-01,  3.52676757516271866d-01,  8.69637112843634624d-02 ], [4,4])
  double precision :: s4(4), s8(4), l8, err4, err8
  integer :: step

  s4 = [0.4d0, 0.0d0, 0.0d0, 2.0d0]
  s8 = s4
  do step = 1, orbits*2000
    call rk4_step(s4, two_pi/2000)
  end do
  do step = 1, orbits*200
    call rk8_step(s8, two_pi/200)
  end do

  l8 = s8(1)*s8(4) - s8(2)*s8(3)
  err4 = hypot(s4(1) - 0.4d0, s4(2))
  err8 = hypot(s8(1) - 0.4d0, s8(2))
  bench = err4 + err8
  if (err4 > 1d-3 .or. abs(energy(s4)+0.5d0) > 1d-6 .or. &
      err8 > 1d-8 .or. abs(energy(s8)+0.5d0) > 1d-12 .or. abs(l8-0.8d0) > 1d-12) bench = -1
contains
  subroutine kepler_rhs(s, ds)
    double precision, intent(in) :: s(4)
    double precision, intent(out) :: ds(4)
    double precision :: r2, inv_r3

    r2 = s(1)*s(1) + s(2)*s(2)
    inv_r3 = 1.0d0 / (r2*sqrt(r2))
    ds(1) = s(3)
    ds(2) = s(4)
    ds(3) = -s(1)*inv_r3
    ds(4) = -s(2)*inv_r3
  end subroutine

  subroutine rk4_step(s, h)
    double precision, intent(inout) :: s(4)
    double precision, intent(in) :: h
    double precision :: k1(4), k2(4), k3(4), k4(4), tmp(4), h2, h6

    h2 = 0.5d0*h
    h6 = h/6.0d0
    call kepler_rhs(s, k1)
    tmp = s + h2*k1
    call kepler_rhs(tmp, k2)
    tmp = s + h2*k2
    call kepler_rhs(tmp, k3)
    tmp = s + h*k3
    call kepler_rhs(tmp, k4)
    s = s + h6*(k1 + 2.0d0*k2 + 2.0d0*k3 + k4)
  end subroutine

  subroutine rk8_step(s, h)
    double precision, intent(inout) :: s(4)
    double precision, intent(in) :: h
    double precision :: k(4,4), f0(4), stage(4), next_k(4), max_diff, diff
    integer :: i, it, d

    call kepler_rhs(s, f0)
    do i = 1, 4
      k(:,i) = f0
    end do
    do it = 1, 32
      max_diff = 0.0d0
      do i = 1, 4
        do d = 1, 4
          stage(d) = s(d) + h*(a(1,i)*k(d,1) + a(2,i)*k(d,2) + a(3,i)*k(d,3) + a(4,i)*k(d,4))
        end do
        call kepler_rhs(stage, next_k)
        do d = 1, 4
          diff = abs(next_k(d) - k(d,i))
          if (diff > max_diff) max_diff = diff
          k(d,i) = next_k(d)
        end do
      end do
      if (max_diff < 1d-14) exit
    end do
    do d = 1, 4
      s(d) = s(d) + h*(weight(1)*k(d,1) + weight(2)*k(d,2) + weight(3)*k(d,3) + weight(4)*k(d,4))
    end do
  end subroutine

  double precision function energy(s)
    double precision, intent(in) :: s(4)
    energy = 0.5d0*(s(3)*s(3) + s(4)*s(4)) - 1.0d0/sqrt(s(1)*s(1) + s(2)*s(2))
  end function
end function
