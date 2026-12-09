//! A counting global allocator: [`CountingAlloc`] forwards to the system allocator and counts each allocation
//! and its bytes; [`totals`] reads the counts.
//!
//! The counts are process-wide: every thread's allocations count, not only the UI thread's. A `realloc` counts
//! as one allocation of its new size. Each count is one relaxed atomic add on a cache line of its own.
//!
//! [`trim`] hands the heap's free memory back to the kernel (glibc's `malloc_trim`), after a trim of the app's
//! caches (`ve_basics::trim`), so freed pages are not swapped out and in again.

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;
use std::sync::atomic::{AtomicU64, Ordering};

/// A counter alone on its cache line, so the two counters do not contend.
#[repr(align(64))]
struct Padded(AtomicU64);

static ALLOCS: Padded = Padded(AtomicU64::new(0));
static ALLOC_BYTES: Padded = Padded(AtomicU64::new(0));

thread_local! {
    /// The allocations of this thread, for [`thread_allocs`]. Owned by `count`; const-initialised and without a
    /// destructor, so bumping it never allocates and works until the thread is gone.
    static THREAD_ALLOCS: Cell<u64> = const { Cell::new(0) };
}

/// The system allocator, counting allocations and their bytes. Install it in the app's binary:
///
/// ```ignore
/// #[global_allocator]
/// static ALLOC: ve_alloc_count::CountingAlloc = ve_alloc_count::CountingAlloc;
/// ```
#[derive(Clone, Copy, Debug, Default)]
pub struct CountingAlloc;

// SAFETY: every call goes to `System` with the caller's arguments unchanged; the counters do not touch memory the
// allocator hands out.
#[expect(unsafe_code, reason = "a GlobalAlloc impl is unsafe by definition")]
unsafe impl GlobalAlloc for CountingAlloc {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        count(layout.size());
        // SAFETY: the caller upholds `GlobalAlloc::alloc`'s contract, which `System` shares.
        unsafe { System.alloc(layout) }
    }

    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        count(layout.size());
        // SAFETY: as for `alloc`.
        unsafe { System.alloc_zeroed(layout) }
    }

    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        count(new_size);
        // SAFETY: `ptr` and `layout` came from this allocator, which is `System`'s; the caller upholds the rest.
        unsafe { System.realloc(ptr, layout, new_size) }
    }

    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        // SAFETY: `ptr` and `layout` came from this allocator, which is `System`'s.
        unsafe { System.dealloc(ptr, layout) }
    }
}

fn count(bytes: usize) {
    ALLOCS.0.fetch_add(1, Ordering::Relaxed);
    ALLOC_BYTES.0.fetch_add(bytes as u64, Ordering::Relaxed);
    // Fails only while the thread is torn down; nothing reads its count after that.
    let _bumped = THREAD_ALLOCS.try_with(|n| n.set(n.get() + 1));
}

/// Allocations made by the calling thread since it started, when [`CountingAlloc`] is the global allocator: what
/// a measurement reads where other threads allocate meanwhile (tests running in parallel).
pub fn thread_allocs() -> u64 {
    THREAD_ALLOCS.try_with(Cell::get).unwrap_or(0)
}

/// Allocations and their bytes since start, process-wide, when [`CountingAlloc`] is the global allocator; `None`
/// when it is not (nothing counted yet).
pub fn totals() -> Option<(u64, u64)> {
    let n = ALLOCS.0.load(Ordering::Relaxed);
    (n > 0).then(|| (n, ALLOC_BYTES.0.load(Ordering::Relaxed)))
}

/// What [`trim`] did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HeapTrim {
    /// Free memory went back to the kernel.
    Released,
    /// The heap had nothing to give back.
    NothingToRelease,
    /// This platform's allocator has no such call (not glibc): nothing was done.
    Unsupported,
}

impl HeapTrim {
    /// What happened, in a few words.
    pub fn text(self) -> &'static str {
        match self {
            Self::Released => "free heap memory went back to the system",
            Self::NothingToRelease => "the heap had nothing to give back",
            Self::Unsupported => "not available: the allocator is not glibc's",
        }
    }
}

/// Gives the heap's free memory back to the kernel: glibc's `malloc_trim(0)`, on Linux with glibc only.
///
/// Call it after dropping caches. It walks the heap's free lists, so it takes up to a few milliseconds on a
/// large heap: not every frame. It works whatever the global allocator, as long as the memory came from glibc's
/// malloc (the system allocator, [`CountingAlloc`]).
pub fn trim() -> HeapTrim {
    #[cfg(all(target_os = "linux", target_env = "gnu"))]
    {
        if glibc::malloc_trim(0) == 1 {
            HeapTrim::Released
        } else {
            HeapTrim::NothingToRelease
        }
    }
    #[cfg(not(all(target_os = "linux", target_env = "gnu")))]
    {
        HeapTrim::Unsupported
    }
}

#[cfg(all(target_os = "linux", target_env = "gnu"))]
mod glibc {
    use std::ffi::c_int;

    // SAFETY: the declaration matches glibc's `int malloc_trim(size_t pad)` (malloc.h). It takes no pointer and
    // keeps the allocator's own locking, so any call with any `pad` is sound: marked `safe`.
    #[expect(
        unsafe_code,
        reason = "a foreign function declaration needs an unsafe extern block"
    )]
    unsafe extern "C" {
        pub(crate) safe fn malloc_trim(pad: usize) -> c_int;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A large block freed leaves room at the heap's end that the trim gives back.
    #[test]
    fn trim_runs_and_says_what_it_did() {
        let block = vec![1u8; 64 << 20];
        drop(std::hint::black_box(block));
        let done = trim();
        #[cfg(all(target_os = "linux", target_env = "gnu"))]
        assert_ne!(done, HeapTrim::Unsupported, "glibc has malloc_trim");
        assert!(!done.text().is_empty(), "every outcome says something");
    }
}
