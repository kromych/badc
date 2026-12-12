! A Windows GUI application: the loader enters WinMain, which shows a
! message box through user32.dll's MessageBoxA.
module gui
    use iso_c_binding, only: c_char, c_int, c_int32_t, c_null_char, c_null_ptr, c_ptr
    implicit none

    integer(c_int32_t), parameter :: MB_ICONINFORMATION = int(z'40', c_int32_t)

    interface
        function MessageBoxA(hwnd, text, caption, kind) result(r) bind(c, name="MessageBoxA")
            import :: c_char, c_int, c_int32_t, c_ptr
            type(c_ptr), value :: hwnd
            character(kind=c_char), intent(in) :: text(*), caption(*)
            integer(c_int32_t), value :: kind
            integer(c_int) :: r
        end function MessageBoxA
    end interface

contains

    function WinMain(instance, prev, cmdline, show) result(r) bind(c, name="WinMain")
        type(c_ptr), value :: instance, prev, cmdline
        integer(c_int), value :: show
        integer(c_int) :: r
        r = MessageBoxA(c_null_ptr, "Hello from Fortran!" // c_null_char, &
                        "badc GUI" // c_null_char, MB_ICONINFORMATION)
        r = 0
    end function WinMain
end module gui
