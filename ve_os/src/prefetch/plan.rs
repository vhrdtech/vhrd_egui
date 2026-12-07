//! What a prefetch reads, in which order: swapped pages of the process's private mappings and the absent
//! pages of its mapped files, hot ones first, within the bounds.

use crate::smaps::MappingKind;

use super::PrefetchError;
use super::pages::{
    HotSet, Own, SCAN_BYTES_MAX, Source, Span, SpanBuilder, intersect, source, subtract, total,
};

/// A worker takes this much at a time; the pieces of the plan are cut to it, so threads share a big mapping.
pub const CHUNK_BYTES: u64 = 1 << 20;

/// The most spans of one kind collected from one mapping. A plan holds at most its byte bound in pages, so
/// this only bounds the scan of a mapping with millions of scattered swapped pages.
const MAPPING_SPANS_MAX: usize = 1 << 20;

/// The bounds of a plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) struct Limits {
    /// At most this much in all.
    pub(crate) bytes_max: u64,
    /// At most this much of it read from files.
    pub(crate) file_bytes_max: u64,
}

/// What bounded a plan.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Bound {
    /// [`PrefetchSettings::bytes_max`](super::PrefetchSettings::bytes_max), or what `MemAvailable` allowed.
    Bytes,
    /// [`PrefetchSettings::file_bytes_max`](super::PrefetchSettings::file_bytes_max).
    FileBytes,
}

/// One mapping's pages to bring back.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub(crate) struct Scanned {
    /// Heap 0, stack 1, other anonymous memory 2, files 3: the order without a hot set.
    pub(crate) rank: u8,
    /// It holds code.
    pub(crate) executable: bool,
    /// Pages in swap.
    pub(crate) swapped: Vec<Span>,
    /// A file's pages neither in memory nor in swap.
    pub(crate) absent: Vec<Span>,
}

/// What a prefetch reads.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Plan {
    /// The pieces, at most [`CHUNK_BYTES`] each, in the order they are read.
    pub chunks: Vec<Span>,
    /// Bytes to bring back from swap.
    pub swapped_bytes: u64,
    /// Bytes to read from files.
    pub file_bytes: u64,
    /// Bytes of it in the hot set.
    pub hot_bytes: u64,
    /// What cut it short, if anything did.
    pub bound: Option<Bound>,
    /// Some address space was not scanned ([`SCAN_BYTES_MAX`](super::SCAN_BYTES_MAX), or too many spans in one
    /// mapping).
    pub scan_cut: bool,
}

impl Plan {
    /// Its total.
    pub fn bytes(&self) -> u64 {
        self.swapped_bytes + self.file_bytes
    }

    /// The plan for this process now: reads `/proc/self/maps` and the pagemap.
    pub(crate) fn of_self(limits: Limits, hot: Option<&HotSet>) -> Result<Self, PrefetchError> {
        let mut own = Own::open()?;
        let maps = std::mem::take(&mut own.maps);
        let mut scanned_bytes = 0u64;
        let mut scan_cut = false;
        let mut scanned = Vec::new();
        for m in &maps {
            let Some(src) = source(m) else { continue };
            scanned_bytes += m.size_bytes();
            if scanned_bytes > SCAN_BYTES_MAX {
                scan_cut = true;
                break;
            }
            let mut swapped = SpanBuilder::new(own.page, MAPPING_SPANS_MAX);
            let mut absent = SpanBuilder::new(own.page, MAPPING_SPANS_MAX);
            own.scan(m.start, m.end, |addr, flags| {
                if flags.swapped() {
                    swapped.push(addr);
                } else if src == Source::File && !flags.present() {
                    absent.push(addr);
                }
            })?;
            scan_cut |= swapped.cut || absent.cut;
            scanned.push(Scanned {
                rank: match m.kind() {
                    MappingKind::Heap => 0,
                    MappingKind::Stack => 1,
                    _ if src == Source::Anon => 2,
                    _ => 3,
                },
                executable: m.is_executable(),
                swapped: swapped.spans,
                absent: absent.spans,
            });
        }
        let mut plan = assemble(scanned, hot, limits);
        plan.scan_cut |= scan_cut;
        Ok(plan)
    }
}

/// Order and bound the pages of `scanned`. With a hot set: hot swapped pages, hot file pages, then the other
/// swapped pages; file pages that were not hot stay out. Without one: every swapped page (heap, stack, other
/// anonymous memory, written file pages), then the absent pages of code.
pub(crate) fn assemble(mut scanned: Vec<Scanned>, hot: Option<&HotSet>, limits: Limits) -> Plan {
    scanned.sort_by_key(|s| s.rank);
    let mut classes: [Vec<Span>; 4] = Default::default();
    for s in &scanned {
        match hot {
            Some(h) => {
                classes[0].extend(intersect(&s.swapped, h.spans()));
                classes[1].extend(intersect(&s.absent, h.spans()));
                classes[2].extend(subtract(&s.swapped, h.spans()));
            }
            None => {
                classes[2].extend_from_slice(&s.swapped);
                if s.executable {
                    classes[3].extend_from_slice(&s.absent);
                }
            }
        }
    }
    let mut plan = Plan {
        scan_cut: hot.is_some_and(HotSet::is_cut),
        ..Plan::default()
    };
    'classes: for (class, spans) in classes.iter().enumerate() {
        let from_file = class == 1 || class == 3;
        for span in spans {
            let left = limits.bytes_max - plan.bytes();
            let file_left = limits.file_bytes_max - plan.file_bytes;
            let room = if from_file { left.min(file_left) } else { left };
            let take = span.len().min(room);
            if take > 0 {
                push_chunks(&mut plan.chunks, span.start, span.start + take);
                if from_file {
                    plan.file_bytes += take;
                } else {
                    plan.swapped_bytes += take;
                }
                if class < 2 {
                    plan.hot_bytes += take;
                }
            }
            if plan.bytes() == limits.bytes_max {
                break 'classes;
            }
            if from_file && plan.file_bytes == limits.file_bytes_max {
                continue 'classes;
            }
        }
    }
    let wanted: u64 = classes.iter().map(|c| total(c)).sum();
    // Left over with room under bytes_max: only the file bound can have stopped it.
    plan.bound = if plan.bytes() == wanted {
        None
    } else if plan.bytes() == limits.bytes_max {
        Some(Bound::Bytes)
    } else {
        Some(Bound::FileBytes)
    };
    debug_assert_eq!(
        total(&plan.chunks),
        plan.bytes(),
        "the chunks hold the plan"
    );
    plan
}

