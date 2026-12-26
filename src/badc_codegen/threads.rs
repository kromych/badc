//! The threads a process lends its compiles beyond the ones that call in:
//! one budget the driver's units and a lowering's functions take from
//! without waiting, and the stack each such thread gets.

use core::sync::atomic::{AtomicUsize, Ordering};

/// Whether the platform's `std` starts threads. `wasm32-unknown-unknown`'s
/// does not: `thread::spawn` panics there.
const STD_HAS_THREADS: bool = !cfg!(all(target_family = "wasm", target_os = "unknown"));

/// Threads not lent out, and where a lent thread's token comes from when
/// a jobserver bounds them as well.
struct Budget {
    free: AtomicUsize,
    #[cfg(feature = "std")]
    tokens: std::sync::OnceLock<&'static dyn crate::badc_codegen::jobserver::Tokens>,
}

impl Budget {
    const fn new(free: usize) -> Self {
        Budget {
            free: AtomicUsize::new(free),
            #[cfg(feature = "std")]
            tokens: std::sync::OnceLock::new(),
        }
    }
}

impl core::fmt::Debug for Budget {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.free.fmt(f)
    }
}

static BUDGET: Budget = Budget::new(0);
static STACK: AtomicUsize = AtomicUsize::new(0);
static BACKEND: AtomicUsize = AtomicUsize::new(0);
static UNMETERED: Budget = Budget::new(usize::MAX / 2);

/// Lend compiles up to `n` threads beyond the ones that call in. A library
/// that never sets it runs each compile on the calling thread.
pub fn set_thread_budget(n: usize) {
    BUDGET.free.store(n, Ordering::Relaxed);
}

/// Bound the threads [`BUDGET`] lends by `tokens` as well.
#[cfg(feature = "std")]
pub(crate) fn set_tokens(tokens: &'static dyn crate::badc_codegen::jobserver::Tokens) {
    let _ = BUDGET.tokens.set(tokens);
}

/// The stack reservation of a lent thread; 0, the default, is the
/// platform's.
pub fn set_worker_stack(bytes: usize) {
    STACK.store(bytes, Ordering::Relaxed);
}

/// Run each lowering's per-function work on at most `n` threads, the
/// calling one included, whatever the unit's size; 1 runs it there.
pub fn set_backend_threads(n: usize) {
    BACKEND.store(n, Ordering::Relaxed);
}

/// The backend's thread count, if one was set.
pub(crate) fn backend_threads() -> Option<usize> {
    Some(BACKEND.load(Ordering::Relaxed)).filter(|&n| n > 0)
}

#[cfg(feature = "std")]
pub(crate) fn worker_stack() -> usize {
    STACK.load(Ordering::Relaxed)
}

impl Budget {
    fn lend(&'static self, want: usize) -> LentThreads {
        let want = if STD_HAS_THREADS { want } else { 0 };
        let got = self.with_tokens(take_up_to(&self.free, want));
        LentThreads {
            from: self,
            held: AtomicUsize::new(got),
        }
    }

    /// Of `got` threads taken, the ones a token is free for now; the rest
    /// go back at once.
    fn with_tokens(&self, got: usize) -> usize {
        #[cfg(feature = "std")]
        if let Some(tokens) = self.tokens.get() {
            let n = (0..got).take_while(|_| tokens.try_take()).count();
            self.free.fetch_add(got - n, Ordering::AcqRel);
            return n;
        }
        got
    }

    /// Take back `n` lent threads and return their tokens.
    fn give(&self, n: usize) {
        #[cfg(feature = "std")]
        if let Some(tokens) = self.tokens.get() {
            (0..n).for_each(|_| tokens.give());
        }
        self.free.fetch_add(n, Ordering::AcqRel);
    }
}

/// Take up to `want` from `n`; what was taken.
fn take_up_to(n: &AtomicUsize, want: usize) -> usize {
    let mut have = n.load(Ordering::Acquire);
    loop {
        let got = have.min(want);
        match n.compare_exchange_weak(have, have - got, Ordering::AcqRel, Ordering::Acquire) {
            Ok(_) => return got,
            Err(now) => have = now,
        }
    }
}

/// Threads taken from the budget, returned as they are handed back and
/// the rest when dropped.
#[derive(Debug)]
pub struct LentThreads {
    from: &'static Budget,
    held: AtomicUsize,
}

impl LentThreads {
    /// Up to `want` threads, as many as the budget holds now; none where
    /// the platform starts no thread.
    pub fn take(want: usize) -> Self {
        BUDGET.lend(want)
    }

    /// `want` threads outside the budget, for a test that asks for them.
    pub(crate) fn unmetered(want: usize) -> Self {
        UNMETERED.lend(want)
    }

    /// The threads held.
    pub fn count(&self) -> usize {
        self.held.load(Ordering::Acquire)
    }

    /// Hand one thread back to the budget, if any is held.
    pub fn give_back_one(&self) {
        if take_up_to(&self.held, 1) == 1 {
            self.from.give(1);
        }
    }
}

impl Drop for LentThreads {
    fn drop(&mut self) {
        self.from.give(*self.held.get_mut());
    }
}

