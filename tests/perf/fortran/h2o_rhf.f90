function bench(scans) bind(c)
  use iso_c_binding
  implicit none
  integer(c_int), value :: scans
  real(c_double) :: bench
  double precision, parameter :: pi = 3.1415926535897932384626433832795d0
  double precision, parameter :: ang_to_bohr = 1.8897261254578281d0, ha_to_ev = 27.211386245988d0
  integer, parameter :: nao = 13, nocc = 5, nvirt = nao-nocc, ncis = nocc*nvirt
  type cgto
    double precision :: cx, cy, cz
    integer :: lx, ly, lz, nprim
    double precision :: alpha(6), coef(6)
  end type
  type mol_result
    double precision :: e_rhf, e_mp2, cis_e1_ev, cis_e2_ev
  end type
  double precision, save :: eri_ao(nao,nao,nao,nao), eri_mo(nao,nao,nao,nao)
  double precision, save :: tmp1(nao,nao,nao,nao), tmp2(nao,nao,nao,nao)
  double precision, save :: cis_mat(ncis,ncis), cis_vec(ncis,ncis), cis_eval(ncis)
  type(mol_result) :: eq, result
  double precision :: r_eq, theta_eq, scan_sum
  integer :: s

  r_eq = 0.9572d0*ang_to_bohr
  theta_eq = 104.52d0*(pi/180.0d0)
  scan_sum = 0.0d0
  do s = 0, scans-1
    call solve_h2o(r_eq + 0.02d0*s, theta_eq, result)
    if (s == 0) eq = result
    scan_sum = scan_sum + (result%e_rhf + result%e_mp2)
  end do
  bench = eq%e_rhf + eq%e_mp2 + eq%cis_e1_ev + eq%cis_e2_ev
  if (abs(eq%e_rhf+75.9839d0) > 0.005d0 .or. abs(eq%e_mp2+0.134d0) > 0.015d0 .or. &
      eq%cis_e1_ev < 7.0d0 .or. eq%cis_e1_ev > 11.5d0 .or. eq%cis_e2_ev <= eq%cis_e1_ev .or. &
      scan_sum >= 0.0d0) bench = -1
