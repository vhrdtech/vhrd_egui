//! Pages of the process's own address space: spans of addresses, `/proc/self/pagemap` entries, and the
//! [`HotSet`] of pages that were resident at a moment.

use std::fs::File;
use std::path::Path;

use crate::smaps::{Mapping, MappingKind, read_maps};
use crate::stat::read_at;

use super::PrefetchError;

/// The process's own page table flags, 8 bytes per page.
pub const PAGEMAP: &str = "/proc/self/pagemap";

/// The process's own mappings.
pub const MAPS: &str = "/proc/self/maps";

/// The most address space scanned in one pass (plan or capture): 16 M pagemap entries of 4 KiB pages, 128 MiB
/// of reads. A mapping past it is left out and the pass says so.
pub const SCAN_BYTES_MAX: u64 = 64 << 30;

/// The most spans a [`HotSet`] keeps: 4 MiB of spans.
pub const HOT_SPANS_MAX: usize = 256 * 1024;

/// Pagemap entries read at once: 32 KiB.
const PAGEMAP_BATCH: usize = 4096;

/// A span of addresses, `start..end`, page aligned.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Span {
    /// Its first address.
    pub start: u64,
    /// The address after its last.
    pub end: u64,
}

impl Span {
    /// Its length in bytes.
    pub fn len(&self) -> u64 {
        self.end.saturating_sub(self.start)
    }

    /// Whether it holds no byte.
    pub fn is_empty(&self) -> bool {
        self.end <= self.start
    }
}

/// The total length of `spans`.
pub fn total(spans: &[Span]) -> u64 {
    spans.iter().map(Span::len).sum()
}

/// One pagemap entry (`Documentation/admin-guide/mm/pagemap.rst`).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct PageFlags(pub u64);

impl PageFlags {
    /// The page is in memory (bit 63).
    pub fn present(self) -> bool {
        self.0 & (1 << 63) != 0
    }

    /// The page is in swap, zram included (bit 62).
    pub fn swapped(self) -> bool {
        self.0 & (1 << 62) != 0
    }
}

/// Appends addresses in rising order and merges neighbours into spans.
#[derive(Debug)]
pub(crate) struct SpanBuilder {
    page: u64,
    pub(crate) spans: Vec<Span>,
    max: usize,
    pub(crate) cut: bool,
}

impl SpanBuilder {
    pub(crate) fn new(page: u64, max: usize) -> Self {
        Self {
            page,
            spans: Vec::new(),
            max,
            cut: false,
        }
    }

    pub(crate) fn push(&mut self, addr: u64) {
        let full = self.spans.len() == self.max;
        match self.spans.last_mut() {
            Some(last) if last.end == addr => last.end += self.page,
            _ if full => self.cut = true,
            _ => self.spans.push(Span {
                start: addr,
                end: addr + self.page,
            }),
        }
    }
}

/// The parts of `a` inside `b`; both sorted and without overlaps.
pub(crate) fn intersect(a: &[Span], b: &[Span]) -> Vec<Span> {
    let mut out = Vec::new();
    let (mut i, mut j) = (0, 0);
    while let (Some(x), Some(y)) = (a.get(i), b.get(j)) {
        let s = Span {
            start: x.start.max(y.start),
            end: x.end.min(y.end),
        };
        if !s.is_empty() {
            out.push(s);
        }
        if x.end < y.end {
            i += 1;
        } else {
            j += 1;
        }
    }
    out
}

/// The parts of `a` outside `b`; both sorted and without overlaps.
pub(crate) fn subtract(a: &[Span], b: &[Span]) -> Vec<Span> {
    let mut out = Vec::new();
    let mut j = 0;
    for x in a {
        let mut start = x.start;
        while let Some(y) = b.get(j) {
            if y.end <= start {
                j += 1;
                continue;
            }
            if y.start >= x.end {
                break;
            }
            if y.start > start {
                out.push(Span {
                    start,
                    end: y.start,
                });
            }
            start = start.max(y.end);
            if y.end > x.end {
                break;
            }
            j += 1;
        }
        if start < x.end {
            out.push(Span { start, end: x.end });
        }
    }
    out
}

/// What a mapping is to prefetch: its anonymous pages come back from swap, a file's pages from the file.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum Source {
    /// Heap, stack, allocator arenas, buffers.
    Anon,
    /// A mapped file: written private pages swap like anonymous ones, the rest is read from the file.
    File,
}

