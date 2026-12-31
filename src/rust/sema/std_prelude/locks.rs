/// Locks that are words for which threads wait.
pub(crate) mod __lock {
    use crate::__futex::{wait, wake, wake_all};
    use crate::cell::Cell;
    use crate::hint;
    use crate::sync::atomic::AtomicU32;
    use crate::sync::atomic::Ordering::{Acquire, Relaxed, Release};
    use crate::time::Duration;

    /// Reads the word again and again for a short time, until `is_final` holds for its value.
    fn spin(word: &AtomicU32, is_final: impl Fn(u32) -> bool) -> u32 {
        let mut rounds = 100;
        loop {
            let state = word.load(Relaxed);
            if is_final(state) || rounds == 0 {
                return state;
            }
            hint::spin_loop();
            rounds -= 1;
        }
    }

    pub struct Mutex(AtomicU32);

    const FREE: u32 = 0;
    const LOCKED: u32 = 1;
    /// Locked, and other threads can wait for it.
    const CONTENDED: u32 = 2;

    impl Mutex {
        pub const fn new() -> Self {
            Self(AtomicU32::new(FREE))
        }
        #[inline]
        pub fn try_lock(&self) -> bool {
            self.0.compare_exchange(FREE, LOCKED, Acquire, Relaxed).is_ok()
        }
        #[inline]
        pub fn lock(&self) {
            if !self.try_lock() {
                self.lock_contended();
            }
        }
        #[cold]
        fn lock_contended(&self) {
            let mut state = spin(&self.0, |state| state != LOCKED);
            if state == FREE {
                match self.0.compare_exchange(FREE, LOCKED, Acquire, Relaxed) {
                    Ok(_) => return,
                    Err(now) => state = now,
                }
            }
            // From here on the lock is taken as contended: another thread can still wait.
            while state == CONTENDED || self.0.swap(CONTENDED, Acquire) != FREE {
                wait(&self.0, CONTENDED, None);
                state = spin(&self.0, |state| state != LOCKED);
            }
        }
        /// # Safety
        /// The current thread has the lock.
        #[inline]
        pub unsafe fn unlock(&self) {
            if self.0.swap(FREE, Release) == CONTENDED {
                wake(&self.0);
            }
        }
    }

    pub struct Condvar {
        /// The number of notifications so far.
        count: AtomicU32,
        /// The number of threads that wait. Each adds itself while it has the mutex, so a thread
        /// that notifies after a change under the mutex knows about it.
        waiting: AtomicU32,
    }

    impl Condvar {
        pub const fn new() -> Self {
            Self { count: AtomicU32::new(0), waiting: AtomicU32::new(0) }
        }
        pub fn notify_one(&self) {
            self.count.fetch_add(1, Relaxed);
            if self.waiting.load(Relaxed) != 0 {
                wake(&self.count);
            }
        }
        pub fn notify_all(&self) {
            self.count.fetch_add(1, Relaxed);
            if self.waiting.load(Relaxed) != 0 {
                wake_all(&self.count);
            }
        }
        /// Returns `false` if the time is up.
        ///
        /// # Safety
        /// The current thread has the lock of `mutex`.
        pub unsafe fn wait(&self, mutex: &Mutex, timeout: Option<Duration>) -> bool {
            let count = self.count.load(Relaxed);
            self.waiting.fetch_add(1, Relaxed);
            unsafe { mutex.unlock() };
            let is_in_time = wait(&self.count, count, timeout);
            self.waiting.fetch_sub(1, Relaxed);
            mutex.lock();
            is_in_time
        }
    }

    pub struct RwLock {
        /// The number of readers, or `WRITTEN`, and the bits of those who wait.
        state: AtomicU32,
        /// What writers wait for. It counts the times that one has been woken.
        writers: AtomicU32,
    }

    const READER: u32 = 1;
    const COUNT: u32 = (1 << 30) - 1;
    const WRITTEN: u32 = COUNT;
    const MAX_READERS: u32 = COUNT - 1;
    const READERS_WAIT: u32 = 1 << 30;
    const WRITERS_WAIT: u32 = 1 << 31;

    fn is_free(state: u32) -> bool {
        state & COUNT == 0
    }
    /// New readers wait behind those that wait already, so that writers get their turn.
    fn is_readable(state: u32) -> bool {
        state & COUNT < MAX_READERS && state & (READERS_WAIT | WRITERS_WAIT) == 0
    }
    /// A reader that was woken joins others that read although writers wait: otherwise all of
    /// the readers would sleep again if a writer comes before the first of them has the lock.
    fn is_readable_after_wait(state: u32) -> bool {
        state & COUNT < MAX_READERS && state & READERS_WAIT == 0 && !is_free(state)
    }

