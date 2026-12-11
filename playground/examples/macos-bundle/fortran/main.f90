! macOS AArch64 Loadable Bundle (.bundle, Mach-O MH_BUNDLE for dlopen)
module bundle_mod
    use iso_c_binding, only: c_int32_t, c_int64_t
    implicit none
contains
    function bundle_api_version() result(v) bind(c, name="bundle_api_version")
        integer(c_int32_t) :: v
        v = 1
    end function bundle_api_version

    function bundle_transform(x, scale) result(res) bind(c, name="bundle_transform")
        integer(c_int64_t), value :: x, scale
        integer(c_int64_t) :: res
        res = x * scale + 1_8
    end function bundle_transform
end module bundle_mod
