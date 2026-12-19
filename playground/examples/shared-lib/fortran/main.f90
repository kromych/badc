! Shared library (.so / .dylib / .dll) exporting C-ABI symbols via BIND(C).
module libdemo
    use iso_c_binding, only: c_int8_t, c_int32_t, c_int64_t, c_size_t
    implicit none
contains
    function add_i64(a, b) result(res) bind(c, name="add_i64")
        integer(c_int64_t), value :: a, b
        integer(c_int64_t) :: res
        res = a + b
    end function add_i64

    function fnv1a_32(bytes, n) result(h) bind(c, name="fnv1a_32")
        integer(c_int8_t), intent(in) :: bytes(*)
        integer(c_size_t), value :: n
        integer(c_int32_t) :: h
        integer(c_int64_t) :: acc, bval, i
        integer(c_int64_t), parameter :: MASK32 = 4294967295_8
        acc = 2166136261_8
        do i = 1_8, n
            bval = iand(int(bytes(i), 8), 255_8)
            acc = ieor(acc, bval)
            acc = iand(acc * 16777619_8, MASK32)
        end do
        h = int(acc, c_int32_t)
    end function fnv1a_32
end module libdemo
