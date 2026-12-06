// N-queens: the placements of n queens on an n x n board with no two in a
// column or on a diagonal, counted by backtracking one row at a time. The
// taken columns and both diagonal directions are bit masks; the diagonals
// move one bit per row, a row's free squares are the complement of their
// union, and x & -x takes the lowest of them.
module nqueens;
import std::io;

const int MAX_N = 10;

fn long place(uint cols, uint left, uint right, uint full)
{
    if (cols == full) return 1;
    long count = 0;
    uint free = full & ~(cols | left | right);
    while (free != 0)
    {
        uint bit = free & -free;
        free ^= bit;
        count += place(cols | bit, (left | bit) << 1, (right | bit) >> 1, full);
    }
    return count;
}

fn int main()
{
    long total = 0;
    for (int n = 1; n <= MAX_N; n++)
    {
        long count = place(0, 0, 0, (1u << n) - 1);
        io::printfn("%2d queens: %d", n, count);
        total += count;
    }
    io::printfn("total: %d", total);
    return 0;
}
