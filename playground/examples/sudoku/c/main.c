// Sudoku by backtracking. Each row, column and box keeps the digits it
// holds as a 9-bit mask; the search fills the empty cell with the fewest
// candidates, tries them in increasing order, and stops at a second
// solution, so a puzzle whose solution is unique is searched exhaustively.
#include <stdio.h>

static const char *const puzzles[] = {
    "800000000003600000070090200050007000000045700000100030001000068008500010090000400",
    "100007090030020008009600500005300900010080002600004000300000010040000007007000300",
    "000000010400000000020000000000050407008000300001090000300400200050100000000806000",
};

static unsigned char cell[81], solution[81];
static unsigned row[9], col[9], box[9];
static int found;
static long nodes;

static int box_of(int i) { return i / 27 * 3 + i % 9 / 3; }

static int bits(unsigned m)
{
    int n = 0;
    for (; m != 0; m &= m - 1)
        n++;
    return n;
}

static int digit_of(unsigned bit)
{
    int d = 1;
    while (bit >>= 1)
        d++;
    return d;
}

static void search(int filled)
{
    nodes++;
    if (filled == 81) {
        if (found++ == 0)
            for (int i = 0; i < 81; i++)
                solution[i] = cell[i];
        return;
    }
    int best = -1, best_count = 10;
    unsigned best_mask = 0;
    for (int i = 0; i < 81 && best_count > 1; i++) {
        if (cell[i] != 0)
            continue;
        unsigned m = ~(row[i / 9] | col[i % 9] | box[box_of(i)]) & 0x1ff;
        int n = bits(m);
        if (n < best_count) {
            best = i;
            best_count = n;
            best_mask = m;
        }
    }
    int r = best / 9, c = best % 9, b = box_of(best);
    for (unsigned m = best_mask; m != 0 && found < 2; m &= m - 1) {
        unsigned bit = m & -m;
        cell[best] = (unsigned char)digit_of(bit);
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

int main(void)
{
    for (int p = 0; p < 3; p++) {
        int filled = 0;
        found = 0;
        nodes = 0;
        for (int i = 0; i < 9; i++)
            row[i] = col[i] = box[i] = 0;
        for (int i = 0; i < 81; i++) {
            int d = puzzles[p][i] - '0';
            cell[i] = (unsigned char)d;
            if (d != 0) {
                unsigned bit = 1u << (d - 1);
                row[i / 9] |= bit;
                col[i % 9] |= bit;
                box[box_of(i)] |= bit;
                filled++;
            }
        }
        search(filled);
        printf("puzzle %d: %s, %ld nodes\n", p + 1, found == 1 ? "one solution" : "not unique", nodes);
        for (int r = 0; r < 9; r++) {
            for (int c = 0; c < 9; c++)
                printf("%d%s", solution[r * 9 + c], c == 8 ? "\n" : c % 3 == 2 ? " | " : " ");
            if (r == 2 || r == 5)
                printf("------+-------+------\n");
        }
    }
    return 0;
}
