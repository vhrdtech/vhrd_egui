//! A search in parts (TERM-4): each part reads a bounded number of rows, so that neither the UI thread nor the reader
//! thread waits for a walk through the whole scrollback.
//!
//! Between two parts the program may print, which moves all rows up. A walk follows the selection or, without one, the
//! growth of the scrollback. With a full scrollback and no selection a walk to newer rows can miss a few of them.

use alacritty_terminal::grid::Dimensions as _;
use alacritty_terminal::index::{Column, Direction, Line, Point};
use alacritty_terminal::term::search::{Match, RegexIter};

use super::{COUNT_MAX, Count, Found, Toward};
use crate::links::is_wrapped;
use crate::model::Terminal;

/// Most rows that a part starts with.
const ROWS_MAX: i32 = 1_000;
/// Most rows that a part grows by to end where a wrapped line ends. A match across the cut of a longer line is missed.
const WRAPPED_MAX: i32 = 100;

/// `cells` as alacritty counts lines.
pub(super) fn count(cells: usize) -> i32 {
    i32::try_from(cells).unwrap_or(i32::MAX)
}

/// A way once through all rows, and around at the end.
#[derive(Clone, Copy, Debug)]
struct Walk {
    toward: Toward,
    /// The row that the next part starts with.
    next: i32,
    /// How many rows are left.
    left: i32,
    /// The selection's first row and the length of the scrollback at the last part.
    before: (Option<i32>, i32),
}

/// A search for the next match, under way.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Hunt {
    walk: Walk,
    /// Matches on the wrong side of it are passed over in the first part.
    origin: Option<Point>,
}

/// A count of all matches, under way.
#[derive(Clone, Copy, Debug)]
pub(crate) struct Tally {
    walk: Walk,
    of: usize,
    /// Which one is selected, 1 for the oldest.
    from_oldest: Option<usize>,
}

impl Terminal {
    /// Starts to look for the next match from `origin`.
    pub(super) fn hunt_from(&self, origin: Point, toward: Toward) -> Hunt {
        let back = match toward {
            Toward::Older => Toward::Newer,
            Toward::Newer => Toward::Older,
        };
        let next = self.whole(origin.line.0, back);
        // The line it starts in comes again at the end, for the matches passed over.
        let line = (next - self.whole(origin.line.0, toward)).abs() + 1;
        let walk = Walk {
            toward,
            next,
            left: count(self.term.total_lines()).saturating_add(line),
            before: self.before(),
        };
        Hunt {
            walk,
            origin: Some(origin),
        }
    }

    /// Goes on with `hunt` for one part; `None` while rows are left. A match is selected and in view.
    pub(crate) fn hunt(&mut self, hunt: &mut Hunt) -> Option<Found> {
        let Some(part) = self.part(&mut hunt.walk) else {
            self.term.selection = None;
            return Some(Found::Nothing);
        };
        let found = self.first_match(part, hunt.walk.toward, hunt.origin.take())?;
        self.show_match(&found);
        Some(Found::Match)
    }

    /// Starts to count the matches of the pattern searched last.
    pub(crate) fn tally_all(&self) -> Tally {
        let walk = Walk {
            // Only this way round is a cell in one match at most.
            toward: Toward::Newer,
            next: self.term.topmost_line().0,
            left: count(self.term.total_lines()),
            before: self.before(),
        };
        Tally {
            walk,
            of: 0,
            from_oldest: None,
        }
    }

    /// Goes on with `tally` for one part; `None` while rows are left.
    pub(crate) fn tally(&mut self, tally: &mut Tally) -> Option<Count> {
        if let Some((first, last)) = self.part(&mut tally.walk)
            && let Some((_, regex)) = self.search.kept.as_mut()
        {
            let term = &self.term;
            let selected = term.selection.as_ref().and_then(|s| s.to_range(term));
            let matches = RegexIter::new(first, last, Direction::Right, term, regex)
                .take_while(|found| (first..=last).contains(found.start()))
                .take((COUNT_MAX + 1).saturating_sub(tally.of));
            for found in matches {
                tally.of += 1;
                if selected.is_some_and(|selected| selected.start == *found.start()) {
                    tally.from_oldest = Some(tally.of);
                }
            }
            if tally.of <= COUNT_MAX && tally.walk.left > 0 {
                return None;
            }
        }
        Some(Count {
            at: tally.from_oldest.map(|at| tally.of - at + 1),
            of: tally.of,
        })
    }

    /// The first match between `first` and `last` on the way `toward`, from `origin` on.
    fn first_match(
        &mut self,
        (first, last): (Point, Point),
        toward: Toward,
        origin: Option<Point>,
    ) -> Option<Match> {
        let (_, regex) = self.search.kept.as_mut()?;
        let (start, end, direction) = match toward {
            Toward::Older => (last, first, Direction::Left),
            Toward::Newer => (first, last, Direction::Right),
        };
        let is_ahead = |found: &Match| match (origin, toward) {
            (None, _) => true,
            (Some(origin), Toward::Older) => *found.start() <= origin,
            (Some(origin), Toward::Newer) => *found.start() >= origin,
        };
        RegexIter::new(start, end, direction, &self.term, regex)
            .take_while(|found| (first..=last).contains(found.start()))
            .find(is_ahead)
    }

