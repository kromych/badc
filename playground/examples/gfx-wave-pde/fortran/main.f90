! Interactive 2D acoustic wave equation PDE solver in Fortran.
program wave_pde
  use playground
  implicit none

  integer, parameter :: GW = 128, GH = 96
  real(c_float) :: u_prev(GW, GH), u_curr(GW, GH), u_next(GW, GH)
  integer(c_int32_t) :: pixels(GW * GH)
  integer :: x, y, step, ok, cmap, gx, gy, frame
  real(c_float) :: c, c2, damp, lap, v, t, mx, my
  integer(c_int32_t) :: mb

  ok = pg_init(640, 480, '2D Wave Equation PDE (Fortran)')
  call reset_field()

  frame = 0
  do while (pg_frame() /= 0)
    c = pg_slider_f('speed', 'Wave c', 0.10, 0.65, 0.44, 0.01)
    damp = pg_slider_f('damp', 'Damping', 0.960, 0.999, 0.992, 0.001)
    cmap = pg_select('cmap', 'Colormap', 'Viridis,Plasma,Inferno,Turbo,Coolwarm,Gray', PG_CMAP_COOLWARM)
    if (pg_button('drop', 'Drop Wave') /= 0) then
      call drop_ripple(20 + mod(frame * 37, GW - 40), 18 + mod(frame * 53, GH - 36), 1.4)
    end if
    if (pg_button('reset', 'Reset') /= 0) call reset_field()

    call pg_mouse(mx, my, mb)
    if (iand(mb, PG_MOUSE_LEFT) /= 0) then
      gx = int(mx * real(GW, c_float) / 640.0) + 1
      gy = int(my * real(GH, c_float) / 480.0) + 1
      call drop_ripple(gx, gy, 0.85)
    end if

    c2 = c * c
    do step = 1, 2
      do y = 2, GH - 1
        do x = 2, GW - 1
          lap = u_curr(x - 1, y) + u_curr(x + 1, y) + u_curr(x, y - 1) + u_curr(x, y + 1) - 4.0 * u_curr(x, y)
          v = (2.0 * u_curr(x, y) - u_prev(x, y) + c2 * lap) * damp
          u_next(x, y) = v
        end do
      end do
      u_prev = u_curr
      u_curr = u_next
    end do

    do y = 1, GH
      do x = 1, GW
        t = 0.5 + u_curr(x, y) * 0.75
        pixels((y - 1) * GW + x) = pg_pack_rgba(pg_colormap(t, cmap))
      end do
    end do

    call pg_clear(pg_rgb(12, 16, 24))
    call pg_blit_ex(pixels, GW, GH, 0, PG_PIXFMT_RGBA8, 0.0, 0.0, 640.0, 480.0, PG_FILTER_LINEAR)
    call pg_rect(10.0, 10.0, 390.0, 24.0, pg_rgba(10, 14, 22, 190))
    call pg_text(18.0, 15.0, 13.0, pg_rgb(235, 240, 250), '2D Wave PDE (Fortran) | click to inject ripples')
    frame = frame + 1
  end do

contains

  subroutine drop_ripple(cx, cy, amp)
    integer, intent(in) :: cx, cy
    real(c_float), intent(in) :: amp
    integer :: ix, iy
    real(c_float) :: dx, dy, g
    do iy = cy - 6, cy + 6
      if (iy <= 1 .or. iy >= GH) cycle
      do ix = cx - 6, cx + 6
        if (ix <= 1 .or. ix >= GW) cycle
        dx = real(ix - cx, c_float)
        dy = real(iy - cy, c_float)
        g = amp * exp(-(dx * dx + dy * dy) / 7.5)
        u_curr(ix, iy) = u_curr(ix, iy) + g
        u_prev(ix, iy) = u_prev(ix, iy) + g * 0.92
      end do
    end do
  end subroutine drop_ripple

  subroutine reset_field()
    u_prev = 0.0
    u_curr = 0.0
    u_next = 0.0
    call drop_ripple(GW / 3, GH / 2, 1.35)
    call drop_ripple(2 * GW / 3, GH / 2, -1.35)
  end subroutine reset_field

end program wave_pde
