! Math intrinsics and high-resolution timing via SYSTEM_CLOCK.
program math_clock
    implicit none
    integer(8) :: t0, t1, rate
    real(8) :: s, x, elapsed_ms
    integer :: i

    call system_clock(t0, rate)
    s = 0.0d0
    do i = 1, 200
        x = dble(i) * 0.01d0
        s = s + sin(x) * cos(x) + exp(-x) + sqrt(x)
    end do
    call system_clock(t1)
    if (rate > 0_8) then
        elapsed_ms = dble(t1 - t0) * 1000.0d0 / dble(rate)
    else
        elapsed_ms = 0.0d0
    end if
    print '(A,F13.9,A,F11.9,A)', 'sum = ', s, ' (erf(1.0) = ', erf(1.0d0), ')'
    print '(A,F0.2,A)', 'elapsed: ', elapsed_ms, ' ms'
end program math_clock
