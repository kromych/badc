! Interactive 3D Lorenz chaotic strange attractor in Fortran.
program lorenz_3d
  use playground
  implicit none

  integer, parameter :: MAX_PTS = 1000
  real(c_float) :: px(MAX_PTS), py(MAX_PTS), pz(MAX_PTS), pspd(MAX_PTS)
  type(pg_vert3d) :: segs(MAX_PTS * 2)
  real(c_float) :: model(16), view(16), proj(16)
  real(c_float) :: lx, ly, lz, yaw, pitch, dist, sigma, rho, beta
  real(c_float) :: mx, my, dx, dy, wheel, cx, cy, cz
  integer(c_int32_t) :: mb, ok, orbit, cmap, i, nsegs, pt_count

  ok = pg_init(640, 480, '3D Lorenz Strange Attractor (Fortran)')
  call pg_mat4_identity(model)
  lx = 0.1; ly = 0.0; lz = 0.0; pt_count = 0
  do i = 1, 300
    call step_lorenz(0.005, 10.0, 28.0, 2.6667)
  end do

  yaw = 0.6; pitch = 0.35; dist = 78.0
  do while (pg_frame() /= 0)
    sigma = pg_slider_f('sigma', 'sigma', 4.0, 20.0, 10.0, 0.2)
    rho = pg_slider_f('rho', 'rho', 10.0, 45.0, 28.0, 0.5)
    beta = pg_slider_f('beta', 'beta', 0.5, 5.0, 2.67, 0.05)
    orbit = pg_checkbox('orbit', 'Auto-Orbit', 1)
    cmap = pg_select('cmap', 'Palette', 'Viridis,Plasma,Inferno,Turbo,Coolwarm,Gray', PG_CMAP_TURBO)
    if (pg_button('reset', 'Reset') /= 0) then
      lx = 0.1; ly = 0.0; lz = 0.0; pt_count = 0
    end if

    call pg_mouse(mx, my, mb)
    call pg_mouse_delta(dx, dy, wheel)
    if (iand(mb, PG_MOUSE_LEFT) /= 0) then
      yaw = yaw + dx * 0.008
      pitch = max(-1.45, min(1.45, pitch + dy * 0.008))
    else if (orbit /= 0) then
      yaw = yaw + pg_dt() * 0.45
    end if
    dist = max(28.0, min(140.0, dist - wheel * 4.0))

    do i = 1, 8
      call step_lorenz(0.004, sigma, rho, beta)
    end do

    call pg_clear(pg_rgb(10, 13, 20))
    cx = dist * cos(pitch) * cos(yaw)
    cy = dist * sin(pitch)
    cz = dist * cos(pitch) * sin(yaw)
    call pg_mat4_look_at(view, cx, cy, cz, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0)
    call pg_mat4_perspective(proj, 0.9, 640.0 / 480.0, 0.5, 400.0)

    call pg_3d_begin(view, proj)
    call pg_3d_state(ior(PG_3D_DEPTH_TEST, PG_3D_DEPTH_WRITE))
    call pg_3d_material(pg_rgb(255, 255, 255), 0.0, 1.0, 0)
    if (pt_count >= 2) then
      nsegs = pt_count - 1
      do i = 1, nsegs
        segs(2 * i - 1) = pg_vert3d(px(i), pz(i), py(i), 0.0, 1.0, 0.0, 0.0, 0.0, pg_colormap(pspd(i) / 260.0, cmap))
        segs(2 * i) = pg_vert3d(px(i + 1), pz(i + 1), py(i + 1), 0.0, 1.0, 0.0, 0.0, 0.0, pg_colormap(pspd(i + 1) / 260.0, cmap))
      end do
      call pg_draw_verts_3d(segs, nsegs * 2, model, PG_PRIM_LINES)
    end if
    call pg_3d_end()

    call pg_rect(10.0, 10.0, 420.0, 24.0, pg_rgba(10, 14, 22, 195))
    call pg_text(18.0, 15.0, 13.0, pg_rgb(235, 240, 250), 'Lorenz 3D (Fortran) | drag to orbit, scroll to zoom')
  end do

contains

  subroutine step_lorenz(dt, s, r, b)
    real(c_float), intent(in) :: dt, s, r, b
    real(c_float) :: vx, vy, vz, spd
    integer :: k
    vx = s * (ly - lx)
    vy = lx * (r - lz) - ly
    vz = lx * ly - b * lz
    lx = lx + vx * dt
    ly = ly + vy * dt
    lz = lz + vz * dt
    spd = sqrt(vx * vx + vy * vy + vz * vz)
    if (pt_count < MAX_PTS) then
      pt_count = pt_count + 1
      px(pt_count) = lx; py(pt_count) = ly; pz(pt_count) = lz - 25.0; pspd(pt_count) = spd
    else
      do k = 1, MAX_PTS - 1
        px(k) = px(k + 1); py(k) = py(k + 1); pz(k) = pz(k + 1); pspd(k) = pspd(k + 1)
      end do
      px(MAX_PTS) = lx; py(MAX_PTS) = ly; pz(MAX_PTS) = lz - 25.0; pspd(MAX_PTS) = spd
    end if
  end subroutine step_lorenz

end program lorenz_3d
