/// The types of `std::sync` that wait for other threads.
pub(crate) mod __sync {
    use crate::__lock;
    use crate::__lock::Outcome;
    use crate::cell::{Cell, UnsafeCell};
    use crate::error::Error;
    use crate::fmt;
    use crate::marker::PhantomData;
    use crate::mem;
    use crate::ops::{Deref, DerefMut};
    use crate::ptr::NonNull;
    use crate::sync::atomic::{AtomicBool, AtomicU64, Ordering};
    use crate::thread;
    use crate::time::{Duration, Instant};

    /// Whether a thread has panicked with the lock.
    struct Poison(AtomicBool);

    impl Poison {
        const fn new() -> Self {
            Self(AtomicBool::new(false))
        }
        fn get(&self) -> bool {
            self.0.load(Ordering::Relaxed)
        }
        fn clear(&self) {
            self.0.store(false, Ordering::Relaxed);
        }
        /// Called before the lock is released that was taken with `was_panicking`.
        fn release(&self, was_panicking: bool) {
            if !was_panicking && thread::panicking() {
                self.0.store(true, Ordering::Relaxed);
            }
        }
        fn check<T>(&self, value: T) -> LockResult<T> {
            match self.get() {
                true => Err(PoisonError { value }),
                false => Ok(value),
            }
        }
    }

    pub struct PoisonError<T> {
        value: T,
    }

    pub enum TryLockError<T> {
        Poisoned(PoisonError<T>),
        WouldBlock,
    }

    pub type LockResult<T> = Result<T, PoisonError<T>>;
    pub type TryLockResult<T> = Result<T, TryLockError<T>>;

