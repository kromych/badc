! Dynamic ALLOCATABLE heap array + recursive quicksort.
program qsort_demo
    implicit none
    integer, parameter :: N = 16
    integer(8), parameter :: MASK32 = 4294967295_8
    integer, allocatable :: a(:)
    integer(8) :: seed
    integer :: i

    allocate(a(N))
    seed = 2026_8
    do i = 1, N
        seed = iand(seed * 1103515245_8 + 12345_8, MASK32)
        a(i) = int(mod(ishft(seed, -16), 100_8))
    end do
    call quicksort(a, 1, N)
    do i = 1, N
        if (i == 1) then
            write(*, '(I0)', advance='no') a(i)
        else
            write(*, '(A,I0)', advance='no') ' ', a(i)
        end if
    end do
    write(*, '(A)') ''
    deallocate(a)
contains
    recursive subroutine quicksort(arr, lo, hi)
        integer, intent(inout) :: arr(:)
        integer, intent(in) :: lo, hi
        integer :: i, j, pivot, tmp
        if (lo >= hi) return
        pivot = arr((lo + hi) / 2)
        i = lo
        j = hi
        do
            do while (arr(i) < pivot)
                i = i + 1
            end do
            do while (arr(j) > pivot)
                j = j - 1
            end do
            if (i >= j) exit
            tmp = arr(i)
            arr(i) = arr(j)
            arr(j) = tmp
            i = i + 1
            j = j - 1
        end do
        call quicksort(arr, lo, j)
        call quicksort(arr, j + 1, hi)
    end subroutine quicksort
end program qsort_demo