/// `work` over `items` on the calling thread and the threads `lent` holds,
/// each result at its item's index. Items are handed out in index order;
/// after a panic no more are, and the lowest-index item's panic is raised.
#[cfg(feature = "std")]
pub(crate) fn run_on<I: Send, R: Send>(
    items: Vec<I>,
    lent: &LentThreads,
    work: impl Fn(I) -> R + Sync,
) -> Vec<R> {
    use std::sync::Mutex;
    use std::sync::atomic::AtomicBool;
    if lent.count() == 0 {
        return items.into_iter().map(work).collect();
    }
    let n = items.len();
    let queue = Mutex::new(items.into_iter().enumerate());
    let stop = AtomicBool::new(false);
    let take = || {
        let mut done = Vec::new();
        while !stop.load(Ordering::Acquire) {
            let next = queue.lock().unwrap_or_else(|e| e.into_inner()).next();
            let Some((i, item)) = next else { break };
            let out = std::panic::catch_unwind(core::panic::AssertUnwindSafe(|| work(item)));
            stop.fetch_or(out.is_err(), Ordering::AcqRel);
            done.push((i, out));
        }
        done
    };
    let mut slots: Vec<Option<std::thread::Result<R>>> = (0..n).map(|_| None).collect();
    std::thread::scope(|scope| {
        let take = &take;
        let workers: Vec<_> = (0..lent.count())
            .filter_map(|_| {
                let b = std::thread::Builder::new();
                let b = match worker_stack() {
                    0 => b,
                    bytes => b.stack_size(bytes),
                };
                b.spawn_scoped(scope, take).ok()
            })
            .collect();
        let mine = take();
        for done in workers.into_iter().map(|w| w.join()).chain([Ok(mine)]) {
            for (i, out) in done.unwrap_or_else(|p| std::panic::resume_unwind(p)) {
                slots[i] = Some(out);
            }
        }
    });
    // Every item below the lowest panicking one was handed out before it,
    // so its slot is full.
    (slots.into_iter().map_while(|s| s))
        .map(|out| out.unwrap_or_else(|p| std::panic::resume_unwind(p)))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lent_threads_come_back_to_the_budget() {
        let budget: &'static Budget =
            alloc::boxed::Box::leak(alloc::boxed::Box::new(Budget::new(3)));
        let lent = budget.lend(5);
        assert_eq!(lent.count(), 3);
        assert_eq!(budget.lend(1).count(), 0);
        lent.give_back_one();
        assert_eq!((lent.count(), budget.free.load(Ordering::Acquire)), (2, 1));
        drop(lent);
        assert_eq!(budget.lend(8).count(), 3);
    }

    #[test]
    #[cfg(feature = "std")]
    fn results_keep_the_order_of_the_items() {
        let budget: &'static Budget =
            alloc::boxed::Box::leak(alloc::boxed::Box::new(Budget::new(3)));
        let lent = budget.lend(3);
        let out = run_on((0..1000u64).collect(), &lent, |i| {
            std::thread::yield_now();
            i * i
        });
        assert_eq!(
            out,
            (0..1000u64).map(|i| i * i).collect::<alloc::vec::Vec<_>>()
        );
    }

    /// A jobserver holding `k` tokens.
    #[cfg(feature = "std")]
    struct Fake(AtomicUsize);

    #[cfg(feature = "std")]
    impl crate::badc_codegen::jobserver::Tokens for Fake {
        fn try_take(&self) -> bool {
            take_up_to(&self.0, 1) == 1
        }
        fn give(&self) {
            self.0.fetch_add(1, Ordering::AcqRel);
        }
    }

    /// `work` run under a jobserver of `k` tokens; the most items it ran at
    /// once and the tokens free after.
    #[cfg(feature = "std")]
    fn under_jobserver(k: usize, work: impl Fn(usize) + Sync) -> (usize, usize) {
        let tokens: &'static Fake = alloc::boxed::Box::leak(alloc::boxed::Box::new(Fake(k.into())));
        let budget: &'static Budget =
            alloc::boxed::Box::leak(alloc::boxed::Box::new(Budget::new(16)));
        let _ = budget.tokens.set(tokens);
        let (now, most) = (AtomicUsize::new(0), AtomicUsize::new(0));
        let lent = budget.lend(15);
        assert_eq!(lent.count(), k);
        let _ = std::panic::catch_unwind(core::panic::AssertUnwindSafe(|| {
            run_on((0..64usize).collect(), &lent, |i| {
                most.fetch_max(now.fetch_add(1, Ordering::AcqRel) + 1, Ordering::AcqRel);
                std::thread::sleep(std::time::Duration::from_millis(2));
                now.fetch_sub(1, Ordering::AcqRel);
                work(i);
            })
        }));
        drop(lent);
        assert_eq!(budget.free.load(Ordering::Acquire), 16);
        (most.into_inner(), tokens.0.load(Ordering::Acquire))
    }

    /// A lent thread takes a token besides the caller's implicit slot, and
    /// every token comes back, a panicking item's run included.
    #[test]
    #[cfg(feature = "std")]
    fn a_jobserver_bounds_the_threads_and_gets_its_tokens_back() {
        for k in [0, 1, 3] {
            let (most, free) = under_jobserver(k, |_| {});
            assert!(most <= k + 1, "{most} items at once under {k} tokens");
            assert_eq!(free, k);
            let (_, free) = under_jobserver(k, |i| assert_ne!(i, 7));
            assert_eq!(free, k);
        }
    }

    #[test]
    #[cfg(feature = "std")]
    fn the_lowest_index_panic_is_raised() {
        let budget: &'static Budget =
            alloc::boxed::Box::leak(alloc::boxed::Box::new(Budget::new(3)));
        let lent = budget.lend(3);
        let caught = std::panic::catch_unwind(core::panic::AssertUnwindSafe(|| {
            run_on((0..64usize).collect(), &lent, |i| {
                if i % 16 == 5 {
                    std::panic::panic_any(i);
                }
                i
            })
        }));
        assert_eq!(caught.unwrap_err().downcast_ref::<usize>(), Some(&5));
    }
}
