/// The auto traits of the types of `std` that do not follow from their parts.
mod __std_auto_traits {
    use crate::panic::{RefUnwindSafe, UnwindSafe};
    use crate::sync::mpsc;

    macro_rules! always {
        ($($tr:ident for $($name:ty),*;)*) => { $($( impl $tr for $name {} )*)* };
    }
    macro_rules! never {
        ($($tr:ident for $($name:ty),*;)*) => { $($( impl !$tr for $name {} )*)* };
    }
    macro_rules! send_and_sync {
        ($($name:ty),* $(,)?) => { $( unsafe impl Send for $name {} unsafe impl Sync for $name {} )* };
    }

    unsafe impl<K: Send, V: Send> Send for crate::collections::hash_map::IterMut<'_, K, V> {}
    unsafe impl<K: Sync, V: Sync> Sync for crate::collections::hash_map::IterMut<'_, K, V> {}
    impl<K, V> !UnwindSafe for crate::collections::hash_map::IterMut<'_, K, V> {}
    unsafe impl<K: Send, V: Send> Send for crate::collections::hash_map::ValuesMut<'_, K, V> {}
    unsafe impl<K: Sync, V: Sync> Sync for crate::collections::hash_map::ValuesMut<'_, K, V> {}
    impl<K, V> !UnwindSafe for crate::collections::hash_map::ValuesMut<'_, K, V> {}
    impl<K: UnwindSafe, V: UnwindSafe, S: UnwindSafe> UnwindSafe for crate::collections::HashMap<K, V, S> {}
    impl<K: RefUnwindSafe, V: RefUnwindSafe> UnwindSafe for crate::collections::hash_map::Drain<'_, K, V> {}
    impl<K: RefUnwindSafe> UnwindSafe for crate::collections::hash_set::Drain<'_, K> {}

    unsafe impl<T: ?Sized + Send> Send for crate::sync::Mutex<T> {}
    unsafe impl<T: ?Sized + Send> Sync for crate::sync::Mutex<T> {}
    impl<T: ?Sized> UnwindSafe for crate::sync::Mutex<T> {}
    impl<T: ?Sized> RefUnwindSafe for crate::sync::Mutex<T> {}
    unsafe impl<T: ?Sized + Send> Send for crate::sync::ReentrantLock<T> {}
    unsafe impl<T: ?Sized + Send> Sync for crate::sync::ReentrantLock<T> {}
    impl<T: ?Sized + UnwindSafe> UnwindSafe for crate::sync::ReentrantLock<T> {}
    impl<T: ?Sized + RefUnwindSafe> RefUnwindSafe for crate::sync::ReentrantLock<T> {}
    impl<T: ?Sized> !Send for crate::sync::ReentrantLockGuard<'_, T> {}
    unsafe impl<T: ?Sized + Sync> Sync for crate::sync::ReentrantLockGuard<'_, T> {}
    impl<T: ?Sized> !Send for crate::sync::MutexGuard<'_, T> {}
    unsafe impl<T: ?Sized + Sync> Sync for crate::sync::MutexGuard<'_, T> {}
    impl<T: ?Sized> UnwindSafe for crate::sync::MutexGuard<'_, T> {}
    impl<T: ?Sized> RefUnwindSafe for crate::sync::MutexGuard<'_, T> {}
    unsafe impl<T: ?Sized + Send> Send for crate::sync::RwLock<T> {}
    unsafe impl<T: ?Sized + Send + Sync> Sync for crate::sync::RwLock<T> {}
    impl<T: ?Sized> UnwindSafe for crate::sync::RwLock<T> {}
    impl<T: ?Sized> RefUnwindSafe for crate::sync::RwLock<T> {}
    impl<T: ?Sized> !Send for crate::sync::RwLockReadGuard<'_, T> {}
    unsafe impl<T: ?Sized + Sync> Sync for crate::sync::RwLockReadGuard<'_, T> {}
    impl<T: ?Sized> !Send for crate::sync::RwLockWriteGuard<'_, T> {}
    unsafe impl<T: ?Sized + Sync> Sync for crate::sync::RwLockWriteGuard<'_, T> {}
    impl<T: ?Sized> UnwindSafe for crate::sync::RwLockWriteGuard<'_, T> {}
    impl<T: ?Sized> RefUnwindSafe for crate::sync::RwLockWriteGuard<'_, T> {}
    unsafe impl<T: Send> Send for crate::sync::OnceLock<T> {}
    unsafe impl<T: Sync + Send> Sync for crate::sync::OnceLock<T> {}
    impl<T: UnwindSafe> UnwindSafe for crate::sync::OnceLock<T> {}
    impl<T: RefUnwindSafe + UnwindSafe> RefUnwindSafe for crate::sync::OnceLock<T> {}
    unsafe impl<T: Sync + Send, F: Send> Sync for crate::sync::LazyLock<T, F> {}
    impl<T: UnwindSafe, F: UnwindSafe> UnwindSafe for crate::sync::LazyLock<T, F> {}
    impl<T: RefUnwindSafe + UnwindSafe, F: UnwindSafe> RefUnwindSafe for crate::sync::LazyLock<T, F> {}

    unsafe impl<T: Send> Send for mpsc::Sender<T> {}
    unsafe impl<T: Send> Sync for mpsc::Sender<T> {}
    unsafe impl<T: Send> Send for mpsc::SyncSender<T> {}
    unsafe impl<T: Send> Sync for mpsc::SyncSender<T> {}
    unsafe impl<T: Send> Send for mpsc::Receiver<T> {}
    impl<T> !Sync for mpsc::Receiver<T> {}
    impl<T> UnwindSafe for mpsc::Sender<T> {}
    impl<T> RefUnwindSafe for mpsc::Sender<T> {}
    impl<T> UnwindSafe for mpsc::SyncSender<T> {}
    impl<T> RefUnwindSafe for mpsc::SyncSender<T> {}
    impl<T> UnwindSafe for mpsc::Receiver<T> {}
    impl<T> RefUnwindSafe for mpsc::Receiver<T> {}

    unsafe impl<T> Send for crate::thread::JoinHandle<T> {}
    unsafe impl<T> Sync for crate::thread::JoinHandle<T> {}
    impl<T> !UnwindSafe for crate::thread::JoinHandle<T> {}
    impl<T> !RefUnwindSafe for crate::thread::JoinHandle<T> {}
    unsafe impl<T> Send for crate::thread::ScopedJoinHandle<'_, T> {}
    unsafe impl<T> Sync for crate::thread::ScopedJoinHandle<'_, T> {}
    impl<T> !UnwindSafe for crate::thread::ScopedJoinHandle<'_, T> {}
    impl<T> !RefUnwindSafe for crate::thread::ScopedJoinHandle<'_, T> {}
    send_and_sync! { crate::thread::Scope<'_, '_> }
    #[cfg(windows)]
    send_and_sync! {
        crate::os::windows::io::OwnedHandle, crate::os::windows::io::BorrowedHandle<'_>,
        crate::os::windows::io::HandleOrNull, crate::os::windows::io::HandleOrInvalid,
    }
    never! {
        UnwindSafe for crate::thread::Scope<'_, '_>;
    }
    // The reference has another condition variable there.
    #[cfg(target_os = "macos")]
    never! {
        UnwindSafe for crate::sync::Barrier;
    }
    #[cfg(not(target_os = "macos"))]
    always! {
        UnwindSafe for crate::sync::Barrier;
    }
    always! {
        UnwindSafe for crate::sync::Condvar, crate::sync::Once;
        RefUnwindSafe for crate::sync::Condvar, crate::sync::Once, crate::sync::Barrier;
    }
}
