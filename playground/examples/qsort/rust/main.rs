//! A vector keeps its elements on the heap; its memory is given back where the
//! vector goes out of scope.

/// Pseudo-random numbers below 100.
fn numbers(mut seed: u32) -> impl Iterator<Item = u32> {
    std::iter::repeat_with(move || {
        seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
        (seed >> 16) % 100
    })
}

fn main() {
    let mut sorted: Vec<u32> = numbers(2026).take(16).collect();
    sorted.sort_unstable();
    let words: Vec<String> = sorted.iter().map(u32::to_string).collect();
    println!("{}", words.join(" "));
}
