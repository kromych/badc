! Links Fortran 90 with cross-platform assembly (fast.S) via BIND(C)!
! Switch Platform (Linux / macOS / Windows, x86-64 / AArch64) and build.
program main_asm
    use iso_c_binding, only: c_int64_t
    implicit none

    interface
        function add_scaled(base, idx) result(res) bind(c, name="add_scaled")
            import :: c_int64_t
            integer(c_int64_t), value :: base, idx
            integer(c_int64_t) :: res
        end function add_scaled
    end interface

    integer(c_int64_t) :: i
    do i = 0_8, 4_8
        print '(A,I0,A,I0)', 'add_scaled(100, ', i, ') = ', add_scaled(100_8, i)
    end do
end program main_asm
