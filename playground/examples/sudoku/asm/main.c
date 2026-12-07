// Sudoku by backtracking, with the search in hand-written assembly
// (search.S): this file sets up the board and prints what it finds. Each
// row, column and box keeps the digits it holds as a 9-bit mask; the
// search fills the empty cell with the fewest candidates, tries them in
// increasing order, and stops at a second solution, so a puzzle whose
// solution is unique is searched exhaustively. Build it (Output: Download
// Binary) and run it.
#include <stddef.h>
#include <stdio.h>

static const char *const puzzles[] = {
    "800000000003600000070090200050007000000045700000100030001000068008500010090000400",
    "100007090030020008009600500005300900010080002600004000300000010040000007007000300",
    "000000010400000000020000000000050407008000300001090000300400200050100000000806000",
};

struct board {
    unsigned used[27];          // rows 0-8, columns 9-17, boxes 18-26
    int found;
    long long nodes;
    unsigned char unit[81][3];  // each cell's row, column and box
    unsigned char cell[81];
    unsigned char solution[81];
};

_Static_assert(offsetof(struct board, found) == 108 && offsetof(struct board, nodes) == 112 &&
                   offsetof(struct board, unit) == 120 && offsetof(struct board, cell) == 363 &&
                   offsetof(struct board, solution) == 444,
               "the offsets search.S uses");

// search.S: the search from a board with `filled` digits.
void search(struct board *b, int filled);

int main(void)
{
    static struct board b;
    for (int i = 0; i < 81; i++) {
        b.unit[i][0] = (unsigned char)(i / 9);
        b.unit[i][1] = (unsigned char)(9 + i % 9);
        b.unit[i][2] = (unsigned char)(18 + i / 27 * 3 + i % 9 / 3);
    }
    for (int p = 0; p < 3; p++) {
        int filled = 0;
        b.found = 0;
        b.nodes = 0;
        for (int u = 0; u < 27; u++)
            b.used[u] = 0;
        for (int i = 0; i < 81; i++) {
            int d = puzzles[p][i] - '0';
            b.cell[i] = (unsigned char)d;
            if (d != 0) {
                for (int k = 0; k < 3; k++)
                    b.used[b.unit[i][k]] |= 1u << (d - 1);
                filled++;
            }
        }
        search(&b, filled);
        printf("puzzle %d: %s, %lld nodes\n", p + 1, b.found == 1 ? "one solution" : "not unique", b.nodes);
        for (int r = 0; r < 9; r++) {
            for (int c = 0; c < 9; c++)
                printf("%d%s", b.solution[r * 9 + c], c == 8 ? "\n" : c % 3 == 2 ? " | " : " ");
            if (r == 2 || r == 5)
                printf("------+-------+------\n");
        }
    }
    return 0;
}