/// Whether a mapping is read: private and readable, not a device (GPU memory is not paged and may be slow to
/// read through the CPU), not a kernel mapping.
pub(crate) fn source(m: &Mapping) -> Option<Source> {
    if !m.is_readable() || !m.is_private() {
        return None;
    }
    match m.kind() {
        MappingKind::Anon | MappingKind::Heap | MappingKind::Stack => Some(Source::Anon),
        MappingKind::File if !m.name.starts_with("/dev/") && !m.name.starts_with("anon_inode:") => {
            Some(Source::File)
        }
        MappingKind::File | MappingKind::Special => None,
    }
}

/// The page size.
#[cfg(unix)]
pub(crate) fn page_bytes() -> u64 {
    rustix::param::page_size() as u64
}

/// Not on Unix: no pagemap to read, so x86_64's 4 KiB, which only the parsers use.
#[cfg(not(unix))]
pub(crate) fn page_bytes() -> u64 {
    4096
}

/// The process's own mappings and its pagemap.
pub(crate) struct Own {
    pub(crate) maps: Vec<Mapping>,
    pagemap: File,
    pub(crate) page: u64,
    buf: Vec<u8>,
}

impl Own {
    pub(crate) fn open() -> Result<Self, PrefetchError> {
        let maps = read_maps(Path::new(MAPS)).map_err(PrefetchError::Maps)?;
        let pagemap = File::open(PAGEMAP).map_err(PrefetchError::Pagemap)?;
        Ok(Self {
            maps,
            pagemap,
            page: page_bytes(),
            buf: vec![0; PAGEMAP_BATCH * 8],
        })
    }

    /// Call `visit` with the address and flags of every page of `start..end`.
    pub(crate) fn scan(
        &mut self,
        start: u64,
        end: u64,
        mut visit: impl FnMut(u64, PageFlags),
    ) -> Result<(), PrefetchError> {
        let mut addr = start;
        while addr < end {
            let pages = ((end - addr) / self.page).min(PAGEMAP_BATCH as u64);
            let want = usize::try_from(pages * 8).expect("at most one batch");
            let buf = &mut self.buf[..want];
            let read = read_at(&self.pagemap, buf, addr / self.page * 8)
                .map_err(PrefetchError::Pagemap)?;
            if read == 0 {
                break;
            }
            let (entries, _) = buf[..read].as_chunks::<8>();
            for entry in entries {
                visit(addr, PageFlags(u64::from_ne_bytes(*entry)));
                addr += self.page;
            }
        }
        Ok(())
    }
}

/// The bytes of `span`, in the process's own address space, that are in swap now.
pub fn swapped_bytes(span: Span) -> Result<u64, PrefetchError> {
    let mut own = Own::open()?;
    let page = own.page;
    let mut swapped = 0;
    own.scan(span.start, span.end, |_, flags| {
        if flags.swapped() {
            swapped += page;
        }
    })?;
    Ok(swapped)
}

/// The whole pages inside `bytes`, in the process's own address space.
pub fn span_of(bytes: &[u8]) -> Span {
    let page = page_bytes();
    let start = bytes.as_ptr() as u64;
    Span {
        start: start.div_ceil(page) * page,
        end: (start + bytes.len() as u64) / page * page,
    }
}

/// The pages that were in memory at a moment: the working set to bring back first.
///
/// Capture it when the app goes to the background (after a trim), before anything is swapped; a prefetch
/// started on the return then reads these pages before the rest. Without root this is the only view of which
/// pages were in use: the kernel's idle page tracking needs privileges.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct HotSet {
    spans: Vec<Span>,
    cut: bool,
}

impl HotSet {
    /// Capture the resident pages of every mapping a prefetch reads. Reads `/proc/self/maps` and the
    /// pagemap: milliseconds for a few GiB of address space; call it off the UI thread where one is at hand.
    pub fn capture() -> Result<Self, PrefetchError> {
        let mut own = Own::open()?;
        let maps = std::mem::take(&mut own.maps);
        let mut spans = SpanBuilder::new(own.page, HOT_SPANS_MAX);
        let mut scanned = 0u64;
        let mut cut = false;
        for m in maps.iter().filter(|m| source(m).is_some()) {
            scanned += m.size_bytes();
            if scanned > SCAN_BYTES_MAX {
                cut = true;
                break;
            }
            own.scan(m.start, m.end, |addr, flags| {
                if flags.present() {
                    spans.push(addr);
                }
            })?;
        }
        Ok(Self {
            cut: cut || spans.cut,
            spans: spans.spans,
        })
    }

