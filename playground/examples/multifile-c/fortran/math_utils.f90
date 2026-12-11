module math_utils
    implicit none
    integer :: g_math_calls = 0
contains
    integer(8) function gcd_i64(a_in, b_in) result(a)
        integer(8), intent(in) :: a_in, b_in
        integer(8) :: b, t
        g_math_calls = g_math_calls + 1
        a = abs(a_in)
        b = abs(b_in)
        do while (b /= 0_8)
            t = mod(a, b)
            a = b
            b = t
        end do
    end function gcd_i64

    integer(8) function ipow_i64(base_in, exp_in) result(res)
        integer(8), intent(in) :: base_in
        integer, intent(in) :: exp_in
        integer(8) :: base
        integer :: e
        g_math_calls = g_math_calls + 1
        base = base_in
        e = exp_in
        res = 1_8
        do while (e > 0)
            if (iand(e, 1) /= 0) res = res * base
            base = base * base
            e = ishft(e, -1)
        end do
    end function ipow_i64
end module math_utils
