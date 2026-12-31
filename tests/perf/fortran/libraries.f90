function bench(kind) bind(c)
  use iso_c_binding
  implicit none
  integer(c_int), value :: kind
  real(c_double) :: bench

  interface
    function perf_sha(buf) bind(c)
      import
      integer(c_int8_t), intent(in) :: buf(*)
      integer(c_int) :: perf_sha
    end function
    function perf_deflate(src, dec) bind(c)
      import
      integer(c_int8_t), intent(in) :: src(*)
      integer(c_int8_t), intent(out) :: dec(*)
      integer(c_int) :: perf_deflate
    end function
    function perf_noise(x, y, z) bind(c)
      import
      real(c_float), value :: x, y, z
      real(c_float) :: perf_noise
    end function
    function perf_open() bind(c)
      import
      integer(c_int) :: perf_open
    end function
    function perf_insert(k, v) bind(c)
      import
      integer(c_int), value :: k, v
      integer(c_int) :: perf_insert
    end function
    function perf_total() bind(c)
      import
      integer(c_int) :: perf_total
    end function
    function perf_batch() bind(c)
      import
      integer(c_int) :: perf_batch
    end function
    function perf_count(table) bind(c)
      import
      integer(c_int), value :: table
      integer(c_int) :: perf_count
    end function
    subroutine perf_close() bind(c)
    end subroutine
    function perf_eval() bind(c)
      import
      integer(c_int) :: perf_eval
    end function
  end interface

  select case (kind)
    case (1)
      bench = dble(crypto())
    case (2)
      bench = dble(compress())
    case (3)
      bench = dble(perlin())
    case (4)
      bench = dble(rows())
    case (5)
      bench = dble(batch())
    case (6)
      bench = dble(perf_eval())
    case default
      bench = -1
  end select
contains
  integer function crypto() result(sum)
    integer(c_int8_t) :: buf(0:127)
    integer :: i, byte
    do i = 0, 127
      buf(i) = int(i*31 + 7,1)
    end do
    sum = 0
    do i = 0, 199999
      byte = perf_sha(buf)
      if (byte < 0) then
        sum = -1
        return
      end if
      buf(iand(i,127)) = ieor(buf(iand(i,127)),int(byte,1))
      sum = sum + byte
    end do
  end function

  integer function compress() result(sum)
    integer(c_int8_t) :: src(0:16383), dec(0:16383)
    integer :: i, len
    do i = 0, 16383
      src(i) = int(ieor(i*73,ishft(i,-3)),1)
    end do
    sum = 0
    do i = 0, 2999
      len = perf_deflate(src, dec)
      if (len < 0) then
        sum = -1
        return
      end if
      sum = sum + len + iand(int(dec(i)),255)
      src(i) = ieor(src(i),int(len,1))
    end do
  end function

  integer function perlin() result(sum)
    integer :: f, y, x
    real(c_float) :: z, sample
    sum = 0
    do f = 0, 299
      z = f * 0.05_c_float
      do y = 0, 95
        do x = 0, 95
          sample = perf_noise(x*0.10_c_float, y*0.10_c_float, z)
          sum = sum + int(sample*256.0_c_float)
        end do
      end do
    end do
  end function

  integer function rows()
    integer :: i, v
    rows = -1
    if (perf_open() /= 0) return
    do i = 0, 29999
      v = ishft(i*int(z'9E3779B1'),-16)
      if (perf_insert(i,v) /= 0) return
    end do
    rows = perf_total()
  end function

  integer function batch()
    integer :: a, b, c
    batch = -1
    if (perf_batch() /= 0) return
    a = perf_count(1)
    b = perf_count(2)
    c = perf_count(3)
    call perf_close()
    if (a == 85715 .and. b == 10000 .and. c == 50000) batch = a+b+c
  end function
end function
