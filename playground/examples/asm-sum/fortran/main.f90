! Auto-vectorized at -O (AVX2 ymm on x86-64, NEON .4s on AArch64).
! Try -march=x86-64-v4 (AVX-512 zmm) or -fno-vectorize to compare.
module vecsum
    use iso_c_binding, only: c_int, c_float
    implicit none
contains
    function sum_i32(a, n) result(s) bind(c, name="sum_i32")
        integer(c_int), intent(in) :: a(*)
        integer(c_int), value :: n
        integer(c_int) :: s, i
        s = 0
        do i = 1, n
            s = s + a(i)
        end do
    end function sum_i32

    subroutine add_f32(out, a, b, n) bind(c, name="add_f32")
        real(c_float), intent(out) :: out(*)
        real(c_float), intent(in) :: a(*), b(*)
        integer(c_int), value :: n
        integer(c_int) :: i
        do i = 1, n
            out(i) = a(i) + b(i)
        end do
    end subroutine add_f32
end module vecsum
