/// `std::sync::mpsc`: a queue behind a lock, with a condition for each side to wait for.
#[cfg(badc_next)]
pub mod __mpsc {
    use crate::collections::VecDeque;
    use crate::error::Error;
    use crate::fmt;
    use crate::mem;
    use crate::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
    use crate::time::{Duration, Instant};

    struct Channel<T> {
        state: Mutex<State<T>>,
        /// For the receiver: there is a message, or no sender anymore.
        filled: Condvar,
        /// For the senders: a message was taken, or there is no receiver anymore.
        taken: Condvar,
        /// How many messages can wait. With 0 a sender waits until its message is taken.
        capacity: Option<usize>,
    }

    struct State<T> {
        messages: VecDeque<T>,
        /// The number of messages that were taken so far.
        taken: u64,
        senders: usize,
        /// The number of senders that wait.
        blocked: usize,
        receiver: Side,
    }

    #[derive(PartialEq, Eq)]
    enum Side {
        Ready,
        Waits,
        Gone,
    }

    impl<T> Channel<T> {
        fn new(capacity: Option<usize>) -> Arc<Self> {
            let (messages, receiver) = (VecDeque::new(), Side::Ready);
            let state = State { messages, taken: 0, senders: 1, blocked: 0, receiver };
            let (filled, taken) = (Condvar::new(), Condvar::new());
            Arc::new(Self { state: Mutex::new(state), filled, taken, capacity })
        }

        fn lock(&self) -> MutexGuard<'_, State<T>> {
            self.state.lock().unwrap_or_else(PoisonError::into_inner)
        }

        /// With the capacity 0 there is at most one message, whose sender waits.
        fn has_room(&self, state: &State<T>) -> bool {
            let limit = self.capacity.map_or(usize::MAX, |n| n.max(1));
            state.messages.len() < limit
        }

