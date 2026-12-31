function bench(reps) bind(c)
  use iso_c_binding
  implicit none
  integer(c_int), value :: reps
  real(c_double) :: bench
  integer, parameter :: n1 = 10, n2 = 10, n3 = 10, ndvr = n1*n2*n3, nlanczos = 90
  double precision, parameter :: w1 = 3832.17d0, w2 = 1648.47d0, w3 = 3942.53d0
  ! Hoy-Mills-Strey cubic and quartic force constants in inverse centimeters.
  double precision, parameter :: phi_111 = -309.5d0, phi_112 = 36.0d0, phi_122 = 155.0d0
  double precision, parameter :: phi_222 = -62.0d0, phi_133 = -922.0d0, phi_233 = 142.0d0
  double precision, parameter :: phi_1111 = 35.0d0, phi_2222 = 12.0d0, phi_3333 = 38.0d0
  double precision, parameter :: phi_1122 = -22.0d0, phi_1133 = 95.0d0, phi_2233 = -24.0d0
  double precision, save :: t1(n1,n1), t2(n2,n2), t3(n3,n3), q1_pts(n1), q2_pts(n2), q3_pts(n3)
  double precision, save :: potential(ndvr), lanczos(ndvr,nlanczos)
  double precision, save :: tri(nlanczos,nlanczos), tri_vec(nlanczos,nlanczos), tri_eval(nlanczos)
  double precision :: levels(6), checksum, zpe, nu2, nu2_2, nu1, nu3
  integer :: r

  call build_ho_dvr(n1, w1, q1_pts, t1)
  call build_ho_dvr(n2, w2, q2_pts, t2)
  call build_ho_dvr(n3, w3, q3_pts, t3)
  call build_potential()
  checksum = 0.0d0
  do r = 1, reps
    call solve_lanczos(levels)
    checksum = checksum + (levels(1) + levels(2) + levels(4) + levels(5))
  end do
  zpe = levels(1)
  nu2 = levels(2) - zpe
  nu2_2 = levels(3) - zpe
  nu1 = levels(4) - zpe
  nu3 = levels(5) - zpe
  bench = zpe + nu2 + nu2_2 + nu1 + nu3
  if (zpe < 4400 .or. zpe > 4900 .or. nu2 < 1450 .or. nu2 > 1750 .or. &
      nu2_2 <= nu2 .or. nu1 <= nu2_2 .or. nu3 <= nu1 .or. nu1 < 3400 .or. nu1 > 3950 .or. &
      nu3 < 3500 .or. nu3 > 4050 .or. checksum <= 0) bench = -1
