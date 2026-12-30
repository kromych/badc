//! The allocator of the drivers on Linux. Most of what a compiler allocates is small, and mostly
//! the thread that has made it frees it. So each thread keeps the small blocks that it frees, by
//! their size, and cuts new ones from a chunk of its own. Threads exchange blocks in batches. Small
//! blocks never go back to the system; the large ones are those of the C library.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::ptr::{self, null_mut};
use std::sync::atomic::{AtomicPtr, Ordering};

/// The alignment of all small blocks. Their sizes are multiples of it.
const ALIGN: usize = 16;
/// Up to here each multiple of [`ALIGN`] is a size of blocks, and then four for each doubling.
const FINE: usize = 1024;
/// The largest small block.
const MOST: usize = 32 * 1024;
const FINE_SIZES: usize = FINE / ALIGN;
const SIZES: usize = FINE_SIZES + 4 * (MOST / FINE).ilog2() as usize;
const CHUNK: usize = 1024 * 1024;

/// The number of the size of blocks that `layout` gets, or none if it is not small.
const fn size_number(layout: Layout) -> Option<usize> {
    let size = layout.size();
    if size > MOST || layout.align() > ALIGN {
        return None;
    }
    if size <= FINE {
        return Some(size.saturating_sub(1) / ALIGN);
    }
    let doublings = ((size - 1) / FINE).ilog2() as usize;
    let quarter = (size - 1) / ((FINE / 4) << doublings) - 4;
    Some(FINE_SIZES + 4 * doublings + quarter)
}

const fn bytes_of(number: usize) -> usize {
    match number.checked_sub(FINE_SIZES) {
        None => (number + 1) * ALIGN,
        Some(n) => (n % 4 + 5) * ((FINE / 4) << (n / 4)),
    }
}

/// How many blocks of this size are a batch.
const fn batch_of(number: usize) -> u32 {
    let count = 64 * 1024 / bytes_of(number);
    if count > 512 { 512 } else { count as u32 }
}

/// A block that is free, or the rest of a chunk.
struct Free {
    /// The next block of the batch. For a chunk, its end.
    next: *mut Free,
    /// In the first block of a batch, and in a chunk: the next one of the shared list.
    batch: *mut Free,
}

/// What threads have given away: the batches of one size, or chunks. A thread that changes the
/// list has it for that time, and leaves [`BUSY`] in its place.
struct Batches(AtomicPtr<Free>);

const BUSY: *mut Free = ptr::without_provenance_mut(1);

static SHARED: [Batches; SIZES] = [const { Batches(AtomicPtr::new(null_mut())) }; SIZES];
static CHUNKS: Batches = Batches(AtomicPtr::new(null_mut()));

impl Batches {
    fn take(&self) -> *mut Free {
        let mut tries = 0;
        loop {
            let first = self.0.swap(BUSY, Ordering::Acquire);
            if first != BUSY {
                return first;
            }
            tries += 1;
            if tries % 64 == 0 {
                std::thread::yield_now();
            }
            core::hint::spin_loop();
        }
    }

    /// # Safety
    /// `batch` is a list of free blocks of this size, or a chunk, that nothing else has.
    unsafe fn push(&self, batch: *mut Free) {
        let next = self.take();
        // SAFETY: as above.
        unsafe { (*batch).batch = next };
        self.0.store(batch, Ordering::Release);
    }

    fn pop(&self) -> *mut Free {
        if self.0.load(Ordering::Relaxed).is_null() {
            return null_mut();
        }
        let first = self.take();
        let rest = match first.is_null() {
            true => first,
            // SAFETY: the first block of a batch in the list, which this thread has.
            false => unsafe { (*first).batch },
        };
        self.0.store(rest, Ordering::Release);
        first
    }
}

/// The free blocks of one size that a thread has.
struct Shelf {
    first: Cell<*mut Free>,
    /// At least as many as there are in `first`, and at most a batch.
    count: Cell<u32>,
    /// Another batch, so that a thread at the limit does not exchange one for each block.
    spare: Cell<*mut Free>,
}

struct Local {
    shelves: [Shelf; SIZES],
    /// What is left of the chunk that new blocks are cut from.
    chunk: Cell<*mut u8>,
    left: Cell<usize>,
}

