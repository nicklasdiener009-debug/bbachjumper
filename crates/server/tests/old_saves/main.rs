//! Saves of the real world, kept in `tests/saves`, still load. `tests/saves/README.md` says
//! how to raise the version of a section and how to record another save.
#![allow(unsafe_code)] // Seeing how much memory is asked for needs an allocator of our own.

mod again;
mod damage;
mod gear;
mod keep;
mod layouts;
mod loads;
mod play;
mod record;
mod summary;

use std::alloc::{GlobalAlloc, Layout, System};
use std::sync::atomic::{AtomicUsize, Ordering::Relaxed};

/// Does all of them, as many side by side as there are cores. There is one more kept save
/// after every new version, so one after the other would take longer each time. A panic in
/// one of them fails the test.
fn side_by_side<T: Sync>(all: &[T], one: impl Fn(&T) + Sync) {
    let next = AtomicUsize::new(0);
    let cores = std::thread::available_parallelism().map_or(1, usize::from);
    std::thread::scope(|scope| {
        for _ in 0..cores {
            scope.spawn(|| {
                while let Some(item) = all.get(next.fetch_add(1, Relaxed)) {
                    one(item);
                }
            });
        }
    });
}

/// Remembers the most bytes that were ever asked for at once.
struct Watched;
static MOST: AtomicUsize = AtomicUsize::new(0);

// SAFETY: it only looks at the sizes, and leaves the work to the system's allocator.
unsafe impl GlobalAlloc for Watched {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        MOST.fetch_max(layout.size(), Relaxed);
        System.alloc(layout)
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        MOST.fetch_max(layout.size(), Relaxed);
        System.alloc_zeroed(layout)
    }
    unsafe fn realloc(&self, at: *mut u8, layout: Layout, size: usize) -> *mut u8 {
        MOST.fetch_max(size, Relaxed);
        System.realloc(at, layout, size)
    }
    unsafe fn dealloc(&self, at: *mut u8, layout: Layout) {
        System.dealloc(at, layout)
    }
}

#[global_allocator]
static WATCHED: Watched = Watched;
