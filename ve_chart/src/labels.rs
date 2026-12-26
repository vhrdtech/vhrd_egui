//! Texts that make room for each other: a name moves, then it is shortened, then it goes to the card.

use crate::place::Rect;
use crate::scene::{Form, Ink, LeftOut, Scene, Text};
use crate::text::Measure;

/// The side of a square that a line is known to pass, in points.
const CELL: f32 = 4.0;
/// The most columns of cells that the lines of a layer take, upright ones aside. A layer with more is lines all over the
/// pane, where one more changes nothing.
const COLUMNS_MAX: usize = 65_536;
/// The side of a square by which texts are found, in points: a text lies in few of them, and few texts in one.
const BLOCK: f32 = 32.0;
/// The room about a text, in points.
const APART: f32 = 2.0;
/// The fewest characters of a shortened name, the ellipsis aside.
const SHORTEST: usize = 3;

/// Which places a picture's texts and lines have taken.
#[derive(Clone, Debug, Default)]
pub(crate) struct Taken {
    texts: Vec<Rect>,
    /// By block, row by row: where its list in `links` starts, from 1; 0 for none.
    blocks: Vec<u32>,
    /// A text and the next link of its block, from 1.
    links: Vec<[u32; 2]>,
    /// The blocks across and up.
    grid: [usize; 2],
    /// One bit a cell of [`CELL`], column by column, so that an upright stroke is a word or two.
    lines: Vec<u64>,
    columns: usize,
    rows: usize,
    /// The words of a column.
    words: usize,
    /// How many columns of cells the lines of a layer may still take.
    spare: usize,
    /// The words of a shortened name.
    short: String,
}

impl Taken {
    /// Empties it for a picture of `size`.
    pub(crate) fn clear(&mut self, size: [f32; 2]) {
        self.texts.clear();
        self.links.clear();
        self.grid = size.map(|s| (s / BLOCK).ceil().clamp(1.0, 1_024.0) as usize);
        self.blocks.clear();
        self.blocks.resize(self.grid[0] * self.grid[1], 0);
        let cells = size.map(|s| (s / CELL).ceil().clamp(0.0, 16_384.0) as usize);
        [self.columns, self.rows] = cells;
        self.lines.clear();
        self.words = self.rows.div_ceil(64);
        self.lines.resize(self.columns * self.words, 0);
        self.start_layer();
    }

    /// Starts a layer: its lines may take [`COLUMNS_MAX`] columns of cells.
    pub(crate) fn start_layer(&mut self) {
        self.spare = COLUMNS_MAX;
    }

    /// Takes the cells that a line from `a` to `b` passes.
    pub(crate) fn line(&mut self, a: [f32; 2], b: [f32; 2]) {
        let (a, b) = if a[0] <= b[0] { (a, b) } else { (b, a) };
        let (first, last) = (a[0] / CELL, b[0] / CELL);
        if last < 0.0 || first.is_nan() || first >= self.columns as f32 {
            return;
        }
        let (from, to) = (
            first.max(0.0) as usize,
            (last as usize).min(self.columns - 1),
        );
        if from == to {
            return self.upright(from, a[1], b[1]);
        }
        let Some(spare) = self.spare.checked_sub(to - from) else {
            return;
        };
        self.spare = spare;
        let slope = (b[1] - a[1]) / (last - first);
        let at = |x: f32| a[1] + slope * (x.clamp(first, last) - first);
        for column in from..=to {
            self.upright(column, at(column as f32), at(column as f32 + 1.0));
        }
    }

    /// Takes the cells of one column between two heights.
    fn upright(&mut self, column: usize, a: f32, b: f32) {
        let (low, high) = (a.min(b) / CELL, a.max(b) / CELL);
        if high < 0.0 || low.is_nan() || low >= self.rows as f32 {
            return;
        }
        let (from, to) = (low.max(0.0) as usize, (high as usize).min(self.rows - 1));
        for (word, mask) in masks(from, to + 1) {
            self.lines[column * self.words + word] |= mask;
        }
    }

    /// How many cells under `rect` a line passes.
    fn lines_under(&self, rect: &Rect) -> u32 {
        let cell = |v: f32, max: usize| ((v / CELL).max(0.0) as usize).min(max);
        let (from, to) = (
            cell(rect.min[1], self.rows),
            cell(rect.max[1] + CELL, self.rows),
        );
        let columns = cell(rect.min[0], self.columns)..cell(rect.max[0] + CELL, self.columns);
        let under = |column: usize| {
            masks(from, to).map(move |(word, mask)| {
                (self.lines[column * self.words + word] & mask).count_ones()
            })
        };
        columns.flat_map(under).sum()
    }

    /// Takes the place of a text that stands where it must.
    pub(crate) fn text(&mut self, rect: Rect) {
        let text = self.texts.len() as u32;
        self.texts.push(rect);
        for block in blocks(self.grid, &rect.grown(APART)) {
            self.links.push([text, self.blocks[block]]);
            self.blocks[block] = self.links.len() as u32;
        }
    }