    impl RwLock {
        pub const fn new() -> Self {
            Self { state: AtomicU32::new(0), writers: AtomicU32::new(0) }
        }

        #[inline]
        pub fn try_read(&self) -> bool {
            let more = |state| is_readable(state).then_some(state + READER);
            self.state.fetch_update(Acquire, Relaxed, more).is_ok()
        }
        #[inline]
        pub fn read(&self) {
            let state = self.state.load(Relaxed);
            let is_read = is_readable(state)
                && self.state.compare_exchange_weak(state, state + READER, Acquire, Relaxed).is_ok();
            if !is_read {
                self.read_contended();
            }
        }
        #[cold]
        fn read_contended(&self) {
            let look = || {
                spin(&self.state, |s| s & COUNT != WRITTEN || s & (READERS_WAIT | WRITERS_WAIT) != 0)
            };
            let mut has_waited = false;
            let mut state = look();
            loop {
                if is_readable(state) || has_waited && is_readable_after_wait(state) {
                    match self.state.compare_exchange_weak(state, state + READER, Acquire, Relaxed) {
                        Ok(_) => return,
                        Err(now) => state = now,
                    }
                    continue;
                }
                assert!(state & COUNT != MAX_READERS, "too many active read locks on RwLock");
                let waits = state | READERS_WAIT;
                if state != waits
                    && let Err(now) = self.state.compare_exchange(state, waits, Relaxed, Relaxed)
                {
                    state = now;
                    continue;
                }
                wait(&self.state, waits, None);
                has_waited = true;
                state = look();
            }
        }
        /// # Safety
        /// The current thread has the lock for reading.
        #[inline]
        pub unsafe fn unlock_read(&self) {
            let state = self.state.fetch_sub(READER, Release) - READER;
            // Readers wait only while there is a writer that has the lock or waits for it.
            if is_free(state) && state & WRITERS_WAIT != 0 {
                self.wake_next(state);
            }
        }

        #[inline]
        pub fn try_write(&self) -> bool {
            let written = |state| is_free(state).then_some(state + WRITTEN);
            self.state.fetch_update(Acquire, Relaxed, written).is_ok()
        }
        #[inline]
        pub fn write(&self) {
            if self.state.compare_exchange_weak(0, WRITTEN, Acquire, Relaxed).is_err() {
                self.write_contended();
            }
        }
        #[cold]
        fn write_contended(&self) {
            let look = || spin(&self.state, |s| is_free(s) || s & WRITERS_WAIT != 0);
            let mut state = look();
            // After a wait another writer can still sleep, but the bit was cleared.
            let mut others = 0;
            loop {
                if is_free(state) {
                    let written = state | WRITTEN | others;
                    match self.state.compare_exchange_weak(state, written, Acquire, Relaxed) {
                        Ok(_) => return,
                        Err(now) => state = now,
                    }
                    continue;
                }
                let waits = state | WRITERS_WAIT;
                if state != waits
                    && let Err(now) = self.state.compare_exchange(state, waits, Relaxed, Relaxed)
                {
                    state = now;
                    continue;
                }
                others = WRITERS_WAIT;
                let count = self.writers.load(Acquire);
                state = self.state.load(Relaxed);
                // The lock was released before `count` was read: the thread would miss its turn.
                if is_free(state) || state & WRITERS_WAIT == 0 {
                    continue;
                }
                wait(&self.writers, count, None);
                state = look();
            }
        }
        /// # Safety
        /// The current thread has the lock for writing.
        #[inline]
        pub unsafe fn unlock_write(&self) {
            let state = self.state.fetch_sub(WRITTEN, Release) - WRITTEN;
            if state != 0 {
                self.wake_next(state);
            }
        }
        /// Makes the writer a reader.
        ///
        /// # Safety
        /// The current thread has the lock for writing.
        pub unsafe fn downgrade(&self) {
            let state = self.state.fetch_sub(WRITTEN - READER, Release);
            if state & READERS_WAIT != 0 {
                self.state.fetch_sub(READERS_WAIT, Relaxed);
                wake_all(&self.state);
            }
        }

        /// Wakes a writer, or all readers if no writer waits, after the lock became free with
        /// the value `state`. If another thread changes the state first, that one has the lock,
        /// and wakes the next.
        #[cold]
        fn wake_next(&self, mut state: u32) {
            let clear = |from, to| self.state.compare_exchange(from, to, Relaxed, Relaxed);
            if state == WRITERS_WAIT {
                match clear(state, 0) {
                    Ok(_) => {
                        self.wake_writer();
                        return;
                    }
                    Err(now) => state = now,
                }
            }
            if state == READERS_WAIT + WRITERS_WAIT {
                if clear(state, READERS_WAIT).is_err() || self.wake_writer() {
                    return;
                }
                // No writer sleeps, or the system does not tell: the readers get the lock.
                state = READERS_WAIT;
            }
            if state == READERS_WAIT && clear(state, 0).is_ok() {
                wake_all(&self.state);
            }
        }
        fn wake_writer(&self) -> bool {
            self.writers.fetch_add(1, Release);
            wake(&self.writers)
        }
    }

