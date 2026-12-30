//! Per-function work of a lowering on the threads the budget lends it.
//!
//! The items go out in chunks in index order, and the calling thread works
//! through them too. Each result goes to its item's index, so what a pass
//! makes of the results is the same for every thread count. A chunk runs
//! under the caller's settings, its work counts are added in index order,
//! and a call made while running one stays on its thread.

use alloc::vec::Vec;

/// The functions below which a unit's work stays on the calling thread
/// unless a thread count is asked for.
#[cfg(feature = "std")]
const SMALL_UNIT: usize = 64;

/// The chunks each thread takes on average, which evens out functions of
/// unequal cost.
#[cfg(feature = "std")]
const CHUNKS_A_THREAD: usize = 8;

/// `f` over `items`, its results in the order of `items`.
pub(crate) fn map_mut<T: Send, R: Send>(items: &mut [T], f: impl Fn(&mut T) -> R + Sync) -> Vec<R> {
    map_mut_with(items, || (), |_, item| f(item))
}

/// `f` over `items`.
pub(crate) fn for_each_mut<T: Send>(items: &mut [T], f: impl Fn(&mut T) + Sync) {
    map_mut(items, f);
}

/// `f` over `items` with scratch state `make` gives each chunk.
pub(crate) fn for_each_mut_with<T: Send, S>(
    items: &mut [T],
    make: impl Fn() -> S + Sync,
    f: impl Fn(&mut S, &mut T) + Sync,
) {
    map_mut_with(items, make, f);
}

/// `f` over `items` with scratch state `make` gives each chunk, its
/// results in the order of `items`.
pub fn map_mut_with<T: Send, S, R: Send>(
    items: &mut [T],
    make: impl Fn() -> S + Sync,
    f: impl Fn(&mut S, &mut T) -> R + Sync,
) -> Vec<R> {
    map_chunks(items, |items| {
        let mut scratch = make();
        items.iter_mut().map(|item| f(&mut scratch, item)).collect()
    })
}

/// What `f` makes of each chunk of `items`, in their order.
pub(crate) fn map_chunks<T: Send, R: Send>(
    items: &mut [T],
    f: impl Fn(&mut [T]) -> Vec<R> + Sync,
) -> Vec<R> {
    #[cfg(feature = "std")]
    if let Some(lent) = lend(items.len()) {
        let chunk = items.len().div_ceil((lent.count() + 1) * CHUNKS_A_THREAD);
        return run(items.chunks_mut(chunk).collect(), &lent, f);
    }
    f(items)
}

/// The threads lent for `n` items, or `None` to run them here. A test's
/// thread count is met whatever the budget holds.
#[cfg(feature = "std")]
fn lend(n: usize) -> Option<crate::badc_codegen::threads::LentThreads> {
    use crate::badc_codegen::threads::{LentThreads, backend_threads};
    let s = super::thread_state::settings();
    if s.in_pool || n < 2 {
        return None;
    }
    let lent = match (s.threads.or_else(test_threads), backend_threads()) {
        (Some(t), _) => LentThreads::unmetered(t.min(n) - 1),
        (None, Some(t)) => LentThreads::take(t.min(n) - 1),
        (None, None) if n < SMALL_UNIT => return None,
        (None, None) => LentThreads::take(n - 1),
    };
    (lent.count() > 0).then_some(lent)
}

/// The thread count `BADC_POOL_THREADS` sets for every pool call a test
/// build makes, when the caller's settings set none.
#[cfg(feature = "std")]
fn test_threads() -> Option<usize> {
    #[cfg(feature = "codegen_test")]
    {
        static N: std::sync::OnceLock<Option<usize>> = std::sync::OnceLock::new();
        *N.get_or_init(|| {
            let n = std::env::var("BADC_POOL_THREADS")
                .ok()?
                .parse::<usize>()
                .ok()?;
            (n >= 1).then_some(n)
        })
    }
    #[cfg(not(feature = "codegen_test"))]
    None
}

