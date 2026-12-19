! Multi-file Fortran 90 project: runs in the SSA interpreter AND links natively!
program main_prog
    use math_utils, only: g_math_calls, gcd_i64, ipow_i64
    implicit none

    print '(A,I0)', 'gcd(84, 30)   = ', gcd_i64(84_8, 30_8)
    print '(A,I0)', 'pow(2, 16)    = ', ipow_i64(2_8, 16)
    print '(A,I0)', 'calls so far  = ', g_math_calls
end program main_prog