    /// How many texts there are.
    pub(crate) fn count(&self) -> usize {
        self.texts.len()
    }

    /// Forgets all texts after the first `count`.
    pub(crate) fn back_to(&mut self, count: usize) {
        while self.texts.len() > count
            && let Some(rect) = self.texts.pop()
        {
            // the last text heads the list of each of its blocks
            for block in blocks(self.grid, &rect.grown(APART)) {
                self.blocks[block] = self.links[self.blocks[block] as usize - 1][1];
            }
        }
        let is_kept = |link: &[u32; 2]| (link[0] as usize) < count;
        self.links.truncate(self.links.partition_point(is_kept));
    }

    /// The texts of the blocks that `rect` lies in, some of them twice. What is off the picture counts to the block at
    /// its edge.
    fn texts_near(&self, rect: &Rect) -> impl Iterator<Item = &Rect> {
        blocks(self.grid, rect).flat_map(|block| {
            let link = |at: u32| Some(self.links[at.checked_sub(1)? as usize]);
            std::iter::successors(link(self.blocks[block]), move |[_, next]| link(*next))
                .map(|[text, _]| &self.texts[text as usize])
        })
    }

    /// Whether no text is at `rect`.
    pub(crate) fn is_free(&self, rect: &Rect) -> bool {
        let rect = rect.grown(APART / 2.0);
        !self
            .texts_near(&rect)
            .any(|t| t.grown(APART / 2.0).overlaps(&rect))
    }

    /// Whether a line from `a` to `b` crosses no text; one that ends at a text does not cross it.
    pub(crate) fn is_open(&self, a: [f32; 2], b: [f32; 2]) -> bool {
        const STEPS: u32 = 16;
        (0..STEPS).all(|k| {
            let t = k as f32 / STEPS as f32;
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            let point = Rect { min: p, max: p };
            !self.texts_near(&point).any(|text| text.holds(p))
        })
    }

    /// How many of the steps from `a` to `b` have a line close by, the marks at `a` aside, and how many steps there are.
    pub(crate) fn passed(&self, a: [f32; 2], b: [f32; 2]) -> [u32; 2] {
        let d = [b[0] - a[0], b[1] - a[1]];
        let steps = (d[0].abs().max(d[1].abs()) / CELL) as u32;
        let is_taken = |k: &u32| {
            let t = *k as f32 / steps as f32;
            let p = [a[0] + d[0] * t, a[1] + d[1] * t];
            let [column, row] = p.map(|v| (v / CELL).max(0.0) as usize);
            let columns = column.saturating_sub(1)..(column + 2).min(self.columns);
            let is_in = |column| self.lines[column * self.words + row / 64] >> (row % 64) & 1 == 1;
            row < self.rows && columns.into_iter().any(is_in)
        };
        [(2..steps).filter(is_taken).count() as u32, steps]
    }

    /// The best of the places for a text of `size`: in `within`, clear of every text, with the fewest lines under it
    /// and along the way to the point it is about, and of equal ones the first.
    pub(crate) fn best(
        &self,
        places: impl Iterator<Item = [f32; 2]>,
        size: [f32; 2],
        within: &Rect,
        about: Option<[f32; 2]>,
    ) -> Option<[f32; 2]> {
        let mut best: Option<(u32, [f32; 2])> = None;
        for at in places {
            let rect = Rect::about(at, size);
            if !within.holds_all(&rect) || !self.is_free(&rect) {
                continue;
            }
            let way = about.map_or(0, |a| self.passed(a, rect.near(a))[0]);
            let lines = self.lines_under(&rect) + way;
            if best.is_none_or(|(least, _)| lines < least) {
                best = Some((lines, at));
            }
            if lines == 0 {
                break;
            }
        }
        best.map(|(_, at)| at)
    }
}

/// The blocks of a grid that `rect` lies in.
fn blocks(grid: [usize; 2], rect: &Rect) -> impl Iterator<Item = usize> + use<> {
    let at = |v: f32, i: usize| ((v / BLOCK).max(0.0) as usize).min(grid[i].max(1) - 1);
    let columns = at(rect.min[0], 0)..=at(rect.max[0], 0);
    let rows = at(rect.min[1], 1)..=at(rect.max[1], 1);
    rows.flat_map(move |row| columns.clone().map(move |column| row * grid[0] + column))
}

/// The words that the bits `from..to` lie in, with those bits.
fn masks(from: usize, to: usize) -> impl Iterator<Item = (usize, u64)> {
    let bits = move |word: usize| {
        let first = from.max(word * 64) - word * 64;
        let count = to.min(word * 64 + 64) - word * 64 - first;
        (word, u64::MAX >> (64 - count) << first)
    };
    let words = if from < to {
        from / 64..to.div_ceil(64)
    } else {
        0..0
    };
    words.map(bits)
}

/// A name to place.
pub(crate) struct Wanted<'a> {
    pub(crate) text: &'a str,
    pub(crate) size: f32,
    pub(crate) ink: Ink,
    /// Where it is noted when it has no room.
    pub(crate) or: LeftOut,
    pub(crate) within: Rect,
    /// The point it is about, which a line may join it to.
    pub(crate) about: Option<[f32; 2]>,
}

