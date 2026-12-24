! A freestanding ELF executable: _start in Fortran, the raw Linux system
! calls in syscall.S, no C library.
module start_mod
    use iso_c_binding, only: c_char, c_int, c_long, c_size_t
    implicit none

    interface
        function sys_write(fd, buf, n) result(r) bind(c, name="sys_write")
            import :: c_char, c_int, c_long, c_size_t
            integer(c_int), value :: fd
            character(kind=c_char), intent(in) :: buf(*)
            integer(c_size_t), value :: n
            integer(c_long) :: r
        end function sys_write

        subroutine sys_exit(code) bind(c, name="sys_exit")
            import :: c_int
            integer(c_int), value :: code
        end subroutine sys_exit
    end interface

contains

    subroutine start() bind(c, name="_start")
        character(kind=c_char, len=*), parameter :: msg = &
            "Hello from a freestanding ELF in Fortran!" // achar(10)
        integer(c_long) :: r
        r = sys_write(1_c_int, msg, len(msg, kind=c_size_t))
        call sys_exit(0_c_int)
    end subroutine start
end module start_mod