thread_local! {
    static LOCAL: Local = const {
        Local {
            shelves: [const {
                Shelf {
                    first: Cell::new(null_mut()),
                    count: Cell::new(0),
                    spare: Cell::new(null_mut()),
                }
            }; SIZES],
            chunk: Cell::new(null_mut()),
            left: Cell::new(0),
        }
    };
}

impl Local {
    fn alloc(&self, number: usize) -> *mut u8 {
        let shelf = &self.shelves[number];
        let block = shelf.first.get();
        if block.is_null() {
            return self.refill(number);
        }
        // SAFETY: a free block of this thread.
        shelf.first.set(unsafe { (*block).next });
        shelf.count.set(shelf.count.get() - 1);
        block.cast()
    }

    #[cold]
    fn refill(&self, number: usize) -> *mut u8 {
        let shelf = &self.shelves[number];
        let mut batch = shelf.spare.replace(null_mut());
        if batch.is_null() {
            batch = SHARED[number].pop();
        }
        if batch.is_null() {
            return self.cut(bytes_of(number));
        }
        // SAFETY: a list of free blocks that this thread has now.
        shelf.first.set(unsafe { (*batch).next });
        shelf.count.set(batch_of(number) - 1);
        batch.cast()
    }

    /// A new block of `bytes`, or null without memory.
    fn cut(&self, bytes: usize) -> *mut u8 {
        while self.left.get() < bytes {
            self.keep_rest();
            let rest = CHUNKS.pop();
            if !rest.is_null() {
                // SAFETY: a chunk that this thread has now.
                let end = unsafe { (*rest).next };
                self.left.set(end.addr() - rest.addr());
                self.chunk.set(rest.cast());
                continue;
            }
            // SAFETY: the size is not zero.
            let chunk = unsafe { System.alloc(Layout::from_size_align_unchecked(CHUNK, ALIGN)) };
            if chunk.is_null() {
                return chunk;
            }
            self.chunk.set(chunk);
            self.left.set(CHUNK);
        }
        let block = self.chunk.get();
        self.left.set(self.left.get() - bytes);
        // SAFETY: the chunk has at least `bytes` more.
        self.chunk.set(unsafe { block.add(bytes) });
        block
    }

    /// Makes free blocks of what is left of the chunk, which is too little for another block.
    fn keep_rest(&self) {
        for number in (0..SIZES).rev() {
            while self.left.get() >= bytes_of(number) {
                let block = self.cut(bytes_of(number));
                // SAFETY: a new block of this size.
                unsafe { self.free(block, number) };
            }
        }
    }

    /// Gives the chunk to the next thread that needs one.
    fn give_chunk(&self) {
        let (left, chunk) = (self.left.replace(0), self.chunk.replace(null_mut()));
        if left >= size_of::<Free>() {
            // SAFETY: nothing else has the rest of the chunk, which has room for a `Free`.
            unsafe {
                (*chunk.cast::<Free>()).next = chunk.add(left).cast();
                CHUNKS.push(chunk.cast());
            }
        }
    }

    /// # Safety
    /// `block` is a small block with the size `number`, which nothing uses any more.
    unsafe fn free(&self, block: *mut u8, number: usize) {
        let shelf = &self.shelves[number];
        if shelf.count.get() >= batch_of(number) {
            self.put_aside(number);
        }
        let block: *mut Free = block.cast();
        // SAFETY: as above. A block has room for a `Free`.
        unsafe { (*block).next = shelf.first.get() };
        shelf.first.set(block);
        shelf.count.set(shelf.count.get() + 1);
    }

    #[cold]
    fn put_aside(&self, number: usize) {
        let shelf = &self.shelves[number];
        shelf.count.set(0);
        let full = shelf.first.replace(null_mut());
        let before = shelf.spare.replace(full);
        if !before.is_null() {
            // SAFETY: the blocks are free, and this thread does not have them any more.
            unsafe { SHARED[number].push(before) };
        }
    }
}

impl Drop for Local {
    fn drop(&mut self) {
        self.give_chunk();
        for (shelf, shared) in self.shelves.iter().zip(&SHARED) {
            for batch in [&shelf.first, &shelf.spare] {
                let batch = batch.replace(null_mut());
                if !batch.is_null() {
                    // SAFETY: the blocks are free, and the thread ends.
                    unsafe { shared.push(batch) };
                }
            }
        }
    }
}