contains
  ! A matrix entry in row i, column j is stored as a(j,i).
  subroutine jacobi_sym(n, a, evals, evecs)
    integer, intent(in) :: n
    double precision, intent(inout) :: a(n,n)
    double precision, intent(out) :: evals(n), evecs(n,n)
    integer :: i, j, p, q, r, best, sweep
    double precision :: off, apq, app, aqq, tau, t, c, s, arp, arq, vrp, vrq, tmp

    evecs = 0.0d0
    do i = 1, n
      evecs(i,i) = 1.0d0
    end do
    do sweep = 1, 60
      off = 0.0d0
      do p = 1, n
        do q = p+1, n
          apq = a(q,p)
          off = off + apq*apq
        end do
      end do
      if (off < 1d-24) exit
      do p = 1, n
        do q = p+1, n
          apq = a(q,p)
          if (abs(apq) < 1d-15) cycle
          app = a(p,p)
          aqq = a(q,q)
          tau = (aqq - app) / (2.0d0*apq)
          if (tau >= 0.0d0) then
            t = 1.0d0 / (tau + sqrt(1.0d0 + tau*tau))
          else
            t = -1.0d0 / (-tau + sqrt(1.0d0 + tau*tau))
          end if
          c = 1.0d0 / sqrt(1.0d0 + t*t)
          s = t*c
          a(p,p) = app - t*apq
          a(q,q) = aqq + t*apq
          a(q,p) = 0.0d0
          a(p,q) = 0.0d0
          do r = 1, n
            if (r /= p .and. r /= q) then
              arp = a(p,r)
              arq = a(q,r)
              a(p,r) = c*arp - s*arq
              a(r,p) = a(p,r)
              a(q,r) = s*arp + c*arq
              a(r,q) = a(q,r)
            end if
            vrp = evecs(p,r)
            vrq = evecs(q,r)
            evecs(p,r) = c*vrp - s*vrq
            evecs(q,r) = s*vrp + c*vrq
          end do
        end do
      end do
    end do

    do i = 1, n
      evals(i) = a(i,i)
    end do
    do i = 1, n
      best = i
      do j = i+1, n
        if (evals(j) < evals(best)) best = j
      end do
      if (best == i) cycle
      tmp = evals(i)
      evals(i) = evals(best)
      evals(best) = tmp
      do r = 1, n
        tmp = evecs(i,r)
        evecs(i,r) = evecs(best,r)
        evecs(best,r) = tmp
      end do
    end do
  end subroutine

  subroutine build_ho_dvr(n, omega, points, t_dvr)
    integer, intent(in) :: n
    double precision, intent(in) :: omega
    double precision, intent(out) :: points(n), t_dvr(n,n)
    double precision :: pos(n1,n1), eig(n1,n1), kinetic(n1,n1), tmp(n1,n1), v, off, s
    integer :: m, i, j, k

    pos = 0.0d0
    do m = 1, n-1
      v = sqrt(0.5d0*m)
      pos(m+1,m) = v
      pos(m,m+1) = v
    end do
    call jacobi_sym(n, pos, points, eig)
    kinetic = 0.0d0
    do m = 1, n
      kinetic(m,m) = 0.5d0 * omega * (m - 0.5d0)
      if (m+2 <= n) then
        off = -0.25d0 * omega * sqrt(dble(m*(m+1)))
        kinetic(m+2,m) = off
        kinetic(m,m+2) = off
      end if
    end do
    do i = 1, n
      do j = 1, n
        s = 0.0d0
        do k = 1, n
          s = s + kinetic(k,i)*eig(j,k)
        end do
        tmp(j,i) = s
      end do
    end do
    do i = 1, n
      do j = 1, n
        s = 0.0d0
        do k = 1, n
          s = s + eig(i,k)*tmp(j,k)
        end do
        t_dvr(j,i) = s
      end do
    end do
  end subroutine

  subroutine build_potential()
    integer :: i, j, k
    double precision :: q1, q2, q3, q1_2, q2_2, q3_2, q1_3, q2_3, q1_4, q2_4, q3_4
    double precision :: harmonic, cubic, quartic, r2

    do i = 1, n1
      q1 = q1_pts(i)
      q1_2 = q1*q1
      q1_3 = q1_2*q1
      q1_4 = q1_2*q1_2
      do j = 1, n2
        q2 = q2_pts(j)
        q2_2 = q2*q2
        q2_3 = q2_2*q2
        q2_4 = q2_2*q2_2
        do k = 1, n3
          q3 = q3_pts(k)
          q3_2 = q3*q3
          q3_4 = q3_2*q3_2
          harmonic = 0.5d0*(w1*q1_2 + w2*q2_2 + w3*q3_2)
          cubic = (phi_111/6.0d0)*q1_3 + 0.5d0*phi_112*q1_2*q2 + 0.5d0*phi_122*q1*q2_2 &
                + (phi_222/6.0d0)*q2_3 + 0.5d0*phi_133*q1*q3_2 + 0.5d0*phi_233*q2*q3_2
          quartic = (phi_1111/24.0d0)*q1_4 + (phi_2222/24.0d0)*q2_4 + (phi_3333/24.0d0)*q3_4 &
                  + 0.25d0*phi_1122*q1_2*q2_2 + 0.25d0*phi_1133*q1_2*q3_2 + 0.25d0*phi_2233*q2_2*q3_2
          r2 = q1_2 + q2_2 + q3_2
          potential(((i-1)*n2+j-1)*n3+k) = harmonic + cubic + quartic + 0.08d0*r2*r2
        end do
      end do
    end do
  end subroutine

  ! Matrix-free application of the potential and three kinetic contractions.
  subroutine apply_h(src, dst)
    double precision, intent(in) :: src(ndvr)
    double precision, intent(out) :: dst(ndvr)
    double precision :: s, t
    integer :: i, ip, j, jp, k, kp, ij, jk, base

    do i = 1, ndvr
      dst(i) = potential(i)*src(i)
    end do
    do i = 1, n1
      do ip = 1, n1
        t = t1(ip,i)
        do jk = 1, n2*n3
          dst((i-1)*n2*n3+jk) = dst((i-1)*n2*n3+jk) + t*src((ip-1)*n2*n3+jk)
        end do
      end do
    end do
    do i = 1, n1
      do j = 1, n2
        base = ((i-1)*n2+j-1)*n3
        do jp = 1, n2
          t = t2(jp,j)
          do k = 1, n3
            dst(base+k) = dst(base+k) + t*src(((i-1)*n2+jp-1)*n3+k)
          end do
        end do
      end do
    end do
    do ij = 0, n1*n2-1
      do k = 1, n3
        s = 0.0d0
        do kp = 1, n3
          s = s + t3(kp,k)*src(ij*n3+kp)
        end do
        dst(ij*n3+k) = dst(ij*n3+k) + s
      end do
    end do
  end subroutine

  subroutine solve_lanczos(evals)
    double precision, intent(out) :: evals(6)
    double precision :: w(ndvr), alpha(nlanczos), beta(nlanczos)
    double precision :: norm2, inv_n, v, a, dot, b2, b, inv_b
    integer :: i, j, m, pass

    norm2 = 0.0d0
    do i = 1, ndvr
      v = sin(0.37d0*i) + 0.5d0*cos(0.71d0*i)
      lanczos(i,1) = v
      norm2 = norm2 + v*v
    end do
    inv_n = 1.0d0/sqrt(norm2)
    do i = 1, ndvr
      lanczos(i,1) = lanczos(i,1)*inv_n
    end do

    do m = 1, nlanczos
      call apply_h(lanczos(1,m), w)
      a = 0.0d0
      do i = 1, ndvr
        a = a + lanczos(i,m)*w(i)
      end do
      alpha(m) = a

      ! Two passes of Gram-Schmidt reorthogonalization.
      do pass = 1, 2
        do j = 1, m
          dot = 0.0d0
          do i = 1, ndvr
            dot = dot + lanczos(i,j)*w(i)
          end do
          do i = 1, ndvr
            w(i) = w(i) - dot*lanczos(i,j)
          end do
        end do
      end do
      b2 = 0.0d0
      do i = 1, ndvr
        b2 = b2 + w(i)*w(i)
      end do
      b = sqrt(b2)
      beta(m) = b
      if (m < nlanczos) then
        inv_b = 0.0d0
        if (b > 1d-14) inv_b = 1.0d0/b
        do i = 1, ndvr
          lanczos(i,m+1) = w(i)*inv_b
        end do
      end if
    end do

    tri = 0.0d0
    do m = 1, nlanczos
      tri(m,m) = alpha(m)
      if (m < nlanczos) then
        tri(m+1,m) = beta(m)
        tri(m,m+1) = beta(m)
      end if
    end do
    call jacobi_sym(nlanczos, tri, tri_eval, tri_vec)
    evals = tri_eval(1:6)
  end subroutine
end function
