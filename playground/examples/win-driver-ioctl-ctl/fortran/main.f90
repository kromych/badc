! The user-mode program of the IOCTL driver: it opens \\.\BadcIoctl and
! sends the driver's METHOD_BUFFERED control codes with DeviceIoControl.
!   badc_ioctl_ctl.exe [message]   the statistics, and a message XORed twice
!   badc_ioctl_ctl.exe --reset     resets the statistics
module ioctl_ctl
    use iso_c_binding
    use iso_fortran_env, only: error_unit
    implicit none
    private
    public :: run

    integer(c_int32_t), parameter :: GENERIC_READ = int(z'80000000', c_int32_t)
    integer(c_int32_t), parameter :: GENERIC_WRITE = int(z'40000000', c_int32_t)
    integer(c_int32_t), parameter :: OPEN_EXISTING = 3, FILE_ATTRIBUTE_NORMAL = int(z'80', c_int32_t)

    ! The protocol of ioctl_shared.h in the driver's example.
    character(len=*), parameter :: DEVICE_NAME = '\\.\BadcIoctl'
    integer, parameter :: MAX_PAYLOAD = 64
    integer(c_int32_t), parameter :: DEVICE_TYPE = int(z'8000', c_int32_t), METHOD_BUFFERED = 0
    integer(c_int32_t), parameter :: FILE_READ_ACCESS = 1, FILE_WRITE_ACCESS = 2

    type, bind(c) :: driver_info
        integer(c_int32_t) :: version = 0, reserved = 0
        integer(c_int64_t) :: ioctl_count = 0, bytes_transformed = 0
    end type driver_info

    type, bind(c) :: echo_request
        integer(c_int8_t) :: key = 0
        integer(c_int8_t) :: reserved(3) = 0
        integer(c_int32_t) :: length = 0
        integer(c_int8_t) :: data(MAX_PAYLOAD) = 0
    end type echo_request

    type, bind(c) :: echo_response
        integer(c_int32_t) :: length = 0, sequence = 0
        integer(c_int8_t) :: data(MAX_PAYLOAD) = 0
    end type echo_response

    interface
        function CreateFileA(name, access, share, security, disposition, flags, template) &
                result(h) bind(c, name="CreateFileA")
            import :: c_char, c_int32_t, c_ptr
            character(kind=c_char), intent(in) :: name(*)
            integer(c_int32_t), value :: access, share, disposition, flags
            type(c_ptr), value :: security, template
            type(c_ptr) :: h
        end function CreateFileA

        function DeviceIoControl(device, code, in, in_size, out, out_size, returned, overlapped) &
                result(ok) bind(c, name="DeviceIoControl")
            import :: c_int, c_int32_t, c_ptr
            type(c_ptr), value :: device, in, out, overlapped
            integer(c_int32_t), value :: code, in_size, out_size
            integer(c_int32_t), intent(out) :: returned
            integer(c_int) :: ok
        end function DeviceIoControl

        function CloseHandle(h) result(ok) bind(c, name="CloseHandle")
            import :: c_int, c_ptr
            type(c_ptr), value :: h
            integer(c_int) :: ok
        end function CloseHandle

        function GetLastError() result(err) bind(c, name="GetLastError")
            import :: c_int32_t
            integer(c_int32_t) :: err
        end function GetLastError
    end interface

