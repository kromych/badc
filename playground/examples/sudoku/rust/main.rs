//! Sudoku by backtracking. Each row, column, and box keeps its digits as a set
//! of 9 bits. The search fills the empty cell with the fewest candidates, tries
//! them in increasing order, and stops at a second solution, so a puzzle whose
//! solution is unique is searched exhaustively.

use std::fmt;

const PUZZLES: [&str; 3] = [
    "800000000003600000070090200050007000000045700000100030001000068008500010090000400",
    "100007090030020008009600500005300900010080002600004000300000010040000007007000300",
    "000000010400000000020000000000050407008000300001090000300400200050100000000806000",
];

/// A set of the digits from 1 to 9.
#[derive(Clone, Copy, Default, PartialEq)]
struct Digits(u16);

impl Digits {
    fn one(digit: u8) -> Self {
        Self(1 << (digit - 1))
    }
    fn len(self) -> u32 {
        self.0.count_ones()
    }
    fn iter(self) -> impl Iterator<Item = u8> {
        (1..=9).filter(move |&digit| self.0 & Self::one(digit).0 != 0)
    }
}

#[derive(Clone)]
struct Board {
    /// 0 stands for an empty cell.
    cells: [u8; 81],
    /// What the rows, the columns, and the boxes hold.
    units: [[Digits; 9]; 3],
}

impl Board {
    fn parse(text: &str) -> Self {
        let mut board = Self { cells: [0; 81], units: Default::default() };
        for (at, digit) in text.bytes().map(|b| b - b'0').enumerate() {
            if digit != 0 {
                board.toggle(at, digit);
            }
        }
        board
    }

    /// The row, the column, and the box of a cell.
    fn units_of(at: usize) -> [usize; 3] {
        let (row, column) = (at / 9, at % 9);
        [row, column, row / 3 * 3 + column / 3]
    }

    /// Puts the digit into the cell, or takes it out of it.
    fn toggle(&mut self, at: usize, digit: u8) {
        self.cells[at] ^= digit;
        for (units, i) in self.units.iter_mut().zip(Self::units_of(at)) {
            units[i].0 ^= Digits::one(digit).0;
        }
    }

    fn candidates(&self, at: usize) -> Digits {
        let units = self.units.iter().zip(Self::units_of(at));
        Digits(!units.fold(0, |taken, (units, i)| taken | units[i].0) & 0x1ff)
    }

    /// The first empty cell with at most one candidate, or else one with the fewest.
    fn next_cell(&self) -> Option<(usize, Digits)> {
        let empty = (0..81).filter(|&at| self.cells[at] == 0);
        let mut empty = empty.map(|at| (at, self.candidates(at)));
        let all = empty.clone();
        let is_clear = |(_, digits): &(usize, Digits)| digits.len() <= 1;
        empty.find(is_clear).or_else(|| all.min_by_key(|(_, digits)| digits.len()))
    }
}

impl fmt::Display for Board {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        for (r, row) in self.cells.chunks(9).enumerate() {
            if r == 3 || r == 6 {
                writeln!(f, "------+-------+------")?;
            }
            let boxes: Vec<_> = row
                .chunks(3)
                .map(|cells| cells.iter().map(u8::to_string).collect::<Vec<_>>().join(" "))
                .collect();
            writeln!(f, "{}", boxes.join(" | "))?;
        }
        Ok(())
    }
}

#[derive(Default)]
struct Search {
    solutions: Vec<Board>,
    nodes: u64,
}

impl Search {
    fn run(&mut self, board: &mut Board) {
        self.nodes += 1;
        let Some((at, candidates)) = board.next_cell() else {
            self.solutions.push(board.clone());
            return;
        };
        for digit in candidates.iter() {
            if self.solutions.len() == 2 {
                break;
            }
            board.toggle(at, digit);
            self.run(board);
            board.toggle(at, digit);
        }
    }
}

fn main() {
    for (i, puzzle) in PUZZLES.into_iter().enumerate() {
        let mut search = Search::default();
        search.run(&mut Board::parse(puzzle));
        let verdict = match search.solutions.len() {
            1 => "one solution",
            _ => "not unique",
        };
        println!("puzzle {}: {verdict}, {} nodes", i + 1, search.nodes);
        print!("{}", search.solutions[0]);
    }
}
