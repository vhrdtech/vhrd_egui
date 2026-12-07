//! The threads that read a plan's pieces through `/proc/self/mem`: the kernel faults each page in for the
//! read, from swap or from the file, as a touch by the app would.

use std::fs::File;
use std::sync::atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering};

use super::pages::Span;
use crate::stat::read_at;

/// The process's own memory, readable by offset = address.
pub const MEM: &str = "/proc/self/mem";

/// One read: 64 KiB, so a cancel lands within 16 pages.
pub const READ_BYTES: usize = 64 * 1024;

/// What the threads did so far; shared with the handle.
#[derive(Debug, Default)]
pub(crate) struct Counters {
    pub(crate) done_bytes: AtomicU64,
    pub(crate) skipped_bytes: AtomicU64,
    pub(crate) cancel: AtomicBool,
}

/// Read `chunks` with `threads` threads, this one among them, the next free chunk to whoever is free: the
/// order of the plan holds across threads. Returns how many threads read; a thread that could not be started
/// leaves its share to the others.
pub(crate) fn read_all(
    mem: &File,
    chunks: &[Span],
    threads: u32,
    page: u64,
    counters: &Counters,
) -> u32 {
    let next = AtomicUsize::new(0);
    let work = || read_chunks(mem, chunks, &next, page, counters);
    std::thread::scope(|scope| {
        let mut running = 1;
        for _ in 1..threads {
            let spawned = std::thread::Builder::new()
                .name("ve_os prefetch".to_owned())
                .spawn_scoped(scope, work);
            if spawned.is_ok() {
                running += 1;
            }
        }
        work();
        running
    })
}

fn read_chunks(mem: &File, chunks: &[Span], next: &AtomicUsize, page: u64, counters: &Counters) {
    let mut buf = vec![0u8; READ_BYTES];
    while let Some(chunk) = chunks.get(next.fetch_add(1, Ordering::Relaxed)) {
        let mut at = chunk.start;
        while at < chunk.end {
            if counters.cancel.load(Ordering::Relaxed) {
                return;
            }
            let want = usize::try_from(chunk.end - at).map_or(READ_BYTES, |n| n.min(READ_BYTES));
            match read_at(mem, &mut buf[..want], at) {
                Ok(0) => {
                    counters
                        .skipped_bytes
                        .fetch_add(chunk.end - at, Ordering::Relaxed);
                    break;
                }
                Ok(n) => {
                    counters.done_bytes.fetch_add(n as u64, Ordering::Relaxed);
                    at += n as u64;
                }
                Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
                // Unmapped since the plan, or past the end of a mapped file: step over the page.
                Err(_) => {
                    let next_page = (at / page + 1) * page;
                    let step = next_page.min(chunk.end) - at;
                    counters.skipped_bytes.fetch_add(step, Ordering::Relaxed);
                    at += step;
                }
            }
        }
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    use super::*;
    use crate::prefetch::pages::{page_bytes, span_of};

    #[test]
    fn every_byte_of_the_chunks_is_read_once() {
        let buf = vec![7u8; 4 << 20];
        let span = span_of(&buf);
        let mid = span.start + (span.len() / 2) / page_bytes() * page_bytes();
        let chunks = [
            Span {
                start: span.start,
                end: mid,
            },
            Span {
                start: mid,
                end: span.end,
            },
        ];
        let mem = File::open(MEM).unwrap();
        let counters = Counters::default();
        let threads = read_all(&mem, &chunks, 3, page_bytes(), &counters);
        assert!((1..=3).contains(&threads));
        assert_eq!(counters.done_bytes.into_inner(), span.len());
        assert_eq!(counters.skipped_bytes.into_inner(), 0);
    }

    #[test]
    fn a_cancelled_read_reads_nothing() {
        let buf = vec![7u8; 1 << 20];
        let mem = File::open(MEM).unwrap();
        let counters = Counters::default();
        counters.cancel.store(true, Ordering::Relaxed);
        read_all(&mem, &[span_of(&buf)], 2, page_bytes(), &counters);
        assert_eq!(counters.done_bytes.into_inner(), 0);
    }

    #[test]
    fn an_unmapped_chunk_is_skipped_page_by_page() {
        let page = page_bytes();
        // The zero page is never mapped.
        let chunks = [Span {
            start: 0,
            end: 4 * page,
        }];
        let mem = File::open(MEM).unwrap();
        let counters = Counters::default();
        read_all(&mem, &chunks, 1, page, &counters);
        assert_eq!(counters.done_bytes.into_inner(), 0);
        assert_eq!(counters.skipped_bytes.into_inner(), 4 * page);
    }
}
