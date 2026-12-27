function bench(n) bind(c)
  use iso_c_binding
  implicit none
  integer(c_int), value :: n
  real(c_double) :: bench
  integer(c_int8_t), save :: bitmap(0:499999)
  integer :: stride, x, y, bits, hash, b, i
  integer(c_int64_t) :: pixels
  double precision :: cr, ci

  stride = (n + 7) / 8
  do y = 0, n-1
    ci = 2.0d0*y/n - 1.0d0
    bits = 0
    do x = 0, n-1
      cr = 2.0d0*x/n - 1.5d0
      bits = ior(ishft(bits,1), bounded(cr,ci))
      if (iand(x,7) == 7) then
        bitmap(y*stride + x/8) = int(bits,1)
        bits = 0
      end if
    end do
    if (iand(n,7) /= 0) bitmap(y*stride + n/8) = int(ishft(bits,8-iand(n,7)),1)
  end do

  pixels = 0
  hash = int(z'811C9DC5')
  do i = 0, stride*n-1
    b = iand(int(bitmap(i)),255)
    hash = ieor(hash,b)*16777619
    do while (b /= 0)
      pixels = pixels + 1
      b = iand(b,b-1)
    end do
  end do
  bench = dble(iand(int(hash,8),4294967295_8))
  if (pixels /= 1588053) bench = -1
contains
  integer function bounded(cr,ci)
    double precision, intent(in) :: cr, ci
    double precision :: zr, zi, zr2, zi2, zri
    integer :: k

    zr = 0.0d0
    zi = 0.0d0
    zr2 = 0.0d0
    zi2 = 0.0d0
    bounded = 0
    do k = 1, 50
      zri = zr*zi
      zi = zri + zri + ci
      zr = zr2 - zi2 + cr
      zr2 = zr*zr
      zi2 = zi*zi
      if (zr2 + zi2 > 4.0d0) return
    end do
    bounded = 1
  end function
end function