    /// The states of something that is done once. `WAITED` is added while a thread waits.
    pub struct Once(AtomicU32);

    const DONE: u32 = 0;
    const RUNS: u32 = 1;
    const POISONED: u32 = 2;
    const NEW: u32 = 3;
    const WAITED: u32 = 4;

    /// What a thread finds that has the only access to a `Once`.
    #[derive(Clone, Copy, PartialEq, Eq)]
    pub enum Outcome {
        New,
        Poisoned,
        Done,
    }

    /// Sets the state at the end of a run.
    struct Run<'a> {
        once: &'a Once,
        end: Cell<u32>,
    }
    impl Drop for Run<'_> {
        fn drop(&mut self) {
            if self.once.0.swap(self.end.get(), Release) & WAITED != 0 {
                wake_all(&self.once.0);
            }
        }
    }

    impl Once {
        pub const fn new() -> Self {
            Self(AtomicU32::new(NEW))
        }
        pub const fn done() -> Self {
            Self(AtomicU32::new(DONE))
        }
        #[inline]
        pub fn is_done(&self) -> bool {
            self.0.load(Acquire) == DONE
        }
        pub fn outcome(&mut self) -> Outcome {
            match *self.0.get_mut() & !WAITED {
                DONE => Outcome::Done,
                NEW => Outcome::New,
                _ => Outcome::Poisoned,
            }
        }
        pub fn set_outcome(&mut self, outcome: Outcome) {
            *self.0.get_mut() = match outcome {
                Outcome::New => NEW,
                Outcome::Poisoned => POISONED,
                Outcome::Done => DONE,
            };
        }

        /// Waits for the end of a run in another thread; `state` is what was read last.
        fn wait_for_change(&self, state: u32) {
            let waits = state | WAITED;
            if state == waits || self.0.compare_exchange_weak(state, waits, Relaxed, Acquire).is_ok() {
                wait(&self.0, waits, None);
            }
        }

        /// Waits until it is done.
        #[cold]
        pub fn wait(&self, ignores_poison: bool) {
            loop {
                let state = self.0.load(Acquire);
                match state & !WAITED {
                    DONE => return,
                    POISONED if !ignores_poison => poisoned(),
                    _ => self.wait_for_change(state),
                }
            }
        }

        /// Calls `f` unless it is done. The argument of `f` tells whether an earlier call has
        /// panicked. If the result is `false` the state is that after a panic.
        #[cold]
        #[track_caller]
        pub fn call(&self, ignores_poison: bool, f: &mut dyn FnMut(bool) -> bool) {
            loop {
                let state = self.0.load(Acquire);
                match state & !WAITED {
                    DONE => return,
                    POISONED if !ignores_poison => poisoned(),
                    RUNS => self.wait_for_change(state),
                    before => {
                        let runs = RUNS | state & WAITED;
                        if self.0.compare_exchange_weak(state, runs, Acquire, Relaxed).is_ok() {
                            let run = Run { once: self, end: Cell::new(POISONED) };
                            if f(before == POISONED) {
                                run.end.set(DONE);
                            }
                            return;
                        }
                    }
                }
            }
        }
    }

    #[cold]
    #[track_caller]
    fn poisoned() -> ! {
        panic!("Once instance has previously been poisoned")
    }

    /// A thread that stops until another one lets it go on, which can happen before.
    pub struct Parker(AtomicU32);

    const EMPTY: u32 = 0;
    const NOTIFIED: u32 = 1;
    const PARKED: u32 = u32::MAX;

    impl Parker {
        pub const fn new() -> Self {
            Self(AtomicU32::new(EMPTY))
        }
        /// # Safety
        /// The parker belongs to the current thread.
        pub unsafe fn park(&self) {
            if self.0.fetch_sub(1, Acquire) == NOTIFIED {
                return;
            }
            loop {
                wait(&self.0, PARKED, None);
                if self.0.compare_exchange(NOTIFIED, EMPTY, Acquire, Acquire).is_ok() {
                    return;
                }
            }
        }
        /// # Safety
        /// The parker belongs to the current thread.
        pub unsafe fn park_timeout(&self, timeout: Duration) {
            if self.0.fetch_sub(1, Acquire) != NOTIFIED {
                wait(&self.0, PARKED, Some(timeout));
                // Takes the notification, if there is one.
                self.0.swap(EMPTY, Acquire);
            }
        }
        pub fn unpark(&self) {
            if self.0.swap(NOTIFIED, Release) == PARKED {
                wake(&self.0);
            }
        }
    }
}
