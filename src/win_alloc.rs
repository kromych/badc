//! Lightweight two-level size-class allocator cache over [`std::alloc::System`]
//! for the Windows CLI binary.
//!
//! Windows's default process heap serializes allocations `>= 16 KiB` behind a
//! process-wide heap lock and routes `>= 512 KiB` buffers through
//! `VirtualAlloc`/`VirtualFree`, triggering cross-core TLB shootdowns across
//! worker threads. Caching power-of-two blocks per thread (with a small global
//! large-block spillover slab across `std::thread::scope` passes) eliminates
//! heap lock contention and kernel churn with zero external dependencies.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::UnsafeCell;
use std::ptr::{self, null_mut};
use std::sync::Mutex;

const MIN_SHIFT: usize = 5; // 32 B
const NUM_BUCKETS: usize = 22; // 32 B .. 64 MiB
const MAX_CACHED_SIZE: usize = 1usize << (MIN_SHIFT + NUM_BUCKETS - 1);
const L1_SLOT_CAP: usize = 32;
const L1_BYTE_CAP: usize = 64 * 1024 * 1024;
const L2_FIRST_BUCKET: usize = 9; // 16 KiB
const L2_BUCKETS: usize = NUM_BUCKETS - L2_FIRST_BUCKET;
const L2_SLOT_CAP: usize = 16;
const L2_BYTE_CAP: usize = 256 * 1024 * 1024;

#[inline]
fn bucket_of(layout: Layout) -> Option<(usize, usize)> {
    let sz = layout.size();
    if sz == 0 || sz > MAX_CACHED_SIZE || layout.align() > 16 {
        return None;
    }
    let cap = sz.max(1 << MIN_SHIFT).next_power_of_two();
    let b = (cap.trailing_zeros() as usize) - MIN_SHIFT;
    Some((b, cap))
}

#[inline]
fn sys_layout(cap: usize) -> Layout {
    // SAFETY: `cap` is a non-zero power of two >= 32 and <= 64 MiB; align is 16.
    unsafe { Layout::from_size_align_unchecked(cap, 16) }
}

#[inline]
fn l1_limit(b: usize) -> usize {
    if b <= 10 {
        L1_SLOT_CAP // <= 32 KiB
    } else if b <= 16 {
        8 // 64 KiB .. 2 MiB
    } else {
        2 // 4 MiB .. 64 MiB
    }
}

#[derive(Clone, Copy)]
struct SendPtr(*mut u8);

// SAFETY: pointers originate from the process-wide `System` allocator and are
// transferred exclusively between caches / callers.
unsafe impl Send for SendPtr {}

struct GlobalSlab {
    buckets: [[SendPtr; L2_SLOT_CAP]; L2_BUCKETS],
    lens: [u8; L2_BUCKETS],
    bytes: usize,
}

impl GlobalSlab {
    const fn new() -> Self {
        Self {
            buckets: [[SendPtr(null_mut()); L2_SLOT_CAP]; L2_BUCKETS],
            lens: [0; L2_BUCKETS],
            bytes: 0,
        }
    }

    fn pop(&mut self, b: usize, cap: usize) -> *mut u8 {
        let idx = b - L2_FIRST_BUCKET;
        let len = self.lens[idx] as usize;
        if len == 0 {
            return null_mut();
        }
        self.lens[idx] = (len - 1) as u8;
        self.bytes = self.bytes.saturating_sub(cap);
        self.buckets[idx][len - 1].0
    }

    fn push(&mut self, b: usize, cap: usize, p: *mut u8) -> bool {
        let idx = b - L2_FIRST_BUCKET;
        let len = self.lens[idx] as usize;
        if len >= L2_SLOT_CAP || self.bytes + cap > L2_BYTE_CAP {
            return false;
        }
        self.buckets[idx][len] = SendPtr(p);
        self.lens[idx] = (len + 1) as u8;
        self.bytes += cap;
        true
    }
}

static GLOBAL_SLAB: Mutex<GlobalSlab> = Mutex::new(GlobalSlab::new());

struct TlsCache {
    buckets: [[*mut u8; L1_SLOT_CAP]; NUM_BUCKETS],
    lens: [u8; NUM_BUCKETS],
    bytes: usize,
    busy: bool,
}

impl TlsCache {
    const fn new() -> Self {
        Self {
            buckets: [[null_mut(); L1_SLOT_CAP]; NUM_BUCKETS],
            lens: [0; NUM_BUCKETS],
            bytes: 0,
            busy: false,
        }
    }
}