/// A block for a thread whose `Local` is gone.
#[cold]
fn late_alloc(number: usize) -> *mut u8 {
    let block = SHARED[number].pop();
    if block.is_null() {
        // SAFETY: the size is not zero.
        return unsafe { System.alloc(Layout::from_size_align_unchecked(bytes_of(number), ALIGN)) };
    }
    // SAFETY: a list of free blocks that this thread has now.
    unsafe {
        let rest = (*block).next;
        if !rest.is_null() {
            SHARED[number].push(rest);
        }
    }
    block.cast()
}

/// # Safety
/// `block` is a small block with the size `number`, which nothing uses any more.
#[cold]
unsafe fn late_free(block: *mut u8, number: usize) {
    let block: *mut Free = block.cast();
    // SAFETY: as above.
    unsafe {
        (*block).next = null_mut();
        SHARED[number].push(block);
    }
}

struct Heap;

#[cfg(target_os = "linux")]
#[global_allocator]
static GLOBAL: Heap = Heap;

// SAFETY: a small block has at least the size and the alignment of the layout, and is either in
// use or on one list. All others are those of the system.
unsafe impl GlobalAlloc for Heap {
    #[inline]
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let Some(number) = size_number(layout) else {
            // SAFETY: the contract of the caller.
            return unsafe { System.alloc(layout) };
        };
        LOCAL
            .try_with(|local| local.alloc(number))
            .unwrap_or_else(|_| late_alloc(number))
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        if size_number(layout).is_none() {
            // SAFETY: the contract of the caller.
            return unsafe { System.alloc_zeroed(layout) };
        }
        // SAFETY: the contract of the caller, and a block has the size of the layout.
        unsafe {
            let block = self.alloc(layout);
            if !block.is_null() {
                ptr::write_bytes(block, 0, layout.size());
            }
            block
        }
    }

    #[inline]
    unsafe fn dealloc(&self, block: *mut u8, layout: Layout) {
        let Some(number) = size_number(layout) else {
            // SAFETY: the contract of the caller.
            return unsafe { System.dealloc(block, layout) };
        };
        // SAFETY: the block is from `alloc` with this layout.
        let freed = LOCAL.try_with(|local| unsafe { local.free(block, number) });
        if freed.is_err() {
            // SAFETY: as above.
            unsafe { late_free(block, number) };
        }
    }

    unsafe fn realloc(&self, block: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        // SAFETY: the caller sees to it that the size fits.
        let new = unsafe { Layout::from_size_align_unchecked(new_size, layout.align()) };
        match (size_number(layout), size_number(new)) {
            // SAFETY: the contract of the caller.
            (None, None) => unsafe { System.realloc(block, layout, new_size) },
            (Some(old), Some(new)) if old == new => block,
            // SAFETY: two blocks, of which each has the size of its layout.
            _ => unsafe {
                let to = self.alloc(new);
                if !to.is_null() {
                    ptr::copy_nonoverlapping(block, to, layout.size().min(new_size));
                    self.dealloc(block, layout);
                }
                to
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::mpsc;

    fn layout(size: usize) -> Layout {
        Layout::from_size_align(size, 8).unwrap()
    }

    #[test]
    fn each_size_gets_the_smallest_block_that_has_room() {
        let mut last = 0;
        for size in 1..=MOST {
            let number = size_number(layout(size)).unwrap();
            assert!(
                bytes_of(number) >= size && bytes_of(number).is_multiple_of(ALIGN),
                "{size}"
            );
            assert!(number == 0 || bytes_of(number - 1) < size, "{size}");
            assert!(number == last || number == last + 1, "{size}");
            last = number;
        }
        assert_eq!((last, bytes_of(last)), (SIZES - 1, MOST));
        assert_eq!(size_number(layout(MOST + 1)), None);
        assert_eq!(size_number(Layout::from_size_align(8, 32).unwrap()), None);
    }

    /// A block in use, filled with a byte of its own.
    struct Used(*mut u8, usize, u8);
    // SAFETY: only the owner uses the block.
    unsafe impl Send for Used {}

    impl Used {
        fn new(size: usize, byte: u8) -> Self {
            // SAFETY: the size is not zero.
            let block = unsafe { Heap.alloc(layout(size)) };
            assert!(!block.is_null() && block.addr() % 8 == 0);
            // SAFETY: a new block of this size.
            unsafe { ptr::write_bytes(block, byte, size) };
            Self(block, size, byte)
        }

        fn check(&self) {
            // SAFETY: the block has this size, and all of it is written.
            let bytes = unsafe { std::slice::from_raw_parts(self.0, self.1) };
            assert!(bytes.iter().all(|&byte| byte == self.2));
        }

        fn resize(&mut self, size: usize) {
            self.check();
            // SAFETY: the block is from `alloc` with this layout.
            self.0 = unsafe { Heap.realloc(self.0, layout(self.1), size) };
            self.1 = self.1.min(size);
            self.check();
            // SAFETY: the block has this size now.
            unsafe { ptr::write_bytes(self.0, self.2, size) };
            self.1 = size;
        }

        fn free(self) {
            self.check();
            // SAFETY: the block is from `alloc` with this layout.
            unsafe { Heap.dealloc(self.0, layout(self.1)) };
        }
    }

    /// Several threads make, resize, and free blocks, also those of each other.
    #[test]
    fn no_two_blocks_in_use_share_memory() {
        let threads = 4;
        let (senders, receivers): (Vec<_>, Vec<_>) = (0..threads).map(|_| mpsc::channel()).unzip();
        std::thread::scope(|scope| {
            for (t, receiver) in receivers.into_iter().enumerate() {
                let next = senders[(t + 1) % threads].clone();
                scope.spawn(move || {
                    let mut state = 0x9e37_79b9_u32.wrapping_mul(t as u32 + 1) | 1;
                    let mut random = |below: usize| {
                        state ^= state << 13;
                        state ^= state >> 17;
                        state ^= state << 5;
                        state as usize % below
                    };
                    let mut used: Vec<Used> = Vec::new();
                    for step in 0..60_000 {
                        let most = [64, 64, 600, 5000, 2 * MOST][random(5)];
                        match random(8) {
                            0..=3 => used.push(Used::new(1 + random(most), step as u8)),
                            4 if !used.is_empty() => {
                                let i = random(used.len());
                                used[i].resize(1 + random(most));
                            }
                            5 if !used.is_empty() => {
                                let block = used.swap_remove(random(used.len()));
                                let _ = next.send(block).map_err(|e| e.0.free());
                            }
                            6 => receiver.try_iter().for_each(Used::free),
                            _ if used.len() > 40 => {
                                used.drain(..20).for_each(Used::free);
                            }
                            _ => {}
                        }
                    }
                    used.into_iter().for_each(Used::free);
                    drop(next);
                    receiver.try_iter().for_each(Used::free);
                });
            }
        });
    }

    #[test]
    fn a_new_block_is_zero_on_demand() {
        for size in [1, 100, 5000, MOST, MOST + 1] {
            Used::new(size, 0xff).free();
            // SAFETY: the size is not zero.
            let block = unsafe { Heap.alloc_zeroed(layout(size)) };
            let used = Used(block, size, 0);
            used.check();
            used.free();
        }
    }

    /// The blocks of a thread that has ended serve others.
    #[test]
    fn blocks_outlive_their_threads() {
        let made = std::thread::spawn(|| {
            let used: Vec<Used> = (0..3000)
                .map(|i| Used::new(48 + i % 100, i as u8))
                .collect();
            used
        });
        let made = made.join().unwrap();
        made.iter().for_each(Used::check);
        made.into_iter().for_each(Used::free);
        let freed = std::thread::spawn(|| (0..3000).for_each(|i| Used::new(48, i as u8).free()));
        freed.join().unwrap();
        late_blocks();
    }

    fn late_blocks() {
        let number = size_number(layout(48)).unwrap();
        let (a, b) = (late_alloc(number), late_alloc(number));
        assert!(!a.is_null() && !b.is_null() && a != b);
        // SAFETY: both are from `late_alloc` with this size.
        unsafe {
            late_free(a, number);
            late_free(b, number);
        }
    }
}