contains
  double precision function double_fact(n) result(r)
    integer, intent(in) :: n
    integer :: k
    r = 1.0d0
    do k = n, 2, -2
      r = r*k
    end do
  end function

  double precision function prim_norm(a, lx, ly, lz)
    double precision, intent(in) :: a
    integer, intent(in) :: lx, ly, lz
    double precision :: p, num, den
    p = (2.0d0*a/pi)**0.75d0
    num = (4.0d0*a)**(0.5d0*(lx+ly+lz))
    den = sqrt(double_fact(2*lx-1) * double_fact(2*ly-1) * double_fact(2*lz-1))
    prim_norm = p*num/den
  end function

  subroutine init_cgto(g, cy, cz, lx, ly, lz, nprim, alpha, coef)
    type(cgto), intent(out) :: g
    integer, intent(in) :: lx, ly, lz, nprim
    double precision, intent(in) :: cy, cz, alpha(nprim), coef(nprim)
    integer :: i
    g%cx = 0.0d0
    g%cy = cy
    g%cz = cz
    g%lx = lx
    g%ly = ly
    g%lz = lz
    g%nprim = nprim
    do i = 1, nprim
      g%alpha(i) = alpha(i)
      g%coef(i) = coef(i)*prim_norm(alpha(i),lx,ly,lz)
    end do
  end subroutine

  ! Hehre-Ditchfield-Pople 6-31G basis for O and H.
  subroutine build_h2o_631g(r_bohr, theta, pos, charge, basis)
    double precision, intent(in) :: r_bohr, theta
    double precision, intent(out) :: pos(3,3), charge(3)
    type(cgto), intent(out) :: basis(nao)
    double precision, parameter :: o1s_a(6) = [ &
      5484.671660d0, 825.2349460d0, 188.0469580d0, 52.96450000d0, 16.89757040d0, 5.799635340d0 ]
    double precision, parameter :: o1s_c(6) = [ &
      0.001831074430d0, 0.01395017220d0, 0.06844507810d0, 0.2327143360d0, 0.4701928980d0, 0.3585208530d0 ]
    double precision, parameter :: o2sp_a(3) = [15.53961625d0, 3.599933586d0, 1.013761750d0]
    double precision, parameter :: o2s_c(3) = [-0.1107775495d0, -0.1480262627d0, 1.130767015d0]
    double precision, parameter :: o2p_c(3) = [0.07087426823d0, 0.3397528391d0, 0.7271585773d0]
    double precision, parameter :: o3sp_a(1) = [0.2700058226d0], unit_c(1) = [1.0d0]
    double precision, parameter :: h1s_a(3) = [18.73113696d0, 2.825394365d0, 0.6401216923d0]
    double precision, parameter :: h1s_c(3) = [0.03349460434d0, 0.2347269535d0, 0.8137573261d0]
    double precision, parameter :: h2s_a(1) = [0.1612777588d0]
    double precision :: hy, hz

    hy = r_bohr*sin(0.5d0*theta)
    hz = r_bohr*cos(0.5d0*theta)
    pos(:,1) = [0.0d0, 0.0d0, 0.0d0]
    pos(:,2) = [0.0d0, hy, hz]
    pos(:,3) = [0.0d0, -hy, hz]
    charge = [8.0d0, 1.0d0, 1.0d0]

    call init_cgto(basis(1), 0.0d0, 0.0d0, 0, 0, 0, 6, o1s_a, o1s_c)
    call init_cgto(basis(2), 0.0d0, 0.0d0, 0, 0, 0, 3, o2sp_a, o2s_c)
    call init_cgto(basis(3), 0.0d0, 0.0d0, 1, 0, 0, 3, o2sp_a, o2p_c)
    call init_cgto(basis(4), 0.0d0, 0.0d0, 0, 1, 0, 3, o2sp_a, o2p_c)
    call init_cgto(basis(5), 0.0d0, 0.0d0, 0, 0, 1, 3, o2sp_a, o2p_c)
    call init_cgto(basis(6), 0.0d0, 0.0d0, 0, 0, 0, 1, o3sp_a, unit_c)
    call init_cgto(basis(7), 0.0d0, 0.0d0, 1, 0, 0, 1, o3sp_a, unit_c)
    call init_cgto(basis(8), 0.0d0, 0.0d0, 0, 1, 0, 1, o3sp_a, unit_c)
    call init_cgto(basis(9), 0.0d0, 0.0d0, 0, 0, 1, 1, o3sp_a, unit_c)
    call init_cgto(basis(10), hy, hz, 0, 0, 0, 3, h1s_a, h1s_c)
    call init_cgto(basis(11), hy, hz, 0, 0, 0, 1, h2s_a, unit_c)
    call init_cgto(basis(12), -hy, hz, 0, 0, 0, 3, h1s_a, h1s_c)
    call init_cgto(basis(13), -hy, hz, 0, 0, 0, 1, h2s_a, unit_c)
  end subroutine

  subroutine boys_eval(mmax, t, f)
    integer, intent(in) :: mmax
    double precision, intent(in) :: t
    double precision, intent(out) :: f(0:4)
    integer :: m, k, mtop
    double precision :: exp_mt, inv2t, term, sum, fm

    if (t < 1d-7) then
      do m = 0, mmax
        f(m) = 1.0d0/(2*m+1) - t/(2*m+3) + 0.5d0*t*t/(2*m+5)
      end do
      return
    end if
    exp_mt = exp(-t)
    if (t > 25.0d0) then
      inv2t = 0.5d0/t
      f(0) = 0.5d0*sqrt(pi/t)*erf(sqrt(t))
      do m = 0, mmax-1
        f(m+1) = ((2*m+1)*f(m) - exp_mt)*inv2t
      end do
      return
    end if

    mtop = mmax + 12
    term = 1.0d0/(2*mtop+1)
    sum = term
    do k = 1, 39
      term = term * ((2.0d0*t)/(2*mtop+2*k+1))
      sum = sum + term
      if (term < 1d-16*sum) exit
    end do
    fm = exp_mt*sum
    do m = mtop, 1, -1
      if (m <= mmax) f(m) = fm
      fm = (2.0d0*t*fm + exp_mt)/(2*m-1)
    end do
    f(0) = fm
  end subroutine

  ! McMurchie-Davidson Hermite expansion for two Cartesian Gaussians.
  recursive function hermite_e(i,j,t,qx,a,b) result(val)
    integer, intent(in) :: i, j, t
    double precision, intent(in) :: qx, a, b
    double precision :: p, q, val

    val = 0.0d0
    if (t < 0 .or. t > i+j) return
    p = a + b
    q = a*b/p
    if (i == 0 .and. j == 0) then
      val = exp(-q*qx*qx)
    else if (j == 0) then
      val = (1.0d0/(2.0d0*p))*hermite_e(i-1,0,t-1,qx,a,b) &
          - (q*qx/a)*hermite_e(i-1,0,t,qx,a,b) + (t+1)*hermite_e(i-1,0,t+1,qx,a,b)
    else
      val = (1.0d0/(2.0d0*p))*hermite_e(i,j-1,t-1,qx,a,b) &
          + (q*qx/b)*hermite_e(i,j-1,t,qx,a,b) + (t+1)*hermite_e(i,j-1,t+1,qx,a,b)
    end if
  end function

  recursive function hermite_r(t,u,v,n,p,pcx,pcy,pcz,f) result(r)
    integer, intent(in) :: t, u, v, n
    double precision, intent(in) :: p, pcx, pcy, pcz, f(0:4)
    double precision :: r, scale
    integer :: k

    if (t == 0 .and. u == 0 .and. v == 0) then
      scale = 1.0d0
      do k = 1, n
        scale = scale * (-2.0d0*p)
      end do
      r = scale*f(n)
    else if (t > 0) then
      r = pcx*hermite_r(t-1,u,v,n+1,p,pcx,pcy,pcz,f)
      if (t > 1) r = r + (t-1)*hermite_r(t-2,u,v,n+1,p,pcx,pcy,pcz,f)
    else if (u > 0) then
      r = pcy*hermite_r(0,u-1,v,n+1,p,pcx,pcy,pcz,f)
      if (u > 1) r = r + (u-1)*hermite_r(0,u-2,v,n+1,p,pcx,pcy,pcz,f)
    else
      r = pcz*hermite_r(0,0,v-1,n+1,p,pcx,pcy,pcz,f)
      if (v > 1) r = r + (v-1)*hermite_r(0,0,v-2,n+1,p,pcx,pcy,pcz,f)
    end if
  end function

  double precision function prim_overlap(a,ga,b,gb,lb,mb,nb)
    double precision, intent(in) :: a, b
    type(cgto), intent(in) :: ga, gb
    integer, intent(in) :: lb, mb, nb
    double precision :: sx, sy, sz
    sx = hermite_e(ga%lx,lb,0,ga%cx-gb%cx,a,b)
    sy = hermite_e(ga%ly,mb,0,ga%cy-gb%cy,a,b)
    sz = hermite_e(ga%lz,nb,0,ga%cz-gb%cz,a,b)
    prim_overlap = (pi/(a+b))**1.5d0 * sx*sy*sz
  end function

  double precision function prim_kinetic(a,ga,b,gb)
    double precision, intent(in) :: a, b
    type(cgto), intent(in) :: ga, gb
    integer :: lb, mb, nb
    double precision :: t0, t1, t2
    lb = gb%lx
    mb = gb%ly
    nb = gb%lz
    t0 = b*(2*(lb+mb+nb)+3)*prim_overlap(a,ga,b,gb,lb,mb,nb)
    t1 = -2.0d0*b*b*(prim_overlap(a,ga,b,gb,lb+2,mb,nb) &
                    + prim_overlap(a,ga,b,gb,lb,mb+2,nb) + prim_overlap(a,ga,b,gb,lb,mb,nb+2))
    t2 = 0.0d0
    if (lb >= 2) t2 = t2 + (lb*(lb-1))*prim_overlap(a,ga,b,gb,lb-2,mb,nb)
    if (mb >= 2) t2 = t2 + (mb*(mb-1))*prim_overlap(a,ga,b,gb,lb,mb-2,nb)
    if (nb >= 2) t2 = t2 + (nb*(nb-1))*prim_overlap(a,ga,b,gb,lb,mb,nb-2)
    prim_kinetic = t0 + t1 - 0.5d0*t2
  end function

  subroutine expand_pair(a,ga,b,gb,ex,ey,ez)
    double precision, intent(in) :: a, b
    type(cgto), intent(in) :: ga, gb
    double precision, intent(out) :: ex(0:2), ey(0:2), ez(0:2)
    integer :: t
    do t = 0, ga%lx+gb%lx
      ex(t) = hermite_e(ga%lx,gb%lx,t,ga%cx-gb%cx,a,b)
    end do
    do t = 0, ga%ly+gb%ly
      ey(t) = hermite_e(ga%ly,gb%ly,t,ga%cy-gb%cy,a,b)
    end do
    do t = 0, ga%lz+gb%lz
      ez(t) = hermite_e(ga%lz,gb%lz,t,ga%cz-gb%cz,a,b)
    end do
  end subroutine

  double precision function prim_nuc(a,ga,b,gb,pos)
    double precision, intent(in) :: a, b, pos(3)
    type(cgto), intent(in) :: ga, gb
    double precision :: p, pcx, pcy, pcz, arg, val, f(0:4), ex(0:2), ey(0:2), ez(0:2)
    integer :: t, u, v, tmax, umax, vmax
    p = a + b
    pcx = (a*ga%cx + b*gb%cx)/p - pos(1)
    pcy = (a*ga%cy + b*gb%cy)/p - pos(2)
    pcz = (a*ga%cz + b*gb%cz)/p - pos(3)
    arg = p*(pcx*pcx + pcy*pcy + pcz*pcz)
    tmax = ga%lx + gb%lx
    umax = ga%ly + gb%ly
    vmax = ga%lz + gb%lz
    call boys_eval(tmax+umax+vmax, arg, f)
    call expand_pair(a,ga,b,gb,ex,ey,ez)

    val = 0.0d0
    do t = 0, tmax
      do u = 0, umax
        do v = 0, vmax
          val = val + ex(t)*ey(u)*ez(v)*hermite_r(t,u,v,0,p,pcx,pcy,pcz,f)
        end do
      end do
    end do
    prim_nuc = (2.0d0*pi/p)*val
  end function

  double precision function prim_eri(ga,ia,gb,ib,gc,ic,gd,id)
    type(cgto), intent(in) :: ga, gb, gc, gd
    integer, intent(in) :: ia, ib, ic, id
    double precision :: a, b, c, d, p, q, alpha, pqx, pqy, pqz, arg, val, e1, e2, sign
    double precision :: f(0:4), ex1(0:2), ey1(0:2), ez1(0:2), ex2(0:2), ey2(0:2), ez2(0:2)
    integer :: t, u, v, tau, nu, phi, tmax, umax, vmax, tau_max, nu_max, phi_max

    a = ga%alpha(ia)
    b = gb%alpha(ib)
    c = gc%alpha(ic)
    d = gd%alpha(id)
    p = a + b
    q = c + d
    alpha = p*q/(p+q)
    pqx = (a*ga%cx + b*gb%cx)/p - (c*gc%cx + d*gd%cx)/q
    pqy = (a*ga%cy + b*gb%cy)/p - (c*gc%cy + d*gd%cy)/q
    pqz = (a*ga%cz + b*gb%cz)/p - (c*gc%cz + d*gd%cz)/q
    arg = alpha*(pqx*pqx + pqy*pqy + pqz*pqz)

    tmax = ga%lx + gb%lx
    umax = ga%ly + gb%ly
    vmax = ga%lz + gb%lz
    tau_max = gc%lx + gd%lx
    nu_max = gc%ly + gd%ly
    phi_max = gc%lz + gd%lz
    call boys_eval(tmax+umax+vmax+tau_max+nu_max+phi_max, arg, f)
    call expand_pair(a,ga,b,gb,ex1,ey1,ez1)
    call expand_pair(c,gc,d,gd,ex2,ey2,ez2)

    val = 0.0d0
    do t = 0, tmax
      do u = 0, umax
        do v = 0, vmax
          e1 = ex1(t)*ey1(u)*ez1(v)
          if (e1 == 0.0d0) cycle
          do tau = 0, tau_max
            do nu = 0, nu_max
              do phi = 0, phi_max
                e2 = ex2(tau)*ey2(nu)*ez2(phi)
                if (e2 == 0.0d0) cycle
                sign = 1.0d0
                if (iand(tau+nu+phi,1) /= 0) sign = -1.0d0
                val = val + sign*e1*e2*hermite_r(t+tau,u+nu,v+phi,0,alpha,pqx,pqy,pqz,f)
              end do
            end do
          end do
        end do
      end do
    end do
    prim_eri = (2.0d0*pi**2.5d0 / (p*q*sqrt(p+q))) * val
  end function

  double precision function contracted_eri(a,b,c,d) result(sum)
    type(cgto), intent(in) :: a, b, c, d
    integer :: ia, ib, ic, id
    double precision :: ca, cab, cabc
    sum = 0.0d0
    do ia = 1, a%nprim
      ca = a%coef(ia)
      do ib = 1, b%nprim
        cab = ca*b%coef(ib)
        do ic = 1, c%nprim
          cabc = cab*c%coef(ic)
          do id = 1, d%nprim
            sum = sum + cabc*d%coef(id)*prim_eri(a,ia,b,ib,c,ic,d,id)
          end do
        end do
      end do
    end do
  end function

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
      if (off < 1d-28) exit
      do p = 1, n
        do q = p+1, n
          apq = a(q,p)
          if (abs(apq) < 1d-16) cycle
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

  subroutine core_matrices(basis, pos, charge, overlap, hcore)
    type(cgto), intent(in) :: basis(nao)
    double precision, intent(in) :: pos(3,3), charge(3)
    double precision, intent(out) :: overlap(nao,nao), hcore(nao,nao)
    double precision :: sij, tij, vij, cc, a, b
    integer :: i, j, ia, ib, k

    do i = 1, nao
      do j = i, nao
        sij = 0.0d0
        tij = 0.0d0
        vij = 0.0d0
        do ia = 1, basis(i)%nprim
          do ib = 1, basis(j)%nprim
            cc = basis(i)%coef(ia)*basis(j)%coef(ib)
            a = basis(i)%alpha(ia)
            b = basis(j)%alpha(ib)
            sij = sij + cc*prim_overlap(a,basis(i),b,basis(j),basis(j)%lx,basis(j)%ly,basis(j)%lz)
            tij = tij + cc*prim_kinetic(a,basis(i),b,basis(j))
            do k = 1, 3
              vij = vij - charge(k)*cc*prim_nuc(a,basis(i),b,basis(j),pos(1,k))
            end do
          end do
        end do
        overlap(j,i) = sij
        overlap(i,j) = sij
        hcore(j,i) = tij + vij
        hcore(i,j) = tij + vij
      end do
    end do
  end subroutine

  ! Eight equivalent permutations share each electron repulsion integral.
  subroutine build_eri(basis)
    type(cgto), intent(in) :: basis(nao)
    integer :: i, j, k, l, ij, kl
    double precision :: v

    do i = 1, nao
      do j = 1, i
        ij = i*(i-1)/2+j
        do k = 1, nao
          do l = 1, k
            kl = k*(k-1)/2+l
            if (ij < kl) cycle
            v = contracted_eri(basis(i),basis(j),basis(k),basis(l))
            eri_ao(l,k,j,i) = v
            eri_ao(l,k,i,j) = v
            eri_ao(k,l,j,i) = v
            eri_ao(k,l,i,j) = v
            eri_ao(j,i,l,k) = v
            eri_ao(j,i,k,l) = v
            eri_ao(i,j,l,k) = v
            eri_ao(i,j,k,l) = v
          end do
        end do
      end do
    end do
  end subroutine

  subroutine solve_scf(overlap, hcore, e_elec, eps, coeff)
    double precision, intent(inout) :: overlap(nao,nao)
    double precision, intent(in) :: hcore(nao,nao)
    double precision, intent(out) :: e_elec, eps(nao), coeff(nao,nao)
    double precision :: seval(nao), svec(nao,nao), x(nao,nao), density(nao,nao)
    double precision :: fock(nao,nao), fp(nao,nao), tmp(nao,nao), cp(nao,nao)
    double precision :: s, g, e_prev, max_dd, dnew, diff
    integer :: i, j, k, l, m, iter

    ! Symmetric orthogonalizer X = S^(-1/2).
    call jacobi_sym(nao, overlap, seval, svec)
    do i = 1, nao
      do j = 1, nao
        s = 0.0d0
        do k = 1, nao
          s = s + svec(k,i)*(1.0d0/sqrt(seval(k)))*svec(k,j)
        end do
        x(j,i) = s
      end do
    end do

    density = 0.0d0
    e_prev = 0.0d0
    do iter = 1, 80
      do i = 1, nao
        do j = 1, nao
          g = 0.0d0
          do k = 1, nao
            do l = 1, nao
              g = g + density(l,k)*(2.0d0*eri_ao(l,k,j,i) - eri_ao(l,j,k,i))
            end do
          end do
          fock(j,i) = hcore(j,i) + g
        end do
      end do
      e_elec = 0.0d0
      do i = 1, nao
        do j = 1, nao
          e_elec = e_elec + density(j,i)*(hcore(j,i) + fock(j,i))
        end do
      end do

      ! Diagonalize X^T F X and recover the orbital coefficients.
      do i = 1, nao
        do j = 1, nao
          s = 0.0d0
          do k = 1, nao
            s = s + fock(k,i)*x(j,k)
          end do
          tmp(j,i) = s
        end do
      end do
      do i = 1, nao
        do j = 1, nao
          s = 0.0d0
          do k = 1, nao
            s = s + x(i,k)*tmp(j,k)
          end do
          fp(j,i) = s
        end do
      end do
      call jacobi_sym(nao, fp, eps, cp)
      do i = 1, nao
        do j = 1, nao
          s = 0.0d0
          do k = 1, nao
            s = s + x(k,i)*cp(j,k)
          end do
          coeff(j,i) = s
        end do
      end do

      max_dd = 0.0d0
      do i = 1, nao
        do j = 1, nao
          dnew = 0.0d0
          do m = 1, nocc
            dnew = dnew + coeff(m,i)*coeff(m,j)
          end do
          diff = abs(dnew-density(j,i))
          if (diff > max_dd) max_dd = diff
          density(j,i) = dnew
        end do
      end do
      if (iter > 1 .and. abs(e_elec-e_prev) < 1d-12 .and. max_dd < 1d-10) exit
      e_prev = e_elec
    end do
  end subroutine

  ! Transform the four indices from atomic to molecular orbitals in turn.
  subroutine transform_eri(c)
    double precision, intent(in) :: c(nao,nao)
    double precision :: sum
    integer :: i, j, k, l, p, q, r, s

    do p = 1, nao
      do j = 1, nao
        do k = 1, nao
          do l = 1, nao
            sum = 0.0d0
            do i = 1, nao
              sum = sum + c(p,i)*eri_ao(l,k,j,i)
            end do
            tmp1(l,k,j,p) = sum
          end do
        end do
      end do
    end do
    do p = 1, nao
      do q = 1, nao
        do k = 1, nao
          do l = 1, nao
            sum = 0.0d0
            do j = 1, nao
              sum = sum + c(q,j)*tmp1(l,k,j,p)
            end do
            tmp2(l,k,q,p) = sum
          end do
        end do
      end do
    end do
    do p = 1, nao
      do q = 1, nao
        do r = 1, nao
          do l = 1, nao
            sum = 0.0d0
            do k = 1, nao
              sum = sum + c(r,k)*tmp2(l,k,q,p)
            end do
            tmp1(l,r,q,p) = sum
          end do
        end do
      end do
    end do
    do p = 1, nao
      do q = 1, nao
        do r = 1, nao
          do s = 1, nao
            sum = 0.0d0
            do l = 1, nao
              sum = sum + c(s,l)*tmp1(l,r,q,p)
            end do
            eri_mo(s,r,q,p) = sum
          end do
        end do
      end do
    end do
  end subroutine

  subroutine solve_h2o(r_bohr, theta, res)
    double precision, intent(in) :: r_bohr, theta
    type(mol_result), intent(out) :: res
    type(cgto) :: basis(nao)
    double precision :: pos(3,3), charge(3), dx, dy, dz, e_nuc, e_elec, e_mp2
    double precision :: overlap(nao,nao), hcore(nao,nao), eps(nao), coeff(nao,nao)
    double precision :: iajb, ibja, val
    integer :: i, j, a, b, row, col

    call build_h2o_631g(r_bohr, theta, pos, charge, basis)
    e_nuc = 0.0d0
    do a = 1, 3
      do b = a+1, 3
        dx = pos(1,a) - pos(1,b)
        dy = pos(2,a) - pos(2,b)
        dz = pos(3,a) - pos(3,b)
        e_nuc = e_nuc + charge(a)*charge(b)/sqrt(dx*dx + dy*dy + dz*dz)
      end do
    end do
    call core_matrices(basis, pos, charge, overlap, hcore)
    call build_eri(basis)
    call solve_scf(overlap, hcore, e_elec, eps, coeff)
    call transform_eri(coeff)

    ! Closed-shell MP2 correlation energy.
    e_mp2 = 0.0d0
    do i = 1, nocc
      do j = 1, nocc
        do a = nocc+1, nao
          do b = nocc+1, nao
            iajb = eri_mo(b,j,a,i)
            ibja = eri_mo(a,j,b,i)
            e_mp2 = e_mp2 + iajb*(2.0d0*iajb - ibja)/(eps(i) + eps(j) - eps(a) - eps(b))
          end do
        end do
      end do
    end do

    ! Singlet CIS Hamiltonian.
    do i = 1, nocc
      do a = 1, nvirt
        row = (i-1)*nvirt + a
        do j = 1, nocc
          do b = 1, nvirt
            col = (j-1)*nvirt + b
            val = 2.0d0*eri_mo(b+nocc,j,a+nocc,i) - eri_mo(b+nocc,a+nocc,j,i)
            if (i == j .and. a == b) val = val + (eps(a+nocc) - eps(i))
            cis_mat(col,row) = val
          end do
        end do
      end do
    end do
    call jacobi_sym(ncis, cis_mat, cis_eval, cis_vec)
    res%e_rhf = e_elec + e_nuc
    res%e_mp2 = e_mp2
    res%cis_e1_ev = cis_eval(1)*ha_to_ev
    res%cis_e2_ev = cis_eval(2)*ha_to_ev
  end subroutine
end function
