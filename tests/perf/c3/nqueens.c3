module nqueens;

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

fn double bench(int max_n) @export("bench")
{
    long total = 0;
    for (int n = 1; n <= max_n; n++) total += place(0, 0, 0, (1u << n) - 1);
    return (double)total;
}
