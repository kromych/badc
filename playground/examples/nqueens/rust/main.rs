//! N-queens: the placements of n queens on an n x n board with no two in a
//! column or on a diagonal, counted by backtracking one row at a time.
//!
//! The squares of a row are the bits of a number. The diagonals that are taken
//! move by one bit from each row to the next.

/// The squares of a row that the queens above it attack.
#[derive(Clone, Copy, Default)]
struct Attacked {
    columns: u32,
    left: u32,
    right: u32,
}

impl Attacked {
    /// What is attacked in the next row if a queen stands on `square`.
    fn below(self, square: u32) -> Self {
        Self {
            columns: self.columns | square,
            left: (self.left | square) << 1,
            right: (self.right | square) >> 1,
        }
    }
}

/// The bits of `set`, from the lowest on.
fn squares(mut set: u32) -> impl Iterator<Item = u32> {
    std::iter::from_fn(move || {
        let lowest = set & set.wrapping_neg();
        set ^= lowest;
        (lowest != 0).then_some(lowest)
    })
}

fn placements(board: u32, attacked: Attacked) -> u64 {
    if attacked.columns == board {
        return 1;
    }
    let free = board & !(attacked.columns | attacked.left | attacked.right);
    squares(free)
        .map(|square| placements(board, attacked.below(square)))
        .sum()
}

fn main() {
    let mut total = 0;
    for n in 1..=10 {
        let count = placements((1 << n) - 1, Attacked::default());
        println!("{n:2} queens: {count}");
        total += count;
    }
    println!("total: {total}");
}