/// `work` over `chunks`, each chunk under the caller's settings with the
/// work it counts added here in order; the outputs concatenated in order.
#[cfg(feature = "std")]
fn run<C: Send, R: Send>(
    chunks: Vec<C>,
    lent: &crate::badc_codegen::threads::LentThreads,
    work: impl Fn(C) -> Vec<R> + Sync,
) -> Vec<R> {
    use super::thread_state::{self, Settings};
    let caller = Settings {
        in_pool: true,
        ..thread_state::settings()
    };
    let outs = crate::badc_codegen::threads::run_on(chunks, lent, |chunk| {
        thread_state::with_settings(|s| *s = caller, || counted(|| work(chunk)))
    });
    let mut results = Vec::new();
    for (out, _work) in outs {
        #[cfg(test)]
        thread_state::count(|w| w.add(&_work));
        results.extend(out);
    }
    results
}

/// `f`'s result and the work it counted, the thread's own count kept.
#[cfg(all(test, feature = "std"))]
fn counted<R>(f: impl FnOnce() -> R) -> (R, super::thread_state::Work) {
    use super::thread_state::{Work, count, take_work};
    struct Restore(Work);
    impl Drop for Restore {
        fn drop(&mut self) {
            let own = self.0;
            count(|w| *w = own);
        }
    }
    let _restore = Restore(take_work());
    let r = f();
    (r, take_work())
}

#[cfg(all(not(test), feature = "std"))]
fn counted<R>(f: impl FnOnce() -> R) -> (R, ()) {
    (f(), ())
}

/// Run `f` with the pool's calls on this thread taking `n` threads,
/// lent or not; 1 keeps them here.
#[cfg(all(test, feature = "std"))]
pub(crate) fn with_threads<R>(n: usize, f: impl FnOnce() -> R) -> R {
    super::thread_state::with_settings(|s| s.threads = Some(n), f)
}

#[cfg(all(test, feature = "std"))]
mod tests {
    use super::*;
    use crate::badc_codegen::ssa::thread_state::{self, count, work};

    #[test]
    fn results_and_counts_come_back_in_item_order() {
        let mut items: Vec<u64> = (0..300).collect();
        count(|w| w.alloc_density_trial = None);
        let before = work().alloc_colorings;
        let out = with_threads(4, || {
            map_mut(&mut items, |x| {
                count(|w| {
                    w.alloc_colorings += 1;
                    w.alloc_density_trial = Some((*x, 0));
                });
                *x += 1;
                *x * 2
            })
        });
        assert_eq!(out, (1..=300).map(|x| x * 2).collect::<Vec<_>>());
        assert_eq!(items, (1..=300).collect::<Vec<_>>());
        assert_eq!(work().alloc_colorings - before, 300);
        assert_eq!(work().alloc_density_trial, Some((299, 0)));
    }

    #[test]
    fn a_chunk_runs_under_the_callers_settings_and_nested_calls_stay_on_its_thread() {
        let mut items: Vec<u32> = (0..64).collect();
        let seen = with_threads(4, || {
            crate::badc_codegen::ssa::slot_coalesce::with_spans(|| {
                map_mut(&mut items, |_| {
                    let s = thread_state::settings();
                    let inner = lend(64).is_none();
                    (s.spans, s.in_pool, inner)
                })
            })
        });
        assert!(seen.iter().all(|&s| s == (true, true, true)));
        assert!(!thread_state::settings().in_pool);
    }

    #[test]
    fn a_panic_on_a_thread_reaches_the_caller() {
        let mut items: Vec<u32> = (0..64).collect();
        let caught = std::panic::catch_unwind(core::panic::AssertUnwindSafe(|| {
            with_threads(4, || {
                for_each_mut(&mut items, |x| {
                    if *x == 40 {
                        std::panic::panic_any(*x);
                    }
                })
            })
        }));
        assert_eq!(caught.unwrap_err().downcast_ref::<u32>(), Some(&40));
    }
}
