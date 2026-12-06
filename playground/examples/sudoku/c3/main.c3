// Sudoku by backtracking. Each row, column and box keeps the digits it
// holds as a 9-bit mask; the search fills the empty cell with the fewest
// candidates, tries them in increasing order, and stops at a second
// solution, so a puzzle whose solution is unique is searched exhaustively.
module sudoku;
import std::io;

const String[3] PUZZLES = {
    "800000000003600000070090200050007000000045700000100030001000068008500010090000400",
    "100007090030020008009600500005300900010080002600004000300000010040000007007000300",
    "000000010400000000020000000000050407008000300001090000300400200050100000000806000",
};

char[81] cell;
char[81] solution;
uint[9] row;
uint[9] col;
uint[9] box;
int found;
long nodes;

fn int box_of(int i) => i / 27 * 3 + i % 9 / 3;

fn int bits(uint m)
{
    int n = 0;
    for (; m != 0; m &= m - 1) n++;
    return n;
}

fn char digit_of(uint bit)
{
    char d = 1;
    while (bit >>= 1) d++;
    return d;
}

fn void search(int filled)
{
    nodes++;
    if (filled == 81)
    {
        if (found++ == 0) solution = cell;
        return;
    }
    int best = -1;
    int best_count = 10;
    uint best_mask = 0;
    for (int i = 0; i < 81 && best_count > 1; i++)
    {
        if (cell[i] != 0) continue;
        uint m = ~(row[i / 9] | col[i % 9] | box[box_of(i)]) & 0x1ff;
        int n = bits(m);
        if (n < best_count)
        {
            best = i;
            best_count = n;
            best_mask = m;
        }
    }
    int r = best / 9;
    int c = best % 9;
    int b = box_of(best);
    for (uint m = best_mask; m != 0 && found < 2; m &= m - 1)
    {
        uint bit = m & -m;
        cell[best] = digit_of(bit);
        row[r] |= bit;
        col[c] |= bit;
        box[b] |= bit;
        search(filled + 1);
        row[r] &= ~bit;
        col[c] &= ~bit;
        box[b] &= ~bit;
    }
    cell[best] = 0;
}

fn int main()
{
    foreach (p, puzzle : PUZZLES)
    {
        int filled = 0;
        found = 0;
        nodes = 0;
        row = {};
        col = {};
        box = {};
        for (int i = 0; i < 81; i++)
        {
            char d = puzzle[i] - '0';
            cell[i] = d;
            if (d == 0) continue;
            uint bit = 1u << (d - 1);
            row[i / 9] |= bit;
            col[i % 9] |= bit;
            box[box_of(i)] |= bit;
            filled++;
        }
        search(filled);
        io::printfn("puzzle %d: %s, %d nodes", p + 1, found == 1 ? "one solution" : "not unique", nodes);
        for (int r = 0; r < 9; r++)
        {
            for (int c = 0; c < 9; c++)
            {
                io::printf("%d%s", solution[r * 9 + c], c == 8 ? "\n" : c % 3 == 2 ? " | " : " ");
            }
            if (r == 2 || r == 5) io::printn("------+-------+------");
        }
    }
    return 0;
}