    /// The first and the last cell of the next part of `walk`; `None` at its end.
    fn part(&self, walk: &mut Walk) -> Option<(Point, Point)> {
        if walk.left <= 0 {
            return None;
        }
        let (oldest, newest) = self.ends();
        walk.next -= self.moved(walk.before);
        walk.before = self.before();
        let is_inside = (oldest..=newest).contains(&walk.next);
        let rows = walk.left.min(ROWS_MAX) - 1;
        let (near, far) = match walk.toward {
            Toward::Older => {
                let near = if is_inside { walk.next } else { newest };
                (near, (near - rows).max(oldest))
            }
            Toward::Newer => {
                let near = if is_inside { walk.next } else { oldest };
                (near, (near + rows).min(newest))
            }
        };
        let far = self.whole(far, walk.toward);
        walk.left -= (far - near).abs() + 1;
        // Past the last row it goes on at the other end.
        walk.next = match walk.toward {
            Toward::Older => far - 1,
            Toward::Newer => far + 1,
        };
        let first = Point::new(Line(near.min(far)), Column(0));
        let last = Point::new(Line(near.max(far)), self.term.last_column());
        Some((first, last))
    }

    /// The oldest and the newest row.
    fn ends(&self) -> (i32, i32) {
        let term = &self.term;
        (term.topmost_line().0, term.bottommost_line().0)
    }

    /// Where the wrapped line at `row` ends on the way `toward`.
    fn whole(&self, mut row: i32, toward: Toward) -> i32 {
        let (oldest, newest) = self.ends();
        for _ in 0..WRAPPED_MAX {
            match toward {
                Toward::Older if row > oldest && is_wrapped(&self.term, Line(row - 1)) => row -= 1,
                Toward::Newer if row < newest && is_wrapped(&self.term, Line(row)) => row += 1,
                _ => break,
            }
        }
        row
    }

    /// What [`Self::moved`] compares with.
    fn before(&self) -> (Option<i32>, i32) {
        let term = &self.term;
        let selected = term.selection.as_ref().and_then(|s| s.to_range(term));
        let row = selected.map(|selected| selected.start.line.0);
        (row, count(term.history_size()))
    }

    /// How many rows the text has moved up since `before`.
    fn moved(&self, before: (Option<i32>, i32)) -> i32 {
        let now = self.before();
        let rows = match (before.0, now.0) {
            (Some(before), Some(now)) => before - now,
            _ => now.1 - before.1,
        };
        rows.max(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::{Access, SCROLLBACK_MAX, Size};

    /// A full scrollback of `other`, with `first` in its oldest row.
    fn full(first: &str) -> Terminal {
        let size = Size {
            columns: 20,
            rows: 5,
        };
        let mut terminal = Terminal::new(size, Access::PROGRAM);
        terminal.feed(first.as_bytes());
        terminal.feed(&b"\r\nother".repeat(SCROLLBACK_MAX + 4));
        terminal
    }

    /// Goes on with `hunt` to its end; what it says and in how many parts.
    fn whole_hunt(terminal: &mut Terminal, hunt: &mut Hunt) -> (Found, usize) {
        for parts in 1..100 {
            let before = hunt.walk.left;
            let found = terminal.hunt(hunt);
            let read = before - hunt.walk.left;
            assert!(read <= ROWS_MAX + WRAPPED_MAX, "{read} rows in one part");
            if let Some(found) = found {
                return (found, parts);
            }
        }
        panic!("the search never ends");
    }

    #[test]
    fn a_pattern_without_a_match_reads_a_full_scrollback_in_parts() {
        let mut terminal = full("one");
        let mut hunt = terminal.look("rail", Toward::Older).expect("a pattern");
        let (found, parts) = whole_hunt(&mut terminal, &mut hunt);
        assert_eq!(found, Found::Nothing);
        assert!(parts > 10, "{parts}");
    }

    #[test]
    fn the_oldest_row_is_found_and_counted_in_parts() {
        let mut terminal = full("rail");
        let mut hunt = terminal.look("rail", Toward::Older).expect("a pattern");
        assert_eq!(whole_hunt(&mut terminal, &mut hunt).0, Found::Match);
        assert_eq!(terminal.selected_text().as_deref(), Some("rail"));
        let mut tally = terminal.tally_all();
        assert_eq!(terminal.tally(&mut tally), None, "rows are left");
        let count = (0..100).find_map(|_| terminal.tally(&mut tally));
        assert_eq!(count, Some(Count { at: Some(1), of: 1 }));
    }

    #[test]
    fn output_between_two_parts_hides_no_newer_match() {
        let size = Size {
            columns: 20,
            rows: 5,
        };
        let mut terminal = Terminal::new(size, Access::PROGRAM);
        terminal.feed(b"start");
        let rows = usize::try_from(ROWS_MAX).expect("a small number");
        terminal.feed(&b"\r\nother".repeat(rows - 1));
        // The first row after the first part.
        terminal.feed(b"\r\nrail\r\n1\r\n2\r\n3\r\n4\r\n5");
        assert_eq!(terminal.find("start", Toward::Older), Found::Match);
        terminal.term.selection = None;
        let mut hunt = terminal.look("rail", Toward::Newer).expect("a pattern");
        hunt.walk.next = terminal.term.topmost_line().0;
        hunt.origin = None;
        assert_eq!(terminal.hunt(&mut hunt), None);
        terminal.feed(b"\r\n6\r\n7\r\n8");
        assert_eq!(terminal.hunt(&mut hunt), Some(Found::Match));
        assert_eq!(terminal.selected_text().as_deref(), Some("rail"));
    }
}