impl Drop for TlsCache {
    fn drop(&mut self) {
        self.busy = true;
        // Spill large blocks into `GLOBAL_SLAB` so subsequent `thread::scope`
        // passes reuse warm pages without `VirtualAlloc`/`VirtualFree` churn.
        let mut g = GLOBAL_SLAB.try_lock().ok();
        for b in 0..NUM_BUCKETS {
            let cap = 1usize << (MIN_SHIFT + b);
            let len = self.lens[b] as usize;
            for &p in &self.buckets[b][..len] {
                let stashed = if b >= L2_FIRST_BUCKET {
                    g.as_mut().is_some_and(|slab| slab.push(b, cap, p))
                } else {
                    false
                };
                if !stashed {
                    // SAFETY: `p` was allocated from `System` with `sys_layout(cap)`.
                    unsafe {
                        System.dealloc(p, sys_layout(cap));
                    }
                }
            }
            self.lens[b] = 0;
        }
        self.bytes = 0;
    }
}

thread_local! {
    static TLS_CACHE: UnsafeCell<TlsCache> = const { UnsafeCell::new(TlsCache::new()) };
}

fn pop_cached(b: usize, cap: usize) -> *mut u8 {
    let from_l1 = TLS_CACHE
        .try_with(|cell| {
            // SAFETY: thread-local access guarded against re-entrancy via `busy`.
            let cache = unsafe { &mut *cell.get() };
            if cache.busy {
                return null_mut();
            }
            let len = cache.lens[b] as usize;
            if len == 0 {
                return null_mut();
            }
            cache.lens[b] = (len - 1) as u8;
            cache.bytes = cache.bytes.saturating_sub(cap);
            cache.buckets[b][len - 1]
        })
        .unwrap_or(null_mut());
    if !from_l1.is_null() {
        return from_l1;
    }
    if b >= L2_FIRST_BUCKET
        && let Ok(mut slab) = GLOBAL_SLAB.try_lock()
    {
        return slab.pop(b, cap);
    }
    null_mut()
}

fn push_cached(b: usize, cap: usize, p: *mut u8) -> bool {
    let stashed_l1 = TLS_CACHE
        .try_with(|cell| {
            // SAFETY: thread-local access guarded against re-entrancy via `busy`.
            let cache = unsafe { &mut *cell.get() };
            if cache.busy {
                return false;
            }
            let len = cache.lens[b] as usize;
            if len >= l1_limit(b) || cache.bytes + cap > L1_BYTE_CAP {
                return false;
            }
            cache.buckets[b][len] = p;
            cache.lens[b] = (len + 1) as u8;
            cache.bytes += cap;
            true
        })
        .unwrap_or(false);
    if stashed_l1 {
        return true;
    }
    if b >= L2_FIRST_BUCKET
        && let Ok(mut slab) = GLOBAL_SLAB.try_lock()
    {
        return slab.push(b, cap, p);
    }
    false
}

struct WinCacheAlloc;

// SAFETY: delegates to `System` with exact matching `(cap, 16)` layouts for
// cached size classes and untouched layouts for all others.
unsafe impl GlobalAlloc for WinCacheAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let Some((b, cap)) = bucket_of(layout) else {
            return unsafe { System.alloc(layout) };
        };
        let p = pop_cached(b, cap);
        if !p.is_null() {
            return p;
        }
        unsafe { System.alloc(sys_layout(cap)) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        let Some((b, cap)) = bucket_of(layout) else {
            return unsafe { System.alloc_zeroed(layout) };
        };
        let p = pop_cached(b, cap);
        if !p.is_null() {
            unsafe {
                ptr::write_bytes(p, 0, layout.size());
            }
            return p;
        }
        unsafe { System.alloc_zeroed(sys_layout(cap)) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        let Some((b, cap)) = bucket_of(layout) else {
            unsafe { System.dealloc(ptr, layout) };
            return;
        };
        if !push_cached(b, cap, ptr) {
            unsafe { System.dealloc(ptr, sys_layout(cap)) };
        }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        let old_b = bucket_of(layout);
        let Ok(new_layout) = Layout::from_size_align(new_size, layout.align()) else {
            return null_mut();
        };
        let new_b = bucket_of(new_layout);
        match (old_b, new_b) {
            (Some((b1, _)), Some((b2, _))) if b1 == b2 => ptr,
            (None, None) => unsafe { System.realloc(ptr, layout, new_size) },
            _ => {
                let new_p = unsafe { self.alloc(new_layout) };
                if !new_p.is_null() {
                    let copy_n = layout.size().min(new_size);
                    unsafe {
                        ptr::copy_nonoverlapping(ptr, new_p, copy_n);
                        self.dealloc(ptr, layout);
                    }
                }
                new_p
            }
        }
    }
}

#[global_allocator]
static GLOBAL: WinCacheAlloc = WinCacheAlloc;
