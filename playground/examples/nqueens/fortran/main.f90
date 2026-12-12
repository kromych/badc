! N-queens: count placements of n queens on an n x n board using bit masks.
program nqueens
    implicit none
    integer, parameter :: MAX_N = 10
    integer :: n
    integer(8) :: count, total

    total = 0_8
    do n = 1, MAX_N
        count = place(0, 0, 0, ishft(1, n) - 1)
        print '(I2,A,I0)', n, ' queens: ', count
        total = total + count
    end do
    print '(A,I0)', 'total: ', total
contains
    recursive function place(cols, left, right, full) result(cnt)
        integer, intent(in) :: cols, left, right, full
        integer(8) :: cnt
        integer :: free_sq, bit

        if (cols == full) then
            cnt = 1_8
            return
        end if
        cnt = 0_8
        free_sq = iand(full, not(ior(cols, ior(left, right))))
        do while (free_sq /= 0)
            bit = iand(free_sq, -free_sq)
            free_sq = ieor(free_sq, bit)
            cnt = cnt + place(ior(cols, bit), ishft(ior(left, bit), 1), &
                              ishft(ior(right, bit), -1), full)
        end do
    end function place
end program nqueens
