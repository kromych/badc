//! Deterministic multi-core execution helpers for per-function SSA passes and
//! register allocation.
//!
//! Under `std` (excluding unit tests and `codegen_test` where thread-local
//! counters or pressure overrides may be active), functions are processed in
//! dynamically load-balanced chunks via `std::thread::scope` and outputs are
//! reassembled in exact input-slice order. Under `no_std`, small translation
//! units, or `BADC_THREADS=1`, execution stays sequential with zero overhead.

use alloc::vec::Vec;

#[cfg(all(feature = "std", not(test), not(feature = "codegen_test")))]
const MIN_PARALLEL_FUNCS: usize = 64;

#[cfg(all(feature = "std", not(test), not(feature = "codegen_test")))]
fn worker_count(len: usize) -> usize {
    if len < MIN_PARALLEL_FUNCS {
        return 1;
    }
    static MAX_THREADS: std::sync::OnceLock<usize> = std::sync::OnceLock::new();
    let max_threads = *MAX_THREADS.get_or_init(|| {
        if let Ok(raw) = std::env::var("BADC_THREADS")
            && let Ok(n) = raw.trim().parse::<usize>()
            && n >= 1
        {
            return n;
        }
        std::thread::available_parallelism().map_or(1, core::num::NonZeroUsize::get)
    });
    max_threads.min((len / 16).max(1))
}

/// Run `f` over every element of `items`, dynamically load-balanced across
/// worker threads when profitable.
#[cfg(all(feature = "std", not(test), not(feature = "codegen_test")))]
pub(crate) fn for_each_mut<T: Send>(items: &mut [T], f: impl Fn(&mut T) + Sync) {
    let workers = worker_count(items.len());
    if workers <= 1 {
        for item in items {
            f(item);
        }
        return;
    }
    let target_chunks = (workers * 8).min(items.len());
    let chunk_len = items.len().div_ceil(target_chunks).max(1);
    let queue = std::sync::Mutex::new(
        items
            .chunks_mut(chunk_len)
            .collect::<alloc::collections::VecDeque<&mut [T]>>(),
    );
    let f_ref = &f;
    let q_ref = &queue;
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(move || {
                loop {
                    let chunk = {
                        let mut guard = q_ref.lock().unwrap_or_else(|e| e.into_inner());
                        guard.pop_front()
                    };
                    let Some(chunk) = chunk else {
                        break;
                    };
                    for item in chunk {
                        f_ref(item);
                    }
                }
            });
        }
    });
}

#[cfg(not(all(feature = "std", not(test), not(feature = "codegen_test"))))]
pub(crate) fn for_each_mut<T>(items: &mut [T], f: impl Fn(&mut T)) {
    for item in items {
        f(item);
    }
}

/// Map `f` over every element of `items`, returning results in exact input
/// slice order.
#[cfg(all(feature = "std", not(test), not(feature = "codegen_test")))]
pub(crate) fn map_mut<T: Send, R: Send>(items: &mut [T], f: impl Fn(&mut T) -> R + Sync) -> Vec<R> {
    let workers = worker_count(items.len());
    if workers <= 1 {
        return items.iter_mut().map(f).collect();
    }
    let target_chunks = (workers * 8).min(items.len());
    let chunk_len = items.len().div_ceil(target_chunks).max(1);
    let chunks: alloc::collections::VecDeque<(usize, &mut [T])> =
        items.chunks_mut(chunk_len).enumerate().collect();
    let num_chunks = chunks.len();
    let queue = std::sync::Mutex::new(chunks);
    let f_ref = &f;
    let q_ref = &queue;
    let mut ordered: Vec<Option<Vec<R>>> = (0..num_chunks).map(|_| None).collect();
    let per_worker: Vec<Vec<(usize, Vec<R>)>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(move || {
                    let mut local = Vec::new();
                    loop {
                        let item = {
                            let mut guard = q_ref.lock().unwrap_or_else(|e| e.into_inner());
                            guard.pop_front()
                        };
                        let Some((idx, chunk)) = item else {
                            break;
                        };
                        let out: Vec<R> = chunk.iter_mut().map(f_ref).collect();
                        local.push((idx, out));
                    }
                    local
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("c5 worker thread panicked"))
            .collect()
    });
    for batch in per_worker {
        for (idx, vals) in batch {
            ordered[idx] = Some(vals);
        }
    }
    let mut out = Vec::with_capacity(items.len());
    for vals in ordered.into_iter().flatten() {
        out.extend(vals);
    }
    out
}

#[cfg(not(all(feature = "std", not(test), not(feature = "codegen_test"))))]
pub(crate) fn map_mut<T, R>(items: &mut [T], f: impl Fn(&mut T) -> R) -> Vec<R> {
    items.iter_mut().map(f).collect()
}

/// Map `f` over an immutable slice, returning results in exact input order.
#[cfg(all(feature = "std", not(test), not(feature = "codegen_test")))]
pub(crate) fn map_slice<'a, T: Sync, R: Send>(
    items: &'a [T],
    f: impl Fn(&'a T) -> R + Sync,
) -> Vec<R> {
    let workers = worker_count(items.len());
    if workers <= 1 {
        return items.iter().map(f).collect();
    }
    let target_chunks = (workers * 8).min(items.len());
    let chunk_len = items.len().div_ceil(target_chunks).max(1);
    let chunks: alloc::collections::VecDeque<(usize, &'a [T])> =
        items.chunks(chunk_len).enumerate().collect();
    let num_chunks = chunks.len();
    let queue = std::sync::Mutex::new(chunks);
    let f_ref = &f;
    let q_ref = &queue;
    let mut ordered: Vec<Option<Vec<R>>> = (0..num_chunks).map(|_| None).collect();
    let per_worker: Vec<Vec<(usize, Vec<R>)>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(move || {
                    let mut local = Vec::new();
                    loop {
                        let item = {
                            let mut guard = q_ref.lock().unwrap_or_else(|e| e.into_inner());
                            guard.pop_front()
                        };
                        let Some((idx, chunk)) = item else {
                            break;
                        };
                        let out: Vec<R> = chunk.iter().map(f_ref).collect();
                        local.push((idx, out));
                    }
                    local
                })
            })
            .collect();
        handles
            .into_iter()
            .map(|h| h.join().expect("c5 worker thread panicked"))
            .collect()
    });
    for batch in per_worker {
        for (idx, vals) in batch {
            ordered[idx] = Some(vals);
        }
    }
    let mut out = Vec::with_capacity(items.len());
    for vals in ordered.into_iter().flatten() {
        out.extend(vals);
    }
    out
}

#[cfg(not(all(feature = "std", not(test), not(feature = "codegen_test"))))]
pub(crate) fn map_slice<'a, T, R>(items: &'a [T], f: impl Fn(&'a T) -> R) -> Vec<R> {
    items.iter().map(f).collect()
}