        /// Waits until `is_ready` holds or the receiver is gone.
        fn wait_to_send<'a>(
            &'a self,
            mut state: MutexGuard<'a, State<T>>,
            is_ready: impl Fn(&State<T>) -> bool,
        ) -> MutexGuard<'a, State<T>> {
            while state.receiver != Side::Gone && !is_ready(&state) {
                state.blocked += 1;
                state = self.taken.wait(state).unwrap_or_else(PoisonError::into_inner);
                state.blocked -= 1;
            }
            state
        }

        fn push(&self, state: &mut State<T>, message: T) {
            state.messages.push_back(message);
            if state.receiver == Side::Waits {
                self.filled.notify_one();
            }
        }

        /// Returns the message if there is no receiver.
        fn send(&self, message: T) -> Result<(), T> {
            let mut state = self.wait_to_send(self.lock(), |state| self.has_room(state));
            if state.receiver == Side::Gone {
                return Err(message);
            }
            self.push(&mut state, message);
            if self.capacity == Some(0) {
                let taken = state.taken + 1;
                state = self.wait_to_send(state, |state| state.taken >= taken);
                if state.taken < taken {
                    return Err(state.messages.pop_front().unwrap());
                }
            }
            Ok(())
        }

        fn try_send(&self, message: T) -> Result<(), TrySendError<T>> {
            let mut state = self.lock();
            if state.receiver == Side::Gone {
                return Err(TrySendError::Disconnected(message));
            }
            let is_met = self.capacity != Some(0) || state.receiver == Side::Waits;
            if !is_met || !self.has_room(&state) {
                return Err(TrySendError::Full(message));
            }
            self.push(&mut state, message);
            Ok(())
        }

        fn pop(&self, state: &mut State<T>) -> Result<T, TryRecvError> {
            let Some(message) = state.messages.pop_front() else {
                return Err(match state.senders {
                    0 => TryRecvError::Disconnected,
                    _ => TryRecvError::Empty,
                });
            };
            state.taken += 1;
            if state.blocked != 0 {
                self.taken.notify_all();
            }
            Ok(message)
        }

        /// Waits for a message until `end`, or without a limit.
        fn receive(&self, end: Option<Instant>) -> Result<T, RecvTimeoutError> {
            let mut state = self.lock();
            loop {
                match self.pop(&mut state) {
                    Ok(message) => return Ok(message),
                    Err(TryRecvError::Disconnected) => return Err(RecvTimeoutError::Disconnected),
                    Err(TryRecvError::Empty) => {}
                }
                state.receiver = Side::Waits;
                state = match end {
                    None => self.filled.wait(state).unwrap_or_else(PoisonError::into_inner),
                    Some(end) => {
                        let rest = end.saturating_duration_since(Instant::now());
                        if rest.is_zero() {
                            state.receiver = Side::Ready;
                            return Err(RecvTimeoutError::Timeout);
                        }
                        let result = self.filled.wait_timeout(state, rest);
                        result.unwrap_or_else(PoisonError::into_inner).0
                    }
                };
                state.receiver = Side::Ready;
            }
        }

        fn add_sender(self: &Arc<Self>) -> Arc<Self> {
            self.lock().senders += 1;
            Arc::clone(self)
        }
        fn remove_sender(&self) {
            let mut state = self.lock();
            state.senders -= 1;
            if state.senders == 0 {
                self.filled.notify_all();
            }
        }
        fn remove_receiver(&self) {
            let mut state = self.lock();
            state.receiver = Side::Gone;
            // A sender that waits until its message is taken gets it back.
            let rest = match self.capacity {
                Some(0) => VecDeque::new(),
                _ => mem::take(&mut state.messages),
            };
            drop(state);
            self.taken.notify_all();
            drop(rest);
        }
    }

    pub struct Sender<T>(Arc<Channel<T>>);
    pub struct SyncSender<T>(Arc<Channel<T>>);
    pub struct Receiver<T>(Arc<Channel<T>>);

    pub fn channel<T>() -> (Sender<T>, Receiver<T>) {
        let channel = Channel::new(None);
        (Sender(Arc::clone(&channel)), Receiver(channel))
    }
    pub fn sync_channel<T>(bound: usize) -> (SyncSender<T>, Receiver<T>) {
        let channel = Channel::new(Some(bound));
        (SyncSender(Arc::clone(&channel)), Receiver(channel))
    }

    impl<T> Sender<T> {
        pub fn send(&self, message: T) -> Result<(), SendError<T>> {
            self.0.send(message).map_err(SendError)
        }
    }
    impl<T> SyncSender<T> {
        pub fn send(&self, message: T) -> Result<(), SendError<T>> {
            self.0.send(message).map_err(SendError)
        }
        pub fn try_send(&self, message: T) -> Result<(), TrySendError<T>> {
            self.0.try_send(message)
        }
    }

    impl<T> Receiver<T> {
        pub fn try_recv(&self) -> Result<T, TryRecvError> {
            self.0.pop(&mut self.0.lock())
        }
        pub fn recv(&self) -> Result<T, RecvError> {
            self.0.receive(None).map_err(|_| RecvError)
        }
        pub fn recv_timeout(&self, timeout: Duration) -> Result<T, RecvTimeoutError> {
            // A time that the clock cannot show does not come.
            self.0.receive(Instant::now().checked_add(timeout))
        }
        #[unstable(feature = "mpmc_channel")]
        pub fn recv_deadline(&self, deadline: Instant) -> Result<T, RecvTimeoutError> {
            self.0.receive(Some(deadline))
        }
        pub fn iter(&self) -> Iter<'_, T> {
            Iter { rx: self }
        }
        pub fn try_iter(&self) -> TryIter<'_, T> {
            TryIter { rx: self }
        }
    }

    impl<T> Clone for Sender<T> {
        fn clone(&self) -> Self {
            Self(self.0.add_sender())
        }
    }
    impl<T> Clone for SyncSender<T> {
        fn clone(&self) -> Self {
            Self(self.0.add_sender())
        }
    }
    impl<T> Drop for Sender<T> {
        fn drop(&mut self) {
            self.0.remove_sender();
        }
    }
    impl<T> Drop for SyncSender<T> {
        fn drop(&mut self) {
            self.0.remove_sender();
        }
    }
    impl<T> Drop for Receiver<T> {
        fn drop(&mut self) {
            self.0.remove_receiver();
        }
    }
    impl<T> fmt::Debug for Sender<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Sender").finish_non_exhaustive()
        }
    }
    impl<T> fmt::Debug for SyncSender<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("SyncSender").finish_non_exhaustive()
        }
    }
    impl<T> fmt::Debug for Receiver<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("Receiver").finish_non_exhaustive()
        }
    }

    #[derive(Debug)]
    pub struct Iter<'a, T: 'a> {
        rx: &'a Receiver<T>,
    }
    #[derive(Debug)]
    pub struct TryIter<'a, T: 'a> {
        rx: &'a Receiver<T>,
    }
    #[derive(Debug)]
    pub struct IntoIter<T> {
        rx: Receiver<T>,
    }
    impl<T> Iterator for Iter<'_, T> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            self.rx.recv().ok()
        }
    }
    impl<T> Iterator for TryIter<'_, T> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            self.rx.try_recv().ok()
        }
    }
    impl<T> Iterator for IntoIter<T> {
        type Item = T;
        fn next(&mut self) -> Option<T> {
            self.rx.recv().ok()
        }
    }
    impl<'a, T> IntoIterator for &'a Receiver<T> {
        type Item = T;
        type IntoIter = Iter<'a, T>;
        fn into_iter(self) -> Iter<'a, T> {
            self.iter()
        }
    }
    impl<T> IntoIterator for Receiver<T> {
        type Item = T;
        type IntoIter = IntoIter<T>;
        fn into_iter(self) -> IntoIter<T> {
            IntoIter { rx: self }
        }
    }

    #[derive(PartialEq, Eq, Clone, Copy)]
    pub struct SendError<T>(pub T);

    #[derive(PartialEq, Eq, Clone, Copy)]
    pub enum TrySendError<T> {
        Full(T),
        Disconnected(T),
    }

    #[derive(PartialEq, Eq, Clone, Copy, Debug)]
    pub struct RecvError;

    #[derive(PartialEq, Eq, Clone, Copy, Debug)]
    pub enum TryRecvError {
        Empty,
        Disconnected,
    }

    #[derive(PartialEq, Eq, Clone, Copy, Debug)]
    pub enum RecvTimeoutError {
        Timeout,
        Disconnected,
    }

    impl<T> fmt::Debug for SendError<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.debug_struct("SendError").finish_non_exhaustive()
        }
    }
    impl<T> fmt::Display for SendError<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.pad("sending on a closed channel")
        }
    }
    impl<T> fmt::Debug for TrySendError<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.pad(match self {
                Self::Full(_) => "TrySendError::Full(..)",
                Self::Disconnected(_) => "TrySendError::Disconnected(..)",
            })
        }
    }
    impl<T> fmt::Display for TrySendError<T> {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.pad(match self {
                Self::Full(_) => "sending on a full channel",
                Self::Disconnected(_) => "sending on a closed channel",
            })
        }
    }
    impl fmt::Display for RecvError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.pad("receiving on a closed channel")
        }
    }
    impl fmt::Display for TryRecvError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.pad(match self {
                Self::Empty => "receiving on an empty channel",
                Self::Disconnected => "receiving on a closed channel",
            })
        }
    }
    impl fmt::Display for RecvTimeoutError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.pad(match self {
                Self::Timeout => "timed out waiting on channel",
                Self::Disconnected => "channel is empty and sending half is closed",
            })
        }
    }
    impl<T> Error for SendError<T> {}
    impl<T> Error for TrySendError<T> {}
    impl Error for RecvError {}
    impl Error for TryRecvError {}
    impl Error for RecvTimeoutError {}

    impl<T> From<SendError<T>> for TrySendError<T> {
        fn from(SendError(message): SendError<T>) -> Self {
            Self::Disconnected(message)
        }
    }
    impl From<RecvError> for TryRecvError {
        fn from(_: RecvError) -> Self {
            Self::Disconnected
        }
    }
    impl From<RecvError> for RecvTimeoutError {
        fn from(_: RecvError) -> Self {
            Self::Disconnected
        }
    }
}
