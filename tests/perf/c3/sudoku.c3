module sudoku;

const char*[11] PUZZLES = {
    "800000000003600000070090200050007000000045700000100030001000068008500010090000400",
    "100007090030020008009600500005300900010080002600004000300000010040000007007000300",
    "100000002090400050006000700050903000000070000000850040700000600030009080002000001",
    "000000039000001005003050800008090006070002000100400000009080050020000600400700000",
    "000000012000000003002300400001800005060070800000009000008500000900040500470006000",
    "000000000000003085001020000000507000004000100090000000500000073002010000000040009",
    "000000010400000000020000000000050407008000300001090000300400200050100000000806000",
    "000000010400000000020000000000050604008000300001090000300400200050100000000807000",
    "000000012000035000000600070700000300000400800100000000000120000080000040050000600",
    "000000012003600000000007000410020000000500300700000600280000040000300500000000000",
    "000000012008030000000000040120500000000004700060000000507000300000620000000100000",
};

struct Solver
{
    char[81] cell;
    char[81] solution;
    uint[9] row;
    uint[9] col;
    uint[9] box;
    int found;
    long nodes;
}

char[81] box_of;
char[512] bit_count;
char[512] lowest_digit;

fn void init_tables()
{
    for (int i = 0; i < 81; i++) box_of[i] = (char)(i / 27 * 3 + i % 9 / 3);
    for (uint m = 1; m < 512; m++)
    {
        bit_count[m] = (char)(bit_count[m >> 1] + (m & 1));
        uint d = 1;
        while (((m >> (d - 1)) & 1) == 0) d++;
        lowest_digit[m] = (char)d;
    }
}

fn void search(Solver* s, int filled)
{
    s.nodes++;
    if (filled == 81)
    {
        if (s.found++ == 0) s.solution = s.cell;
        return;
    }
    int best = -1;
    int best_count = 10;
    uint best_mask = 0;
    for (int i = 0; i < 81; i++)
    {
        if (s.cell[i] != 0) continue;
        uint m = ~(s.row[i / 9] | s.col[i % 9] | s.box[box_of[i]]) & 0x1ff;
        if (bit_count[m] < best_count)
        {
            best = i;
            best_count = bit_count[m];
            best_mask = m;
            if (best_count <= 1) break;
        }
    }
    int r = best / 9;
    int c = best % 9;
    int b = box_of[best];
    for (uint m = best_mask; m != 0 && s.found < 2; m &= m - 1)
    {
        uint bit = m & -m;
        s.cell[best] = lowest_digit[bit];
        s.row[r] |= bit;
        s.col[c] |= bit;
        s.box[b] |= bit;
        search(s, filled + 1);
        s.row[r] &= ~bit;
        s.col[c] &= ~bit;
        s.box[b] &= ~bit;
    }
    s.cell[best] = 0;
}

fn bool solve(Solver* s, char* puzzle)
{
    int filled = 0;
    for (int i = 0; i < 81; i++)
    {
        char d = puzzle[i] - '0';
        if (d == 0) continue;
        uint bit = 1u << (d - 1);
        if (((s.row[i / 9] | s.col[i % 9] | s.box[box_of[i]]) & bit) != 0) return false;
        s.cell[i] = d;
        s.row[i / 9] |= bit;
        s.col[i % 9] |= bit;
        s.box[box_of[i]] |= bit;
        filled++;
    }
    search(s, filled);
    return s.found == 1;
}

fn double bench(int reps) @export("bench")
{
    init_tables();
    uint checksum = 0;
    long[11] first_nodes;
    for (int r = 0; r < reps; r++)
    {
        foreach (p, puzzle : PUZZLES)
        {
            Solver s;
            if (!solve(&s, puzzle)) return -1;
            if (r == 0) first_nodes[p] = s.nodes;
            if (s.nodes != first_nodes[p]) return -1;
            foreach (digit : s.solution) checksum = checksum * 31u + digit;
        }
    }
    return (double)checksum;
}
