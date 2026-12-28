//! Backtracking sudoku solver that fills the cell with the fewest candidates first.

use std::ffi::c_int;

const PUZZLES: [&str; 11] = [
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
];

/// The box of each cell.
static BOX_OF: [u8; 81] = {
    let mut boxes = [0; 81];
    let mut i = 0;
    while i < boxes.len() {
        boxes[i] = (i / 27 * 3 + i % 9 / 3) as u8;
        i += 1;
    }
    boxes
};

/// The number of digits in each mask.
static BIT_COUNT: [u8; 512] = {
    let mut counts = [0; 512];
    let mut mask = 1;
    while mask < counts.len() {
        counts[mask] = mask.count_ones() as u8;
        mask += 1;
    }
    counts
};

/// The lowest digit in each mask.
static LOWEST_DIGIT: [u8; 512] = {
    let mut digits = [0; 512];
    let mut mask = 1;
    while mask < digits.len() {
        digits[mask] = mask.trailing_zeros() as u8 + 1;
        mask += 1;
    }
    digits
};

struct Solver {
    cells: [u8; 81],
    rows: [u32; 9],
    columns: [u32; 9],
    boxes: [u32; 9],
    found: usize,
    nodes: usize,
    solution: [u8; 81],
}

impl Solver {
    /// Sets up the givens, or returns `None` if two of them clash.
    fn new(puzzle: &str) -> Option<Self> {
        let mut solver = Solver {
            cells: [0; 81],
            rows: [0; 9],
            columns: [0; 9],
            boxes: [0; 9],
            found: 0,
            nodes: 0,
            solution: [0; 81],
        };
        for (cell, byte) in puzzle.bytes().enumerate() {
            let digit = byte - b'0';
            if digit == 0 {
                continue;
            }
            let bit = 1 << (digit - 1);
            if solver.candidates(cell) & bit == 0 {
                return None;
            }
            solver.cells[cell] = digit;
            solver.toggle(cell, bit);
        }
        Some(solver)
    }

    /// The digits that the row, the column, and the box of a cell leave.
    fn candidates(&self, cell: usize) -> u32 {
        let used =
            self.rows[cell / 9] | self.columns[cell % 9] | self.boxes[usize::from(BOX_OF[cell])];
        !used & 0x1ff
    }

    fn toggle(&mut self, cell: usize, bit: u32) {
        self.rows[cell / 9] ^= bit;
        self.columns[cell % 9] ^= bit;
        self.boxes[usize::from(BOX_OF[cell])] ^= bit;
    }

    /// Counts the solutions, up to two.
    fn search(&mut self, filled: usize) {
        self.nodes += 1;
        if filled == 81 {
            if self.found == 0 {
                self.solution = self.cells;
            }
            self.found += 1;
            return;
        }
        let (mut best, mut fewest, mut mask) = (0, 10, 0);
        for (cell, &digit) in self.cells.iter().enumerate() {
            if digit != 0 {
                continue;
            }
            let candidates = self.candidates(cell);
            let count = BIT_COUNT[candidates as usize];
            if count < fewest {
                (best, fewest, mask) = (cell, count, candidates);
                if count <= 1 {
                    break;
                }
            }
        }
        while mask != 0 && self.found < 2 {
            let bit = mask & mask.wrapping_neg();
            mask ^= bit;
            self.cells[best] = LOWEST_DIGIT[bit as usize];
            self.toggle(best, bit);
            self.search(filled + 1);
            self.toggle(best, bit);
        }
        self.cells[best] = 0;
    }
}

/// Returns the solution if there is only one, and the number of nodes searched.
fn solve(puzzle: &str) -> Option<([u8; 81], usize)> {
    let mut solver = Solver::new(puzzle)?;
    let givens = solver.cells.iter().filter(|&&digit| digit != 0).count();
    solver.search(givens);
    (solver.found == 1).then_some((solver.solution, solver.nodes))
}

fn checksum(reps: usize) -> Option<u32> {
    let mut checksum = 0_u32;
    let mut first_nodes = [0; PUZZLES.len()];
    for rep in 0..reps {
        for (puzzle, first) in PUZZLES.iter().zip(&mut first_nodes) {
            let (solution, nodes) = solve(puzzle)?;
            if rep == 0 {
                *first = nodes;
            }
            if nodes != *first {
                return None;
            }
            for digit in solution {
                checksum = checksum.wrapping_mul(31).wrapping_add(u32::from(digit));
            }
        }
    }
    Some(checksum)
}

#[unsafe(no_mangle)]
pub extern "C" fn bench(reps: c_int) -> f64 {
    checksum(reps as usize).map_or(-1.0, f64::from)
}
