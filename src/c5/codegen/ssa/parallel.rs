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

/// Pre-pack weighted mutable items into work units (largest first): heavy items
/// run solo on dedicated cores while small items are grouped into batches of 8
/// or 32 to eliminate queue mutex contention.
#[cfg(all(feature = "std", not(test), not(feature = "codegen_test")))]
fn pack_weighted_mut<T>(
    items: &mut [T],
    weight: impl Fn(&T) -> usize,
    workers: usize,
) -> Vec<Vec<(usize, &mut T)>> {
    let mut entries: Vec<(usize, usize, &mut T)> = items
        .iter_mut()
        .enumerate()
        .map(|(i, x)| (weight(x), i, x))
        .collect();
    // Sort descending by weight so heaviest items pack into solo units first.
    entries.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let solo_min = workers * 2;
    let mut units: Vec<Vec<(usize, &mut T)>> = Vec::new();
    let mut cur: Vec<(usize, &mut T)> = Vec::new();
    let mut cur_cap: usize = 0;
    for (rank, (w, idx, item)) in entries.into_iter().enumerate() {
        let target = if rank < solo_min || w >= 256 {
            1
        } else if w >= 64 {
            8
        } else {
            32
        };
        if target == 1 {
            if !cur.is_empty() {
                units.push(core::mem::take(&mut cur));
                cur_cap = 0;
            }
            units.push(alloc::vec![(idx, item)]);
        } else {
            if cur.is_empty() {
                cur_cap = target;
                cur = Vec::with_capacity(cur_cap);
            }
            cur.push((idx, item));
            if cur.len() >= cur_cap {
                units.push(core::mem::take(&mut cur));
                cur_cap = 0;
            }
        }
    }
    if !cur.is_empty() {
        units.push(cur);
    }
    // Reverse so `Vec::pop()` yields heaviest work units first in O(1).
    units.reverse();
    units
}

/// Run `f` over every element of `items`, scheduling heaviest items first so
/// large functions begin immediately on separate cores instead of clustering
/// into straggler chunks.
#[cfg(all(feature = "std", not(test), not(feature = "codegen_test")))]
pub(crate) fn for_each_mut_weighted<T: Send>(
    items: &mut [T],
    weight: impl Fn(&T) -> usize,
    f: impl Fn(&mut T) + Sync,
) {
    let workers = worker_count(items.len());
    if workers <= 1 {
        for item in items {
            f(item);
        }
        return;
    }
    let queue = std::sync::Mutex::new(pack_weighted_mut(items, weight, workers));
    let f_ref = &f;
    let q_ref = &queue;
    std::thread::scope(|scope| {
        for _ in 0..workers {
            scope.spawn(move || {
                loop {
                    let unit = {
                        let mut guard = q_ref.lock().unwrap_or_else(|e| e.into_inner());
                        guard.pop()
                    };
                    let Some(unit) = unit else {
                        break;
                    };
                    for (_, item) in unit {
                        f_ref(item);
                    }
                }
            });
        }
    });
}

#[cfg(not(all(feature = "std", not(test), not(feature = "codegen_test"))))]
pub(crate) fn for_each_mut_weighted<T>(
    items: &mut [T],
    _weight: impl Fn(&T) -> usize,
    f: impl Fn(&mut T),
) {
    for item in items {
        f(item);
    }
}