    impl<T> PoisonError<T> {
        pub fn new(value: T) -> Self {
            Self { value }
        }
        pub fn into_inner(self) -> T {
            self.value
        }
        pub fn get_ref(&self) -> &T {
            &self.value
        }
        pub fn get_mut(&mut self) -> &mut T {
            &mut self.value
        }
    }
    impl<T> fmt::Debug for PoisonError<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("PoisonError").finish_non_exhaustive()
        }
    }
    impl<T> fmt::Display for PoisonError<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.pad("poisoned lock: another task failed inside")
        }
    }
    impl<T> Error for PoisonError<T> {}

    impl<T> From<PoisonError<T>> for TryLockError<T> {
        fn from(error: PoisonError<T>) -> Self {
            Self::Poisoned(error)
        }
    }
    impl<T> fmt::Debug for TryLockError<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let text = match self {
                Self::Poisoned(_) => "Poisoned(..)",
                Self::WouldBlock => "WouldBlock",
            };
            fmt::Debug::fmt(text, f)
        }
    }
    impl<T> fmt::Display for TryLockError<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            match self {
                Self::Poisoned(error) => fmt::Display::fmt(error, f),
                Self::WouldBlock => f.pad("try_lock failed because the operation would block"),
            }
        }
    }
    impl<T> Error for TryLockError<T> {}

    /// The value that a lock guards, for `Debug`.
    fn debug_lock<T: ?Sized + fmt::Debug, G: Deref<Target = T>>(
        f: &mut fmt::Formatter<'_>,
        name: &str,
        guard: TryLockResult<G>,
        locked: &dyn fmt::Debug,
        poison: &Poison,
    ) -> fmt::Result {
        let mut out = f.debug_struct(name);
        match &guard {
            Ok(guard) => out.field("data", &&**guard),
            Err(TryLockError::Poisoned(error)) => out.field("data", &&**error.get_ref()),
            Err(TryLockError::WouldBlock) => out.field("data", locked),
        };
        out.field("poisoned", &poison.get()).finish_non_exhaustive()
    }

    pub struct Mutex<T: ?Sized> {
        lock: __lock::Mutex,
        poison: Poison,
        data: UnsafeCell<T>,
    }

    #[must_use = "if unused the Mutex will immediately unlock"]
    pub struct MutexGuard<'a, T: ?Sized + 'a> {
        mutex: &'a Mutex<T>,
        was_panicking: bool,
    }

    impl<T> Mutex<T> {
        pub const fn new(value: T) -> Self {
            let (lock, poison) = (__lock::Mutex::new(), Poison::new());
            Self { lock, poison, data: UnsafeCell::new(value) }
        }
        pub fn into_inner(self) -> LockResult<T> {
            self.poison.check(self.data.into_inner())
        }
    }
    impl<T: ?Sized> Mutex<T> {
        /// # Safety
        /// The current thread has taken the lock.
        unsafe fn guard(&self) -> LockResult<MutexGuard<'_, T>> {
            self.poison.check(MutexGuard { mutex: self, was_panicking: thread::panicking() })
        }
        pub fn lock(&self) -> LockResult<MutexGuard<'_, T>> {
            self.lock.lock();
            unsafe { self.guard() }
        }
        pub fn try_lock(&self) -> TryLockResult<MutexGuard<'_, T>> {
            match self.lock.try_lock() {
                true => Ok(unsafe { self.guard() }?),
                false => Err(TryLockError::WouldBlock),
            }
        }
        pub fn is_poisoned(&self) -> bool {
            self.poison.get()
        }
        pub fn clear_poison(&self) {
            self.poison.clear();
        }
        pub fn get_mut(&mut self) -> LockResult<&mut T> {
            self.poison.check(self.data.get_mut())
        }
        #[unstable(feature = "mutex_data_ptr")]
        pub const fn data_ptr(&self) -> *mut T {
            self.data.get()
        }
    }
    impl<T> From<T> for Mutex<T> {
        fn from(value: T) -> Self {
            Self::new(value)
        }
    }
    impl<T: Default> Default for Mutex<T> {
        fn default() -> Self {
            Self::new(T::default())
        }
    }
    impl<T: ?Sized + fmt::Debug> fmt::Debug for Mutex<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            debug_lock(f, "Mutex", self.try_lock(), &"<locked>", &self.poison)
        }
    }

    impl<T: ?Sized> Deref for MutexGuard<'_, T> {
        type Target = T;
        fn deref(&self) -> &T {
            unsafe { &*self.mutex.data.get() }
        }
    }
    impl<T: ?Sized> DerefMut for MutexGuard<'_, T> {
        fn deref_mut(&mut self) -> &mut T {
            unsafe { &mut *self.mutex.data.get() }
        }
    }
    impl<T: ?Sized> Drop for MutexGuard<'_, T> {
        #[inline]
        fn drop(&mut self) {
            self.mutex.poison.release(self.was_panicking);
            unsafe { self.mutex.lock.unlock() };
        }
    }
    impl<T: ?Sized + fmt::Debug> fmt::Debug for MutexGuard<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            (**self).fmt(f)
        }
    }
    impl<T: ?Sized + fmt::Display> fmt::Display for MutexGuard<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            (**self).fmt(f)
        }
    }

    /// A lock that the thread which has it can take again.
    #[unstable(feature = "reentrant_lock")]
    pub struct ReentrantLock<T: ?Sized> {
        lock: __lock::Mutex,
        /// The number of the thread that has the lock, or zero.
        owner: AtomicU64,
        /// Used by the owner alone.
        count: Cell<u32>,
        data: T,
    }

    #[must_use = "if unused the ReentrantLock will immediately unlock"]
    #[unstable(feature = "reentrant_lock")]
    pub struct ReentrantLockGuard<'a, T: ?Sized + 'a> {
        lock: &'a ReentrantLock<T>,
    }

    impl<T> ReentrantLock<T> {
        #[unstable(feature = "reentrant_lock")]
        pub const fn new(value: T) -> Self {
            let (lock, owner) = (__lock::Mutex::new(), AtomicU64::new(0));
            Self { lock, owner, count: Cell::new(0), data: value }
        }
        #[unstable(feature = "reentrant_lock")]
        pub fn into_inner(self) -> T {
            self.data
        }
    }
    impl<T: ?Sized> ReentrantLock<T> {
        #[unstable(feature = "reentrant_lock")]
        pub fn lock(&self) -> ReentrantLockGuard<'_, T> {
            let taken = self.take(|| {
                self.lock.lock();
                true
            });
            assert!(taken, "lock count overflow in reentrant mutex");
            ReentrantLockGuard { lock: self }
        }
        #[unstable(feature = "reentrant_lock")]
        pub fn try_lock(&self) -> Option<ReentrantLockGuard<'_, T>> {
            let taken = self.take(|| self.lock.try_lock());
            taken.then(|| ReentrantLockGuard { lock: self })
        }
        /// Counts the lock once more, or takes it with `lock` if another thread or none has it.
        fn take(&self, lock: impl FnOnce() -> bool) -> bool {
            let this_thread = thread::current_id().as_u64().get();
            if self.owner.load(Ordering::Relaxed) == this_thread {
                let count = self.count.get().checked_add(1);
                self.count.set(count.unwrap_or(u32::MAX));
                return count.is_some();
            }
            let taken = lock();
            if taken {
                self.owner.store(this_thread, Ordering::Relaxed);
                self.count.set(1);
            }
            taken
        }
        #[unstable(feature = "reentrant_lock")]
        pub fn get_mut(&mut self) -> &mut T {
            &mut self.data
        }
        #[unstable(feature = "reentrant_lock_data_ptr")]
        pub const fn data_ptr(&self) -> *const T {
            &raw const self.data
        }
    }
    impl<T> From<T> for ReentrantLock<T> {
        fn from(value: T) -> Self {
            Self::new(value)
        }
    }
    impl<T: Default> Default for ReentrantLock<T> {
        fn default() -> Self {
            Self::new(T::default())
        }
    }
    impl<T: ?Sized + fmt::Debug> fmt::Debug for ReentrantLock<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            let mut out = f.debug_struct("ReentrantLock");
            match self.try_lock() {
                Some(guard) => out.field("data", &&*guard),
                None => out.field("data", &format_args!("<locked>")),
            };
            out.finish_non_exhaustive()
        }
    }
    impl<T: ?Sized> Deref for ReentrantLockGuard<'_, T> {
        type Target = T;
        fn deref(&self) -> &T {
            &self.lock.data
        }
    }
    impl<T: ?Sized> Drop for ReentrantLockGuard<'_, T> {
        fn drop(&mut self) {
            let count = self.lock.count.get() - 1;
            self.lock.count.set(count);
            if count == 0 {
                self.lock.owner.store(0, Ordering::Relaxed);
                // SAFETY: the guard is of this thread, which has the lock.
                unsafe { self.lock.lock.unlock() };
            }
        }
    }
    impl<T: ?Sized + fmt::Debug> fmt::Debug for ReentrantLockGuard<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            (**self).fmt(f)
        }
    }
    impl<T: ?Sized + fmt::Display> fmt::Display for ReentrantLockGuard<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            (**self).fmt(f)
        }
    }

    pub struct RwLock<T: ?Sized> {
        lock: __lock::RwLock,
        poison: Poison,
        data: UnsafeCell<T>,
    }

    #[must_use = "if unused the RwLock will immediately unlock"]
    pub struct RwLockReadGuard<'a, T: ?Sized + 'a> {
        // No reference: the lock can be released before the end of the function that has the guard.
        data: NonNull<T>,
        lock: &'a __lock::RwLock,
    }

    #[must_use = "if unused the RwLock will immediately unlock"]
    pub struct RwLockWriteGuard<'a, T: ?Sized + 'a> {
        lock: &'a RwLock<T>,
        was_panicking: bool,
    }

    impl<T> RwLock<T> {
        pub const fn new(value: T) -> Self {
            let (lock, poison) = (__lock::RwLock::new(), Poison::new());
            Self { lock, poison, data: UnsafeCell::new(value) }
        }
        pub fn into_inner(self) -> LockResult<T> {
            self.poison.check(self.data.into_inner())
        }
    }
    impl<T: ?Sized> RwLock<T> {
        /// # Safety
        /// The current thread has taken the lock for reading.
        unsafe fn read_guard(&self) -> LockResult<RwLockReadGuard<'_, T>> {
            let data = unsafe { NonNull::new_unchecked(self.data.get()) };
            self.poison.check(RwLockReadGuard { data, lock: &self.lock })
        }
        /// # Safety
        /// The current thread has taken the lock for writing.
        unsafe fn write_guard(&self) -> LockResult<RwLockWriteGuard<'_, T>> {
            self.poison.check(RwLockWriteGuard { lock: self, was_panicking: thread::panicking() })
        }
        pub fn read(&self) -> LockResult<RwLockReadGuard<'_, T>> {
            self.lock.read();
            unsafe { self.read_guard() }
        }
        pub fn try_read(&self) -> TryLockResult<RwLockReadGuard<'_, T>> {
            match self.lock.try_read() {
                true => Ok(unsafe { self.read_guard() }?),
                false => Err(TryLockError::WouldBlock),
            }
        }
        pub fn write(&self) -> LockResult<RwLockWriteGuard<'_, T>> {
            self.lock.write();
            unsafe { self.write_guard() }
        }
        pub fn try_write(&self) -> TryLockResult<RwLockWriteGuard<'_, T>> {
            match self.lock.try_write() {
                true => Ok(unsafe { self.write_guard() }?),
                false => Err(TryLockError::WouldBlock),
            }
        }
        pub fn is_poisoned(&self) -> bool {
            self.poison.get()
        }
        pub fn clear_poison(&self) {
            self.poison.clear();
        }
        pub fn get_mut(&mut self) -> LockResult<&mut T> {
            self.poison.check(self.data.get_mut())
        }
        #[unstable(feature = "rwlock_data_ptr")]
        pub const fn data_ptr(&self) -> *mut T {
            self.data.get()
        }
    }
    impl<T> From<T> for RwLock<T> {
        fn from(value: T) -> Self {
            Self::new(value)
        }
    }
    impl<T: Default> Default for RwLock<T> {
        fn default() -> Self {
            Self::new(T::default())
        }
    }
    impl<T: ?Sized + fmt::Debug> fmt::Debug for RwLock<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            debug_lock(f, "RwLock", self.try_read(), &format_args!("<locked>"), &self.poison)
        }
    }

    impl<'a, T: ?Sized> RwLockWriteGuard<'a, T> {
        pub fn downgrade(this: Self) -> RwLockReadGuard<'a, T> {
            let lock = this.lock;
            // A panic from here on does not poison the lock: the thread only reads.
            lock.poison.release(this.was_panicking);
            mem::forget(this);
            unsafe { lock.lock.downgrade() };
            let data = unsafe { NonNull::new_unchecked(lock.data.get()) };
            RwLockReadGuard { data, lock: &lock.lock }
        }
    }
    impl<T: ?Sized> Deref for RwLockReadGuard<'_, T> {
        type Target = T;
        fn deref(&self) -> &T {
            unsafe { self.data.as_ref() }
        }
    }
    impl<T: ?Sized> Deref for RwLockWriteGuard<'_, T> {
        type Target = T;
        fn deref(&self) -> &T {
            unsafe { &*self.lock.data.get() }
        }
    }
    impl<T: ?Sized> DerefMut for RwLockWriteGuard<'_, T> {
        fn deref_mut(&mut self) -> &mut T {
            unsafe { &mut *self.lock.data.get() }
        }
    }
    impl<T: ?Sized> Drop for RwLockReadGuard<'_, T> {
        fn drop(&mut self) {
            unsafe { self.lock.unlock_read() };
        }
    }
    impl<T: ?Sized> Drop for RwLockWriteGuard<'_, T> {
        fn drop(&mut self) {
            self.lock.poison.release(self.was_panicking);
            unsafe { self.lock.lock.unlock_write() };
        }
    }
    impl<T: ?Sized + fmt::Debug> fmt::Debug for RwLockReadGuard<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            (**self).fmt(f)
        }
    }
    impl<T: ?Sized + fmt::Display> fmt::Display for RwLockReadGuard<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            (**self).fmt(f)
        }
    }
    impl<T: ?Sized + fmt::Debug> fmt::Debug for RwLockWriteGuard<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            (**self).fmt(f)
        }
    }
    impl<T: ?Sized + fmt::Display> fmt::Display for RwLockWriteGuard<'_, T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            (**self).fmt(f)
        }
    }

    pub struct Condvar(__lock::Condvar);

    #[derive(Debug, PartialEq, Eq, Copy, Clone)]
    pub struct WaitTimeoutResult(bool);

    impl WaitTimeoutResult {
        pub fn timed_out(&self) -> bool {
            self.0
        }
    }

    impl Condvar {
        pub const fn new() -> Self {
            Self(__lock::Condvar::new())
        }
        pub fn notify_one(&self) {
            self.0.notify_one();
        }
        pub fn notify_all(&self) {
            self.0.notify_all();
        }
        pub fn wait<'a, T>(&self, guard: MutexGuard<'a, T>) -> LockResult<MutexGuard<'a, T>> {
            unsafe { self.0.wait(&guard.mutex.lock, None) };
            guard.mutex.poison.check(guard)
        }
        pub fn wait_while<'a, T, F>(
            &self,
            mut guard: MutexGuard<'a, T>,
            mut condition: F,
        ) -> LockResult<MutexGuard<'a, T>>
        where
            F: FnMut(&mut T) -> bool,
        {
            while condition(&mut *guard) {
                guard = self.wait(guard)?;
            }
            Ok(guard)
        }
        #[deprecated(since = "1.6.0", note = "replaced by `std::sync::Condvar::wait_timeout`")]
        pub fn wait_timeout_ms<'a, T>(
            &self,
            guard: MutexGuard<'a, T>,
            ms: u32,
        ) -> LockResult<(MutexGuard<'a, T>, bool)> {
            match self.wait_timeout(guard, Duration::from_millis(ms.into())) {
                Ok((guard, result)) => Ok((guard, !result.timed_out())),
                Err(error) => {
                    let (guard, result) = error.into_inner();
                    Err(PoisonError::new((guard, !result.timed_out())))
                }
            }
        }
        pub fn wait_timeout<'a, T>(
            &self,
            guard: MutexGuard<'a, T>,
            time: Duration,
        ) -> LockResult<(MutexGuard<'a, T>, WaitTimeoutResult)> {
            let is_in_time = unsafe { self.0.wait(&guard.mutex.lock, Some(time)) };
            guard.mutex.poison.check((guard, WaitTimeoutResult(!is_in_time)))
        }
        pub fn wait_timeout_while<'a, T, F>(
            &self,
            mut guard: MutexGuard<'a, T>,
            time: Duration,
            mut condition: F,
        ) -> LockResult<(MutexGuard<'a, T>, WaitTimeoutResult)>
        where
            F: FnMut(&mut T) -> bool,
        {
            let start = Instant::now();
            loop {
                if !condition(&mut *guard) {
                    return Ok((guard, WaitTimeoutResult(false)));
                }
                let Some(rest) = time.checked_sub(start.elapsed()) else {
                    return Ok((guard, WaitTimeoutResult(true)));
                };
                guard = self.wait_timeout(guard, rest)?.0;
            }
        }
    }
    impl Default for Condvar {
        fn default() -> Self {
            Self::new()
        }
    }
    impl fmt::Debug for Condvar {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Condvar").finish_non_exhaustive()
        }
    }

    pub struct Barrier {
        lock: Mutex<Arrivals>,
        changed: Condvar,
        size: usize,
    }

    struct Arrivals {
        count: usize,
        /// The number of times that all have arrived.
        round: usize,
    }

    pub struct BarrierWaitResult(bool);

    impl Barrier {
        pub const fn new(n: usize) -> Self {
            let lock = Mutex::new(Arrivals { count: 0, round: 0 });
            Self { lock, changed: Condvar::new(), size: n }
        }
        pub fn wait(&self) -> BarrierWaitResult {
            let mut now = self.lock.lock().unwrap_or_else(PoisonError::into_inner);
            let round = now.round;
            now.count += 1;
            let is_last = now.count >= self.size;
            if is_last {
                *now = Arrivals { count: 0, round: round.wrapping_add(1) };
                self.changed.notify_all();
            } else {
                let _ = self.changed.wait_while(now, |now| now.round == round);
            }
            BarrierWaitResult(is_last)
        }
    }
    impl fmt::Debug for Barrier {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Barrier").finish_non_exhaustive()
        }
    }
    impl BarrierWaitResult {
        pub fn is_leader(&self) -> bool {
            self.0
        }
    }
    impl fmt::Debug for BarrierWaitResult {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("BarrierWaitResult").field("is_leader", &self.is_leader()).finish()
        }
    }

    pub struct Once(__lock::Once);

    pub struct OnceState {
        is_poisoned: bool,
        /// Only the thread that runs the function has it.
        _of_thread: PhantomData<Cell<()>>,
    }

    #[deprecated(since = "1.38.0", note = "the `Once::new()` function is now preferred")]
    pub const ONCE_INIT: Once = Once::new();

    impl Once {
        pub const fn new() -> Self {
            Self(__lock::Once::new())
        }
        #[track_caller]
        pub fn call_once<F: FnOnce()>(&self, f: F) {
            if !self.0.is_done() {
                self.run(false, |_| f());
            }
        }
        pub fn call_once_force<F: FnOnce(&OnceState)>(&self, f: F) {
            if !self.0.is_done() {
                let state = |is_poisoned| OnceState { is_poisoned, _of_thread: PhantomData };
                self.run(true, |is_poisoned| f(&state(is_poisoned)));
            }
        }
        #[track_caller]
        fn run(&self, ignores_poison: bool, f: impl FnOnce(bool)) {
            let mut f = Some(f);
            self.0.call(ignores_poison, &mut |is_poisoned| {
                f.take().unwrap()(is_poisoned);
                true
            });
        }
        pub fn is_completed(&self) -> bool {
            self.0.is_done()
        }
        pub fn wait(&self) {
            self.0.wait(false);
        }
        pub fn wait_force(&self) {
            self.0.wait(true);
        }
    }
    const impl Default for Once {
        fn default() -> Self {
            Self::new()
        }
    }
    impl fmt::Debug for Once {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Once").finish_non_exhaustive()
        }
    }
    impl OnceState {
        pub fn is_poisoned(&self) -> bool {
            self.is_poisoned
        }
    }
    impl fmt::Debug for OnceState {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("OnceState").field("poisoned", &self.is_poisoned()).finish()
        }
    }

    pub struct OnceLock<T> {
        once: __lock::Once,
        /// It has a value once that is done.
        value: UnsafeCell<Option<T>>,
    }

    impl<T> OnceLock<T> {
        pub const fn new() -> Self {
            Self { once: __lock::Once::new(), value: UnsafeCell::new(None) }
        }
        #[inline]
        pub fn get(&self) -> Option<&T> {
            match self.once.is_done() {
                true => unsafe { (*self.value.get()).as_ref() },
                false => None,
            }
        }
        pub fn get_mut(&mut self) -> Option<&mut T> {
            self.value.get_mut().as_mut()
        }
        pub fn wait(&self) -> &T {
            self.once.wait(true);
            self.done()
        }
        /// The value after the initialization.
        fn done(&self) -> &T {
            match self.get() {
                Some(value) => value,
                None => unreachable!(),
            }
        }
        pub fn set(&self, value: T) -> Result<(), T> {
            self.try_insert(value).map(drop).map_err(|(_, value)| value)
        }
        #[unstable(feature = "once_cell_try_insert")]
        pub fn try_insert(&self, value: T) -> Result<&T, (&T, T)> {
            let mut value = Some(value);
            let found = self.get_or_init(|| value.take().unwrap());
            match value {
                None => Ok(found),
                Some(value) => Err((found, value)),
            }
        }
        #[inline]
        pub fn get_or_init<F: FnOnce() -> T>(&self, f: F) -> &T {
            match self.get_or_try_init(|| Ok::<T, !>(f())) {
                Ok(value) => value,
            }
        }
        #[unstable(feature = "once_cell_get_mut")]
        pub fn get_mut_or_init<F: FnOnce() -> T>(&mut self, f: F) -> &mut T {
            match self.get_mut_or_try_init(|| Ok::<T, !>(f())) {
                Ok(value) => value,
            }
        }
        #[inline]
        #[unstable(feature = "once_cell_try")]
        pub fn get_or_try_init<F: FnOnce() -> Result<T, E>, E>(&self, f: F) -> Result<&T, E> {
            if let Some(value) = self.get() {
                return Ok(value);
            }
            self.initialize(f)?;
            Ok(self.done())
        }
        #[unstable(feature = "once_cell_get_mut")]
        pub fn get_mut_or_try_init<F: FnOnce() -> Result<T, E>, E>(
            &mut self,
            f: F,
        ) -> Result<&mut T, E> {
            self.get_or_try_init(f)?;
            Ok(self.get_mut().unwrap())
        }
        #[cold]
        fn initialize<F: FnOnce() -> Result<T, E>, E>(&self, f: F) -> Result<(), E> {
            let (mut f, mut result) = (Some(f), Ok(()));
            self.once.call(true, &mut |_| match f.take().unwrap()() {
                Ok(value) => {
                    unsafe { *self.value.get() = Some(value) };
                    true
                }
                Err(error) => {
                    result = Err(error);
                    false
                }
            });
            result
        }
        pub fn into_inner(mut self) -> Option<T> {
            self.take()
        }
        pub fn take(&mut self) -> Option<T> {
            self.once = __lock::Once::new();
            self.value.get_mut().take()
        }
    }
    const impl<T> Default for OnceLock<T> {
        fn default() -> Self {
            Self::new()
        }
    }
    impl<T: fmt::Debug> fmt::Debug for OnceLock<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            debug_value(f, "OnceLock", self.get())
        }
    }
    fn debug_value<T: fmt::Debug>(
        f: &mut fmt::Formatter<'_>,
        name: &str,
        value: Option<&T>,
    ) -> fmt::Result {
        let mut out = f.debug_tuple(name);
        match value {
            Some(value) => out.field(value),
            None => out.field(&format_args!("<uninit>")),
        };
        out.finish()
    }
    impl<T: Clone> Clone for OnceLock<T> {
        fn clone(&self) -> Self {
            match self.get() {
                Some(value) => Self::from(value.clone()),
                None => Self::new(),
            }
        }
    }
    impl<T> From<T> for OnceLock<T> {
        fn from(value: T) -> Self {
            Self { once: __lock::Once::done(), value: UnsafeCell::new(Some(value)) }
        }
    }
    impl<T: PartialEq> PartialEq for OnceLock<T> {
        fn eq(&self, other: &Self) -> bool {
            self.get() == other.get()
        }
    }
    impl<T: Eq> Eq for OnceLock<T> {}
    unsafe impl<#[may_dangle] T> Drop for OnceLock<T> {
        fn drop(&mut self) {}
    }

    pub struct LazyLock<T, F = fn() -> T> {
        once: __lock::Once,
        state: UnsafeCell<Lazy<T, F>>,
    }

    impl<T, F> Drop for LazyLock<T, F> {
        fn drop(&mut self) {}
    }

    enum Lazy<T, F> {
        New(F),
        /// The function runs or has panicked.
        Taken,
        Done(T),
    }

    impl<T, F: FnOnce() -> T> LazyLock<T, F> {
        pub const fn new(f: F) -> Self {
            Self { once: __lock::Once::new(), state: UnsafeCell::new(Lazy::New(f)) }
        }
        #[inline]
        pub fn force(this: &Self) -> &T {
            if !this.once.is_done() {
                this.once.call(true, &mut |_| {
                    unsafe { Self::run(this.state.get()) };
                    true
                });
            }
            match Self::get(this) {
                Some(value) => value,
                None => unreachable!(),
            }
        }
        /// # Safety
        /// The current thread has the only access to the state.
        unsafe fn run(state: *mut Lazy<T, F>) {
            unsafe {
                match state.replace(Lazy::Taken) {
                    Lazy::New(f) => *state = Lazy::Done(f()),
                    Lazy::Taken => panic!("LazyLock instance has previously been poisoned"),
                    done => *state = done,
                }
            }
        }
        pub fn force_mut(this: &mut Self) -> &mut T {
            let is_done = this.once.is_done();
            if !is_done {
                this.once.set_outcome(Outcome::Poisoned);
                unsafe { Self::run(this.state.get_mut()) };
                this.once.set_outcome(Outcome::Done);
            }
            match this.state.get_mut() {
                Lazy::Done(value) => value,
                _ => unreachable!(),
            }
        }
        #[unstable(feature = "lazy_cell_into_inner")]
        pub fn into_inner(mut this: Self) -> Result<T, F> {
            match mem::replace(this.state.get_mut(), Lazy::Taken) {
                Lazy::New(f) => Err(f),
                Lazy::Taken => panic!("LazyLock instance has previously been poisoned"),
                Lazy::Done(value) => Ok(value),
            }
        }
    }
    impl<T, F> LazyLock<T, F> {
        #[inline]
        pub fn get(this: &Self) -> Option<&T> {
            if !this.once.is_done() {
                return None;
            }
            match unsafe { &*this.state.get() } {
                Lazy::Done(value) => Some(value),
                _ => None,
            }
        }
        pub fn get_mut(this: &mut Self) -> Option<&mut T> {
            match this.state.get_mut() {
                Lazy::Done(value) => Some(value),
                _ => None,
            }
        }
    }
    impl<T, F: FnOnce() -> T> Deref for LazyLock<T, F> {
        type Target = T;
        #[inline]
        fn deref(&self) -> &T {
            Self::force(self)
        }
    }
    impl<T, F: FnOnce() -> T> DerefMut for LazyLock<T, F> {
        fn deref_mut(&mut self) -> &mut T {
            Self::force_mut(self)
        }
    }
    const impl<T: Default> Default for LazyLock<T> {
        fn default() -> Self {
            Self::new(T::default)
        }
    }
    impl<T, F> From<T> for LazyLock<T, F> {
        fn from(value: T) -> Self {
            let state = UnsafeCell::new(Lazy::Done(value));
            Self { once: __lock::Once::done(), state }
        }
    }
    impl<T: fmt::Debug, F> fmt::Debug for LazyLock<T, F> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            debug_value(f, "LazyLock", Self::get(self))
        }
    }
}