fn push_chunks(chunks: &mut Vec<Span>, start: u64, end: u64) {
    let mut at = start;
    while at < end {
        let next = (at + CHUNK_BYTES).min(end);
        chunks.push(Span {
            start: at,
            end: next,
        });
        at = next;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const K: u64 = 4096;

    fn s(start_page: u64, end_page: u64) -> Span {
        Span {
            start: start_page * K,
            end: end_page * K,
        }
    }

    fn scanned() -> Vec<Scanned> {
        vec![
            Scanned {
                rank: 3,
                executable: true,
                swapped: vec![],
                absent: vec![s(1000, 1100)],
            },
            Scanned {
                rank: 2,
                executable: false,
                swapped: vec![s(200, 300)],
                absent: vec![],
            },
            Scanned {
                rank: 0,
                executable: false,
                swapped: vec![s(10, 20), s(30, 40)],
                absent: vec![],
            },
        ]
    }

    const OPEN: Limits = Limits {
        bytes_max: u64::MAX,
        file_bytes_max: u64::MAX,
    };

    #[test]
    fn without_a_hot_set_the_heap_comes_first_and_code_last() {
        let p = assemble(scanned(), None, OPEN);
        assert_eq!(p.swapped_bytes, 120 * K);
        assert_eq!(p.file_bytes, 100 * K);
        assert_eq!(p.hot_bytes, 0);
        assert_eq!(p.bound, None);
        assert_eq!(p.chunks.first(), Some(&s(10, 20)));
        assert_eq!(p.chunks.last().map(|c| c.end), Some(1100 * K));
        assert!(p.chunks.iter().all(|c| c.len() <= CHUNK_BYTES));
    }

    #[test]
    fn hot_pages_come_first_and_cold_file_pages_stay_out() {
        let hot = HotSet::from_spans(vec![s(250, 260), s(1050, 1060), s(15, 16)]);
        let p = assemble(scanned(), Some(&hot), OPEN);
        assert_eq!(p.chunks[..3], [s(15, 16), s(250, 260), s(1050, 1060)]);
        assert_eq!(p.hot_bytes, 21 * K);
        assert_eq!(p.file_bytes, 10 * K, "only the hot code pages");
        assert_eq!(p.swapped_bytes, 120 * K);
    }

    #[test]
    fn a_plan_never_passes_its_bounds() {
        for bytes_max in [0, K, 7 * K, 50 * K, 119 * K, 120 * K, 121 * K, 1000 * K] {
            for file_bytes_max in [0, 3 * K, 100 * K] {
                let limits = Limits {
                    bytes_max,
                    file_bytes_max,
                };
                let p = assemble(scanned(), None, limits);
                assert!(p.bytes() <= bytes_max, "{limits:?}: {}", p.bytes());
                assert!(p.file_bytes <= file_bytes_max, "{limits:?}");
                assert_eq!(total(&p.chunks), p.bytes());
                let all = 220 * K;
                let reachable = all.min(bytes_max).min(120 * K + file_bytes_max);
                assert_eq!(p.bytes(), reachable, "{limits:?}: fills what it may");
                assert_eq!(p.bound.is_some(), reachable < all, "{limits:?}");
            }
        }
        let p = assemble(
            scanned(),
            None,
            Limits {
                bytes_max: 1000 * K,
                file_bytes_max: 3 * K,
            },
        );
        assert_eq!(p.bound, Some(Bound::FileBytes));
        let p = assemble(
            scanned(),
            None,
            Limits {
                bytes_max: 7 * K,
                file_bytes_max: 3 * K,
            },
        );
        assert_eq!(p.bound, Some(Bound::Bytes));
        assert_eq!(p.chunks, [s(10, 17)]);
    }

    #[test]
    fn a_big_span_is_cut_into_chunks() {
        let big = Scanned {
            swapped: vec![Span {
                start: 0,
                end: 3 * CHUNK_BYTES + K,
            }],
            ..Scanned::default()
        };
        let p = assemble(vec![big], None, OPEN);
        assert_eq!(p.chunks.len(), 4);
        assert_eq!(p.chunks[3].len(), K);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_plan_of_this_process_keeps_its_bound() {
        let limits = Limits {
            bytes_max: 64 * K,
            file_bytes_max: 16 * K,
        };
        let p = Plan::of_self(limits, None).unwrap();
        assert!(p.bytes() <= 64 * K);
        assert!(p.file_bytes <= 16 * K);
    }
}
