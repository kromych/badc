function bench(reps) bind(c)
  use iso_c_binding
  implicit none
  integer(c_int), value :: reps
  real(c_double) :: bench
  character(len=81), parameter :: puzzles(11) = [ &
    "800000000003600000070090200050007000000045700000100030001000068008500010090000400", &
    "100007090030020008009600500005300900010080002600004000300000010040000007007000300", &
    "100000002090400050006000700050903000000070000000850040700000600030009080002000001", &
    "000000039000001005003050800008090006070002000100400000009080050020000600400700000", &
    "000000012000000003002300400001800005060070800000009000008500000900040500470006000", &
    "000000000000003085001020000000507000004000100090000000500000073002010000000040009", &
    "000000010400000000020000000000050407008000300001090000300400200050100000000806000", &
    "000000010400000000020000000000050604008000300001090000300400200050100000000807000", &
    "000000012000035000000600070700000300000400800100000000000120000080000040050000600", &
    "000000012003600000000007000410020000000500300700000600280000040000300500000000000", &
    "000000012008030000000000040120500000000004700060000000507000300000620000000100000" ]
  integer(c_int8_t) :: cell(0:80), solution(0:80), box_of(0:80)
  integer(c_int8_t) :: bit_count(0:511), lowest_digit(0:511)
  integer :: row(0:8), col(0:8), box(0:8), found
  integer(c_int64_t) :: nodes, first_nodes(11)
  integer :: checksum, r, p, i, m, d

  do i = 0, 80
    box_of(i) = int(i/27*3 + mod(i,9)/3,1)
  end do
  bit_count(0) = 0
  do m = 1, 511
    bit_count(m) = int(bit_count(ishft(m,-1)) + iand(m,1),1)
    d = 1
    do while (.not. btest(m,d-1))
      d = d + 1
    end do
    lowest_digit(m) = int(d,1)
  end do
  bench = -1
  checksum = 0
  do r = 1, reps
    do p = 1, 11
      call solve(puzzles(p))
      if (found /= 1) return
      if (r == 1) first_nodes(p) = nodes
      if (nodes /= first_nodes(p)) return
      do i = 0, 80
        checksum = checksum * 31 + solution(i)
      end do
    end do
  end do
  bench = dble(iand(int(checksum,8),4294967295_8))
contains
  subroutine solve(puzzle)
    character(len=81), intent(in) :: puzzle
    integer :: filled, bit, d, i, r, c, b
    found = 0
    nodes = 0
    row = 0
    col = 0
    box = 0
    filled = 0
    do i = 0, 80
      d = iachar(puzzle(i+1:i+1)) - iachar('0')
      cell(i) = int(d,1)
      if (d == 0) cycle
      r = i/9
      c = mod(i,9)
      b = box_of(i)
      bit = ishft(1,d-1)
      if (iand(ior(ior(row(r),col(c)),box(b)),bit) /= 0) return
      row(r) = ior(row(r),bit)
      col(c) = ior(col(c),bit)
      box(b) = ior(box(b),bit)
      filled = filled + 1
    end do
    call search(filled)
  end subroutine

  recursive subroutine search(filled)
    integer, intent(in) :: filled
    integer :: best, best_count, best_mask, m, i, r, c, b, bit
    nodes = nodes + 1
    if (filled == 81) then
      if (found == 0) solution = cell
      found = found + 1
      return
    end if

    best = -1
    best_count = 10
    best_mask = 0
    do i = 0, 80
      if (cell(i) /= 0) cycle
      m = iand(not(ior(ior(row(i/9),col(mod(i,9))),box(box_of(i)))),511)
      if (bit_count(m) < best_count) then
        best = i
        best_count = bit_count(m)
        best_mask = m
        if (best_count <= 1) exit
      end if
    end do
    r = best/9
    c = mod(best,9)
    b = box_of(best)
    m = best_mask
    do while (m /= 0 .and. found < 2)
      bit = iand(m,-m)
      cell(best) = lowest_digit(bit)
      row(r) = ior(row(r),bit)
      col(c) = ior(col(c),bit)
      box(b) = ior(box(b),bit)
      call search(filled+1)
      row(r) = iand(row(r),not(bit))
      col(c) = iand(col(c),not(bit))
      box(b) = iand(box(b),not(bit))
      m = iand(m,m-1)
    end do
    cell(best) = 0
  end subroutine
end function
