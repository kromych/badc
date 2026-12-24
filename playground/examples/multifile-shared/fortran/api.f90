module api_mod
    use iso_c_binding, only: c_int8_t, c_int32_t, c_int64_t, c_size_t
    use hash_mod, only: fnv1a_32
    implicit none
contains
    function checksum_tagged(tag, bytes, n) result(res) bind(c, name="checksum_tagged")
        integer(c_int32_t), value :: tag
        integer(c_int8_t), intent(in) :: bytes(*)
        integer(c_size_t), value :: n
        integer(c_int32_t) :: res
        integer(c_int64_t) :: mixed, hv
        integer(c_int64_t), parameter :: MASK32 = 4294967295_8
        mixed = iand(iand(int(tag, 8), MASK32) * 2654435761_8, MASK32)
        hv = iand(int(fnv1a_32(bytes, n), 8), MASK32)
        res = int(ieor(mixed, hv), c_int32_t)
    end function checksum_tagged
end module api_mod
