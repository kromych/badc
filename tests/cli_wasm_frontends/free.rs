//! A module without a system: its imports, its exports, and its layouts.
#![no_std]
extern crate alloc;

use alloc::{boxed::Box, format, vec::Vec};
use core::alloc::{GlobalAlloc, Layout};
use core::arch::wasm32;
use core::sync::atomic::{AtomicUsize, Ordering};

#[link(wasm_import_module = "host")]
unsafe extern "C" {
    fn log(text: *const u8, len: usize);
    #[link_name = "twice"]
    safe fn doubled(n: i64) -> i64;
}

const PAGE: usize = 65536;

/// Takes a new page of memory where the last one is used up.
struct Bump {
    next: AtomicUsize,
}

unsafe impl GlobalAlloc for Bump {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        let mut at = self.next.load(Ordering::Relaxed).next_multiple_of(layout.align());
        if at % PAGE == 0 || at / PAGE != (at + layout.size()).div_ceil(PAGE) - 1 {
            let pages = wasm32::memory_grow::<0>(layout.size().div_ceil(PAGE));
            if pages == usize::MAX {
                return core::ptr::null_mut();
            }
            at = pages * PAGE;
        }
        self.next.store(at + layout.size(), Ordering::Relaxed);
        core::ptr::with_exposed_provenance_mut(at)
    }
    unsafe fn dealloc(&self, _: *mut u8, _: Layout) {}
}

#[global_allocator]
static MEMORY: Bump = Bump { next: AtomicUsize::new(0) };

#[panic_handler]
fn panic(info: &core::panic::PanicInfo<'_>) -> ! {
    print(&format!("{info}"));
    wasm32::unreachable()
}

fn print(text: &str) {
    unsafe { log(text.as_ptr(), text.len()) };
}

trait Shape {
    fn area(&self) -> f64;
    fn name(&self) -> &str;
}
struct Square(f64);
struct Rect<'a>(f64, f64, &'a str);
impl Shape for Square {
    fn area(&self) -> f64 {
        self.0 * self.0
    }
    fn name(&self) -> &str {
        "square"
    }
}
impl Shape for Rect<'_> {
    fn area(&self) -> f64 {
        self.0 * self.1
    }
    fn name(&self) -> &str {
        self.2
    }
}

struct Node {
    next: Option<Box<Node>>,
    value: u16,
}

const _: () = assert!(size_of::<&dyn Shape>() == 8 && size_of::<Option<Box<Node>>>() == 4);
const _: () = assert!(size_of::<Node>() == 8 && align_of::<u64>() == 8 && size_of::<Vec<u8>>() == 12);

#[unsafe(no_mangle)]
pub extern "C" fn areas(side: i32) -> f64 {
    let side = f64::from(side);
    let shapes: [Box<dyn Shape>; 2] = [Box::new(Square(side)), Box::new(Rect(side, 2.5, "rect"))];
    for shape in &shapes {
        print(&format!("{}={}", shape.name(), shape.area()));
    }
    shapes.iter().map(|s| s.area()).sum()
}

#[unsafe(export_name = "list")]
pub extern "C" fn list_sum(n: u16) -> i64 {
    let mut head = None;
    for value in 0..n {
        head = Some(Box::new(Node { next: head, value }));
    }
    let nodes = core::iter::successors(head.as_deref(), |n| n.next.as_deref());
    doubled(nodes.map(|n| i64::from(n.value)).sum())
}

#[unsafe(no_mangle)]
pub extern "C" fn pages() -> usize {
    wasm32::memory_size::<0>()
}

#[unsafe(no_mangle)]
pub extern "C" fn element(at: usize) -> u32 {
    [10, 20, 30][at]
}
