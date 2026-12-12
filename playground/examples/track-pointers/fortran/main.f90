! An array allocated with ALLOCATE and read through a pointer after
! DEALLOCATE frees it.
program use_after_free
    implicit none
    integer, pointer :: buf(:), alias(:)
    integer :: value

    allocate(buf(4))
    buf(1) = 42
    print '(A,I0)', 'before free: buf[0] = ', buf(1)
    alias => buf
    deallocate(buf)

    ! With --track-pointers, the SSA interpreter stops here:
    value = alias(1)
    print '(A,I0)', 'after free:  buf[0] = ', value
end program use_after_free