/// Map `f` over every element of `items` heaviest-first, returning results in
/// exact input slice order.
#[cfg(all(feature = "std", not(test), not(feature = "codegen_test")))]
pub(crate) fn map_mut_weighted<T: Send, R: Send>(
    items: &mut [T],
    weight: impl Fn(&T) -> usize,
    f: impl Fn(&mut T) -> R + Sync,
) -> Vec<R> {
    let workers = worker_count(items.len());
    if workers <= 1 {
        return items.iter_mut().map(f).collect();
    }
    let n = items.len();
    let queue = std::sync::Mutex::new(pack_weighted_mut(items, weight, workers));
    let f_ref = &f;
    let q_ref = &queue;
    let per_worker: Vec<Vec<(usize, R)>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(move || {
                    let mut local = Vec::new();
                    loop {
                        let unit = {
                            let mut guard = q_ref.lock().unwrap_or_else(|e| e.into_inner());
                            guard.pop()
                        };
                        let Some(unit) = unit else {
                            break;
                        };
                        for (idx, item) in unit {
                            local.push((idx, f_ref(item)));
                        }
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
    let mut ordered: Vec<Option<R>> = (0..n).map(|_| None).collect();
    for batch in per_worker {
        for (idx, val) in batch {
            ordered[idx] = Some(val);
        }
    }
    ordered
        .into_iter()
        .map(|v| v.expect("all weighted map items produced"))
        .collect()
}

#[cfg(not(all(feature = "std", not(test), not(feature = "codegen_test"))))]
pub(crate) fn map_mut_weighted<T, R>(
    items: &mut [T],
    _weight: impl Fn(&T) -> usize,
    f: impl Fn(&mut T) -> R,
) -> Vec<R> {
    items.iter_mut().map(f).collect()
}

/// Map `f` over an immutable slice heaviest-first, returning results in exact
/// input slice order.
#[cfg(all(feature = "std", not(test), not(feature = "codegen_test")))]
pub(crate) fn map_slice_weighted<'a, T: Sync, R: Send>(
    items: &'a [T],
    weight: impl Fn(&T) -> usize,
    f: impl Fn(&'a T) -> R + Sync,
) -> Vec<R> {
    let workers = worker_count(items.len());
    if workers <= 1 {
        return items.iter().map(f).collect();
    }
    let n = items.len();
    let mut order: Vec<(usize, usize)> = items
        .iter()
        .enumerate()
        .map(|(i, x)| (weight(x), i))
        .collect();
    order.sort_unstable_by(|a, b| b.0.cmp(&a.0).then(a.1.cmp(&b.1)));
    let solo_min = workers * 2;
    let mut spans: Vec<(usize, usize)> = Vec::new();
    let mut i = 0usize;
    while i < n {
        let w = order[i].0;
        let step = if i < solo_min || w >= 256 {
            1
        } else if w >= 64 {
            8
        } else {
            32
        };
        let end = (i + step).min(n);
        spans.push((i, end));
        i = end;
    }
    let num_spans = spans.len();
    let cursor = core::sync::atomic::AtomicUsize::new(0);
    let f_ref = &f;
    let ord_ref = &order;
    let spans_ref = &spans;
    let cur_ref = &cursor;
    let per_worker: Vec<Vec<(usize, R)>> = std::thread::scope(|scope| {
        let handles: Vec<_> = (0..workers)
            .map(|_| {
                scope.spawn(move || {
                    let mut local = Vec::new();
                    loop {
                        let s = cur_ref.fetch_add(1, core::sync::atomic::Ordering::Relaxed);
                        if s >= num_spans {
                            break;
                        }
                        let (lo, hi) = spans_ref[s];
                        for &(_, idx) in &ord_ref[lo..hi] {
                            local.push((idx, f_ref(&items[idx])));
                        }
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
    let mut ordered: Vec<Option<R>> = (0..n).map(|_| None).collect();
    for batch in per_worker {
        for (idx, val) in batch {
            ordered[idx] = Some(val);
        }
    }
    ordered
        .into_iter()
        .map(|v| v.expect("all weighted map_slice items produced"))
        .collect()
}

#[cfg(not(all(feature = "std", not(test), not(feature = "codegen_test"))))]
pub(crate) fn map_slice_weighted<'a, T, R>(
    items: &'a [T],
    _weight: impl Fn(&T) -> usize,
    f: impl Fn(&'a T) -> R,
) -> Vec<R> {
    items.iter().map(f).collect()
}