    /// A set of the given spans, sorted and without overlaps: for tests and for hosts that know their hot
    /// buffers.
    pub fn from_spans(mut spans: Vec<Span>) -> Self {
        spans.sort_by_key(|s| s.start);
        let mut merged: Vec<Span> = Vec::with_capacity(spans.len());
        for s in spans.into_iter().filter(|s| !s.is_empty()) {
            match merged.last_mut() {
                Some(last) if s.start <= last.end => last.end = last.end.max(s.end),
                _ => merged.push(s),
            }
        }
        let cut = merged.len() > HOT_SPANS_MAX;
        merged.truncate(HOT_SPANS_MAX);
        Self { spans: merged, cut }
    }

    /// Its spans, sorted.
    pub fn spans(&self) -> &[Span] {
        &self.spans
    }

    /// The bytes it covers.
    pub fn bytes(&self) -> u64 {
        total(&self.spans)
    }

    /// Whether the capture stopped early ([`SCAN_BYTES_MAX`] or [`HOT_SPANS_MAX`]): pages past it count as
    /// cold.
    pub fn is_cut(&self) -> bool {
        self.cut
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(start: u64, end: u64) -> Span {
        Span { start, end }
    }

    #[test]
    fn neighbouring_pages_merge_into_one_span() {
        let mut b = SpanBuilder::new(4, 2);
        for a in [0, 4, 8, 16, 20, 40] {
            b.push(a);
        }
        assert_eq!(b.spans, [s(0, 12), s(16, 24)]);
        assert!(b.cut, "the third span is over the limit");
    }

    #[test]
    fn intersect_and_subtract_split_spans() {
        let a = [s(0, 10), s(20, 30), s(40, 50)];
        let b = [s(5, 25), s(28, 45)];
        assert_eq!(
            intersect(&a, &b),
            [s(5, 10), s(20, 25), s(28, 30), s(40, 45)]
        );
        assert_eq!(subtract(&a, &b), [s(0, 5), s(25, 28), s(45, 50)]);
        assert_eq!(subtract(&a, &[]), a);
        assert_eq!(intersect(&a, &[]), []);
        // One span of b covering several of a.
        assert_eq!(subtract(&a, &[s(0, 100)]), []);
        assert_eq!(
            subtract(&[s(10, 20)], &[s(12, 14), s(16, 18)]),
            [s(10, 12), s(14, 16), s(18, 20)]
        );
    }

    #[test]
    fn a_hot_set_from_spans_is_sorted_and_merged() {
        let h = HotSet::from_spans(vec![s(20, 30), s(0, 10), s(5, 12), s(30, 30)]);
        assert_eq!(h.spans(), [s(0, 12), s(20, 30)]);
        assert_eq!(h.bytes(), 22);
        assert!(!h.is_cut());
    }

    #[test]
    fn devices_guards_and_shared_mappings_are_not_read() {
        let m = |perms: &str, name: &str| Mapping {
            perms: perms.to_owned(),
            name: name.to_owned(),
            ..Mapping::default()
        };
        assert_eq!(source(&m("rw-p", "")), Some(Source::Anon));
        assert_eq!(source(&m("rw-p", "[heap]")), Some(Source::Anon));
        assert_eq!(source(&m("r-xp", "/usr/lib/libc.so.6")), Some(Source::File));
        assert_eq!(source(&m("---p", "")), None, "a guard region");
        assert_eq!(source(&m("rw-s", "/memfd:wayland-shm")), None, "shared");
        assert_eq!(source(&m("rw-p", "/dev/dri/renderD128")), None, "a device");
        assert_eq!(source(&m("r--p", "[vvar]")), None);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn this_process_has_hot_pages() {
        let h = HotSet::capture().unwrap();
        assert!(h.bytes() > 0);
        assert!(h.spans().windows(2).all(|w| w[0].end < w[1].start));
    }
}
