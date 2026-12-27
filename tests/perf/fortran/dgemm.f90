! Same inputs and weighted checksum as ../dgemm.c with DGEMM_REPS=16.
! Link reference BLAS dgemm.f, lsame.f and the matching XERBLA sources.
program bench_dgemm
  implicit none
  integer, parameter :: n = 360, reps = 16
  double precision, save :: a(0:n-1,0:n-1), b(0:n-1,0:n-1), c(0:n-1,0:n-1)
  double precision :: checksum, total
  integer :: i, j, r
  external dgemm

  do j = 0, n-1
    do i = 0, n-1
      a(i,j) = (mod(17*i + 37*j + 3*i*j, 251) - 125) / 128.0d0
      b(i,j) = (mod(47*i + 13*j + 5*i*j, 257) - 128) / 128.0d0
    end do
  end do

  total = 0.0d0
  do r = 1, reps
    do i = 0, n-1
      b(i,i) = b(i,i) + 1.0d0 / 128.0d0
    end do
    call dgemm('N', 'N', n, n, n, 1.0d0, a, n, b, n, 0.0d0, c, n)
    checksum = 0.0d0
    do j = 0, n-1
      do i = 0, n-1
        checksum = checksum + c(i,j) * ((mod(i,7)+1) * (mod(j,11)+1))
      end do
    end do
    if (checksum * 16384.0d0 /= -233852579.0d0 - 281295.0d0 * r) stop 1
    total = total + checksum
  end do
  print '(F24.11)', total
end program bench_dgemm