/// Places a name at the best of `places`, which a width gives; shortened where the whole name has no room, and noted as
/// left out where that has none either. Gives where it stands.
pub(crate) fn place<P: Iterator<Item = [f32; 2]>>(
    (scene, taken, measure): (&mut Scene, &mut Taken, &dyn Measure),
    wanted: &Wanted<'_>,
    places: impl Fn(f32) -> P,
) -> Option<Rect> {
    if wanted.text.is_empty() {
        return None;
    }
    let mut short = std::mem::take(&mut taken.short);
    let count = wanted.text.chars().count();
    let mut found = None;
    for keep in [count, count * 2 / 3, count * 2 / 5] {
        let text = if keep == count {
            wanted.text
        } else if keep >= SHORTEST {
            short.clear();
            short.extend(wanted.text.chars().take(keep));
            short.truncate(short.trim_end().len());
            short.push('…');
            &short
        } else {
            break;
        };
        let width = measure.width(text, wanted.size);
        let size = [width, wanted.size];
        if let Some(at) = taken.best(places(width), size, &wanted.within, wanted.about) {
            let run = scene.add_text(text);
            let text = Text {
                at,
                run,
                size: wanted.size,
                width,
                ink: wanted.ink,
                halo: true,
            };
            scene.add(wanted.or.pane, wanted.or.part, Form::Text(text));
            taken.text(text.rect());
            found = Some(text.rect());
            break;
        }
    }
    if found.is_none() {
        scene.left_out.push(wanted.or);
    }
    taken.short = short;
    found
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scene::Part;
    use crate::text::PlainFont;

    fn put(taken: &mut Taken, scene: &mut Scene, text: &str, within: Rect) -> Option<Rect> {
        let wanted = Wanted {
            text,
            size: 10.0,
            ink: Ink::Text,
            or: LeftOut {
                pane: 0,
                part: Part::Name(0),
                row: None,
            },
            within,
            about: None,
        };
        let places =
            |width: f32| [[width / 2.0 + 1.0, 10.0], [width / 2.0 + 1.0, 30.0]].into_iter();
        place((scene, taken, &PlainFont), &wanted, places)
    }

    #[test]
    fn a_line_takes_the_cells_it_passes() {
        let mut taken = Taken::default();
        taken.clear([400.0, 400.0]);
        taken.line([10.0, 390.0], [10.5, 10.0]);
        let count = |x: f32, y: f32| taken.lines_under(&Rect::about([x, y], [1.0, 1.0]));
        assert!(
            [12.0, 200.0, 258.0, 388.0]
                .iter()
                .all(|y| count(10.0, *y) > 0)
        );
        assert_eq!(
            [count(10.0, 4.0), count(20.0, 200.0), count(10.0, 397.0)],
            [0; 3]
        );
        let mut taken = Taken::default();
        taken.clear([400.0, 400.0]);
        taken.line([400.0, 0.0], [-100.0, 500.0]);
        let count = |x: f32, y: f32| taken.lines_under(&Rect::about([x, y], [1.0, 1.0]));
        assert!([5.0, 100.0, 300.0].iter().all(|x| count(*x, 400.0 - x) > 0));
        assert_eq!(count(100.0, 100.0), 0);
    }

    #[test]
    fn a_name_moves_then_shortens_then_leaves() {
        let (mut taken, mut scene) = (Taken::default(), Scene::default());
        taken.clear([200.0, 40.0]);
        let within = Rect {
            min: [0.0; 2],
            max: [200.0, 40.0],
        };
        taken.line([0.0, 10.0], [200.0, 10.0]);
        let first = put(&mut taken, &mut scene, "a long name", within).unwrap();
        assert_eq!(first.middle()[1], 30.0, "off the line");
        let second = put(&mut taken, &mut scene, "a long name", within).unwrap();
        assert_eq!(
            second.middle()[1],
            10.0,
            "over the line rather than over a text"
        );
        assert!(put(&mut taken, &mut scene, "a long name", within).is_none());
        assert_eq!(scene.left_out().len(), 1);
        taken.clear([200.0, 40.0]);
        let narrow = Rect {
            min: [0.0; 2],
            max: [40.0, 40.0],
        };
        put(&mut taken, &mut scene, "a long name", narrow).unwrap();
        let (_, last) = scene.texts().last().unwrap();
        assert_eq!(scene.text(last.run), "a long…");
    }

    #[test]
    fn texts_taken_back_leave_their_place_free() {
        let mut taken = Taken::default();
        taken.clear([200.0, 100.0]);
        let first = Rect::about([50.0, 50.0], [60.0, 10.0]);
        let second = Rect::about([70.0, 64.0], [60.0, 10.0]);
        taken.text(first);
        for _ in 0..2 {
            taken.text(second);
            assert!(!taken.is_free(&second), "taken");
            taken.back_to(1);
            assert!(taken.is_free(&second), "free again");
            assert!(!taken.is_free(&first), "the first stays");
        }
        assert_eq!(taken.count(), 1);
    }
}
