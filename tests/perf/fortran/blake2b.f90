function bench(reps) bind(c)
  use iso_c_binding
  implicit none
  integer(c_int), value :: reps
  real(c_double) :: bench
  integer, parameter :: size = 65536
  integer(c_int8_t), save :: buf(0:size-1)
  integer(c_int64_t), parameter :: iv(0:7) = [ &
    int(z'6A09E667F3BCC908',8), int(z'BB67AE8584CAA73B',8), int(z'3C6EF372FE94F82B',8), int(z'A54FF53A5F1D36F1',8), &
    int(z'510E527FADE682D1',8), int(z'9B05688C2B3E6C1F',8), int(z'1F83D9ABFB41BD6B',8), int(z'5BE0CD19137E2179',8) ]
  integer, parameter :: sigma(0:15,12) = reshape([ &
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, &
    14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3, &
    11, 8, 12, 0, 5, 2, 15, 13, 10, 14, 3, 6, 7, 1, 9, 4, &
    7, 9, 3, 1, 13, 12, 11, 14, 2, 6, 5, 10, 4, 0, 15, 8, &
    9, 0, 5, 7, 2, 4, 10, 15, 14, 1, 11, 12, 6, 8, 3, 13, &
    2, 12, 6, 10, 0, 11, 8, 3, 4, 13, 7, 5, 15, 14, 1, 9, &
    12, 5, 1, 15, 14, 13, 4, 10, 0, 7, 6, 3, 9, 2, 8, 11, &
    13, 11, 7, 14, 12, 1, 3, 9, 5, 0, 15, 4, 8, 6, 2, 10, &
    6, 15, 14, 9, 11, 3, 0, 8, 12, 2, 13, 7, 1, 4, 10, 5, &
    10, 2, 8, 4, 7, 6, 1, 5, 15, 11, 9, 14, 3, 12, 13, 0, &
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, &
    14, 10, 4, 8, 9, 15, 13, 6, 1, 12, 0, 2, 11, 7, 5, 3 ], [16,12])
  integer(c_int64_t) :: h(0:7)
  integer :: first, i, r

  do i = 0, size-1
    buf(i) = int(131*i + ishft(i,-9),1)
  end do
  first = 0
  do r = 0, reps-1
    h = iv
    h(0) = ieor(h(0),int(z'01010040',8))
    do i = 0, size-1, 128
      call compress(h, buf(i), i+128, i+128 == size)
    end do
    first = int(iand(h(0),255_8))
    buf(r) = int(buf(r) + ior(first,1),1)
  end do
  bench = dble(first)
contains
  subroutine mix(a,b,c,d,x,y)
    integer(c_int64_t), intent(inout) :: a,b,c,d
    integer(c_int64_t), intent(in) :: x,y
    a = a + b + x
    d = ishftc(ieor(d,a),-32)
    c = c + d
    b = ishftc(ieor(b,c),-24)
    a = a + b + y
    d = ishftc(ieor(d,a),-16)
    c = c + d
    b = ishftc(ieor(b,c),-63)
  end subroutine

  subroutine compress(state, block, t, last)
    integer(c_int64_t), intent(inout) :: state(0:7)
    integer(c_int8_t), intent(in) :: block(128)
    integer, intent(in) :: t
    logical, intent(in) :: last
    integer(c_int64_t) :: m(0:15), v(0:15)
    integer :: i, r

    m = transfer(block,m)
    do i = 0, 7
      v(i) = state(i)
      v(i+8) = iv(i)
    end do
    v(12) = ieor(v(12),int(t,8))
    if (last) v(14) = not(v(14))
    do r = 1, 12
      call mix(v(0),v(4),v(8), v(12),m(sigma(0,r)), m(sigma(1,r)))
      call mix(v(1),v(5),v(9), v(13),m(sigma(2,r)), m(sigma(3,r)))
      call mix(v(2),v(6),v(10),v(14),m(sigma(4,r)), m(sigma(5,r)))
      call mix(v(3),v(7),v(11),v(15),m(sigma(6,r)), m(sigma(7,r)))
      call mix(v(0),v(5),v(10),v(15),m(sigma(8,r)), m(sigma(9,r)))
      call mix(v(1),v(6),v(11),v(12),m(sigma(10,r)),m(sigma(11,r)))
      call mix(v(2),v(7),v(8), v(13),m(sigma(12,r)),m(sigma(13,r)))
      call mix(v(3),v(4),v(9), v(14),m(sigma(14,r)),m(sigma(15,r)))
    end do
    do i = 0, 7
      state(i) = ieor(state(i),ieor(v(i),v(i+8)))
    end do
  end subroutine
end function
