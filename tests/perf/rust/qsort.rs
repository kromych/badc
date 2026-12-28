//! Quicksort with Hoare's partition around the middle element.

use std::ffi::c_int;

fn quicksort(a: &mut [i32]) {
    if a.len() < 2 {
        return;
    }
    let pivot = a[(a.len() - 1) / 2];
    // Everything before `i` is at most the pivot, everything from `j` on at least it.
    let (mut i, mut j) = (0, a.len());
    while i < j {
        while a[i] < pivot {
            i += 1;
        }
        while a[j - 1] > pivot {
            j -= 1;
        }
        if i < j {
            a.swap(i, j - 1);
            i += 1;
            j -= 1;
        }
    }
    quicksort(&mut a[..j]);
    quicksort(&mut a[i..]);
}

#[unsafe(no_mangle)]
pub extern "C" fn bench(n: c_int) -> f64 {
    let mut seed = 12345_u32;
    let mut values: Vec<i32> = (0..n)
        .map(|_| {
            seed = seed.wrapping_mul(1103515245).wrapping_add(12345);
            (seed & 0x7fff_ffff) as i32
        })
        .collect();
    quicksort(&mut values);
    match values.as_slice() {
        [first, .., last] if values.is_sorted() => f64::from(*first) + f64::from(*last),
        _ => -1.0,
    }
}
