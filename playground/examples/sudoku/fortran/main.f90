! Sudoku by backtracking with 9-bit candidate masks.
program sudoku
    implicit none
    character(len=81) :: puzzles(3)
    integer :: cell(0:80), solution(0:80)
    integer :: row(0:8), col(0:8), box(0:8)
    integer :: found, p, i, d, filled, bit, r, c
    integer(8) :: nodes

    puzzles(1) = '800000000003600000070090200050007000000045700000100030001000068008500010090000400'
    puzzles(2) = '100007090030020008009600500005300900010080002600004000300000010040000007007000300'
    puzzles(3) = '000000010400000000020000000000050407008000300001090000300400200050100000000806000'

    do p = 1, 3
        filled = 0
        found = 0
        nodes = 0_8
        row = 0
        col = 0
        box = 0
        do i = 0, 80
            d = ichar(puzzles(p)(i+1:i+1)) - ichar('0')
            cell(i) = d
            if (d /= 0) then
                bit = ishft(1, d - 1)
                row(i / 9) = ior(row(i / 9), bit)
                col(mod(i, 9)) = ior(col(mod(i, 9)), bit)
                box(box_of(i)) = ior(box(box_of(i)), bit)
                filled = filled + 1
            end if
        end do
        call search(filled)
        if (found == 1) then
            print '(A,I0,A,I0,A)', 'puzzle ', p, ': one solution, ', nodes, ' nodes'
        else
            print '(A,I0,A,I0,A)', 'puzzle ', p, ': not unique, ', nodes, ' nodes'
        end if
        do r = 0, 8
            do c = 0, 8
                if (c == 8) then
                    write(*, '(I0)') solution(r * 9 + c)
                else if (mod(c, 3) == 2) then
                    write(*, '(I0,A)', advance='no') solution(r * 9 + c), ' | '
                else
                    write(*, '(I0,A)', advance='no') solution(r * 9 + c), ' '
                end if
            end do
            if (r == 2 .or. r == 5) then
                print '(A)', '------+-------+------'
            end if
        end do
    end do
contains
    pure integer function box_of(idx) result(b)
        integer, intent(in) :: idx
        b = (idx / 27) * 3 + mod(idx, 9) / 3
    end function box_of

    pure integer function bits(mask) result(n)
        integer, intent(in) :: mask
        integer :: m
        n = 0
        m = mask
        do while (m /= 0)
            m = iand(m, m - 1)
            n = n + 1
        end do
    end function bits

    pure integer function digit_of(bval) result(dig)
        integer, intent(in) :: bval
        integer :: v
        dig = 1
        v = ishft(bval, -1)
        do while (v /= 0)
            dig = dig + 1
            v = ishft(v, -1)
        end do
    end function digit_of

    recursive subroutine search(cnt)
        integer, intent(in) :: cnt
        integer :: idx, best, best_count, best_mask, m, n, rr, cc, bb, bval

        nodes = nodes + 1_8
        if (cnt == 81) then
            if (found == 0) then
                solution = cell
            end if
            found = found + 1
            return
        end if

        best = -1
        best_count = 10
        best_mask = 0
        do idx = 0, 80
            if (best_count <= 1) exit
            if (cell(idx) /= 0) cycle
            m = iand(not(ior(row(idx / 9), ior(col(mod(idx, 9)), box(box_of(idx))))), 511)
            n = bits(m)
            if (n < best_count) then
                best = idx
                best_count = n
                best_mask = m
            end if
        end do

        rr = best / 9
        cc = mod(best, 9)
        bb = box_of(best)
        m = best_mask
        do while (m /= 0 .and. found < 2)
            bval = iand(m, -m)
            cell(best) = digit_of(bval)
            row(rr) = ior(row(rr), bval)
            col(cc) = ior(col(cc), bval)
            box(bb) = ior(box(bb), bval)
            call search(cnt + 1)
            row(rr) = iand(row(rr), not(bval))
            col(cc) = iand(col(cc), not(bval))
            box(bb) = iand(box(bb), not(bval))
            m = iand(m, m - 1)
        end do
        cell(best) = 0
    end subroutine search
end program sudoku