contains

    pure integer(c_int32_t) function ctl_code(fn, access)
        integer(c_int32_t), intent(in) :: fn, access
        ctl_code = ior(ior(ishft(DEVICE_TYPE, 16), ishft(access, 14)), ior(ishft(fn, 2), METHOD_BUFFERED))
    end function ctl_code

    integer(c_int32_t) function ioctl_get_info()
        ioctl_get_info = ctl_code(int(z'800', c_int32_t), FILE_READ_ACCESS)
    end function ioctl_get_info

    integer(c_int32_t) function ioctl_echo_xor()
        ioctl_echo_xor = ctl_code(int(z'801', c_int32_t), ior(FILE_READ_ACCESS, FILE_WRITE_ACCESS))
    end function ioctl_echo_xor

    integer(c_int32_t) function ioctl_reset_stats()
        ioctl_reset_stats = ctl_code(int(z'802', c_int32_t), FILE_WRITE_ACCESS)
    end function ioctl_reset_stats

    logical function control(device, code, name, in, in_size, out, out_size)
        type(c_ptr), intent(in) :: device, in, out
        integer(c_int32_t), intent(in) :: code
        character(len=*), intent(in) :: name
        integer, intent(in) :: in_size, out_size
        integer(c_int32_t) :: returned
        control = DeviceIoControl(device, code, in, int(in_size, c_int32_t), out, &
                                  int(out_size, c_int32_t), returned, c_null_ptr) /= 0
        if (.not. control) write (error_unit, '(A,A,I0,A)') name, ' failed (err=', GetLastError(), ')'
    end function control

    subroutine query_info(device)
        type(c_ptr), intent(in) :: device
        type(driver_info), target :: info
        if (.not. control(device, ioctl_get_info(), 'IOCTL_BADC_GET_INFO', c_null_ptr, 0, &
                          c_loc(info), storage_size(info) / 8)) return
        print '(A,I0,A,I0,A,I0,A,I0)', 'Driver v', ishft(info%version, -16), '.', &
            iand(info%version, int(z'FFFF', c_int32_t)), '  ioctls=', info%ioctl_count, &
            '  bytes=', info%bytes_transformed
    end subroutine query_info

    logical function send_xor(device, key, in, n, out)
        type(c_ptr), intent(in) :: device
        integer(c_int8_t), intent(in) :: key, in(:)
        integer, intent(in) :: n
        type(echo_response), target, intent(out) :: out
        type(echo_request), target :: req
        integer :: len
        len = min(n, MAX_PAYLOAD)
        req%key = key
        req%length = len
        req%data(1:len) = in(1:len)
        send_xor = control(device, ioctl_echo_xor(), 'IOCTL_BADC_ECHO_XOR', c_loc(req), &
                           storage_size(req) / 8, c_loc(out), storage_size(out) / 8)
    end function send_xor

    function hex(bytes) result(s)
        integer(c_int8_t), intent(in) :: bytes(:)
        character(len=max(3 * size(bytes) - 1, 0)) :: s
        character(len=16), parameter :: digits = '0123456789abcdef'
        integer :: i, b
        s = ' '
        do i = 1, size(bytes)
            b = iand(int(bytes(i)), 255)
            s(3*i-2:3*i-2) = digits(b/16+1:b/16+1)
            s(3*i-1:3*i-1) = digits(mod(b, 16)+1:mod(b, 16)+1)
        end do
    end function hex

    function text(bytes) result(s)
        integer(c_int8_t), intent(in) :: bytes(:)
        character(len=size(bytes)) :: s
        integer :: i
        do i = 1, size(bytes)
            s(i:i) = achar(iand(int(bytes(i)), 255))
        end do
    end function text

    integer function exchange(device) result(status)
        type(c_ptr), intent(in) :: device
        integer(c_int8_t), parameter :: key = int(z'5A', c_int8_t)
        character(len=256) :: arg
        character(len=:), allocatable :: msg
        integer(c_int8_t) :: bytes(MAX_PAYLOAD)
        type(echo_response) :: encoded, decoded
        integer :: n, i

        status = 1
        if (command_argument_count() > 0) then
            call get_command_argument(1, arg, n)
            msg = arg(1:min(n, len(arg)))
        else
            msg = 'Hello from user mode via badc!'
        end if

        if (msg == '--reset') then
            if (.not. control(device, ioctl_reset_stats(), 'IOCTL_BADC_RESET_STATS', c_null_ptr, 0, &
                              c_null_ptr, 0)) return
            print '(A)', 'Driver statistics reset.'
            call query_info(device)
            status = 0
            return
        end if

        n = min(len(msg), MAX_PAYLOAD)
        do i = 1, n
            bytes(i) = int(ichar(msg(i:i)), c_int8_t)
        end do
        call query_info(device)

        if (.not. send_xor(device, key, bytes, n, encoded)) return
        print '(A,I0,4A)', 'Encoded (#', encoded%sequence, ', key=0x', hex([key]), '): ', &
            hex(encoded%data(1:min(encoded%length, MAX_PAYLOAD)))

        if (.not. send_xor(device, key, encoded%data, int(encoded%length), decoded)) return
        print '(A,I0,A,A)', 'Decoded (#', decoded%sequence, '): ', &
            text(decoded%data(1:min(decoded%length, MAX_PAYLOAD)))

        call query_info(device)
        status = 0
    end function exchange

    integer function run() result(status)
        type(c_ptr) :: device
        integer(c_int) :: ok
        device = CreateFileA(DEVICE_NAME // c_null_char, ior(GENERIC_READ, GENERIC_WRITE), 0_c_int32_t, &
                             c_null_ptr, OPEN_EXISTING, FILE_ATTRIBUTE_NORMAL, c_null_ptr)
        if (transfer(device, 0_c_intptr_t) == -1_c_intptr_t) then
            write (error_unit, '(A,A,A,I0,A)') 'Failed to open ', DEVICE_NAME, ' (err=', GetLastError(), &
                '). Is the IOCTL driver started?'
            status = 1
            return
        end if
        status = exchange(device)
        ok = CloseHandle(device)
    end function run
end module ioctl_ctl

program badc_ioctl_ctl
    use ioctl_ctl, only: run
    implicit none
    if (run() /= 0) stop 1
end program badc_ioctl_ctl
